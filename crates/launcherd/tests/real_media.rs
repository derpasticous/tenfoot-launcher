//! The real Windows media sessions, by hand only (basic now playing,
//! 9 December 2026). Reads what plays now and writes the result to
//! `target/real-media.txt`; with `TENFOOT_MEDIA_TOGGLE=1` it also presses
//! play/pause twice through the session (never through the desktop's input).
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
