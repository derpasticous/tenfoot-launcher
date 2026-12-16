//! Radio in the run loop: the screen's requests, the one hidden mpv, and "one
//! sound at a time" (`docs/contracts.md`). Everything that waits (the station
//! list, the other players) runs as a job and comes back as a [`RadioEvent`];
//! mpv itself is started and ended here.
//!
//! - Starting a station asks every other player to pause, then starts mpv.
//! - The same slot holds a song from Files (`files.rs`), so a station ends a
//!   song and the reverse.
//! - An app that starts, and another program that starts to play, stop the
//!   radio. Nothing that was paused is started again.

use std::sync::atomic::Ordering;

use launcher_core::protocol::{NowPlaying, RadioReply, RadioRequest, Station};

use super::*;
use crate::player::StreamUrl;
use crate::radio::{self, Favourites, Heard, OtherSounds, Playing, RadioEvent, Search};

fn event(radio: RadioEvent) -> JobDone {
    JobDone { radio: Some(radio), ..JobDone::default() }
}

impl<D: Desktop> Daemon<D> {
    pub(super) fn radio_request(&mut self, request: RadioRequest) {
        match request {
            RadioRequest::Search { query, country, tag } => self.radio_search(Search::new(query, country, tag)),
            RadioRequest::Play { station_uuid } => self.radio_play(station_uuid),
            RadioRequest::Stop => {
                self.radio_end();
                self.sound_state();
            }
            RadioRequest::Favourite { station_uuid, on: true } => self.radio_add_favourite(station_uuid),
            RadioRequest::Favourite { station_uuid, on: false } => {
                self.radio_edit_favourites(|f| f.remove(&station_uuid));
            }
        }
    }

    pub(super) fn radio_event(&mut self, event: RadioEvent) {
        match event {
            RadioEvent::Found { search, .. } if search != self.radio.search => {}
            RadioEvent::Found { favourites_first, result, .. } => self.radio_found(favourites_first, result),
            RadioEvent::Ready { play, .. } | RadioEvent::NotFound { play, .. }
                if play != self.radio.play.load(Ordering::SeqCst) => {}
            RadioEvent::Ready { play, station, others, trouble } => {
                if let Some(why) = trouble {
                    self.log(format!("radio: the other players: {why}"));
                }
                self.radio_start(play, station, others);
            }
            RadioEvent::NotFound { message, .. } => {
                self.radio.asked = false;
                self.radio_failed(message);
            }
            RadioEvent::Favourite { result: Ok(station) } => self.radio_edit_favourites(|f| f.add(station)),
            RadioEvent::Favourite { result: Err(message) } => self.radio_failed(message),
            RadioEvent::Fresh(station) => self.radio_refresh_favourite(station),
            RadioEvent::OtherSound { play, source } => {
                if self.radio.playing.as_ref().is_some_and(|p| p.play == play) {
                    self.log(format!("radio: stopped, {source} started to play"));
                    self.radio_end();
                    self.sound_state();
                }
            }
            RadioEvent::Trouble(why) => self.log(format!("radio: {why}")),
        }
    }

    /// An app starts: the radio stops, and a station still being looked up
    /// does not start over it.
    pub(super) fn radio_make_way(&mut self) {
        if self.radio.asked || self.radio.playing.is_some() {
            self.radio_end();
            self.sound_state();
        }
    }

    /// The screen started again: it hears what plays.
    pub(super) fn radio_ui_ready(&mut self) {
        if self.radio.playing.is_some() {
            self.sound_state();
        }
    }

    /// Each tick: has mpv ended by itself? Code 0 is an end on request (the
    /// now-playing card's Stop) or the end of the stream.
    pub(super) fn radio_tick(&mut self) {
        let Some(code) = self.services.player.ended() else { return };
        let Some(ended) = self.radio.playing.take() else { return };
        self.log(format!("the hidden player ended by itself (exit code {code})"));
        self.sound_state();
        match ended.what {
            Heard::Station(station) if code != 0 || self.offline() => {
                self.radio_failed(radio::not_answering(&station.name));
            }
            Heard::Song(song) if code != 0 => self.song_failed(&song),
            _ => {}
        }
    }

    /// The now-playing card of our own mpv names the station.
    pub(super) fn radio_name_session(&self, session: &mut Option<NowPlaying>) {
        if let (Some(session), Some(station)) = (session, self.radio.playing.as_ref().and_then(Playing::station)) {
            radio::name_session(session, station);
        }
    }

    fn radio_search(&mut self, search: Search) {
        self.radio.search += 1;
        let (number, directory) = (self.radio.search, self.services.radio.clone());
        self.job("radio-search", move |_| {
            let result = directory.search(&search);
            event(RadioEvent::Found { search: number, favourites_first: search.is_empty(), result })
        });
    }

    fn radio_found(&mut self, favourites_first: bool, result: Result<Vec<Station>, String>) {
        let favourites = self.radio_favourites();
        let (found, failed) = match result {
            Ok(found) => (found, None),
            Err(message) => (Vec::new(), Some(message)),
        };
        let stations = favourites.mark(found, favourites_first);
        // The favourites show without the station list, and why it is short.
        if failed.is_none() || !stations.is_empty() {
            self.radio.found.clone_from(&stations);
            self.send(DaemonMessage::Radio { reply: RadioReply::Results { stations } });
        }
        if let Some(message) = failed {
            self.radio_failed(message);
        }
    }

    fn radio_play(&mut self, uuid: String) {
        if self.services.player.program().is_none() {
            self.log(missing_line("mpv, which plays the radio", crate::player::MPV_HOW));
            return self.send(DaemonMessage::Radio { reply: RadioReply::Failed { message: radio::NO_MPV.into() } });
        }
        let play = self.radio.play.fetch_add(1, Ordering::SeqCst) + 1;
        self.radio.asked = true;
        let known = self.radio_known(&uuid);
        let own_runs = self.radio.playing.is_some();
        let (last, directory, sounds) =
            (self.radio.play.clone(), self.services.radio.clone(), self.services.sounds.clone());
        self.job("radio-play", move |_| {
            let station = match known.map_or_else(|| directory.station(&uuid), Ok) {
                Ok(station) => station,
                Err(message) => return event(RadioEvent::NotFound { play, message }),
            };
            // Overtaken by a stop, an app or another station: pause nothing.
            if last.load(Ordering::SeqCst) != play {
                return JobDone::default();
            }
            let trouble = sounds.pause_all().err();
            let others = OtherSounds::new(&sounds.playing().unwrap_or_default(), own_runs);
            event(RadioEvent::Ready { play, station, others, trouble })
        });
    }

    fn radio_start(&mut self, play: u64, station: Station, others: OtherSounds) {
        self.radio.asked = false;
        let Some(stream) = StreamUrl::parse(&station.url_resolved) else {
            return self.radio_failed(radio::BAD_ADDRESS.into());
        };
        // mpv ends here in any case: the station or song before makes way.
        self.radio.playing = None;
        let started = match self.services.player.program() {
            Some(program) => self.services.player.play(&program, &stream),
            None => Err("mpv is gone".into()),
        };
        if let Err(why) = started {
            self.log(format!("radio: mpv could not start: {why}"));
            self.services.player.stop();
            self.sound_state();
            return self.radio_failed("The radio could not start. Try again.".into());
        }
        self.log("radio: playing");
        let watch = self.radio_watch(play, others);
        let uuid = station.station_uuid.clone();
        self.radio.playing = Some(Playing { play, what: Heard::Station(station), watch });
        self.sound_state();
        self.radio_count(uuid);
    }

    /// Follows the other programs' sound on a thread of its own, which ends
    /// when the returned sender is dropped.
    pub(super) fn radio_watch(&mut self, play: u64, others: OtherSounds) -> Option<Sender<()>> {
        let tx = self.services.jobs.clone()?;
        let sounds = self.services.sounds.clone();
        let (stop, stopped) = channel();
        let spawned = std::thread::Builder::new()
            .name("radio-others".into())
            .spawn(move || radio::watch(sounds.as_ref(), others, play, &stopped, &tx));
        if let Err(e) = spawned {
            self.log(format!("radio: other players cannot be followed ({e})"));
        }
        Some(stop)
    }

    /// Tells the directory the station is played. A favourite's address is
    /// also looked up again: stations move, and the saved one gets old.
    fn radio_count(&mut self, uuid: String) {
        let favourite = self.radio_favourites().get(&uuid).is_some();
        let directory = self.services.radio.clone();
        self.job("radio-count", move |_| {
            if let Err(why) = directory.count_play(&uuid) {
                return event(RadioEvent::Trouble(format!("the play was not counted: {why}")));
            }
            match favourite.then(|| directory.station(&uuid)) {
                Some(Ok(station)) => event(RadioEvent::Fresh(station)),
                _ => JobDone::default(),
            }
        });
    }

    /// Ends mpv and forgets a station that was asked for.
    pub(super) fn radio_end(&mut self) {
        self.radio.play.fetch_add(1, Ordering::SeqCst);
        self.radio.asked = false;
        self.radio.playing = None;
        self.services.player.stop();
    }

    /// Something started or ended: the radio's state, and the song's when
    /// that changed.
    pub(super) fn sound_state(&mut self) {
        self.radio_state();
        self.song_state_if_changed();
    }

    /// Says which station plays now.
    fn radio_state(&mut self) {
        let playing = self.radio.playing.as_ref().and_then(|p| p.station().cloned());
        let station = playing.map(|s| {
            let favourite = self.radio_favourites().get(&s.station_uuid).is_some();
            Station { favourite, ..s }
        });
        let playing = station.is_some();
        self.send(DaemonMessage::Radio { reply: RadioReply::State { station, playing } });
    }

    fn offline(&self) -> bool {
        self.network.as_ref().is_some_and(|n| !n.internet)
    }

    /// Why it did not work; without internet that is the reason to give.
    fn radio_failed(&mut self, message: String) {
        let message = if self.offline() { radio::NO_INTERNET.to_string() } else { message };
        self.send(DaemonMessage::Radio { reply: RadioReply::Failed { message } });
    }

    /// A station the daemon has seen: the last answer's, the one that plays,
    /// or a favourite.
    fn radio_known(&mut self, uuid: &str) -> Option<Station> {
        let playing = self.radio.playing.iter().filter_map(Playing::station);
        let seen = self.radio.found.iter().chain(playing).find(|s| s.station_uuid == uuid).cloned();
        seen.or_else(|| self.radio_favourites().get(uuid).cloned())
    }

    fn radio_favourites(&mut self) -> Favourites {
        Favourites::load(&self.opts.paths).unwrap_or_else(|e| {
            self.log(format!("radio: the favourites could not be read ({e})"));
            Favourites::default()
        })
    }

    fn radio_add_favourite(&mut self, uuid: String) {
        if let Some(station) = self.radio_known(&uuid) {
            return self.radio_edit_favourites(|f| f.add(station));
        }
        let directory = self.services.radio.clone();
        self.job("radio-favourite", move |_| event(RadioEvent::Favourite { result: directory.station(&uuid) }));
    }

    /// One change to radio.json, answered with the state (its station carries
    /// the mark). A file that does not read is left as it is.
    fn radio_edit_favourites(&mut self, change: impl FnOnce(&mut Favourites)) {
        let paths = &self.opts.paths;
        let saved = Favourites::load(paths).and_then(|mut favourites| {
            change(&mut favourites);
            favourites.save(paths)
        });
        match saved {
            Ok(()) => self.radio_state(),
            Err(e) => {
                self.log(format!("radio: the favourites were not saved: {e}"));
                let message = "Your favourite stations could not be saved.".into();
                self.send(DaemonMessage::Radio { reply: RadioReply::Failed { message } });
            }
        }
    }

    /// A favourite as the directory has it now; silent, nobody asked.
    fn radio_refresh_favourite(&mut self, station: Station) {
        let mut favourites = self.radio_favourites();
        if favourites.refresh(station)
            && let Err(e) = favourites.save(&self.opts.paths)
        {
            self.log(format!("radio: a favourite's new address was not saved: {e}"));
        }
    }
}
