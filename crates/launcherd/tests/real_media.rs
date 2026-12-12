//! The real Windows media sessions, by hand only (basic now playing,
//! 9 December 2026). Reads what plays now and writes the result to
//! `target/real-media.txt`; with `TENFOOT_MEDIA_TOGGLE=1` it also presses
//! play/pause twice through the session (never through the desktop's input).
//! It prints the song's position twice, 3 s apart (`position:` lines).
//! Start a player first (Spotify, or a public video in a separate browser
//! profile).
//!
//!   cargo test -p launcherd --test real_media -- --ignored --nocapture

#![cfg(windows)]

use std::fmt::Write as _;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use launcher_core::protocol::MediaRequest;
use launcherd::media::small_art;
use launcherd::platform::MediaSessions;
use launcherd::platform::windows::media::WinMediaSessions;

#[test]
#[ignore = "reads the real media sessions of this PC; run by hand"]
fn reads_the_current_session() {
    let sessions = WinMediaSessions::new();
    let events = Arc::new(AtomicUsize::new(0));
    let counter = events.clone();
    let mut out = String::new();
    let watched = sessions.watch(Arc::new(move || {
        counter.fetch_add(1, Ordering::SeqCst);
    }));
    let _ = writeln!(out, "watch: {watched:?}");
    let current = sessions.current();
    let _ = writeln!(out, "current: {current:?}");
    // The song's position (11 December 2026): read twice, 3 s apart, to see
    // whether the player moves it on by itself or only says when it changes.
    for look in 0..2 {
        if look > 0 {
            std::thread::sleep(Duration::from_secs(3));
        }
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis());
        match sessions.current() {
            Ok(Some(s)) => match s.timeline {
                Some(t) => {
                    let _ = writeln!(
                        out,
                        "position: {} ms of {} ms ({:?}), positionAt: {:?} ({} ms before now {now})",
                        t.position_ms,
                        t.duration_ms,
                        s.state,
                        t.at_unix_ms,
                        t.at_unix_ms.map_or(-1, |at| now as i128 - i128::from(at)),
                    );
                }
                None => {
                    let _ = writeln!(out, "position: none (the player gives no timeline, or the track has no length)");
                }
            },
            other => {
                let _ = writeln!(out, "position: no session ({other:?})");
            }
        }
    }
    let thumbnail = sessions.thumbnail();
    let small = thumbnail.as_deref().and_then(small_art);
    let _ = writeln!(
        out,
        "thumbnail: {:?} bytes, as a small JPEG: {:?} bytes",
        thumbnail.as_ref().map(Vec::len),
        small.as_ref().map(Vec::len)
    );
    if std::env::var_os("TENFOOT_MEDIA_TOGGLE").is_some() && matches!(current, Ok(Some(_))) {
        for _ in 0..2 {
            let done = sessions.control(MediaRequest::PlayPause);
            std::thread::sleep(Duration::from_secs(2));
            let _ = writeln!(out, "playPause: {done:?}, then: {:?}", sessions.current().map(|s| s.map(|s| s.state)));
        }
    }
    std::thread::sleep(Duration::from_millis(500));
    let _ = writeln!(out, "events while watching: {}", events.load(Ordering::SeqCst));
    sessions.unwatch();
    println!("{out}");
    let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/real-media.txt");
    std::fs::write(file, &out).expect("the result file");
    assert!(watched.is_ok(), "{out}");
    assert!(current.is_ok(), "{out}");
}
