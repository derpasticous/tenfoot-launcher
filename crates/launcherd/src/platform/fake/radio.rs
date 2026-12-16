//! Fakes for the radio: a scripted station directory, scripted sounds of
//! other programs, and a hidden program that never starts anything.

use std::net::IpAddr;
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use crate::platform::{HiddenProcess, Sounds};
use crate::radio::RadioNetwork;

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// An answer as the directory gives it: two stations that can be shown, one
/// the same stream again, one with a file address and one without a name.
pub const STATIONS: &str = r#"[
 {"stationuuid":"aaaa-1","name":" Jazz\tOne ","url":"http://one.example/l.pls","url_resolved":"https://one.example/live.mp3","favicon":"data:image/png;base64,AA","country":"The United Kingdom","countrycode":"GB","tags":"jazz,blues","votes":3,"lastcheckok":1},
 {"stationuuid":"aaaa-2","name":"Jazz One again","url":"","url_resolved":"https://one.example/live.mp3","favicon":"","country":"","tags":""},
 {"stationuuid":"bbbb-1","name":"Only a playlist","url":"http://two.example/list.m3u","url_resolved":"","favicon":"https://two.example/i.png","country":null,"tags":"news"},
 {"stationuuid":"cccc-1","name":"A file","url":"file:///C:/x.mp3","url_resolved":"file:///C:/x.mp3","favicon":"","country":"","tags":""},
 {"stationuuid":"dddd-1","name":"  ","url":"http://three.example/","url_resolved":"http://three.example/","favicon":"","country":"","tags":""}
]"#;

#[derive(Default)]
struct Net {
    asked: Vec<String>,
    down: Vec<String>,
    no_names: bool,
}

/// Servers `s1` and `s2` (DNS); without reverse DNS the list names `s3`.
#[derive(Default)]
pub struct FakeRadioNetwork(Mutex<Net>);

impl FakeRadioNetwork {
    /// Every lookup and address asked for, in order.
    pub fn asked(&self) -> Vec<String> {
        lock(&self.0).asked.clone()
    }
    /// Addresses with `part` in them do not answer.
    pub fn down(&self, part: &str) {
        lock(&self.0).down.push(part.into());
    }
    pub fn all_up(&self) {
        lock(&self.0).down.clear();
    }
    pub fn no_names(&self) {
        lock(&self.0).no_names = true;
    }
}

impl RadioNetwork for Arc<FakeRadioNetwork> {
    fn addresses(&self, host: &str) -> Vec<IpAddr> {
        lock(&self.0).asked.push(format!("dns {host}"));
        vec![IpAddr::from([10, 0, 0, 1]), IpAddr::from([10, 0, 0, 2])]
    }

    fn name_of(&self, ip: IpAddr) -> Option<String> {
        let mut net = lock(&self.0);
        net.asked.push(format!("name {ip}"));
        let last = ip.to_string().chars().last()?;
        (!net.no_names).then(|| format!("s{last}.api.radio-browser.info"))
    }

    fn get(&self, url: &str, _: u64) -> Result<String, String> {
        let mut net = lock(&self.0);
        net.asked.push(url.into());
        if net.down.iter().any(|part| url.contains(part.as_str())) {
            return Err("timed out".into());
        }
        if url.ends_with("/json/servers") {
            return Ok(
                r#"[{"ip":"10.0.0.3","name":"s3.api.radio-browser.info"},{"ip":"1","name":"evil.example"}]"#.into()
            );
        }
        if url.contains("/json/url/") {
            return Ok(r#"{"ok":true}"#.into());
        }
        Ok(if url.contains("gone-9") { "[]".into() } else { STATIONS.into() })
    }
}

#[derive(Default)]
struct Others {
    playing: Vec<String>,
    stubborn: bool,
    pauses: usize,
}

/// What other programs play, as scripted.
#[derive(Default)]
pub struct FakeSounds(Mutex<Others>);

impl FakeSounds {
    pub fn set(&self, sources: &[&str]) {
        lock(&self.0).playing = sources.iter().map(|s| s.to_string()).collect();
    }
    /// From now on nothing pauses when asked.
    pub fn stubborn(&self) {
        lock(&self.0).stubborn = true;
    }
    pub fn pauses(&self) -> usize {
        lock(&self.0).pauses
    }
}

impl Sounds for FakeSounds {
    fn playing(&self) -> Result<Vec<String>, String> {
        Ok(lock(&self.0).playing.clone())
    }

    fn pause_all(&self) -> Result<(), String> {
        let mut others = lock(&self.0);
        others.pauses += 1;
        if others.stubborn {
            return Err("1 player(s) did not pause".into());
        }
        others.playing.clear();
        Ok(())
    }
}

#[derive(Default)]
struct Hidden {
    /// The arguments of each start.
    starts: Vec<Vec<String>>,
    running: bool,
    ended: Option<i32>,
    refuse: bool,
}

/// Records what would have been started.
#[derive(Default)]
pub struct FakeHiddenProcess(Mutex<Hidden>);

impl FakeHiddenProcess {
    pub fn starts(&self) -> Vec<Vec<String>> {
        lock(&self.0).starts.clone()
    }
    pub fn running(&self) -> bool {
        lock(&self.0).running
    }
    /// It ends by itself with this code.
    pub fn end(&self, code: i32) {
        let mut h = lock(&self.0);
        h.running = false;
        h.ended = Some(code);
    }
    /// From now on it does not start.
    pub fn refuse(&self) {
        lock(&self.0).refuse = true;
    }
}

impl HiddenProcess for FakeHiddenProcess {
    fn start(&self, _: &Path, args: &[String]) -> Result<(), String> {
        let mut h = lock(&self.0);
        h.running = false;
        h.ended = None;
        if h.refuse {
            return Err("access denied".into());
        }
        h.starts.push(args.to_vec());
        h.running = true;
        Ok(())
    }

    fn stop(&self) {
        let mut h = lock(&self.0);
        h.running = false;
        h.ended = None;
    }

    fn ended(&self) -> Option<i32> {
        lock(&self.0).ended.take()
    }
}
