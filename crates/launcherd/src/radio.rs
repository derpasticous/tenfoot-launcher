//! Internet radio: the Radio Browser directory (api.radio-browser.info), the
//! favourite stations, and the rules of "one sound at a time" for it. The
//! run loop's side is `supervisor/radio.rs`; the sound is `player.rs`.
//!
//! The directory is run by volunteers on servers that come and go. As its
//! documentation asks: the servers are found through DNS (then their names
//! through reverse DNS), one is taken at random and the next one when it does
//! not answer; requests carry the program's name and version; a station that
//! is played is counted. Nothing else is sent.

use std::collections::BTreeMap;
use std::hash::{BuildHasher, Hasher, RandomState};
use std::net::IpAddr;
use std::sync::atomic::AtomicU64;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use launcher_core::config::{ConfigPaths, read_json, write_json};
use launcher_core::protocol::{NowPlaying, Station};
use launcher_core::weather::percent_encode;
use serde::{Deserialize, Serialize};

use crate::ipc::{Incoming, JobDone};
use crate::platform::Sounds;
use crate::player::{MPV, StreamUrl};

/// What the directory asks every program to say about itself.
pub const CLIENT: &str = concat!("Tenfoot/", env!("CARGO_PKG_VERSION"));
/// Every server of the directory answers to this name.
pub const ALL_SERVERS: &str = "all.api.radio-browser.info";
/// A server's name ends like this; anything else is not asked.
const SERVER_SUFFIX: &str = ".api.radio-browser.info";
/// Servers asked before giving up, and how long each gets.
const TRIES: usize = 3;
const TIMEOUT_SECS: u64 = 8;
/// Stations in one answer: a few screens of tiles.
pub const LIMIT: usize = 60;
/// Longer names and tag lists are cut (anyone may add a station).
const LONGEST_TEXT: usize = 200;
/// How often the other programs' sound is looked at while the radio plays.
pub const LOOK: Duration = Duration::from_secs(1);

pub const NO_INTERNET: &str = "There is no internet connection. Connect to the internet, then try again.";
pub const NO_DIRECTORY: &str = "The list of radio stations is not answering. Try again in a few minutes.";
pub const NO_STATION: &str = "This station is not in the list any more. Choose another one.";
pub const NO_MPV: &str = "Radio needs the mpv player, which is not on this PC. Add it in Settings, This computer.";
pub const BAD_ADDRESS: &str = "This station has no address Tenfoot can play. Choose another one.";

pub fn not_answering(name: &str) -> String {
    format!("{name} is not answering. Choose another station, or try again later.")
}

// ----- the directory ----------------------------------------------------------

pub trait RadioNetwork: Send + Sync {
    /// The addresses of a name (DNS).
    fn addresses(&self, host: &str) -> Vec<IpAddr>;
    /// The name of an address (reverse DNS).
    fn name_of(&self, ip: IpAddr) -> Option<String>;
    /// One GET, as [`CLIENT`], with a timeout in seconds.
    fn get(&self, url: &str, seconds: u64) -> Result<String, String>;
}

/// No network (the run loop's default, so tests never reach out).
pub struct NoNetwork;

impl RadioNetwork for NoNetwork {
    fn addresses(&self, _: &str) -> Vec<IpAddr> {
        Vec::new()
    }
    fn name_of(&self, _: IpAddr) -> Option<String> {
        None
    }
    fn get(&self, _: &str, _: u64) -> Result<String, String> {
        Err("no network in this build".into())
    }
}

pub struct RealNetwork;

impl RadioNetwork for RealNetwork {
    fn addresses(&self, host: &str) -> Vec<IpAddr> {
        use std::net::ToSocketAddrs;
        (host, 443).to_socket_addrs().map(|found| found.map(|a| a.ip()).collect()).unwrap_or_default()
    }
    fn name_of(&self, ip: IpAddr) -> Option<String> {
        crate::platform::host_name_of(ip)
    }
    fn get(&self, url: &str, seconds: u64) -> Result<String, String> {
        launcher_core::weather::http_get_as(url, seconds, CLIENT)
    }
}

/// What a search asks for; empty fields are left out.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Search {
    query: Option<String>,
    /// A two-letter code (`GB`) or a name.
    country: Option<String>,
    tag: Option<String>,
}

impl Search {
    pub fn new(query: Option<String>, country: Option<String>, tag: Option<String>) -> Search {
        let clean = |s: Option<String>| s.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
        Search { query: clean(query), country: clean(country), tag: clean(tag) }
    }

    /// Nothing asked: the favourites and the most played stations.
    pub fn is_empty(&self) -> bool {
        *self == Search::default()
    }

    /// Working stations only, the most played first.
    fn path(&self) -> String {
        let mut path = format!("/json/stations/search?hidebroken=true&order=clickcount&reverse=true&limit={LIMIT}");
        let mut add = |key: &str, value: &str| path.push_str(&format!("&{key}={}", percent_encode(value)));
        if let Some(q) = &self.query {
            add("name", q);
        }
        if let Some(c) = &self.country {
            let code = c.len() == 2 && c.bytes().all(|b| b.is_ascii_alphabetic());
            if code { add("countrycode", &c.to_ascii_uppercase()) } else { add("country", c) }
        }
        if let Some(t) = &self.tag {
            add("tag", t);
        }
        path
    }
}

/// The station directory. Remembers the servers it found, the one that
/// answered last first.
pub struct Directory {
    net: Box<dyn RadioNetwork>,
    servers: Mutex<Vec<String>>,
}

impl Directory {
    pub fn new(net: Box<dyn RadioNetwork>) -> Directory {
        Directory { net, servers: Mutex::new(Vec::new()) }
    }

    pub fn search(&self, search: &Search) -> Result<Vec<Station>, String> {
        self.get(&search.path(), stations_from)
    }

    /// One station by its ID, as it is in the directory now.
    pub fn station(&self, uuid: &str) -> Result<Station, String> {
        if !is_station_id(uuid) {
            return Err(NO_STATION.into());
        }
        let found = self.get(&format!("/json/stations/byuuid?uuids={uuid}"), stations_from)?;
        found.into_iter().find(|s| s.station_uuid == uuid).ok_or_else(|| NO_STATION.to_string())
    }

    /// Tells the directory that a station is played, as it asks.
    pub fn count_play(&self, uuid: &str) -> Result<(), String> {
        if !is_station_id(uuid) {
            return Err(NO_STATION.into());
        }
        self.get(&format!("/json/url/{uuid}"), |_| Some(()))
    }

    /// The first server that gives an answer `read` understands.
    fn get<T>(&self, path: &str, read: impl Fn(&str) -> Option<T>) -> Result<T, String> {
        let mut servers = self.servers.lock().unwrap_or_else(PoisonError::into_inner).clone();
        if servers.is_empty() {
            servers = self.find_servers();
        }
        for i in 0..servers.len().min(TRIES) {
            let answer = self.net.get(&format!("https://{}{path}", servers[i]), TIMEOUT_SECS);
            if let Some(value) = answer.ok().and_then(|body| read(&body)) {
                servers.rotate_left(i);
                *self.servers.lock().unwrap_or_else(PoisonError::into_inner) = servers;
                return Ok(value);
            }
        }
        // Look for servers again the next time: the list may be old.
        self.servers.lock().unwrap_or_else(PoisonError::into_inner).clear();
        Err(NO_DIRECTORY.into())
    }

    /// DNS, then reverse DNS for the names (the certificates need them). Only
    /// a PC whose DNS does not give names asks the directory for its list.
    fn find_servers(&self) -> Vec<String> {
        #[derive(Deserialize)]
        struct Server {
            name: String,
        }
        let addresses = self.net.addresses(ALL_SERVERS);
        let mut names: Vec<String> =
            addresses.into_iter().filter_map(|ip| self.net.name_of(ip)).filter_map(|n| server_name(&n)).collect();
        if names.is_empty() {
            let list = self.net.get(&format!("https://{ALL_SERVERS}/json/servers"), TIMEOUT_SECS);
            let list: Vec<Server> = list.ok().and_then(|b| serde_json::from_str(&b).ok()).unwrap_or_default();
            names = list.iter().filter_map(|s| server_name(&s.name)).collect();
        }
        names.sort();
        names.dedup();
        if !names.is_empty() {
            let first = RandomState::new().build_hasher().finish() as usize % names.len();
            names.rotate_left(first);
        }
        names
    }
}

/// A server's name in small letters, when it is one of the directory's.
fn server_name(name: &str) -> Option<String> {
    let name = name.trim_end_matches('.').to_ascii_lowercase();
    let host = name.strip_suffix(SERVER_SUFFIX)?;
    let ok = !host.is_empty() && host != "all" && host.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-');
    ok.then_some(name)
}

/// Station IDs are UUIDs; nothing else goes into an address.
fn is_station_id(id: &str) -> bool {
    (1..=64).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

/// The stations in an answer that Tenfoot can show and play. `None` when it
/// is no list of stations at all (a sign-in page of a hotel's Wi-Fi).
fn stations_from(body: &str) -> Option<Vec<Station>> {
    let list: Vec<serde_json::Value> = serde_json::from_str(body).ok()?;
    let mut stations: Vec<Station> = Vec::new();
    for station in list.into_iter().filter_map(station_from) {
        if !stations.iter().any(|s| s.url_resolved == station.url_resolved) {
            stations.push(station);
        }
    }
    Some(stations)
}

fn station_from(value: serde_json::Value) -> Option<Station> {
    let serde_json::Value::Object(mut fields) = value else { return None };
    fields.retain(|_, v| !v.is_null());
    // `url_resolved` is the stream itself; `url` may be a playlist file.
    let resolved = fields.get("url_resolved").and_then(|v| v.as_str()).is_some_and(|u| !u.trim().is_empty());
    if !resolved {
        let url = fields.get("url")?.clone();
        fields.insert("url_resolved".into(), url);
    }
    let s: Station = serde_json::from_value(fields.into()).ok()?;
    let station = Station {
        url_resolved: StreamUrl::parse(&s.url_resolved)?.as_str().to_string(),
        name: tidy(&s.name),
        favicon: StreamUrl::parse(&s.favicon).map(|u| u.as_str().to_string()).unwrap_or_default(),
        country: tidy(&s.country),
        tags: tidy(&s.tags),
        favourite: false,
        station_uuid: s.station_uuid,
    };
    (is_station_id(&station.station_uuid) && !station.name.is_empty()).then_some(station)
}

/// One line of sensible length.
fn tidy(text: &str) -> String {
    let words: Vec<&str> =
        text.split(|c: char| c.is_whitespace() || c.is_control()).filter(|w| !w.is_empty()).collect();
    words.join(" ").chars().take(LONGEST_TEXT).collect::<String>().trim_end().to_string()
}

// ----- favourites ---------------------------------------------------------------

/// `radio.json`: the favourite stations as they were when chosen, so they
/// show without internet. The last one added comes last.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Favourites {
    pub schema: u32,
    #[serde(default)]
    pub favourites: Vec<Station>,
}

impl Default for Favourites {
    fn default() -> Favourites {
        Favourites { schema: 1, favourites: Vec::new() }
    }
}

impl Favourites {
    /// No file yet is no favourites; a file that does not read is an error,
    /// so it is never written over.
    pub fn load(paths: &ConfigPaths) -> std::io::Result<Favourites> {
        Ok(read_json(&paths.radio_file())?.unwrap_or_default())
    }

    pub fn save(&self, paths: &ConfigPaths) -> std::io::Result<()> {
        write_json(&paths.radio_file(), self)
    }

    pub fn get(&self, uuid: &str) -> Option<&Station> {
        self.favourites.iter().find(|s| s.station_uuid == uuid)
    }

    pub fn add(&mut self, station: Station) {
        if self.get(&station.station_uuid).is_none() {
            self.favourites.push(Station { favourite: true, ..station });
        }
    }

    pub fn remove(&mut self, uuid: &str) {
        self.favourites.retain(|s| s.station_uuid != uuid);
    }

    /// Takes a favourite's new name and address; true when they changed.
    pub fn refresh(&mut self, station: Station) -> bool {
        let new = Station { favourite: true, ..station };
        match self.favourites.iter_mut().find(|s| s.station_uuid == new.station_uuid) {
            Some(old) if *old != new => {
                *old = new;
                true
            }
            _ => false,
        }
    }

    /// Marks the favourites among `stations`; `first` also puts all of them
    /// in front (the answer to an empty search).
    pub fn mark(&self, stations: Vec<Station>, first: bool) -> Vec<Station> {
        let marked = stations.into_iter().map(|s| Station { favourite: self.get(&s.station_uuid).is_some(), ..s });
        if !first {
            return marked.collect();
        }
        let own = self.favourites.iter().map(|s| Station { favourite: true, ..s.clone() });
        own.chain(marked.filter(|s| !s.favourite)).collect()
    }
}

// ----- one sound at a time --------------------------------------------------------

/// Tells when another program starts to play. A program that played already
/// and would not pause does not count until it stops and starts again.
#[derive(Debug)]
pub struct OtherSounds {
    known: BTreeMap<String, usize>,
}

/// How many sessions of each program play, without our own mpv: one of the
/// `mpv.exe` sessions is ours (Windows does not say which), a second one is
/// the person's own mpv.
fn others(playing: &[String], own_runs: bool) -> BTreeMap<String, usize> {
    let mut counts = BTreeMap::new();
    for source in playing {
        *counts.entry(source.to_lowercase()).or_insert(0) += 1;
    }
    if own_runs && let Some(n) = counts.get_mut(MPV) {
        *n -= 1;
    }
    counts
}

impl OtherSounds {
    /// `playing`: what plays just before our mpv starts (`own_runs`: the one
    /// of the station before is still there).
    pub fn new(playing: &[String], own_runs: bool) -> OtherSounds {
        OtherSounds { known: others(playing, own_runs) }
    }

    /// The program that started to play since the last look, while ours runs.
    pub fn started(&mut self, playing: &[String]) -> Option<String> {
        let now = others(playing, true);
        let before = std::mem::take(&mut self.known);
        let new = now.iter().find(|(source, n)| **n > before.get(*source).copied().unwrap_or(0));
        let new = new.map(|(source, _)| source.clone());
        self.known = now;
        new
    }
}

/// Looks at the other programs' sound every [`LOOK`] until one starts to play
/// (the run loop hears it as [`RadioEvent::OtherSound`]) or the radio stops
/// (`stop`'s sender is gone). Runs only while the radio plays.
pub fn watch(sounds: &dyn Sounds, mut others: OtherSounds, play: u64, stop: &Receiver<()>, tx: &Sender<Incoming>) {
    while let Err(RecvTimeoutError::Timeout) = stop.recv_timeout(LOOK) {
        // A look that fails says nothing about what plays.
        let Ok(playing) = sounds.playing() else { continue };
        if let Some(source) = others.started(&playing) {
            let radio = Some(RadioEvent::OtherSound { play, source });
            let _ = tx.send(Incoming::JobDone(JobDone { radio, ..JobDone::default() }));
            return;
        }
    }
}

// ----- what the jobs tell the run loop ----------------------------------------------

/// A radio job's result. `search` and `play` are the request's number: an
/// answer to anything but the last request is dropped.
#[derive(Debug)]
pub enum RadioEvent {
    Found {
        search: u64,
        favourites_first: bool,
        result: Result<Vec<Station>, String>,
    },
    /// The station is known and the other players were asked to pause.
    Ready {
        play: u64,
        station: Station,
        others: OtherSounds,
        trouble: Option<String>,
    },
    NotFound {
        play: u64,
        message: String,
    },
    /// A station to add to the favourites.
    Favourite {
        result: Result<Station, String>,
    },
    /// A favourite as the directory has it now.
    Fresh(Station),
    /// Another program started to play.
    OtherSound {
        play: u64,
        source: String,
    },
    /// For the log only.
    Trouble(String),
}

/// The now-playing card for our own mpv: a stream without song titles has its
/// file name as the title, so the station's name stands there; next to a song
/// the station stands as the artist when there is none.
pub fn name_session(session: &mut NowPlaying, station: &Station) {
    if !session.source.as_deref().is_some_and(|s| s.eq_ignore_ascii_case(MPV)) {
        return;
    }
    let tail = station.url_resolved.trim_end_matches('/').rsplit('/').next().unwrap_or_default();
    let file = tail.split(['?', '#']).next().unwrap_or_default();
    let title = session.title.as_deref().unwrap_or_default();
    if title.is_empty() || title.contains("://") || title == tail || title == file {
        session.title = Some(station.name.clone());
    } else if session.artist.is_none() && title != station.name {
        session.artist = Some(station.name.clone());
    }
}

/// What the hidden player can play: one slot, so one sound at a time.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Heard {
    Station(Station),
    /// A song opened in Files.
    Song(launcher_core::files::LocalMedia),
}

impl Playing {
    pub fn station(&self) -> Option<&Station> {
        match &self.what {
            Heard::Station(station) => Some(station),
            Heard::Song(_) => None,
        }
    }

    pub fn song(&self) -> Option<&launcher_core::files::LocalMedia> {
        match &self.what {
            Heard::Song(song) => Some(song),
            Heard::Station(_) => None,
        }
    }
}

/// The run loop's radio state.
#[derive(Default)]
pub struct RadioRun {
    pub search: u64,
    /// The last play or stop request's number; jobs read it, so one that was
    /// overtaken does not pause anything.
    pub play: Arc<AtomicU64>,
    /// A station was asked for and is being looked up.
    pub asked: bool,
    /// The last answer's stations: playing one of them needs no lookup.
    pub found: Vec<Station>,
    pub playing: Option<Playing>,
}

/// The one thing Tenfoot's own hidden player plays.
pub struct Playing {
    /// The number of the request that started it.
    pub play: u64,
    pub what: Heard,
    /// Dropped with it, which ends [`watch`].
    pub watch: Option<Sender<()>>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::fake::radio::{FakeRadioNetwork, FakeSounds, STATIONS};
    use std::sync::mpsc::channel;

    fn rig() -> (Arc<FakeRadioNetwork>, Directory) {
        let net = Arc::new(FakeRadioNetwork::default());
        (net.clone(), Directory::new(Box::new(net)))
    }

    #[test]
    fn a_search_asks_one_found_server_for_working_stations() {
        let (net, d) = rig();
        let search = Search::new(Some(" jazz & blues ".into()), Some("gb".into()), Some("  ".into()));
        let found = d.search(&search).unwrap();
        assert_eq!(found[0].name, "Jazz One");
        let asked = net.asked();
        assert_eq!(asked[..3], ["dns all.api.radio-browser.info", "name 10.0.0.1", "name 10.0.0.2"]);
        let (server, query) = asked[3].split_once(".api.radio-browser.info").unwrap();
        assert!(["https://s1", "https://s2"].contains(&server), "{server}");
        assert_eq!(
            query,
            "/json/stations/search?hidebroken=true&order=clickcount&reverse=true&limit=60&name=jazz%20%26%20blues&countrycode=GB"
        );
        // The server is remembered.
        d.search(&Search::new(None, Some("United Kingdom".into()), Some("pop".into()))).unwrap();
        assert_eq!(net.asked().len(), 5);
        assert!(net.asked()[4].ends_with("&country=United%20Kingdom&tag=pop"));
    }

    #[test]
    fn the_next_server_is_asked_and_remembered_when_one_fails() {
        let (net, d) = rig();
        net.down("s1.api.radio-browser.info");
        for _ in 0..4 {
            assert!(d.search(&Search::default()).is_ok());
        }
        let to_s1 = net.asked().iter().filter(|a| a.starts_with("https://s1.")).count();
        assert!(to_s1 <= 1, "a server that failed is not asked first again: {:?}", net.asked());
        net.down("s2.api.radio-browser.info");
        assert_eq!(d.search(&Search::default()), Err(NO_DIRECTORY.to_string()));
        let before = net.asked().len();
        net.all_up();
        assert!(d.search(&Search::default()).is_ok());
        assert!(net.asked()[before].starts_with("dns "), "the servers are looked up again");
    }

    #[test]
    fn without_reverse_dns_the_directory_is_asked_for_its_servers() {
        let (net, d) = rig();
        net.no_names();
        assert!(d.search(&Search::default()).is_ok());
        assert!(net.asked().contains(&"https://all.api.radio-browser.info/json/servers".to_string()));
        assert!(net.asked().last().unwrap().starts_with("https://s3.api.radio-browser.info/json/stations/search"));
    }

    #[test]
    fn only_the_directorys_own_names_are_servers() {
        assert_eq!(server_name("DE1.api.radio-browser.info.").as_deref(), Some("de1.api.radio-browser.info"));
        for bad in ["static.10.0.0.1.clients.example", "evil.example/.api.radio-browser.info", ALL_SERVERS, ""] {
            assert_eq!(server_name(bad), None, "{bad}");
        }
    }

    #[test]
    fn stations_are_cleaned_and_unplayable_ones_left_out() {
        let found = stations_from(STATIONS).unwrap();
        let names: Vec<&str> = found.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, ["Jazz One", "Only a playlist"], "no file address, no nameless one, no double");
        assert_eq!(found[0].country, "The United Kingdom");
        assert_eq!(found[0].favicon, "", "not a web address");
        assert_eq!(found[1].url_resolved, "http://two.example/list.m3u", "`url` stands in");
        assert_eq!(found[1].country, "", "null is empty");
        assert_eq!(stations_from("<html>Sign in to the Wi-Fi</html>"), None);
        assert_eq!(stations_from("[]"), Some(vec![]));
        assert_eq!(tidy(&"é".repeat(500)).chars().count(), LONGEST_TEXT);
    }

    #[test]
    fn a_station_and_its_play_are_asked_by_id_only() {
        let (net, d) = rig();
        assert_eq!(d.station("aaaa-1").unwrap().name, "Jazz One");
        assert_eq!(d.station("gone-9"), Err(NO_STATION.to_string()));
        d.count_play("aaaa-1").unwrap();
        assert!(net.asked().last().unwrap().ends_with(".api.radio-browser.info/json/url/aaaa-1"));
        let before = net.asked().len();
        assert!(d.station("../x?y").is_err() && d.count_play("a/b").is_err() && d.station("").is_err());
        assert_eq!(net.asked().len(), before, "nothing was sent");
    }

    #[test]
    fn favourites_are_kept_marked_and_never_written_over() {
        let root = std::env::temp_dir().join(format!("tenfoot-radio-fav-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let paths = ConfigPaths::new(&root);
        let stations = stations_from(STATIONS).unwrap();
        let mut f = Favourites::load(&paths).unwrap();
        f.add(stations[1].clone());
        f.add(stations[1].clone());
        f.save(&paths).unwrap();
        let f = Favourites::load(&paths).unwrap();
        assert_eq!(f.favourites.len(), 1);
        let marks = |s: &[Station]| s.iter().map(|s| (s.name.clone(), s.favourite)).collect::<Vec<_>>();
        let (one, list) = (("Jazz One".to_string(), false), ("Only a playlist".to_string(), true));
        assert_eq!(marks(&f.mark(stations.clone(), false)), [one.clone(), list.clone()]);
        assert_eq!(marks(&f.mark(stations, true)), [list, one], "an empty search: favourites first, each once");
        std::fs::write(paths.radio_file(), "{ broken").unwrap();
        assert!(Favourites::load(&paths).is_err());
        let _ = std::fs::remove_dir_all(root);
    }

    fn playing(sources: &[&str]) -> Vec<String> {
        sources.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn our_own_mpv_is_not_another_sound_but_a_second_one_is() {
        let mut o = OtherSounds::new(&[], false);
        assert_eq!(o.started(&playing(&[])), None, "still connecting");
        assert_eq!(o.started(&playing(&[MPV])), None, "ours");
        assert_eq!(o.started(&playing(&[MPV, "Spotify.exe"])).as_deref(), Some("spotify.exe"));
        let mut o = OtherSounds::new(&[], false);
        assert_eq!(o.started(&playing(&[&MPV.to_uppercase(), MPV])).as_deref(), Some(MPV));
    }

    #[test]
    fn a_player_that_would_not_pause_counts_only_when_it_starts_again() {
        let mut o = OtherSounds::new(&playing(&["Chrome", MPV]), true);
        assert_eq!(o.started(&playing(&["Chrome", MPV])), None, "it played before the radio");
        assert_eq!(o.started(&playing(&[MPV])), None, "it stopped");
        assert_eq!(o.started(&playing(&["Chrome", MPV])).as_deref(), Some("chrome"));
    }

    #[test]
    fn the_watch_ends_with_the_radio_or_with_another_sound() {
        let sounds = FakeSounds::default();
        let (tx, rx) = channel();
        let (stop, stopped) = channel();
        drop(stop);
        watch(&sounds, OtherSounds::new(&[], false), 1, &stopped, &tx);
        assert!(rx.try_recv().is_err());
        let (_stop, stopped) = channel();
        sounds.set(&[MPV, "Spotify.exe"]);
        watch(&sounds, OtherSounds::new(&[], false), 7, &stopped, &tx);
        let Ok(Incoming::JobDone(done)) = rx.try_recv() else { panic!("nothing said") };
        assert!(matches!(done.radio, Some(RadioEvent::OtherSound { play: 7, source }) if source == "spotify.exe"));
    }

    #[test]
    fn the_card_names_the_station() {
        let mut station = stations_from(STATIONS).unwrap().remove(0);
        station.url_resolved = "https://s.example/a/live.mp3?x=1".into();
        let card = |source: &str, title: &str, artist: Option<&str>| {
            let mut s = NowPlaying {
                source: Some(source.into()),
                title: Some(title.into()),
                artist: artist.map(str::to_string),
                ..NowPlaying::default()
            };
            name_session(&mut s, &station);
            (s.title.unwrap(), s.artist)
        };
        let name = "Jazz One".to_string();
        assert_eq!(card(MPV, "live.mp3", None), (name.clone(), None));
        assert_eq!(card(MPV, "live.mp3?x=1", None), (name.clone(), None));
        assert_eq!(card(MPV, "https://s.example/a/live.mp3?x=1", None), (name.clone(), None));
        assert_eq!(card(MPV, "Band - Song", None), ("Band - Song".into(), Some(name)));
        assert_eq!(card(MPV, "Song", Some("Band")), ("Song".into(), Some("Band".into())));
        assert_eq!(card("Spotify.exe", "live.mp3", None), ("live.mp3".into(), None), "another player's card");
    }
}
