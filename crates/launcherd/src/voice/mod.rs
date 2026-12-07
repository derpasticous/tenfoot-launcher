//! Voice to text in the daemon (owner, 7 December 2026; rule 1: the daemon
//! owns the microphone and the recognizer).
//!
//! - The microphone is open only while someone talks: from the voice button
//!   (or `voice {action: start}`) until it is let go (hold mode), pressed again,
//!   a pause after speech, or a time limit. A listener thread
//!   ([`start_listening`]) reads it and decides when speech has ended
//!   ([`Endpointer`]); closing the capture closes the device.
//! - The recognizer and its model load only for one recording, as a
//!   background job, and are dropped afterwards.
//! - [`Microphones`] and [`Recognizer`] are traits, so the run loop is tested
//!   with fakes (`FakeMicrophones`, `FakeRecognizer`) and nothing on the test
//!   PC is ever opened. Windows: `microphone::CpalMicrophones` (WASAPI through
//!   cpal); the recognizer is whisper.cpp (`whisper.rs`, cargo feature `voice`).
//!
//! The run loop's side is `supervisor/voice.rs`.

pub mod audio;
#[cfg(windows)]
pub mod microphone;
#[cfg(feature = "voice")]
pub mod whisper;

use std::path::Path;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use launcher_core::protocol::MicrophoneInfo;

use crate::ipc::Incoming;
pub use audio::Recording;

/// The microphones the system offers. Opening one starts capturing at once.
pub trait Microphones: Send + Sync {
    /// The microphones there now, and the system's default input's id.
    fn list(&self) -> (Vec<MicrophoneInfo>, Option<String>);
    /// Opens one; dropping the capture closes it. `Err` is a plain sentence.
    fn open(&self, id: &str) -> Result<Box<dyn Capture>, String>;
}

/// An open microphone.
pub trait Capture: Send {
    /// The sound captured since the last call (mono), never blocking.
    fn take(&mut self) -> Recording;
}

/// Turns 16 kHz mono sound into words.
pub trait Recognizer: Send + Sync {
    /// This build has a recognizer at all.
    fn available(&self) -> bool;
    /// Loads `model`, recognizes `audio` (16 kHz mono) and unloads it again.
    /// `hint` is a few words likely to be said (the tiles' names). Slow: only
    /// ever called from a background job.
    fn transcribe(&self, model: &Path, audio: &[f32], hint: &str) -> Result<String, String>;
}

/// No microphone code (other platforms, tests that do not need one).
pub struct NoMicrophones;

impl Microphones for NoMicrophones {
    fn list(&self) -> (Vec<MicrophoneInfo>, Option<String>) {
        (Vec::new(), None)
    }
    fn open(&self, _: &str) -> Result<Box<dyn Capture>, String> {
        Err(NO_MICROPHONE.into())
    }
}

/// A build without a speech recognizer (the `voice` feature off).
pub struct NoRecognizer;

impl Recognizer for NoRecognizer {
    fn available(&self) -> bool {
        false
    }
    fn transcribe(&self, _: &Path, _: &[f32], _: &str) -> Result<String, String> {
        Err(NO_ENGINE.into())
    }
}

/// The recognizer this build has.
pub fn default_recognizer() -> Arc<dyn Recognizer> {
    #[cfg(feature = "voice")]
    {
        Arc::new(whisper::Whisper)
    }
    #[cfg(not(feature = "voice"))]
    {
        Arc::new(NoRecognizer)
    }
}

pub const NO_MICROPHONE: &str =
    "No microphone was found. Plug in a USB microphone, or a remote whose receiver has one.";
pub const NO_MODEL: &str = "Voice needs the speech model. Download it in Settings.";
pub const NO_ENGINE: &str = "This copy of Tenfoot was built without speech recognition.";
pub const VOICE_OFF: &str = "Voice is off. Turn it on in Settings, Voice.";
pub const NOTHING_HEARD: &str = "Nothing was heard. Try again, a little closer to the microphone.";

// ----- When speech has ended ---------------------------------------------------

/// Why listening stopped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EndReason {
    /// The voice button was let go or pressed again, or `stop`.
    Asked,
    /// A pause after speech (tap mode).
    Pause,
    /// No speech at all for a while.
    NoSpeech,
    /// The time limit.
    TooLong,
}

/// Limits, in milliseconds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    /// Silence after speech that ends it (tap mode).
    pub pause_ms: u32,
    /// Listening with no speech at all (tap mode).
    pub no_speech_ms: u32,
    /// The longest recording.
    pub max_ms: u32,
}

impl Limits {
    pub const TAP: Limits = Limits { pause_ms: 1_000, no_speech_ms: 6_000, max_ms: 15_000 };
    /// Holding the button: the release ends it (and the limit, should the
    /// release never come).
    pub const HOLD: Limits = Limits { pause_ms: u32::MAX, no_speech_ms: u32::MAX, max_ms: 20_000 };
}

/// Decides from the loudness of 30 ms frames when someone has spoken and when
/// they stopped. The quietest stretch so far is the room (a TV playing); speech
/// is a frame well above it.
#[derive(Clone, Debug)]
pub struct Endpointer {
    limits: Limits,
    frame: Vec<f32>,
    frame_len: usize,
    rate: u32,
    elapsed_ms: u32,
    /// The room's level (dBFS), the lowest frame level seen, slowly rising.
    floor_db: f32,
    speech_frames: u32,
    silence_ms: u32,
}

/// A frame this far over the room counts as speech.
const SPEECH_OVER_FLOOR_DB: f32 = 12.0;
/// And at least this loud.
const SPEECH_MIN_DB: f32 = -50.0;
/// Frames of speech in a row (90 ms) before it counts: a cough or click is not speech.
const SPEECH_MIN_FRAMES: u32 = 3;
const FRAME_MS: u32 = 30;
/// The quietest the room is taken to be.
const FLOOR_MIN_DB: f32 = -65.0;

impl Endpointer {
    pub fn new(limits: Limits, rate: u32) -> Endpointer {
        let frame_len = (rate as usize * FRAME_MS as usize / 1000).max(1);
        Endpointer {
            limits,
            frame: Vec::with_capacity(frame_len),
            frame_len,
            rate,
            elapsed_ms: 0,
            floor_db: 0.0,
            speech_frames: 0,
            silence_ms: 0,
        }
    }

    /// Speech has been heard.
    pub fn heard_speech(&self) -> bool {
        self.speech_frames >= SPEECH_MIN_FRAMES
    }

    pub fn rate(&self) -> u32 {
        self.rate
    }

    /// More sound; `Some` once listening should stop.
    pub fn feed(&mut self, samples: &[f32]) -> Option<EndReason> {
        let mut end = None;
        for &s in samples {
            self.frame.push(s);
            if self.frame.len() == self.frame_len {
                let level = level_db(&self.frame);
                self.frame.clear();
                if let Some(e) = self.frame_done(level) {
                    end = end.or(Some(e));
                }
            }
        }
        end
    }

    fn frame_done(&mut self, level: f32) -> Option<EndReason> {
        self.elapsed_ms += FRAME_MS;
        // The first frame sets the floor; a quieter frame pulls it down at
        // once, a louder one that is not speech up slowly (the room changed).
        if self.elapsed_ms == FRAME_MS {
            self.floor_db = level.max(FLOOR_MIN_DB);
        }
        let loud = level > SPEECH_MIN_DB && level > self.floor_db + SPEECH_OVER_FLOOR_DB;
        if level < self.floor_db {
            // A microphone that starts with digital silence is not a silent room.
            self.floor_db = level.max(FLOOR_MIN_DB);
        } else if !loud {
            self.floor_db += 0.05 * (level - self.floor_db);
        }
        if loud {
            self.speech_frames += 1;
            self.silence_ms = 0;
        } else {
            self.silence_ms += FRAME_MS;
        }
        if self.elapsed_ms >= self.limits.max_ms {
            return Some(EndReason::TooLong);
        }
        if self.heard_speech() && self.silence_ms >= self.limits.pause_ms {
            return Some(EndReason::Pause);
        }
        if !self.heard_speech() && self.elapsed_ms >= self.limits.no_speech_ms {
            return Some(EndReason::NoSpeech);
        }
        None
    }
}

/// RMS level in dBFS (-100 for silence).
fn level_db(frame: &[f32]) -> f32 {
    let power = frame.iter().map(|s| s * s).sum::<f32>() / frame.len().max(1) as f32;
    if power <= 1e-10 { -100.0 } else { 10.0 * power.log10() }
}

// ----- The listener thread -----------------------------------------------------

/// What background voice work hands back to the run loop.
pub enum VoiceEvent {
    /// Listening `session` ended; the microphone is closed.
    Captured { session: u64, recording: Recording, reason: EndReason, heard_speech: bool, cancelled: bool },
    /// The recognizer's answer for `session`.
    Recognized { session: u64, result: Result<String, String> },
    /// The model download: percent done.
    DownloadProgress(u8),
    /// The model download ended.
    DownloadDone(Result<(), String>),
}

impl std::fmt::Debug for VoiceEvent {
    // Not the sound itself: a log line must not carry a recording.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            VoiceEvent::Captured { session, recording, reason, .. } => {
                write!(f, "Captured {{ session: {session}, seconds: {:.1}, reason: {reason:?} }}", recording.seconds())
            }
            VoiceEvent::Recognized { session, result } => {
                write!(f, "Recognized {{ session: {session}, ok: {} }}", result.is_ok())
            }
            VoiceEvent::DownloadProgress(p) => write!(f, "DownloadProgress({p})"),
            VoiceEvent::DownloadDone(r) => write!(f, "DownloadDone(ok: {})", r.is_ok()),
        }
    }
}

/// How the run loop tells the listener to stop.
#[derive(Clone, Debug, Default)]
pub struct StopFlag(Arc<AtomicU8>);

const RUN: u8 = 0;
const STOP: u8 = 1;
const CANCEL: u8 = 2;

impl StopFlag {
    /// Stop and keep the sound.
    pub fn stop(&self) {
        let _ = self.0.compare_exchange(RUN, STOP, Ordering::SeqCst, Ordering::SeqCst);
    }
    /// Stop and throw the sound away.
    pub fn cancel(&self) {
        self.0.store(CANCEL, Ordering::SeqCst);
    }
    fn get(&self) -> u8 {
        self.0.load(Ordering::SeqCst)
    }
}

/// How often the listener reads the microphone.
const POLL: Duration = Duration::from_millis(50);

/// Reads `capture` on its own thread until speech ends (by `limits`) or
/// `stop` says so, then closes it and sends `VoiceEvent::Captured`.
pub fn start_listening(
    session: u64,
    mut capture: Box<dyn Capture>,
    limits: Limits,
    stop: StopFlag,
    events: Sender<Incoming>,
) -> Result<(), String> {
    std::thread::Builder::new()
        .name("voice-listen".into())
        .spawn(move || {
            let mut recording = Recording::default();
            let mut endpointer: Option<Endpointer> = None;
            let reason = loop {
                let got = capture.take();
                if got.rate != 0 {
                    recording.rate = got.rate;
                    let ep = endpointer.get_or_insert_with(|| Endpointer::new(limits, got.rate));
                    recording.samples.extend_from_slice(&got.samples);
                    if let Some(reason) = ep.feed(&got.samples) {
                        break reason;
                    }
                }
                if stop.get() != RUN {
                    break EndReason::Asked;
                }
                std::thread::sleep(POLL);
            };
            // Closes the device before anything else happens.
            drop(capture);
            let heard_speech = endpointer.as_ref().is_some_and(Endpointer::heard_speech);
            let cancelled = stop.get() == CANCEL;
            let _ = events.send(Incoming::Voice(VoiceEvent::Captured {
                session,
                recording,
                reason,
                heard_speech,
                cancelled,
            }));
        })
        .map(|_| ())
        .map_err(|e| format!("Tenfoot could not listen ({e})."))
}

/// What the run loop knows about voice.
#[derive(Debug, Default)]
pub struct VoiceRun {
    /// Counts listening sessions, so a late event of an older one is ignored.
    pub session: u64,
    /// Listening now: the session, how to stop it, and hold mode.
    pub listening: Option<(u64, StopFlag, bool)>,
    /// Recognizing this session.
    pub recognizing: Option<u64>,
    /// The model download: how far (percent).
    pub downloading: Option<u8>,
    /// Why the last download failed.
    pub download_failed: Option<String>,
    /// The microphones last listed, and the default one.
    pub microphones: Option<(Vec<MicrophoneInfo>, Option<String>)>,
}

/// A few words the recognizer is told to expect: the commands and the names
/// of the tiles (whisper's "prompt").
pub fn hint(app_names: &[String]) -> String {
    let mut names: Vec<&str> = app_names.iter().map(String::as_str).take(40).collect();
    names.dedup();
    if names.is_empty() {
        return "Open YouTube. Go home. Settings. Search for".into();
    }
    format!("Open {}. Go home. Settings. Search for", names.join(", "))
}

// ----- Fakes for tests ---------------------------------------------------------

/// A microphone that plays back recordings, for tests: each `open` takes the
/// next one (and then silence), given in chunks of 100 ms.
#[derive(Default)]
pub struct FakeMicrophones {
    pub mics: Vec<MicrophoneInfo>,
    pub default: Option<String>,
    pub recordings: Mutex<Vec<Recording>>,
    /// Ids opened, in order; and how many captures are open now.
    pub opened: Mutex<Vec<String>>,
    pub open_now: Arc<Mutex<u32>>,
    pub fail_with: Option<String>,
}

struct FakeCapture {
    recording: Recording,
    at: usize,
    open_now: Arc<Mutex<u32>>,
}

impl Capture for FakeCapture {
    fn take(&mut self) -> Recording {
        let chunk = (self.recording.rate / 10).max(1) as usize;
        let end = (self.at + chunk).min(self.recording.samples.len());
        let mut samples = self.recording.samples[self.at..end].to_vec();
        self.at = end;
        if samples.is_empty() {
            samples = vec![0.0; chunk];
        }
        Recording { rate: self.recording.rate, samples }
    }
}

impl Drop for FakeCapture {
    fn drop(&mut self) {
        if let Ok(mut n) = self.open_now.lock() {
            *n -= 1;
        }
    }
}

impl Microphones for FakeMicrophones {
    fn list(&self) -> (Vec<MicrophoneInfo>, Option<String>) {
        (self.mics.clone(), self.default.clone())
    }
    fn open(&self, id: &str) -> Result<Box<dyn Capture>, String> {
        if let Some(e) = &self.fail_with {
            return Err(e.clone());
        }
        self.opened.lock().map_err(|e| e.to_string())?.push(id.to_string());
        *self.open_now.lock().map_err(|e| e.to_string())? += 1;
        let mut all = self.recordings.lock().map_err(|e| e.to_string())?;
        let recording = if all.is_empty() { Recording { rate: 16_000, samples: Vec::new() } } else { all.remove(0) };
        Ok(Box::new(FakeCapture { recording, at: 0, open_now: self.open_now.clone() }))
    }
}

/// A recognizer that answers from a list, for tests.
#[derive(Default)]
pub struct FakeRecognizer {
    pub answers: Mutex<Vec<Result<String, String>>>,
    /// The hints and audio lengths it was given.
    pub calls: Mutex<Vec<(String, usize)>>,
}

impl Recognizer for FakeRecognizer {
    fn available(&self) -> bool {
        true
    }
    fn transcribe(&self, _: &Path, audio: &[f32], hint: &str) -> Result<String, String> {
        self.calls.lock().map_err(|e| e.to_string())?.push((hint.to_string(), audio.len()));
        let mut answers = self.answers.lock().map_err(|e| e.to_string())?;
        if answers.is_empty() { Ok(String::new()) } else { answers.remove(0) }
    }
}

/// A recording of `seconds` with a loud stretch (a "word") in the middle.
pub fn test_recording(rate: u32, quiet_before: f32, speech: f32, quiet_after: f32) -> Recording {
    let n = |s: f32| (s * rate as f32) as usize;
    let mut samples = vec![0.0005f32; n(quiet_before)];
    samples.extend((0..n(speech)).map(|i| 0.3 * (i as f32 * 0.07).sin()));
    samples.extend(vec![0.0005f32; n(quiet_after)]);
    Recording { rate, samples }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(limits: Limits, r: &Recording) -> (Option<EndReason>, u32) {
        let mut ep = Endpointer::new(limits, r.rate);
        // Fed in 50 ms pieces, as the listener does.
        for (i, chunk) in r.samples.chunks((r.rate / 20) as usize).enumerate() {
            if let Some(e) = ep.feed(chunk) {
                return (Some(e), (i as u32 + 1) * 50);
            }
        }
        (None, 0)
    }

    #[test]
    fn a_pause_after_speech_ends_tap_mode() {
        let r = test_recording(16_000, 0.5, 1.0, 3.0);
        let (end, at) = run(Limits::TAP, &r);
        assert_eq!(end, Some(EndReason::Pause));
        // About 1 s after the speech ended at 1.5 s.
        assert!((2400..=2700).contains(&at), "{at}");
    }

    #[test]
    fn no_speech_ends_after_six_seconds() {
        let r = test_recording(48_000, 8.0, 0.0, 0.0);
        assert_eq!(run(Limits::TAP, &r), (Some(EndReason::NoSpeech), 6000));
    }

    #[test]
    fn holding_waits_for_the_release_up_to_the_limit() {
        let r = test_recording(16_000, 0.5, 1.0, 5.0);
        assert_eq!(run(Limits::HOLD, &r).0, None);
        let long = test_recording(16_000, 0.5, 25.0, 0.0);
        let (end, at) = run(Limits::HOLD, &long);
        // Within the 50 ms piece that holds the 20 s mark.
        assert!(end == Some(EndReason::TooLong) && (20_000..=20_050).contains(&at), "{at}");
    }

    #[test]
    fn a_click_is_not_speech() {
        let mut r = test_recording(16_000, 7.0, 0.0, 0.0);
        for s in &mut r.samples[16_000..16_400] {
            *s = 0.5;
        }
        assert_eq!(run(Limits::TAP, &r).0, Some(EndReason::NoSpeech));
    }

    #[test]
    fn speech_over_a_loud_room_still_counts() {
        // A TV at -30 dBFS, speech 20 dB above it.
        let rate = 16_000;
        let tv = |i: usize| 0.03 * ((i as f32 * 0.31).sin() + (i as f32 * 0.017).sin()) / 2.0;
        let mut samples: Vec<f32> = (0..rate as usize * 4).map(tv).collect();
        for (i, s) in samples.iter_mut().enumerate().skip(rate as usize).take(rate as usize) {
            *s += 0.3 * (i as f32 * 0.07).sin();
        }
        let (end, at) = run(Limits::TAP, &Recording { rate, samples });
        assert_eq!(end, Some(EndReason::Pause));
        assert!((2900..=3300).contains(&at), "{at}");
    }

    #[test]
    fn the_hint_names_the_tiles() {
        assert_eq!(hint(&["YouTube".into(), "Plex".into()]), "Open YouTube, Plex. Go home. Settings. Search for");
        assert!(hint(&[]).starts_with("Open YouTube"));
    }

    #[test]
    fn the_listener_closes_the_microphone_and_reports() {
        let mics = FakeMicrophones {
            recordings: Mutex::new(vec![test_recording(16_000, 0.2, 0.5, 2.0)]),
            ..FakeMicrophones::default()
        };
        let (tx, rx) = std::sync::mpsc::channel();
        let capture = mics.open("mic").unwrap();
        assert_eq!(*mics.open_now.lock().unwrap(), 1);
        start_listening(7, capture, Limits::TAP, StopFlag::default(), tx).unwrap();
        let Ok(Incoming::Voice(VoiceEvent::Captured { session, reason, heard_speech, cancelled, recording })) =
            rx.recv_timeout(Duration::from_secs(10))
        else {
            panic!("no capture");
        };
        assert_eq!((session, reason, heard_speech, cancelled), (7, EndReason::Pause, true, false));
        assert!(recording.seconds() > 1.5);
        assert_eq!(*mics.open_now.lock().unwrap(), 0);

        // Cancelled: the flag says so, and the device closes too.
        let (tx, rx) = std::sync::mpsc::channel();
        let stop = StopFlag::default();
        start_listening(8, mics.open("mic").unwrap(), Limits::HOLD, stop.clone(), tx).unwrap();
        stop.cancel();
        let Ok(Incoming::Voice(VoiceEvent::Captured { cancelled, reason, .. })) =
            rx.recv_timeout(Duration::from_secs(10))
        else {
            panic!("no capture");
        };
        assert!(cancelled && reason == EndReason::Asked);
        assert_eq!(*mics.open_now.lock().unwrap(), 0);
    }
}
