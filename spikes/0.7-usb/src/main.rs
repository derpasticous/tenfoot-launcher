//! Spike 0.7: USB drives (plan §8.1, §4.11).
//!
//! Notices drives as they are plugged in (with or without Explorer), lists the
//! films, music, pictures and documents on them, proves a file can be read,
//! and makes a drive safe to remove on request. It never writes to a drive,
//! except the optional `--test-write` check of the "deny write" setting.
//!
//! Usage: spike-usb [--test-write] [--results dir]
//! While it runs, type `eject E` (any drive letter) and Enter, or `q` to stop.

mod platform;

use phase0_common::{Args, Csv, unix_time};
use platform::DriveEvent;
use std::io::{BufRead, Read};
use std::path::Path;
use std::sync::mpsc::channel;

const MEDIA_EXTENSIONS: [&str; 26] = [
    "mp4", "mkv", "avi", "mov", "m4v", "webm", "ts", "wmv", // films
    "mp3", "m4a", "flac", "ogg", "wav", "wma", "aac", // music
    "jpg", "jpeg", "png", "gif", "heic", "bmp", // pictures
    "pdf", "txt", "docx", "odt", "epub", // documents
];

fn is_media(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| MEDIA_EXTENSIONS.contains(&e.to_ascii_lowercase().as_str()))
}

fn main() {
    let args = Args::from_env();
    if let Err(message) = run(&args) {
        eprintln!("spike 0.7 stopped: {message}");
        std::process::exit(1);
    }
}

fn run(args: &Args) -> Result<(), String> {
    let test_write = args.flag("--test-write");
    let mut csv = Csv::create(&args.results_dir(), "spike-0.7-usb.csv", &["time", "event", "drive", "detail"])
        .map_err(|e| format!("cannot write results: {e}"))?;
    let mut log = |event: &str, drive: &str, detail: &str| {
        let _ = csv.row(&[unix_time().to_string(), event.into(), drive.into(), detail.into()]);
    };

    let policy = match platform::deny_write_policy() {
        Some(true) => "ON: Windows refuses writes to removable drives",
        Some(false) => "OFF: removable drives can be written (the launcher simply never writes)",
        None => "could not be read",
    };
    println!("Spike 0.7. 'Deny write access to removable disks' setting: {policy}");
    log("policy", "", policy);

    let (tx, rx) = channel::<DriveEvent>();
    platform::watch(tx)?;
    println!("Watching for drives. Plug in a USB stick.");
    println!("Type  eject E  (with the stick's letter) and press Enter to make it safe to remove; type  q  to stop.");
    println!();

    let (line_tx, line_rx) = channel::<String>();
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines().map_while(Result::ok) {
            if line_tx.send(line).is_err() {
                break;
            }
        }
    });

    loop {
        while let Ok(event) = rx.try_recv() {
            match event {
                DriveEvent::Arrived { root, label, file_system, removable, present } => {
                    let kind = if removable { "removable" } else { "fixed" };
                    let verb = if present { "present" } else { "arrived" };
                    println!("Drive {root} {verb}: \"{label}\", {file_system}, {kind}");
                    log(verb, &root, &format!("{label} {file_system} {kind}"));
                    if removable {
                        list_media(&root, &mut log);
                        if test_write {
                            write_test(&root, &mut log);
                        }
                    }
                }
                DriveEvent::Removed { root } => {
                    println!("Drive {root} removed.");
                    log("removed", &root, "");
                }
            }
        }
        match line_rx.recv_timeout(std::time::Duration::from_millis(200)) {
            Ok(line) => {
                let line = line.trim().to_ascii_lowercase();
                if line == "q" {
                    break;
                }
                if let Some(letter) = line.strip_prefix("eject").map(str::trim).filter(|l| l.len() == 1) {
                    let root = format!("{}:\\", letter.to_ascii_uppercase());
                    let steps = platform::eject(&root);
                    let all_ok = !steps.is_empty() && steps.iter().all(|s| s.ok);
                    for s in &steps {
                        println!("  {:<32} {}{}", s.name, if s.ok { "ok" } else { "FAILED " }, s.detail);
                        log(
                            "eject-step",
                            &root,
                            &format!("{}: {} {}", s.name, if s.ok { "ok" } else { "failed" }, s.detail),
                        );
                    }
                    if all_ok {
                        println!("  >>> {root} is safe to remove. Unplug it now and watch for a Windows warning. <<<");
                    } else {
                        println!("  The drive is NOT safe to remove yet.");
                    }
                    log("eject", &root, if all_ok { "safe to remove" } else { "not safe" });
                } else if !line.is_empty() {
                    println!("Type  eject E  or  q");
                }
            }
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
        }
    }
    println!("Stopped. Fill in spike 0.7 in the results sheet.");
    Ok(())
}

fn list_media(root: &str, log: &mut impl FnMut(&str, &str, &str)) {
    let mut found = Vec::new();
    collect_media(Path::new(root), 0, &mut found);
    println!("  {} media file(s) found (films, music, pictures, documents; other files hidden).", found.len());
    for path in found.iter().take(15) {
        println!("    {}", path.display());
    }
    log("listed", root, &format!("{} media files", found.len()));
    if let Some(first) = found.first() {
        let mut buf = [0u8; 4096];
        let read = std::fs::File::open(first).and_then(|mut f| f.read(&mut buf));
        match read {
            Ok(n) => {
                println!("  Read {n} bytes from {} (opened read-only).", first.display());
                log("read", root, &format!("ok: {}", first.display()));
            }
            Err(e) => {
                println!("  Could not read {}: {e}", first.display());
                log("read", root, &format!("failed: {e}"));
            }
        }
    }
}

fn collect_media(dir: &Path, depth: u32, found: &mut Vec<std::path::PathBuf>) {
    if depth > 3 || found.len() >= 500 {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_media(&path, depth + 1, found);
        } else if is_media(&path) {
            found.push(path);
        }
    }
}

fn write_test(root: &str, log: &mut impl FnMut(&str, &str, &str)) {
    let path = Path::new(root).join("phase0-write-test.tmp");
    match std::fs::write(&path, b"phase 0 write test") {
        Ok(()) => {
            let _ = std::fs::remove_file(&path);
            println!("  Write test: writing WAS allowed (the test file was removed again).");
            log("write-test", root, "allowed");
        }
        Err(e) => {
            println!("  Write test: writing was refused ({e}).");
            log("write-test", root, &format!("refused: {e}"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filters_media_files() {
        assert!(is_media(Path::new("E:\\Films\\Holiday.MKV")));
        assert!(is_media(Path::new("photo.jpeg")));
        assert!(!is_media(Path::new("setup.exe")));
        assert!(!is_media(Path::new("autorun.inf")));
        assert!(!is_media(Path::new("no_extension")));
    }
}
