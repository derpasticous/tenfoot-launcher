//! The real station directory, the real mpv and the real media sessions, by
//! hand only (16 December 2026). It makes no sound (mpv plays to nowhere) and
//! pauses only its own mpv: when another program plays, that part is skipped.
//! Name an mpv with `TV_LAUNCHER_MPV` when none is installed.
//!
//!   cargo test -p launcherd --test real_radio -- --ignored --nocapture

#![cfg(windows)]

use std::sync::Arc;
use std::time::{Duration, Instant};

use launcherd::platform::windows::hidden_process::WinHiddenProcess;
use launcherd::platform::windows::media::WinMediaSessions;
use launcherd::platform::windows::sounds::WinSounds;
use launcherd::platform::{MediaSessions, Sounds};
use launcherd::player::{MPV, Player, StreamUrl, find_mpv};
use launcherd::radio::{ALL_SERVERS, Directory, RadioNetwork, RealNetwork, Search};

fn ours(sources: &[String]) -> usize {
    sources.iter().filter(|s| s.eq_ignore_ascii_case(MPV)).count()
}

/// Looks until `what` holds, for at most 20 s.
fn until(what: impl Fn(&[String]) -> bool) -> Vec<String> {
    let start = Instant::now();
    loop {
        let playing = WinSounds.playing().expect("the media sessions");
        if what(&playing) || start.elapsed() > Duration::from_secs(20) {
            return playing;
        }
        std::thread::sleep(Duration::from_millis(250));
    }
}

#[test]
#[ignore = "uses the internet and starts mpv; run by hand"]
fn a_real_station_plays_without_a_sound() {
    for ip in RealNetwork.addresses(ALL_SERVERS) {
        println!("server {ip}: {:?}", RealNetwork.name_of(ip));
    }
    let directory = Directory::new(Box::new(RealNetwork));
    let found = directory.search(&Search::new(None, Some("us".into()), Some("jazz".into()))).expect("stations");
    println!("{} stations", found.len());
    assert!(!found.is_empty());
    let station = directory.station(&found[0].station_uuid).expect("the station by its ID");
    assert_eq!(station.name, found[0].name);

    let process = Arc::new(WinHiddenProcess::default());
    let player = Player::new(process.clone(), Arc::new(find_mpv), true);
    let program = player.program().expect("an mpv (TV_LAUNCHER_MPV)");
    let before = WinSounds.playing().expect("the media sessions");
    println!("playing before: {before:?}");

    player.play(&program, &StreamUrl::parse(&station.url_resolved).expect("an address")).expect("mpv starts");
    let playing = until(|p| ours(p) > ours(&before));
    println!("playing with the radio: {playing:?}");
    assert_eq!(ours(&playing), ours(&before) + 1);
    std::thread::sleep(Duration::from_secs(4));
    let current = WinMediaSessions::new().current().expect("the current session");
    if let Some(s) = current.filter(|s| s.source.eq_ignore_ascii_case(MPV)) {
        println!("card: title {:?}, artist {:?}, {:?}, stop {}", s.title, s.artist, s.state, s.can_stop);
        println!("station: {:?} at {}", station.name, station.url_resolved);
    }
    if before.is_empty() && ours(&playing) == playing.len() {
        WinSounds.pause_all().expect("our mpv pauses");
        assert!(until(|p| p.is_empty()).is_empty(), "paused");
        println!("paused through Windows");
    } else {
        println!("pausing not tried: something else plays");
    }
    player.stop();
    assert_eq!(process.pid(), None);
    assert_eq!(ours(&until(|p| ours(p) == ours(&before))), ours(&before), "its session is gone");

    // A server that is not there.
    let started = Instant::now();
    player.play(&program, &StreamUrl::parse("http://127.0.0.1:1/x").expect("an address")).expect("mpv starts");
    let code = loop {
        if let Some(code) = player.ended() {
            break code;
        }
        assert!(started.elapsed() < Duration::from_secs(30), "mpv did not give up");
        std::thread::sleep(Duration::from_millis(100));
    };
    println!("no server: exit code {code} after {:?}", started.elapsed());
    assert_ne!(code, 0);
}
