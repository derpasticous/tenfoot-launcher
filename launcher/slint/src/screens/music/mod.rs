//! The Music screen: what plays now (with the way to the visualizer),
//! internet radio, the favorite stations and the person's own music.
//!
//! - Radio and the favorites are the daemon's (`radio {action}`, answered
//!   with `results`, `state` and `failed`); this screen only asks and shows.
//!   An empty search gives the popular stations with the favorites first,
//!   which is also how the favorites are read.
//! - What plays is the now-playing session every home screen shows (our own
//!   radio has one too), or the station where its player has none.
//! - My music is a list another part fills ([`Track`]); until then it offers
//!   to choose a folder.
//!
//! Views: "" and "radio", "favorites", "library" (Blue Bar's buttons under
//! Music, the contract test, the pictures).

use launcher_core::protocol::{Action, DaemonMessage, MediaRequest, RadioReply, RadioRequest, Station, UiMessage};
use slint::{ComponentHandle, ModelRc, VecModel};

use super::{Ctx, Screen, TextMode, TextRequest, visualiser};
use crate::{ChoiceData, MusicRow, MusicState, NowPlaying, Tokens};

pub const VIEWS: &[&str] = &["", "radio", "favorites", "library"];

const NOW: &str = "now";
const RADIO: &str = "radio";
const FAVORITES: &str = "favorites";
const LIBRARY: &str = "library";
const STATION: &str = "music-station-";
const SAVED: &str = "music-saved-";
const TRACK: &str = "music-track-";
const KIND: &str = "music-kind-";
const SECTION: &str = "music-section-";
const GROUP: &str = "group-";
/// The `Ctx::request_text` key of the search.
const SEARCH: &str = "search";
const LONGEST_SEARCH: usize = 60;

/// The kinds of stations: the value, its name, and the directory's tag.
const KINDS: [(&str, &str, &str); 14] = [
    ("popular", "Popular", ""),
    ("pop", "Pop", "pop"),
    ("rock", "Rock", "rock"),
    ("dance", "Dance", "dance"),
    ("hiphop", "Hip-hop", "hip hop"),
    ("soul", "Soul", "soul"),
    ("jazz", "Jazz", "jazz"),
    ("classical", "Classical", "classical"),
    ("country", "Country", "country"),
    ("chill", "Chill", "chillout"),
    ("eighties", "80s", "80s"),
    ("oldies", "Oldies", "oldies"),
    ("news", "News", "news"),
    ("talk", "Talk", "talk"),
];
const POPULAR: &str = "popular";

pub fn make() -> Box<dyn Screen> {
    Box::new(Music::default())
}

/// A song on this PC (filled by the part that reads the music folder).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Track {
    pub title: String,
    pub artist: String,
    pub album: String,
    /// In seconds; 0: not known.
    pub length: u32,
}

/// Made-up songs for offline mode.
fn sample_tracks() -> Vec<Track> {
    let track = |title: &str, artist: &str, album: &str, length| Track {
        title: title.into(),
        artist: artist.into(),
        album: album.into(),
        length,
    };
    vec![
        track("Amber Streetlights", "Nova Lane", "Night Bus", 222),
        track("Copper Sky", "The Quiet Miles", "Slow Harbour", 251),
        track("Half Past Never", "Mara Vell", "Postcards", 198),
        track("Low Tide", "The Harbour Lights", "Slow Harbour", 305),
        track("Paper Moons", "Mara Vell", "Postcards", 187),
        track("Stillwater Tides", "The Harbour Lights", "Slow Harbour", 215),
        track("The Long Way Home", "Nova Lane", "Night Bus", 274),
    ]
}

/// The first two of a station's tags, with a capital ("Jazz, Smooth jazz").
fn tags(station: &Station) -> String {
    let capital = |t: &str| {
        let mut c = t.chars();
        c.next().map(|first| first.to_uppercase().chain(c).collect::<String>()).unwrap_or_default()
    };
    let named: Vec<String> =
        station.tags.split(',').map(str::trim).filter(|t| !t.is_empty()).take(2).map(capital).collect();
    named.join(", ")
}

/// A station's line: its kind of music and its country.
pub fn station_detail(station: &Station) -> String {
    // The directory's long official names.
    let country = match station.country.trim() {
        "The United States Of America" => "United States",
        "The United Kingdom Of Great Britain And Northern Ireland" => "United Kingdom",
        "The Russian Federation" => "Russia",
        other => other.strip_prefix("The ").unwrap_or(other),
    };
    let tags = tags(station);
    match (tags.is_empty(), country.is_empty()) {
        (false, false) => format!("{tags} · {country}"),
        (false, true) => tags,
        (true, _) => country.to_string(),
    }
}

/// "3:42"; "" when it is not known.
fn minutes(seconds: u32) -> String {
    if seconds == 0 { String::new() } else { format!("{}:{:02}", seconds / 60, seconds % 60) }
}

fn now<'a>(ctx: &'a Ctx) -> NowPlaying<'a> {
    ctx.ui.global::<NowPlaying>()
}

/// What the screen waits for, or what went wrong.
#[derive(Clone, Debug, Default, PartialEq)]
enum Status {
    #[default]
    Quiet,
    Looking,
    Connecting(String),
    Failed(String),
}

#[derive(Default)]
struct Music {
    open: bool,
    kind: String,
    query: String,
    stations: Vec<Station>,
    /// The favorites, once they were read.
    saved: Option<Vec<Station>>,
    /// A list was asked for and not answered yet: is it the empty search
    /// (which also gives the favorites)?
    asked: Option<bool>,
    status: Status,
    /// The station asked to play last.
    wanted: Option<String>,
    tracks: Vec<Track>,
}

impl Music {
    fn state<'a>(ctx: &'a Ctx) -> MusicState<'a> {
        ctx.ui.global::<MusicState>()
    }

    // ----- Asking -----

    fn look(&mut self, ctx: &mut Ctx) {
        let tag = KINDS.iter().find(|(id, ..)| *id == self.kind).map_or("", |(_, _, tag)| *tag);
        let query = (!self.query.is_empty()).then(|| self.query.clone());
        let tag = (query.is_none() && !tag.is_empty()).then(|| tag.to_string());
        self.asked = Some(query.is_none() && tag.is_none());
        self.stations.clear();
        self.status = Status::Looking;
        ctx.send(UiMessage::Radio(RadioRequest::Search { query, country: None, tag }));
        self.show(ctx);
    }

    /// The first time a section needs the stations.
    /// Shows a section, and reads its list the first time. What failed in
    /// another section is not said here.
    fn turn_to(&mut self, ctx: &mut Ctx, section: &str) {
        let state = Self::state(ctx);
        if state.get_section() != section {
            state.set_section(section.into());
            if matches!(self.status, Status::Failed(_)) {
                self.status = Status::Quiet;
                self.show(ctx);
            }
        }
        self.look_once(ctx, section);
    }

    fn look_once(&mut self, ctx: &mut Ctx, section: &str) {
        let needs = match section {
            RADIO => self.stations.is_empty(),
            FAVORITES => self.saved.is_none(),
            _ => false,
        };
        if needs && self.asked.is_none() && !matches!(self.status, Status::Failed(_)) {
            if section == FAVORITES {
                self.kind = POPULAR.into();
                self.query.clear();
            }
            self.look(ctx);
        }
    }

    /// OK on a station: play it, or stop it when it plays.
    fn play(&mut self, ctx: &mut Ctx, station: &Station) {
        if ctx.shared.station.as_ref().is_some_and(|s| s.station_uuid == station.station_uuid) {
            ctx.send(UiMessage::Radio(RadioRequest::Stop));
            return;
        }
        self.status = Status::Connecting(station.name.clone());
        self.wanted = Some(station.station_uuid.clone());
        ctx.send(UiMessage::Radio(RadioRequest::Play { station_uuid: station.station_uuid.clone() }));
        self.show(ctx);
    }

    fn is_saved(&self, station: &Station) -> bool {
        match &self.saved {
            Some(saved) => saved.iter().any(|s| s.station_uuid == station.station_uuid),
            None => station.favourite,
        }
    }

    /// Into Favorites, or out of them.
    fn keep(&mut self, ctx: &mut Ctx, station: &Station) {
        let on = !self.is_saved(station);
        ctx.send(UiMessage::Radio(RadioRequest::Favourite { station_uuid: station.station_uuid.clone(), on }));
        // (Not read yet: the next empty search gives them all.)
        if let Some(saved) = &mut self.saved {
            saved.retain(|s| s.station_uuid != station.station_uuid);
            if on {
                saved.push(Station { favourite: true, ..station.clone() });
            }
        }
        for s in self.stations.iter_mut().filter(|s| s.station_uuid == station.station_uuid) {
            s.favourite = on;
        }
        let name = &station.name;
        ctx.notice(&if on { format!("{name} is in Favorites.") } else { format!("{name} is no longer in Favorites.") });
        self.show(ctx);
    }

    fn station_at(&self, item: &str) -> Option<Station> {
        let at = |prefix: &str| item.strip_prefix(prefix).and_then(|i| i.parse::<usize>().ok());
        match (at(STATION), at(SAVED)) {
            (Some(i), _) => self.stations.get(i).cloned(),
            (_, Some(i)) => self.saved.as_ref()?.get(i).cloned(),
            _ => None,
        }
    }

    fn go_to(&mut self, ctx: &mut Ctx, section: &str) {
        self.turn_to(ctx, section);
        self.show(ctx);
        let prefix = if ctx.ui.global::<Tokens>().get_glass() { GROUP } else { SECTION };
        ctx.focus_item(&format!("{prefix}{section}"));
    }

    // ----- Showing -----

    fn station_row(&self, ctx: &Ctx, station: &Station) -> MusicRow {
        let playing = ctx.shared.station.as_ref().is_some_and(|s| s.station_uuid == station.station_uuid);
        let saved = self.is_saved(station);
        let detail = station_detail(station);
        let hint = format!(
            "Press OK to {}. Press Menu to {} Favorites.",
            if playing { "stop it" } else { "listen" },
            if saved { "take it out of" } else { "keep it in" },
        );
        let mut label = station.name.clone();
        for (say, more) in [(!detail.is_empty(), detail.as_str()), (playing, "playing"), (saved, "favorite")] {
            if say {
                label.push_str(", ");
                label.push_str(more);
            }
        }
        MusicRow {
            name: station.name.as_str().into(),
            detail: detail.into(),
            playing,
            favorite: saved,
            hint: hint.into(),
            label: label.into(),
        }
    }

    fn track_row(track: &Track, playing: bool) -> MusicRow {
        let length = minutes(track.length);
        let detail = if length.is_empty() { track.artist.clone() } else { format!("{} · {length}", track.artist) };
        MusicRow {
            name: track.title.as_str().into(),
            label: format!("{}, {detail}", track.title).into(),
            detail: detail.into(),
            playing,
            favorite: false,
            hint: format!("From {}. Press OK to play.", track.album).into(),
        }
    }

    fn show(&self, ctx: &Ctx) {
        let s = Self::state(ctx);
        s.set_kind(if self.query.is_empty() { self.kind.as_str() } else { "" }.into());
        s.set_query(self.query.as_str().into());
        let rows = |list: &[Station]| {
            ModelRc::new(VecModel::from(list.iter().map(|st| self.station_row(ctx, st)).collect::<Vec<_>>()))
        };
        s.set_stations(rows(&self.stations));
        s.set_saved(rows(self.saved.as_deref().unwrap_or_default()));
        s.set_saved_known(self.saved.is_some());
        let (text, waiting, warning) = match &self.status {
            Status::Quiet => (String::new(), false, false),
            Status::Looking => ("Looking for stations…".into(), true, false),
            Status::Connecting(name) => (format!("Connecting to {name}…"), true, false),
            Status::Failed(why) => (why.clone(), false, true),
        };
        s.set_status(text.into());
        s.set_waiting(waiting);
        s.set_warning(warning);
        let playing = now(ctx).get_shown().then(|| now(ctx).get_title());
        let tracks: Vec<MusicRow> = self
            .tracks
            .iter()
            .map(|t| Self::track_row(t, playing.as_ref().is_some_and(|p| p.as_str() == t.title)))
            .collect();
        s.set_tracks(ModelRc::new(VecModel::from(tracks)));
        self.show_song(ctx);
    }

    fn show_song(&self, ctx: &Ctx) {
        let s = Self::state(ctx);
        let p = now(ctx);
        let station = ctx.shared.station.as_ref();
        s.set_station(station.is_some());
        s.set_station_saved(station.is_some_and(|st| self.is_saved(st)));
        s.set_visualiser(visualiser::is_on(ctx.shared));
        let session = p.get_shown();
        s.set_has_song(session || station.is_some());
        s.set_has_cover(session && p.get_has_art());
        s.set_timed(session && p.get_progress() >= 0.0);
        if session {
            s.set_title(p.get_title());
            s.set_artist(p.get_artist());
            s.set_source(if station.is_some() { "Internet radio".into() } else { p.get_source() });
            s.set_spoken(p.get_spoken());
            s.set_cover(p.get_art());
            s.set_playing(p.get_playing());
            s.set_can_pause(p.get_can_play_pause());
            s.set_can_next(p.get_can_next());
            s.set_can_previous(p.get_can_previous());
            s.set_can_stop(p.get_can_stop() || station.is_some());
        } else if let Some(station) = station {
            s.set_title(station.name.as_str().into());
            s.set_artist(station_detail(station).into());
            s.set_source("Internet radio".into());
            s.set_spoken(station.name.as_str().into());
            s.set_playing(true);
            s.set_can_pause(false);
            s.set_can_next(false);
            s.set_can_previous(false);
            s.set_can_stop(true);
        }
    }

    fn radio_said(&mut self, reply: &RadioReply) {
        match reply {
            RadioReply::Results { stations } => {
                // The empty search has the favorites, all of them, first.
                if self.asked == Some(true) {
                    self.saved = Some(stations.iter().filter(|s| s.favourite).cloned().collect());
                }
                self.asked = None;
                self.stations.clone_from(stations);
                if stations.is_empty() {
                    self.status = Status::Failed("No station was found. Try another name or kind of music.".into());
                } else if self.status == Status::Looking {
                    self.status = Status::Quiet;
                }
            }
            RadioReply::State { station, playing } => {
                let is_wanted = station.as_ref().map(|s| &s.station_uuid) == self.wanted.as_ref();
                if *playing && is_wanted {
                    self.wanted = None;
                    self.status = Status::Quiet;
                }
            }
            RadioReply::Failed { message } => {
                self.asked = None;
                self.wanted = None;
                self.status = Status::Failed(message.clone());
            }
        }
    }
}

impl Screen for Music {
    fn enter(&mut self, ctx: &mut Ctx, view: &str) {
        self.open = true;
        if self.kind.is_empty() {
            self.kind = POPULAR.into();
        }
        self.status = Status::Quiet;
        self.asked = None;
        if ctx.shared.offline && self.tracks.is_empty() {
            self.tracks = sample_tracks();
        }
        let kinds: Vec<ChoiceData> = KINDS
            .iter()
            .map(|(id, name, _)| ChoiceData { value: (*id).into(), label: (*name).into(), disabled: false })
            .collect();
        Self::state(ctx).set_kinds(ModelRc::new(VecModel::from(kinds)));
        crate::data::catch_up_position(ctx.ui);
        let section = if [RADIO, FAVORITES, LIBRARY].contains(&view) { view } else { NOW };
        if section == NOW {
            Self::state(ctx).set_section(NOW.into());
            self.show(ctx);
        } else {
            self.go_to(ctx, section);
        }
    }

    fn leave(&mut self, _ctx: &mut Ctx) {
        self.open = false;
    }

    fn link_lost(&mut self, ctx: &mut Ctx) {
        self.asked = None;
        if matches!(self.status, Status::Looking | Status::Connecting(_)) {
            self.status = Status::Quiet;
        }
        if self.open {
            self.show(ctx);
        }
    }

    fn focus_changed(&mut self, ctx: &mut Ctx, item: &str) {
        // A group at the left shows its rows as soon as it is reached.
        if let Some(section) = item.strip_prefix(GROUP) {
            self.turn_to(ctx, section);
        }
    }

    fn select(&mut self, ctx: &mut Ctx, item: &str) {
        if let Some(station) = self.station_at(item) {
            return self.play(ctx, &station);
        }
        if let Some(section) = item.strip_prefix(SECTION) {
            return self.go_to(ctx, section);
        }
        if let Some(kind) = item.strip_prefix(KIND) {
            self.kind = kind.to_string();
            self.query.clear();
            return self.look(ctx);
        }
        match item {
            "music-back" => ctx.close(),
            "music-visualiser" => ctx.open("visualiser", ""),
            "music-pause" => ctx.send(UiMessage::Media(MediaRequest::PlayPause)),
            "music-next" => ctx.send(UiMessage::Media(MediaRequest::Next)),
            "music-previous" => ctx.send(UiMessage::Media(MediaRequest::Previous)),
            "music-stop" if ctx.shared.station.is_some() => ctx.send(UiMessage::Radio(RadioRequest::Stop)),
            "music-stop" => ctx.send(UiMessage::Media(MediaRequest::Stop)),
            "music-favorite" => {
                if let Some(station) = ctx.shared.station.clone() {
                    self.keep(ctx, &station);
                }
            }
            "music-find" | "music-find-stations" => self.go_to(ctx, RADIO),
            "music-search" => ctx.request_text(TextRequest {
                key: SEARCH.into(),
                mode: TextMode::Text,
                title: "Search for a radio station".into(),
                initial: self.query.clone(),
                max_len: Some(LONGEST_SEARCH),
            }),
            "music-folder" => ctx.notice("Choosing a music folder is not built yet."),
            _ => {
                let i = item.strip_prefix(TRACK).and_then(|i| i.parse::<usize>().ok());
                if let Some(track) = i.and_then(|i| self.tracks.get(i)) {
                    ctx.notice(&format!("{} can't play yet: that is not built.", track.title));
                }
            }
        }
    }

    fn text_entered(&mut self, ctx: &mut Ctx, key: &str, text: &str, done: bool) {
        if key == SEARCH && done {
            self.query = text.trim().to_string();
            if self.query.is_empty() {
                self.kind = POPULAR.into();
            }
            self.look(ctx);
        }
    }

    fn menu(&mut self, ctx: &mut Ctx, focused: &str) {
        if let Some(station) = self.station_at(focused) {
            self.keep(ctx, &station);
        }
    }

    fn action(&mut self, ctx: &mut Ctx, action: Action) {
        if action == Action::PlayPause && now(ctx).get_shown() {
            ctx.send(UiMessage::Media(MediaRequest::PlayPause));
        }
    }

    fn message(&mut self, ctx: &mut Ctx, message: &DaemonMessage) {
        match message {
            DaemonMessage::Radio { reply } => self.radio_said(reply),
            DaemonMessage::NowPlaying { .. } | DaemonMessage::ShellSettings { .. } => {}
            _ => return,
        }
        if self.open {
            self.show(ctx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn station(tags: &str, country: &str) -> Station {
        Station {
            station_uuid: "a".into(),
            name: "A".into(),
            url_resolved: String::new(),
            favicon: String::new(),
            country: country.into(),
            tags: tags.into(),
            favourite: false,
        }
    }

    #[test]
    fn a_stations_line_is_short() {
        assert_eq!(station_detail(&station("smooth jazz, lounge,easy", "Germany")), "Smooth jazz, Lounge · Germany");
        assert_eq!(station_detail(&station("", "The United States Of America")), "United States");
        assert_eq!(station_detail(&station("news", "")), "News");
        assert_eq!(station_detail(&station(" , ", "The Netherlands")), "Netherlands");
    }

    #[test]
    fn lengths_are_minutes_and_seconds() {
        assert_eq!(minutes(187), "3:07");
        assert_eq!(minutes(0), "");
    }
}
