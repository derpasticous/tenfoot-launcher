//! Where input events come from. Windows (Raw Input with RIDEV_INPUTSINK, and
//! XInput polling) is written now; a Linux (evdev) reader can send the same
//! events later.

use std::sync::mpsc::Sender;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Keyboard,
    /// A HID report from a remote (consumer control or a vendor page).
    Remote,
    Gamepad,
}

impl Source {
    pub fn name(self) -> &'static str {
        match self {
            Source::Keyboard => "keyboard",
            Source::Remote => "remote",
            Source::Gamepad => "gamepad",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Down,
    Up,
    /// A raw report with no up/down meaning of its own.
    Report,
}

#[derive(Clone, Debug)]
pub struct InputEvent {
    pub source: Source,
    pub device: String,
    pub action: Action,
    /// Key code, button bit or usage, depending on the source.
    pub code: u32,
    pub label: String,
    /// True if the platform layer recognised this as a Home button.
    pub is_home_button: bool,
}

/// Gamepad buttons the chord uses, as platform-neutral names.
pub const GAMEPAD_BACK: u32 = 0x0020;
pub const GAMEPAD_START: u32 = 0x0010;

#[cfg(windows)]
mod windows;

/// Starts reading every input device in the background and sends what it sees.
/// Runs until the process ends.
#[cfg(windows)]
pub fn start(tx: Sender<InputEvent>, extra_home_keys: Vec<u32>) -> Result<(), String> {
    windows::start(tx, extra_home_keys)
}

#[cfg(not(windows))]
pub fn start(_tx: Sender<InputEvent>, _extra_home_keys: Vec<u32>) -> Result<(), String> {
    Err("spike 0.6 is written for Windows only in Phase 0; the Linux (evdev) version comes later".into())
}
