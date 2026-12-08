//! The eleven steps (launcher/ui/src/setup/steps/, plus "codeAsks" and
//! "textSize" from the Slint rebuild). Each one keeps its own state while it
//! is on screen and starts fresh when it is opened again.

mod apps;
mod code_asks;
mod final_check;
mod input;
mod look;
mod sign_in;
mod startup;
mod system;
mod text_size;
mod weather;
mod welcome;

use launcher_core::protocol::{DaemonMessage, SetupEvent, SetupRequest};
use serde_json::Value;

use super::progress::Progress;
use super::wiz::Wiz;
use crate::SetupState;
use crate::screens::Shared;
use crate::{SetupAct, SetupLine, SetupRowData};

/// What `show` may read.
pub struct Show<'a> {
    pub ui: &'a crate::AppWindow,
    pub state: SetupState<'a>,
    pub progress: &'a Progress,
    pub shared: &'a Shared,
}

/// One step. Every method has a default, so a step implements what it uses.
pub trait Step {
    /// The request answers, timers and focus requests of the first look.
    fn start(&mut self, _w: &mut Wiz) {}
    /// OK or a click on one of the step's own items.
    fn select(&mut self, _w: &mut Wiz, _item: &str) {}
    /// The answer to one of the step's requests.
    fn reply(&mut self, _w: &mut Wiz, _request: &SetupRequest, _result: Result<Value, String>) {}
    fn event(&mut self, _w: &mut Wiz, _event: &SetupEvent) {}
    /// Any daemon message (session state, autolaunch status …).
    fn daemon(&mut self, _w: &mut Wiz, _message: &DaemonMessage) {}
    fn timer(&mut self, _w: &mut Wiz, _tag: u64) {}
    fn mouse_moved(&mut self, _w: &mut Wiz) {}
    /// Back; true when the step used it (a sub-list, a second code entry).
    fn back(&mut self, _w: &mut Wiz) -> bool {
        false
    }
    fn digit(&mut self, _w: &mut Wiz, _digit: u8) {}
    /// Text asked for with `request_text` (`Screen::text_entered`).
    fn text_entered(&mut self, _w: &mut Wiz, _key: &str, _text: &str, _done: bool) {}
    /// Next shows only once the step has what it needs (Skip is always there).
    fn can_next(&self, _p: &Progress) -> bool {
        true
    }
    fn next_label(&self) -> &'static str {
        "Next"
    }
    /// The footer hides while the step listens for buttons.
    fn footer(&self) -> bool {
        true
    }
    /// Next was chosen; false = the default (mark the step done, go on).
    fn next(&mut self, _w: &mut Wiz) -> bool {
        false
    }
    /// Watch every pointer move (the mouse test).
    fn watch_mouse(&self) -> bool {
        false
    }
    fn leave(&mut self, _w: &mut Wiz) {}
    fn show(&self, s: &Show);
}

pub fn make(step: &str, p: &Progress) -> Box<dyn Step> {
    match step {
        "codeAsks" => Box::new(code_asks::CodeAsksStep::default()),
        "textSize" => Box::new(text_size::TextSize),
        "system" => Box::new(system::System::default()),
        "input" => Box::new(input::Input::default()),
        "weather" => Box::new(weather::Weather::default()),
        "apps" => Box::new(apps::Apps::new(p)),
        "signIn" => Box::new(sign_in::SignIn::default()),
        "look" => Box::new(look::Look::default()),
        "startup" => Box::new(startup::Startup::default()),
        "finalCheck" => Box::new(final_check::FinalCheck::default()),
        _ => Box::new(welcome::Welcome::new(p)),
    }
}

// ----- Small builders for what the steps show -----

pub fn line(text: impl Into<String>, tone: i32) -> SetupLine {
    SetupLine { text: text.into().into(), tone }
}

pub const NORMAL: i32 = 0;
pub const GOOD: i32 = 1;
pub const WARNING: i32 = 2;

pub fn act(id: impl Into<String>, text: impl Into<String>) -> SetupAct {
    SetupAct { id: id.into().into(), text: text.into().into(), ..SetupAct::default() }
}

pub fn primary(id: impl Into<String>, text: impl Into<String>) -> SetupAct {
    SetupAct { primary: true, ..act(id, text) }
}

pub fn row(name: impl Into<String>) -> SetupRowData {
    SetupRowData { name: name.into().into(), ..SetupRowData::default() }
}
