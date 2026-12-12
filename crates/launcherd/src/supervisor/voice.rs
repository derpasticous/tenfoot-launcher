//! Voice to text on the run loop (`crate::voice` has the parts). The loop
//! opens the microphone, hands it to the listener thread, starts recognition
//! as a background job and tells the UI every change (`voice`, `voiceStatus`).
//! It never waits for sound or for the recognizer.

use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use launcher_core::apps::RowsFile;
use launcher_core::protocol::{DaemonMessage, ModelState, VoiceRequest, VoiceState, VoiceStatus};
use launcher_core::voice::{MODEL, model_path, model_present, pick_microphone};

use super::{Daemon, Desktop, State};
use crate::ipc::Incoming;
use crate::voice::{self, EndReason, Limits, StopFlag, VoiceEvent};

impl<D: Desktop> Daemon<D> {
    pub(super) fn voice_request(&mut self, request: VoiceRequest) {
        match request {
            VoiceRequest::Status => self.send_voice_status(true),
            VoiceRequest::Start => {
                if self.voice.listening.is_none() {
                    self.voice_start(false);
                }
            }
            VoiceRequest::Stop => self.voice_stop(false),
            VoiceRequest::Cancel => self.voice_stop(true),
            VoiceRequest::Download => self.voice_download(),
            VoiceRequest::Settings { enabled, microphone } => {
                if let Some(on) = enabled {
                    self.config.voice.enabled = on;
                    if !on {
                        self.voice_stop(true);
                    }
                }
                if let Some(id) = microphone {
                    self.config.voice.microphone = (!id.is_empty()).then_some(id);
                }
                self.save_config_and_tell();
                self.send_voice_status(false);
            }
        }
    }

    /// The voice button: pressed (`voice`) or let go in hold mode (`voiceEnd`).
    /// Only at home (the launcher in front) and never during the input test,
    /// where the button is being recorded.
    pub(super) fn voice_button(&mut self, pressed: bool) {
        if *self.session.state() != State::Home || self.services.input.testing() {
            return;
        }
        match (pressed, self.voice.listening.is_some()) {
            // Tap mode: a second press stops.
            (true, true) => self.voice_stop(false),
            (true, false) if self.voice.recognizing.is_none() => {
                let path = crate::input::map::input_file_path(&self.opts.paths);
                let hold =
                    crate::input::map::load_input_map(&path).0.voice_mode == launcher_core::buttons::VoiceMode::Hold;
                self.voice_start(hold);
            }
            (false, true) => self.voice_stop(false),
            _ => {}
        }
    }

    fn voice_state(&mut self, state: VoiceState) {
        self.send(DaemonMessage::Voice { state });
    }

    fn voice_fail(&mut self, message: &str) {
        self.voice_state(VoiceState::Failed { message: message.into() });
    }

    /// Opens the microphone, if everything voice needs is there.
    fn voice_start(&mut self, hold: bool) {
        if !self.services.recognizer.available() {
            return self.voice_fail(voice::NO_ENGINE);
        }
        if !self.config.voice.enabled {
            return self.voice_fail(voice::VOICE_OFF);
        }
        if !model_present(&self.opts.paths, &MODEL) {
            return self.voice_fail(voice::NO_MODEL);
        }
        let (mics, default) = self.services.microphones.list();
        let Some(mic) = pick_microphone(self.config.voice.microphone.as_deref(), &mics, default.as_deref()) else {
            return self.voice_fail(voice::NO_MICROPHONE);
        };
        let id = mic.id.clone();
        let capture = match self.services.microphones.open(&id) {
            Ok(capture) => capture,
            Err(message) => return self.voice_fail(&message),
        };
        let Some(events) = self.services.jobs.clone() else {
            // No background threads (a test without a job channel): nothing listens.
            return self.voice_fail("Tenfoot cannot listen here.");
        };
        self.voice.session += 1;
        let session = self.voice.session;
        let stop = StopFlag::default();
        let limits = if hold { Limits::HOLD } else { Limits::TAP };
        if let Err(message) = voice::start_listening(session, capture, limits, stop.clone(), events) {
            return self.voice_fail(&message);
        }
        self.log("voice: listening");
        self.voice.listening = Some((session, stop, hold));
        self.voice_state(VoiceState::Listening { hold });
    }

    /// Stops listening: the sound is recognized, or thrown away (`cancel`).
    pub(super) fn voice_stop(&mut self, cancel: bool) {
        let Some((_, stop, _)) = &self.voice.listening else { return };
        if cancel {
            stop.cancel();
        } else {
            stop.stop();
        }
    }

    /// Stops listening when the launcher is no longer in front (an app opened).
    pub(super) fn voice_check_front(&mut self) {
        if self.voice.listening.is_some() && *self.session.state() != State::Home {
            self.voice_stop(true);
        }
    }

    pub(super) fn voice_event(&mut self, event: VoiceEvent) {
        match event {
            VoiceEvent::Captured { session, recording, reason, heard_speech, cancelled } => {
                if self.voice.listening.as_ref().is_some_and(|(s, _, _)| *s == session) {
                    self.voice.listening = None;
                }
                self.log(format!("voice: the microphone is closed ({reason:?}, {:.1} s)", recording.seconds()));
                if session != self.voice.session || cancelled {
                    return self.voice_state(VoiceState::Idle);
                }
                if !heard_speech || reason == EndReason::NoSpeech {
                    return self.voice_fail(voice::NOTHING_HEARD);
                }
                self.voice.recognizing = Some(session);
                self.voice_state(VoiceState::Recognizing);
                let recognizer = self.services.recognizer.clone();
                let model = model_path(&self.opts.paths, &MODEL);
                let apps: Vec<(String, String)> = self.apps.values().map(|a| (a.id.clone(), a.name.clone())).collect();
                // A missing or unreadable rows.json: every app has a tile.
                let rows = launcher_core::config::read_json::<RowsFile>(&self.opts.paths.rows_file()).ok().flatten();
                let hint = voice::hint(&hint_names(&apps, rows.as_ref()));
                let work = move || {
                    let audio = voice::audio::for_recognizer(&recording);
                    recognizer.transcribe(&model, &audio, &hint)
                };
                match self.services.jobs.clone() {
                    Some(tx) => {
                        let spawned = std::thread::Builder::new().name("voice-recognize".into()).spawn(move || {
                            let result = work();
                            let _ = tx.send(Incoming::Voice(VoiceEvent::Recognized { session, result }));
                        });
                        if spawned.is_err() {
                            self.voice.recognizing = None;
                            self.voice_fail("Tenfoot could not work out the words.");
                        }
                    }
                    None => {
                        let result = work();
                        self.voice_event(VoiceEvent::Recognized { session, result });
                    }
                }
            }
            VoiceEvent::Recognized { session, result } => {
                if self.voice.recognizing != Some(session) {
                    return;
                }
                self.voice.recognizing = None;
                match result {
                    Ok(text) if !launcher_core::voice::for_text_field(&text).is_empty() => {
                        self.voice_state(VoiceState::Heard { text })
                    }
                    Ok(_) => self.voice_fail(voice::NOTHING_HEARD),
                    Err(message) => self.voice_fail(&message),
                }
            }
            VoiceEvent::DownloadProgress(percent) => {
                if self.voice.downloading.is_some_and(|p| percent > p) {
                    self.voice.downloading = Some(percent);
                    self.send_voice_status(false);
                }
            }
            VoiceEvent::DownloadDone(result) => {
                self.voice.downloading = None;
                self.voice.download_failed = result.err();
                if let Some(e) = &self.voice.download_failed {
                    self.log(format!("voice: the model download failed: {e}"));
                }
                self.send_voice_status(false);
            }
        }
    }

    /// Downloads the speech model in the background (once at a time).
    fn voice_download(&mut self) {
        if self.voice.downloading.is_some() || model_present(&self.opts.paths, &MODEL) {
            return self.send_voice_status(false);
        }
        self.voice.downloading = Some(0);
        self.voice.download_failed = None;
        self.send_voice_status(false);
        let paths = self.opts.paths.clone();
        let download = self.services.download.clone();
        let Some(tx) = self.services.jobs.clone() else {
            let result = download(&paths, &mut |_| {});
            return self.voice_event(VoiceEvent::DownloadDone(result));
        };
        let spawned = std::thread::Builder::new().name("voice-download".into()).spawn(move || {
            let progress_tx = tx.clone();
            let mut last = 0u8;
            let result = download(&paths, &mut |percent| {
                // Every 2 %: enough for the bar, few messages.
                if percent >= last.saturating_add(2) || percent == 100 {
                    last = percent;
                    let _ = progress_tx.send(Incoming::Voice(VoiceEvent::DownloadProgress(percent)));
                }
            });
            let _ = tx.send(Incoming::Voice(VoiceEvent::DownloadDone(result)));
        });
        if spawned.is_err() {
            self.voice_event(VoiceEvent::DownloadDone(Err("The download could not start.".into())));
        }
    }

    /// `voiceStatus`; `relist` looks for microphones again first.
    pub(super) fn send_voice_status(&mut self, relist: bool) {
        if relist || self.voice.microphones.is_none() {
            self.voice.microphones = Some(self.services.microphones.list());
        }
        let (mics, default) = self.voice.microphones.clone().unwrap_or_default();
        let listening_with =
            pick_microphone(self.config.voice.microphone.as_deref(), &mics, default.as_deref()).map(|m| m.id.clone());
        let model = match (&self.voice.downloading, &self.voice.download_failed) {
            (Some(percent), _) => ModelState::Downloading { percent: *percent },
            _ if model_present(&self.opts.paths, &MODEL) => ModelState::Ready,
            (None, Some(message)) => ModelState::Failed { message: message.clone() },
            (None, None) => ModelState::Missing,
        };
        let status = VoiceStatus {
            enabled: self.config.voice.enabled,
            engine: self.services.recognizer.available(),
            model,
            model_mb: MODEL.megabytes(),
            microphones: mics,
            microphone: self.config.voice.microphone.clone(),
            listening_with,
        };
        self.send(DaemonMessage::VoiceStatus { status });
    }
}

/// The real model download (`launcher_core::voice::download_model`); tests
/// plug in their own.
pub fn download_model(paths: &launcher_core::config::ConfigPaths, progress: &mut dyn FnMut(u8)) -> Result<(), String> {
    let cancel = AtomicBool::new(false);
    let mut report = |got: u64, total: u64| {
        let percent = (got * 100).checked_div(total).map_or(0, |p| p.min(100) as u8);
        progress(percent);
    };
    launcher_core::voice::download_model(paths, &MODEL, &mut report, &cancel).map(|_| ())
}

/// A download that never reaches the network (the default in tests).
pub fn no_download(_: &launcher_core::config::ConfigPaths, _: &mut dyn FnMut(u8)) -> Result<(), String> {
    Err("No downloads in this build.".into())
}

pub type DownloadFn =
    Arc<dyn Fn(&launcher_core::config::ConfigPaths, &mut dyn FnMut(u8)) -> Result<(), String> + Send + Sync>;

/// The tiles' names for the recognizer's hint, as the home screen shows them:
/// `apps` are (id, name); with rows, the apps in them in row order (an app in
/// no row has no tile), else every app.
pub fn hint_names(apps: &[(String, String)], rows: Option<&RowsFile>) -> Vec<String> {
    let Some(rows) = rows else {
        return apps.iter().map(|(_, name)| name.clone()).collect();
    };
    rows.rows
        .iter()
        .flat_map(|r| &r.apps)
        .filter_map(|id| apps.iter().find(|(i, _)| i == id))
        .map(|(_, name)| name.clone())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use launcher_core::apps::Row;

    #[test]
    fn the_hint_names_the_tiles_in_row_order() {
        let apps: Vec<(String, String)> =
            [("kodi", "Kodi"), ("plex", "Plex"), ("steam", "Steam"), ("twitch", "Twitch")]
                .iter()
                .map(|(a, b)| (a.to_string(), b.to_string()))
                .collect();
        assert_eq!(hint_names(&apps, None), vec!["Kodi", "Plex", "Steam", "Twitch"]);
        let row = |id: &str, ids: &[&str]| Row {
            id: id.into(),
            title: id.into(),
            apps: ids.iter().map(|s| s.to_string()).collect(),
            order: Default::default(),
        };
        let rows = RowsFile {
            schema: 1,
            rows: vec![row("watch", &["twitch", "gone", "plex"]), row("games", &["steam"])],
            recently_used: false,
        };
        // Kodi is in no row, so it has no tile; "gone" has no app.
        assert_eq!(hint_names(&apps, Some(&rows)), vec!["Twitch", "Plex", "Steam"]);
    }
}
