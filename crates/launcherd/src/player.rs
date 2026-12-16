//! The music player: one hidden `mpv.exe` (no window, no configuration of
//! its own), started for a stream and ended with the daemon. Windows' media
//! controls see it by itself, so the now-playing card (`media.rs`) has its
//! pause and stop buttons without a second control channel.
//!
//! mpv is looked for at every start, so one installed while Tenfoot runs is
//! found at once.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::platform::{HiddenProcess, NoHiddenProcess};

/// mpv's program, and the name its media session has in Windows.
pub const MPV: &str = if cfg!(windows) { "mpv.exe" } else { "mpv" };
/// Names the mpv to use, for development.
pub const MPV_ENV: &str = "TV_LAUNCHER_MPV";
/// How to fix a missing mpv (the `MISSING:` line).
pub const MPV_HOW: &str = "add it in Settings, This computer, or put mpv.exe next to launcherd.exe";

/// No window, no settings or scripts of the person's own mpv, no yt-dlp, and
/// an end when the stream ends; a station that stays silent for 15 s is given
/// up. A playlist from the internet may not name files on this PC.
const FLAGS: [&str; 10] = [
    "--no-config",
    "--no-video",
    "--force-window=no",
    "--idle=no",
    "--ytdl=no",
    "--no-terminal",
    "--load-scripts=no",
    "--load-unsafe-playlists=no",
    "--keep-open=no",
    "--network-timeout=15",
];

/// Where mpv is looked for.
pub type FindMpv = Arc<dyn Fn() -> Option<PathBuf> + Send + Sync>;

#[derive(Clone)]
pub struct Player {
    process: Arc<dyn HiddenProcess>,
    find: FindMpv,
    /// Laptop test mode: it plays without a sound.
    silent: bool,
}

/// No mpv and nothing to start it with (tests, other platforms).
impl Default for Player {
    fn default() -> Player {
        Player::new(Arc::new(NoHiddenProcess), Arc::new(|| None), true)
    }
}

impl Player {
    pub fn new(process: Arc<dyn HiddenProcess>, find: FindMpv, silent: bool) -> Player {
        Player { process, find, silent }
    }

    /// The installed mpv.
    pub fn program(&self) -> Option<PathBuf> {
        (self.find)()
    }

    /// Plays one stream, ending the one before.
    pub fn play(&self, program: &Path, stream: &StreamUrl) -> Result<(), String> {
        self.process.start(program, &arguments(stream, self.silent))
    }

    pub fn stop(&self) {
        self.process.stop();
    }

    /// mpv's exit code, said once, when it ended by itself.
    pub fn ended(&self) -> Option<i32> {
        self.process.ended()
    }
}

/// A stream's address: http or https with a host, no spaces or control
/// characters. The only thing the player takes, so nothing else reaches mpv.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StreamUrl(String);

impl StreamUrl {
    const LONGEST: usize = 2048;

    pub fn parse(text: &str) -> Option<StreamUrl> {
        let text = text.trim();
        let (scheme, rest) = text.split_once("://")?;
        let scheme = scheme.to_ascii_lowercase();
        let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
        let ok = matches!(scheme.as_str(), "http" | "https")
            && !host.is_empty()
            && text.len() <= StreamUrl::LONGEST
            && !text.contains(|c: char| c.is_whitespace() || c.is_control());
        ok.then(|| StreamUrl(format!("{scheme}://{rest}")))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// mpv's arguments. Everything after `--` is a file to mpv, never an option.
fn arguments(stream: &StreamUrl, silent: bool) -> Vec<String> {
    let mut args: Vec<String> = FLAGS.iter().map(|f| f.to_string()).collect();
    if silent {
        args.push("--ao=null".into());
    }
    args.push("--".into());
    args.push(stream.0.clone());
    args
}

/// The installed mpv: beside the daemon, named by [`MPV_ENV`], where
/// `Install-Mpv.ps1` puts it, then in PATH.
pub fn find_mpv() -> Option<PathBuf> {
    let beside = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf));
    let var = |name: &str| std::env::var_os(name).map(PathBuf::from);
    let installed =
        [var("LOCALAPPDATA").map(|d| d.join("Programs").join("mpv")), var("ProgramFiles").map(|d| d.join("mpv"))];
    let path = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect::<Vec<_>>()).unwrap_or_default();
    let folders: Vec<PathBuf> = installed.into_iter().flatten().chain(path).collect();
    candidates(beside.as_deref(), var(MPV_ENV), &folders).into_iter().find(|p| p.is_file())
}

/// Where mpv may be, best first. A folder that is not a full path (an empty
/// or relative PATH entry) is skipped: it would mean the current folder.
fn candidates(beside: Option<&Path>, named: Option<PathBuf>, folders: &[PathBuf]) -> Vec<PathBuf> {
    let near = beside.into_iter().flat_map(|d| [d.join(MPV), d.join("mpv").join(MPV)]);
    let rest = folders.iter().filter(|d| d.is_absolute()).map(|d| d.join(MPV));
    near.chain(named).chain(rest).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_web_addresses_are_streams() {
        for good in ["http://a.example/x.mp3", "https://a.example:8443/classic?b=1#c", "http://1.2.3.4:80"] {
            assert_eq!(StreamUrl::parse(good).map(|u| u.0).as_deref(), Some(good));
        }
        assert_eq!(StreamUrl::parse(" HTTPS://A.example/X ").unwrap().as_str(), "https://A.example/X");
        let long = format!("http://a.example/{}", "x".repeat(StreamUrl::LONGEST));
        for bad in [
            "",
            "--script=evil.lua",
            "--http://a.example/",
            "-http://a.example/",
            r"C:\Windows\win.ini",
            r"\\server\share\x.mp3",
            "file:///C:/x.mp3",
            "ftp://a.example/x",
            "edl://http://a.example/x",
            "av://lavfi:sine",
            "memory://http://x",
            "http://",
            "http:///x",
            "http:a.example",
            "http://a.example/a b",
            "http://a.example/a\n--script=x",
            "http://a.example/\0",
            &long,
        ] {
            assert_eq!(StreamUrl::parse(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn the_address_comes_last_after_the_end_of_the_options() {
        let args = arguments(&StreamUrl::parse("http://a.example/--script=x").unwrap(), false);
        let end = args.iter().position(|a| a == "--").unwrap();
        assert_eq!(args[end + 1..], ["http://a.example/--script=x"]);
        for flag in ["--no-config", "--no-video", "--force-window=no", "--idle=no", "--ytdl=no"] {
            assert!(args[..end].iter().any(|a| a == flag), "{flag}");
        }
        assert!(!args.contains(&"--ao=null".to_string()));
        let silent = arguments(&StreamUrl::parse("http://a.example/").unwrap(), true);
        assert!(silent.iter().position(|a| a == "--ao=null").unwrap() < silent.len() - 2);
    }

    #[test]
    fn mpv_beside_the_daemon_wins_and_relative_folders_are_skipped() {
        let root = std::env::temp_dir();
        let (beside, named, path) = (root.join("tenfoot"), root.join("dev").join(MPV), root.join("bin"));
        let found = candidates(Some(&beside), Some(named.clone()), &["".into(), "bin".into(), path.clone()]);
        assert_eq!(found, [beside.join(MPV), beside.join("mpv").join(MPV), named, path.join(MPV)]);
        assert!(candidates(None, None, &[]).is_empty());
    }
}
