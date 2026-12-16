//! The visualizer's ear: listens to what the PC plays (any player, not only
//! the radio) while the picture is on screen, and says the levels about 30
//! times a second. Only numbers leave this module; the sound is looked at for
//! a moment and thrown away, never kept, written or sent.
//!
//! Windows gives no sound at all while nothing plays, so a pause in it counts
//! as silence, and after a while the output is opened again: the person may
//! have changed it (the TV, headphones).

use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

use launcher_core::levels::Analyser;
use launcher_core::protocol::{DaemonMessage, VisualiserReply};

use crate::ipc::{Incoming, JobDone};
use crate::voice::Capture;

/// What the system plays, all programs together.
pub trait PlayedSound: Send + Sync {
    /// Starts to listen; dropping the capture ends it.
    fn open(&self) -> Result<Box<dyn Capture>, String>;
}

/// Where what is played cannot be heard.
pub struct NoPlayedSound;

impl PlayedSound for NoPlayedSound {
    fn open(&self) -> Result<Box<dyn Capture>, String> {
        Err("this build cannot listen to what plays".into())
    }
}

/// Said when there is nothing to listen to.
pub const CANNOT_HEAR: &str = "Tenfoot cannot hear what this PC plays, so the picture moves by itself.";

const EVERY: Duration = Duration::from_millis(33);
/// This long without any sound: look at the output again.
const REOPEN: Duration = Duration::from_secs(4);

fn say(tx: &Sender<Incoming>, reply: VisualiserReply) -> bool {
    let messages = vec![DaemonMessage::Visualiser { reply }];
    tx.send(Incoming::JobDone(JobDone { messages, ..JobDone::default() })).is_ok()
}

/// Listens until told to stop (or the sender is dropped). On its own thread.
pub fn listen(sound: &dyn PlayedSound, stop: &Receiver<()>, tx: &Sender<Incoming>) {
    let mut failed = false;
    loop {
        match sound.open() {
            Ok(mut capture) => {
                failed = false;
                if !follow(capture.as_mut(), stop, tx) {
                    return;
                }
            }
            Err(why) => {
                if !failed {
                    eprintln!("launcherd: visualizer: {why}");
                    if !say(tx, VisualiserReply::Failed { message: CANNOT_HEAR.into() }) {
                        return;
                    }
                }
                failed = true;
                if stop.recv_timeout(REOPEN) != Err(RecvTimeoutError::Timeout) {
                    return;
                }
            }
        }
    }
}

/// One open output; true when it should be opened again.
fn follow(capture: &mut dyn Capture, stop: &Receiver<()>, tx: &Sender<Incoming>) -> bool {
    let mut analyser: Option<(u32, Analyser)> = None;
    let (mut last, mut heard) = (Instant::now(), Instant::now());
    loop {
        if stop.recv_timeout(EVERY) != Err(RecvTimeoutError::Timeout) {
            return false;
        }
        let now = Instant::now();
        let seconds = (now - last).as_secs_f32();
        last = now;
        let new = capture.take();
        if analyser.as_ref().is_none_or(|(rate, _)| *rate != new.rate) {
            analyser = Some((new.rate, Analyser::new(new.rate)));
        }
        let Some((_, analyser)) = &mut analyser else { continue };
        if new.samples.is_empty() {
            if now - heard > REOPEN {
                return true;
            }
            analyser.push_silence(seconds);
        } else {
            heard = now;
            analyser.push(&new.samples);
        }
        let levels = (&analyser.frame(seconds)).into();
        if !say(tx, VisualiserReply::Levels { levels }) {
            return false;
        }
    }
}
