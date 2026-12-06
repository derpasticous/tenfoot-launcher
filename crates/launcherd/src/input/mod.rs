//! Input (plan §4.6 and the owner's input rule of 6 December 2026): every
//! keyboard, remote and gamepad becomes the same small set of [`Action`]s.
//!
//! - `map`: which key or button means what, and the remapping file `input.json`
//! - `gamepad`: D-pad and stick with repeat, buttons, the Back+Start chord
//! - `admin`: the hidden admin combination
//! - `kiosk`: which keys the kiosk lock swallows
//! - `windows`: the thin readers (Raw Input with `RIDEV_INPUTSINK`, XInput
//!   polling, the low-level hook); everything they see goes through
//!   [`InputRouter`], which is pure and tested here.
//!
//! # In the daemon
//!
//! [`daemon_hook`] is `supervisor::Hooks::start_input`: it loads `input.json`,
//! starts the readers (and the kiosk lock when `config.kioskLock` is on) and a
//! thread that routes every event and hands it to the run loop with
//! `supervisor::send_action` ([`deliver`]). The run loop knows who is in front,
//! so the router runs with [`Context::Home`] and `Daemon::input` applies the
//! app rule (only Home counts). Until the run loop can tell the router its
//! context and accept `adminMenu`, the game rule (only the chord) and the
//! admin combination are tested here but not yet live.

use std::sync::mpsc::Sender;

use launcher_core::protocol::Action;

use crate::ipc::Incoming;
use crate::state::Millis;
use crate::supervisor::send_action;

pub mod admin;
pub mod gamepad;
pub mod kiosk;
pub mod map;
#[cfg(windows)]
pub mod windows;

use admin::AdminSequence;
use gamepad::{GamepadMapper, PadState};
use map::{InputMap, vk};

/// Up to four XInput pads.
pub const PAD_SLOTS: usize = 4;

/// One thing a reader saw.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RawEvent {
    /// A keyboard key (also remotes that act as keyboards). `down` repeats while held.
    Key { vk: u16, down: bool },
    /// A remote button that is not a key: a HID usage on `page`, pressed.
    Hid { page: u16, usage: u16 },
    /// A gamepad's state; sent on every change and on every poll while something is held.
    Pad { slot: u8, state: PadState },
    /// The gamepad was unplugged.
    PadGone { slot: u8 },
}

/// Who is in front, which decides what the daemon acts on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Context {
    /// The launcher's own screens: every action counts.
    Home,
    /// An app: keys are left to it; only Home counts.
    App,
    /// A game (`fullscreen: off`): the gamepad belongs to it except for the
    /// Back+Start chord; a remote's or keyboard's Home still counts.
    Game,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Routed {
    /// `forward`: send it to the UI as `input` (false for keys the UI reads itself).
    Action { action: Action, forward: bool },
    /// The hidden admin combination was completed.
    AdminMenu,
}

pub struct InputRouter {
    map: InputMap,
    admin: AdminSequence,
    mods: u8,
    pads: [GamepadMapper; PAD_SLOTS],
}

impl InputRouter {
    pub fn new(map: InputMap) -> InputRouter {
        let admin = AdminSequence::new(map.admin_sequence.clone());
        InputRouter { map, admin, mods: 0, pads: Default::default() }
    }

    /// After the input test wrote a new `input.json`.
    pub fn set_map(&mut self, map: InputMap) {
        *self = InputRouter { pads: std::mem::take(&mut self.pads), mods: self.mods, ..InputRouter::new(map) };
    }

    pub fn handle(&mut self, event: RawEvent, ctx: Context, now: Millis) -> Vec<Routed> {
        let (actions, key) = match event {
            RawEvent::Key { vk, down } => {
                if let Some(bit) = modifier_bit(vk) {
                    if down {
                        self.mods |= bit;
                    } else {
                        self.mods &= !bit;
                    }
                    return Vec::new();
                }
                if !down {
                    return Vec::new();
                }
                (self.map.key(vk, self.mods).into_iter().collect(), Some((vk, self.mods)))
            }
            RawEvent::Hid { page, usage } => (self.map.hid(page, usage).into_iter().collect(), None),
            RawEvent::Pad { slot, state } => match self.pads.get_mut(usize::from(slot)) {
                Some(pad) => (pad.update(state, now, ctx, &self.map), None),
                None => return Vec::new(),
            },
            RawEvent::PadGone { slot } => {
                if let Some(pad) = self.pads.get_mut(usize::from(slot)) {
                    pad.reset();
                }
                return Vec::new();
            }
        };
        let mut out = Vec::new();
        for action in actions {
            if ctx != Context::Home {
                // The gamepad mapper already applied its own rule for games.
                if action == Action::Home {
                    out.push(Routed::Action { action, forward: false });
                }
                continue;
            }
            if action != Action::Home && self.admin.press(action, now) {
                out.push(Routed::AdminMenu);
            } else {
                let ui_does = key.is_some_and(|(vk, mods)| self.map.ui_does(vk, mods, action));
                out.push(Routed::Action { action, forward: !ui_does });
            }
        }
        out
    }
}

/// The buttons pressed in one HID report from a remote. Consumer-control
/// reports are a report ID followed by 16-bit usages (0 = nothing); Media
/// Center remotes send a report ID and one button code. An all-zero report is
/// a release and gives nothing.
pub fn hid_report_events(page: u16, report: &[u8]) -> Vec<RawEvent> {
    let body = report.get(1..).unwrap_or(&[]);
    match page {
        map::PAGE_CONSUMER => body
            .as_chunks::<2>()
            .0
            .iter()
            .map(|&pair| u16::from_le_bytes(pair))
            .filter(|&usage| usage != 0)
            .map(|usage| RawEvent::Hid { page, usage })
            .collect(),
        map::PAGE_MCE => body
            .first()
            .filter(|&&code| code != 0)
            .map(|&code| RawEvent::Hid { page, usage: u16::from(code) })
            .into_iter()
            .collect(),
        _ => Vec::new(),
    }
}

/// Hands one routed event to the run loop: Home always, other actions only
/// when the UI does not read that key itself. False when the run loop is gone.
pub fn deliver(routed: Routed, incoming: &Sender<Incoming>) -> bool {
    match routed {
        Routed::Action { action, forward } if forward || action == Action::Home => send_action(incoming, action),
        // No `Incoming` carries the admin menu yet (see the module docs).
        Routed::Action { .. } | Routed::AdminMenu => true,
    }
}

/// `supervisor::Hooks::start_input` on Windows.
#[cfg(windows)]
pub fn daemon_hook() -> Box<dyn FnOnce(Sender<Incoming>)> {
    Box::new(|incoming| {
        let paths = launcher_core::config::ConfigPaths::from_env();
        let (map, problems) = paths.as_ref().map(|p| map::load_input_map(&map::input_file_path(p))).unwrap_or_default();
        for problem in problems {
            eprintln!("launcherd: input.json not used: {problem}");
        }
        let kiosk_lock = paths.as_ref().and_then(|p| p.load_config().ok()).is_some_and(|c| c.kiosk_lock);
        let (tx, rx) = std::sync::mpsc::channel();
        let readers = match windows::InputReaders::start(tx) {
            Ok(r) => r,
            Err(e) => {
                eprintln!("launcherd: no remote or keyboard input: {e}");
                return;
            }
        };
        if !readers.gamepads_readable() {
            println!(
                "{}",
                crate::supervisor::missing_line("XInput (gamepads)", "Install the DirectX runtime or use the remote.")
            );
        }
        readers.set_kiosk_lock(kiosk_lock);
        let started = std::time::Instant::now();
        let spawned = std::thread::Builder::new().name("input-router".into()).spawn(move || {
            let _readers = readers; // the readers stop when this thread ends
            let mut router = InputRouter::new(map);
            for event in rx {
                let now = Millis::try_from(started.elapsed().as_millis()).unwrap_or(Millis::MAX);
                if !router.handle(event, Context::Home, now).into_iter().all(|r| deliver(r, &incoming)) {
                    return;
                }
            }
        });
        if let Err(e) = spawned {
            eprintln!("launcherd: could not start the input thread: {e}");
        }
    })
}

fn modifier_bit(code: u16) -> Option<u8> {
    match code {
        vk::CONTROL | vk::LCONTROL | vk::RCONTROL => Some(map::CTRL),
        vk::ALT | vk::LALT | vk::RALT => Some(map::ALT),
        vk::SHIFT | vk::LSHIFT | vk::RSHIFT => Some(map::SHIFT),
        vk::LWIN | vk::RWIN => Some(map::WIN),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gamepad::bits;

    fn key(vk: u16) -> RawEvent {
        RawEvent::Key { vk, down: true }
    }

    fn act(action: Action, forward: bool) -> Vec<Routed> {
        vec![Routed::Action { action, forward }]
    }

    #[test]
    fn keys_the_ui_reads_are_not_sent_twice() {
        let mut r = InputRouter::new(InputMap::default());
        assert_eq!(r.handle(key(vk::DOWN), Context::Home, 0), act(Action::Down, false));
        assert_eq!(r.handle(key(vk::NEXT_TRACK), Context::Home, 0), act(Action::FastForward, true));
        assert_eq!(
            r.handle(RawEvent::Hid { page: map::PAGE_CONSUMER, usage: 0x41 }, Context::Home, 0),
            act(Action::Ok, true)
        );
        assert!(r.handle(RawEvent::Key { vk: vk::DOWN, down: false }, Context::Home, 0).is_empty());
        assert!(r.handle(key(0x7B), Context::Home, 0).is_empty(), "F12 means nothing");
    }

    #[test]
    fn hid_reports() {
        assert_eq!(
            hid_report_events(map::PAGE_CONSUMER, &[0x03, 0x41, 0x00]),
            [RawEvent::Hid { page: 0x0C, usage: 0x41 }]
        );
        assert!(hid_report_events(map::PAGE_CONSUMER, &[0x03, 0x00, 0x00]).is_empty());
        assert_eq!(
            hid_report_events(map::PAGE_MCE, &[0x02, 0x0D, 0x00]),
            [RawEvent::Hid { page: 0xFFBC, usage: 0x0D }]
        );
        assert!(hid_report_events(map::PAGE_MCE, &[0x02]).is_empty());
        assert!(hid_report_events(0x01, &[0x01, 0x02, 0x03]).is_empty());
        assert!(hid_report_events(map::PAGE_CONSUMER, &[]).is_empty());
    }

    #[test]
    fn delivery_sends_home_and_what_the_ui_cannot_read() {
        use launcher_core::protocol::CtlRequest;
        let (tx, rx) = std::sync::mpsc::channel();
        assert!(deliver(Routed::Action { action: Action::Home, forward: false }, &tx));
        assert!(deliver(Routed::Action { action: Action::Down, forward: false }, &tx));
        assert!(deliver(Routed::Action { action: Action::RowNext, forward: true }, &tx));
        assert!(deliver(Routed::AdminMenu, &tx));
        let sent: Vec<Action> = rx
            .try_iter()
            .map(|m| match m {
                Incoming::Ctl { request: CtlRequest::Inject { action }, .. } => action,
                _ => panic!("not an inject"),
            })
            .collect();
        assert_eq!(sent, [Action::Home, Action::RowNext]);
        drop(rx);
        assert!(!deliver(Routed::Action { action: Action::Home, forward: true }, &tx));
    }

    #[test]
    fn modifiers_are_tracked() {
        let mut r = InputRouter::new(InputMap::default());
        r.handle(key(vk::LWIN), Context::Home, 0);
        r.handle(key(vk::ALT), Context::Home, 0);
        assert_eq!(r.handle(key(vk::ENTER), Context::Home, 0), act(Action::Home, true));
        r.handle(RawEvent::Key { vk: vk::LWIN, down: false }, Context::Home, 0);
        r.handle(RawEvent::Key { vk: vk::ALT, down: false }, Context::Home, 0);
        assert_eq!(r.handle(key(vk::ENTER), Context::Home, 0), act(Action::Ok, false));
    }

    #[test]
    fn in_an_app_only_home_is_acted_on() {
        let mut r = InputRouter::new(InputMap::default());
        assert!(r.handle(key(vk::DOWN), Context::App, 0).is_empty());
        assert!(r.handle(key(vk::ESCAPE), Context::App, 0).is_empty());
        assert_eq!(r.handle(key(vk::BROWSER_HOME), Context::App, 0), act(Action::Home, false));
        assert_eq!(
            r.handle(RawEvent::Hid { page: map::PAGE_MCE, usage: 0x0D }, Context::Game, 0),
            act(Action::Home, false)
        );
        let a = RawEvent::Pad { slot: 0, state: PadState { buttons: bits::A, ..PadState::default() } };
        assert!(r.handle(a, Context::App, 0).is_empty());
    }

    #[test]
    fn the_admin_combination_replaces_its_last_press() {
        let mut r = InputRouter::new(InputMap::default());
        let seq = [vk::UP, vk::UP, vk::DOWN, vk::DOWN, vk::LEFT, vk::RIGHT, vk::LEFT, vk::RIGHT];
        let out: Vec<Routed> =
            seq.iter().enumerate().flat_map(|(i, &k)| r.handle(key(k), Context::Home, i as Millis * 200)).collect();
        assert_eq!(out.len(), 8);
        assert_eq!(out[7], Routed::AdminMenu);
        // Not while an app runs.
        let out: Vec<Routed> = seq
            .iter()
            .enumerate()
            .flat_map(|(i, &k)| r.handle(key(k), Context::App, 9_000 + i as Millis * 200))
            .collect();
        assert!(out.is_empty());
    }

    #[test]
    fn the_gamepad_goes_through_and_pads_are_separate() {
        let mut r = InputRouter::new(InputMap::default());
        let a = PadState { buttons: bits::A, ..PadState::default() };
        assert_eq!(r.handle(RawEvent::Pad { slot: 1, state: a }, Context::Home, 0), act(Action::Ok, true));
        assert_eq!(r.handle(RawEvent::Pad { slot: 0, state: a }, Context::Home, 10), act(Action::Ok, true));
        assert!(r.handle(RawEvent::Pad { slot: 1, state: a }, Context::Home, 20).is_empty());
        r.handle(RawEvent::PadGone { slot: 1 }, Context::Home, 30);
        assert_eq!(r.handle(RawEvent::Pad { slot: 1, state: a }, Context::Home, 40), act(Action::Ok, true));
        assert!(r.handle(RawEvent::Pad { slot: 9, state: a }, Context::Home, 50).is_empty());
    }

    #[test]
    fn a_new_map_keeps_held_buttons() {
        let mut r = InputRouter::new(InputMap::default());
        let a = PadState { buttons: bits::A, ..PadState::default() };
        r.handle(RawEvent::Pad { slot: 0, state: a }, Context::Home, 0);
        let file = map::InputFile {
            keyboard: vec![map::KeyBinding {
                vk: vk::DOWN,
                ctrl: false,
                alt: false,
                shift: false,
                win: false,
                action: Some(Action::Up),
            }],
            ..map::InputFile::default()
        };
        r.set_map(InputMap::from_file(&file));
        assert!(r.handle(RawEvent::Pad { slot: 0, state: a }, Context::Home, 16).is_empty());
        assert_eq!(r.handle(key(vk::DOWN), Context::Home, 20), act(Action::Up, true));
    }
}
