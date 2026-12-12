//! Input (plan §4.6 and the owner's input rule of 6 December 2026): every
//! keyboard, remote and gamepad becomes the same small set of [`Action`]s.
//!
//! - `map`: which key or button means what, and the remapping file `input.json`
//! - `gamepad`: D-pad and stick with repeat, buttons, the Back+Start chord
//! - `admin`: the hidden admin combination
//! - `kiosk`: which keys the low-level hook swallows (the kiosk lock, and the
//!   Windows key while the launcher is in front)
//! - `windows`: the thin readers (Raw Input with `RIDEV_INPUTSINK`, XInput
//!   polling, the low-level hook); everything they see goes through
//!   [`InputRouter`], which is pure and tested here.
//!
//! # In the daemon
//!
//! [`daemon_hook`] is `supervisor::Hooks::start_input`: it loads `input.json`,
//! starts the readers (and the low-level hook: the kiosk lock when
//! `config.kioskLock` is on, the Windows key at home unless
//! `TV_LAUNCHER_LAPTOP_TEST` is set) and a
//! thread that routes every event and hands it to the run loop as
//! `Incoming::Input` or `Incoming::AdminMenu` ([`deliver`]). The run loop
//! tells the router who is in front through [`InputShared`] (launcher: every
//! action counts; an app: only Home), turns the setup wizard's input test on
//! and off, and asks for `input.json` to be read again after the test saved it.
//! [`Context::Game`] (only the chord) is kept for a later per-tile choice;
//! the run loop does not use it.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::mpsc::Sender;

use launcher_core::protocol::{Action, InputDevice, InputDeviceKind, RawPress};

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
use map::{InputMap, PadButton, vk};

/// Up to four XInput pads.
pub const PAD_SLOTS: usize = 4;

/// One thing a reader saw.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RawEvent {
    /// A keyboard key (also remotes that act as keyboards). `down` repeats while held.
    Key { vk: u16, down: bool },
    /// A remote button that is not a key: a HID usage on `page`, pressed.
    Hid { page: u16, usage: u16 },
    /// Every button on `page` was let go (an all-zero report).
    HidRelease { page: u16 },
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
    /// Tenfoot stepped aside and the desktop is in front (Shared PC, or a
    /// TV box paused): keys and the Windows key are the desktop's; only Home
    /// and the desktop key count.
    Desktop,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Routed {
    /// `forward`: send it to the UI as `input` (false for keys the UI reads itself).
    Action { action: Action, forward: bool },
    /// The hidden admin combination was completed.
    AdminMenu,
    /// Alt+Tab was pressed: the person is switching programs on purpose (a TV
    /// box pauses keeping Tenfoot in front).
    AltTab,
}

/// What the run loop and the input thread share: who is in front, the setup
/// wizard's input test, a pending re-read of `input.json`, and which gamepad
/// slots are connected.
#[derive(Clone, Debug, Default)]
pub struct InputShared(Arc<SharedState>);

#[derive(Debug, Default)]
struct SharedState {
    /// 0 launcher, 1 app, 2 game, 3 desktop.
    context: AtomicU8,
    testing: AtomicBool,
    reload: AtomicBool,
    /// One bit per XInput slot.
    pads: AtomicU8,
}

impl InputShared {
    pub fn set_context(&self, ctx: Context) {
        let n = match ctx {
            Context::Home => 0,
            Context::App => 1,
            Context::Game => 2,
            Context::Desktop => 3,
        };
        self.0.context.store(n, Ordering::Relaxed);
    }

    pub fn context(&self) -> Context {
        match self.0.context.load(Ordering::Relaxed) {
            0 => Context::Home,
            2 => Context::Game,
            3 => Context::Desktop,
            _ => Context::App,
        }
    }

    /// The setup wizard's input test: presses also arrive as `RawPress`, and
    /// gamepads send nothing else.
    pub fn set_testing(&self, on: bool) {
        self.0.testing.store(on, Ordering::Relaxed);
    }

    pub fn testing(&self) -> bool {
        self.0.testing.load(Ordering::Relaxed)
    }

    /// Read `input.json` again before the next event.
    pub fn request_reload(&self) {
        self.0.reload.store(true, Ordering::Relaxed);
    }

    pub fn take_reload(&self) -> bool {
        self.0.reload.swap(false, Ordering::Relaxed)
    }

    fn pad_present(&self, slot: u8, present: bool) {
        let bit = 1u8.checked_shl(u32::from(slot)).unwrap_or(0);
        if present {
            self.0.pads.fetch_or(bit, Ordering::Relaxed);
        } else {
            self.0.pads.fetch_and(!bit, Ordering::Relaxed);
        }
    }

    /// The setup wizard's device list: the keyboard-like remote, each gamepad
    /// that has sent anything, and the mouse.
    pub fn devices(&self) -> Vec<InputDevice> {
        let pads = self.0.pads.load(Ordering::Relaxed);
        let mut out = vec![InputDevice {
            id: "keyboard".into(),
            kind: InputDeviceKind::Remote,
            name: "Remote or keyboard".into(),
        }];
        for slot in 0..PAD_SLOTS {
            if pads & (1 << slot) != 0 {
                out.push(InputDevice {
                    id: format!("xinput-{slot}"),
                    kind: InputDeviceKind::Gamepad,
                    name: format!("Controller {}", slot + 1),
                });
            }
        }
        out.push(InputDevice { id: "mouse".into(), kind: InputDeviceKind::Mouse, name: "Mouse".into() });
        out
    }
}

pub struct InputRouter {
    map: InputMap,
    admin: AdminSequence,
    mods: u8,
    pads: [GamepadMapper; PAD_SLOTS],
    /// Buttons held on each pad, for the input test's presses.
    test_prev: [u16; PAD_SLOTS],
    /// A Windows key is down and nothing else was pressed since: its release
    /// at home is Home.
    win_alone: bool,
    /// The remote button last pressed on each page, for its release.
    hid_held: Vec<(u16, u16)>,
    /// Esc alone is down: since when, and whether its hold already went home.
    esc_held: Option<(Millis, bool)>,
}

/// Gamepad bits and their `RawPress::button` names (the D-pad cannot be remapped).
const TEST_BUTTONS: [(u16, &str, Option<PadButton>); 15] = [
    (gamepad::bits::DPAD_UP, "dpadUp", None),
    (gamepad::bits::DPAD_DOWN, "dpadDown", None),
    (gamepad::bits::DPAD_LEFT, "dpadLeft", None),
    (gamepad::bits::DPAD_RIGHT, "dpadRight", None),
    (gamepad::bits::START, "start", Some(PadButton::Start)),
    (gamepad::bits::BACK, "back", Some(PadButton::Back)),
    (gamepad::bits::LS, "ls", Some(PadButton::Ls)),
    (gamepad::bits::RS, "rs", Some(PadButton::Rs)),
    (gamepad::bits::LB, "lb", Some(PadButton::Lb)),
    (gamepad::bits::RB, "rb", Some(PadButton::Rb)),
    (gamepad::bits::GUIDE, "guide", Some(PadButton::Guide)),
    (gamepad::bits::A, "a", Some(PadButton::A)),
    (gamepad::bits::B, "b", Some(PadButton::B)),
    (gamepad::bits::X, "x", Some(PadButton::X)),
    (gamepad::bits::Y, "y", Some(PadButton::Y)),
];

impl InputRouter {
    pub fn new(map: InputMap) -> InputRouter {
        let admin = AdminSequence::new(map.admin_sequence.clone());
        InputRouter {
            map,
            admin,
            mods: 0,
            pads: std::array::from_fn(|slot| GamepadMapper::for_slot(slot as u8)),
            test_prev: [0; PAD_SLOTS],
            win_alone: false,
            hid_held: Vec::new(),
            esc_held: None,
        }
    }

    /// After the input test wrote a new `input.json`.
    pub fn set_map(&mut self, map: InputMap) {
        *self = InputRouter {
            pads: std::mem::take(&mut self.pads),
            mods: self.mods,
            test_prev: self.test_prev,
            hid_held: std::mem::take(&mut self.hid_held),
            ..InputRouter::new(map)
        };
    }

    /// The input test's view of one event: every newly pressed button, named,
    /// with what it does today. Call before [`InputRouter::handle`].
    pub fn raw_presses(&mut self, event: RawEvent) -> Vec<RawPress> {
        let press = |device: String, button: String, action: Option<Action>, released: bool| RawPress {
            device_id: device,
            button,
            action,
            released,
        };
        match event {
            RawEvent::Key { vk, down } if modifier_bit(vk).is_none() => {
                // A combination (Ctrl+Alt+D) is one button, as `Button` writes it.
                let button = map::Button::Key { vk, mods: self.mods }.to_string();
                vec![press("keyboard".into(), button, self.map.key(vk, self.mods), !down)]
            }
            RawEvent::Key { .. } => Vec::new(),
            RawEvent::Hid { page, usage } => {
                vec![press("keyboard".into(), format!("hid:{page}:{usage}"), self.map.hid(page, usage), false)]
            }
            RawEvent::HidRelease { page } => self
                .hid_held
                .iter()
                .filter(|(p, _)| *p == page)
                .map(|&(page, usage)| {
                    press("keyboard".into(), format!("hid:{page}:{usage}"), self.map.hid(page, usage), true)
                })
                .collect(),
            RawEvent::Pad { slot, state } => {
                let Some(prev) = self.test_prev.get_mut(usize::from(slot)) else { return Vec::new() };
                let pressed = state.buttons & !*prev;
                let released = *prev & !state.buttons;
                *prev = state.buttons;
                TEST_BUTTONS
                    .iter()
                    .filter(|(bit, _, _)| (pressed | released) & bit != 0)
                    .map(|(bit, name, button)| {
                        let action = match (button, *bit) {
                            (Some(b), _) => self.map.pad_at(slot, *b),
                            (None, gamepad::bits::DPAD_UP) => Some(Action::Up),
                            (None, gamepad::bits::DPAD_DOWN) => Some(Action::Down),
                            (None, gamepad::bits::DPAD_LEFT) => Some(Action::Left),
                            (None, _) => Some(Action::Right),
                        };
                        press(format!("xinput-{slot}"), (*name).into(), action, released & bit != 0)
                    })
                    .collect()
            }
            RawEvent::PadGone { slot } => {
                if let Some(prev) = self.test_prev.get_mut(usize::from(slot)) {
                    *prev = 0;
                }
                Vec::new()
            }
        }
    }

    pub fn handle(&mut self, event: RawEvent, ctx: Context, now: Millis) -> Vec<Routed> {
        let win_key = matches!(event, RawEvent::Key { vk: vk::LWIN | vk::RWIN, .. });
        if !win_key && !matches!(event, RawEvent::Key { down: false, .. } | RawEvent::PadGone { .. }) {
            // Anything else pressed meanwhile makes it a combination (Win+Alt+Enter).
            self.win_alone = false;
        }
        let (actions, key) = match event {
            RawEvent::Key { vk, down } => {
                if let Some(bit) = modifier_bit(vk) {
                    let was_down = self.mods & bit != 0;
                    if down {
                        self.mods |= bit;
                    } else {
                        self.mods &= !bit;
                    }
                    if win_key {
                        return self.windows_key(down, was_down, ctx);
                    }
                    return Vec::new();
                }
                if vk == vk::ESCAPE && self.mods == 0 && self.map.hold_for_home && self.esc_hold(down, now) {
                    return vec![Routed::Action { action: Action::Home, forward: ctx == Context::Home }];
                }
                if !down {
                    // The voice button let go, when it is held to talk.
                    let end = self.voice_released(self.map.key(vk, self.mods));
                    (end.into_iter().collect(), Some((vk, self.mods)))
                } else if vk == vk::TAB && self.mods & !map::SHIFT == map::ALT {
                    // Alt+Tab (and Alt+Shift+Tab): switching programs on purpose.
                    return vec![Routed::AltTab];
                } else {
                    (self.map.key(vk, self.mods).into_iter().collect(), Some((vk, self.mods)))
                }
            }
            RawEvent::Hid { page, usage } => {
                self.hid_held.retain(|(p, _)| *p != page);
                self.hid_held.push((page, usage));
                (self.map.hid(page, usage).into_iter().collect(), None)
            }
            RawEvent::HidRelease { page } => {
                let held: Vec<(u16, u16)> = self.hid_held.iter().filter(|(p, _)| *p == page).copied().collect();
                self.hid_held.retain(|(p, _)| *p != page);
                let ends = held.into_iter().filter_map(|(p, u)| self.voice_released(self.map.hid(p, u))).collect();
                (ends, None)
            }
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
                // The desktop key also works from the desktop (it brings Tenfoot back).
                if action == Action::Home || (action == Action::Desktop && ctx == Context::Desktop) {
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

impl InputRouter {
    /// Esc held for a second goes home (Saturday item 8): true once per hold,
    /// on a repeat a second after the press, or on a release that late when
    /// the remote sends no repeats. A short press is left to the app.
    fn esc_hold(&mut self, down: bool, now: Millis) -> bool {
        let held_long = |since: Millis| now.saturating_sub(since) >= map::HOLD_FOR_HOME_MS;
        match (down, self.esc_held) {
            (true, None) => {
                self.esc_held = Some((now, false));
                false
            }
            (true, Some((since, false))) if held_long(since) => {
                self.esc_held = Some((since, true));
                true
            }
            (true, _) => false,
            (false, held) => {
                self.esc_held = None;
                held.is_some_and(|(since, fired)| !fired && held_long(since))
            }
        }
    }

    /// `voiceEnd` when a button that does `voice` is let go in hold mode.
    fn voice_released(&self, action: Option<Action>) -> Option<Action> {
        (action == Some(Action::Voice) && self.map.voice_mode == map::VoiceMode::Hold).then_some(Action::VoiceEnd)
    }

    /// The Windows key pressed and released alone means Home while the
    /// launcher is in front (the hook keeps it from Explorer there, see
    /// `kiosk.rs`). Inside an app it stays Windows' own key.
    fn windows_key(&mut self, down: bool, was_down: bool, ctx: Context) -> Vec<Routed> {
        if down {
            if !was_down {
                self.win_alone = ctx == Context::Home;
            }
            return Vec::new();
        }
        let alone = std::mem::take(&mut self.win_alone);
        if alone && ctx == Context::Home {
            vec![Routed::Action { action: Action::Home, forward: true }]
        } else {
            Vec::new()
        }
    }
}

/// The buttons pressed in one HID report from a remote. Consumer-control
/// reports are a report ID followed by 16-bit usages (0 = nothing); Media
/// Center remotes send a report ID and one button code. An all-zero report is
/// a release (`HidRelease`, for the voice button's hold).
pub fn hid_report_events(page: u16, report: &[u8]) -> Vec<RawEvent> {
    let body = report.get(1..).unwrap_or(&[]);
    match page {
        map::PAGE_CONSUMER | map::PAGE_MCE if !body.is_empty() && body.iter().all(|&b| b == 0) => {
            vec![RawEvent::HidRelease { page }]
        }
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
        Routed::Action { action, forward } if forward || matches!(action, Action::Home | Action::Desktop) => {
            send_action(incoming, action)
        }
        Routed::Action { .. } => true,
        Routed::AdminMenu => incoming.send(Incoming::AdminMenu).is_ok(),
        Routed::AltTab => incoming.send(Incoming::AltTab).is_ok(),
    }
}

/// One event through the router, as the input thread does it: the input test's
/// presses first (gamepads send nothing else while it runs), then the routed
/// actions. False when the run loop is gone.
pub fn route_event(
    router: &mut InputRouter,
    shared: &InputShared,
    event: RawEvent,
    now: Millis,
    incoming: &Sender<Incoming>,
) -> bool {
    match event {
        RawEvent::Pad { slot, .. } => shared.pad_present(slot, true),
        RawEvent::PadGone { slot } => shared.pad_present(slot, false),
        RawEvent::Key { .. } | RawEvent::Hid { .. } | RawEvent::HidRelease { .. } => {}
    }
    if shared.testing() {
        for press in router.raw_presses(event) {
            if incoming.send(Incoming::RawPress(press)).is_err() {
                return false;
            }
        }
        if matches!(event, RawEvent::Pad { .. }) {
            return true;
        }
    }
    router.handle(event, shared.context(), now).into_iter().all(|r| deliver(r, incoming))
}

/// `supervisor::Hooks::start_input` on Windows.
#[cfg(windows)]
pub fn daemon_hook() -> Box<dyn FnOnce(Sender<Incoming>, InputShared)> {
    Box::new(|incoming, shared| {
        let paths = launcher_core::config::ConfigPaths::from_env();
        let (map, problems) = paths.as_ref().map(|p| map::load_input_map(&map::input_file_path(p))).unwrap_or_default();
        for problem in problems {
            eprintln!("launcherd: input.json not used: {problem}");
        }
        let kiosk_lock = paths.as_ref().and_then(|p| p.load_config().ok()).is_some_and(|c| c.kiosk_lock);
        let (tx, rx) = std::sync::mpsc::channel();
        let readers = match windows::InputReaders::start(tx, shared.clone()) {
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
        // The Windows key never opens the Start menu over the launcher, except
        // on a working PC running the daemon for a test.
        let home_keys = std::env::var_os("TV_LAUNCHER_LAPTOP_TEST").is_none();
        readers.set_hook(kiosk_lock, home_keys);
        let started = std::time::Instant::now();
        let spawned = std::thread::Builder::new().name("input-router".into()).spawn(move || {
            let _readers = readers; // the readers stop when this thread ends
            let mut router = InputRouter::new(map);
            for event in rx {
                if shared.take_reload()
                    && let Some(paths) = &paths
                {
                    let (map, problems) = map::load_input_map(&map::input_file_path(paths));
                    for problem in problems {
                        eprintln!("launcherd: input.json not used: {problem}");
                    }
                    router.set_map(map);
                }
                let now = Millis::try_from(started.elapsed().as_millis()).unwrap_or(Millis::MAX);
                if !route_event(&mut router, &shared, event, now, &incoming) {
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
        assert_eq!(hid_report_events(map::PAGE_CONSUMER, &[0x03, 0x00, 0x00]), [RawEvent::HidRelease { page: 0x0C }]);
        assert_eq!(
            hid_report_events(map::PAGE_MCE, &[0x02, 0x0D, 0x00]),
            [RawEvent::Hid { page: 0xFFBC, usage: 0x0D }]
        );
        assert!(hid_report_events(map::PAGE_MCE, &[0x02]).is_empty());
        assert_eq!(hid_report_events(map::PAGE_MCE, &[0x02, 0x00]), [RawEvent::HidRelease { page: 0xFFBC }]);
        assert!(hid_report_events(0x01, &[0x01, 0x02, 0x03]).is_empty());
        assert!(hid_report_events(map::PAGE_CONSUMER, &[]).is_empty());
    }

    #[test]
    fn delivery_sends_home_and_what_the_ui_cannot_read() {
        let (tx, rx) = std::sync::mpsc::channel();
        assert!(deliver(Routed::Action { action: Action::Home, forward: false }, &tx));
        assert!(deliver(Routed::Action { action: Action::Down, forward: false }, &tx));
        assert!(deliver(Routed::Action { action: Action::RowNext, forward: true }, &tx));
        assert!(deliver(Routed::AdminMenu, &tx));
        let sent: Vec<String> = rx
            .try_iter()
            .map(|m| match m {
                Incoming::Input(action) => format!("{action:?}"),
                Incoming::AdminMenu => "admin".into(),
                other => panic!("{other:?}"),
            })
            .collect();
        assert_eq!(sent, ["Home", "RowNext", "admin"]);
        drop(rx);
        assert!(!deliver(Routed::Action { action: Action::Home, forward: true }, &tx));
    }

    #[test]
    fn the_shared_context_decides_and_the_input_test_reports_presses() {
        let shared = InputShared::default();
        let mut r = InputRouter::new(InputMap::default());
        let (tx, rx) = std::sync::mpsc::channel();
        let a = RawEvent::Pad { slot: 1, state: PadState { buttons: bits::A, ..PadState::default() } };
        let none = RawEvent::Pad { slot: 1, state: PadState::default() };

        // At home A is OK; in an app nothing.
        assert!(route_event(&mut r, &shared, a, 0, &tx));
        assert!(route_event(&mut r, &shared, none, 10, &tx));
        shared.set_context(Context::App);
        assert!(route_event(&mut r, &shared, a, 20, &tx));
        assert!(route_event(&mut r, &shared, none, 30, &tx));
        let got: Vec<String> = rx.try_iter().map(|m| format!("{m:?}")).collect();
        assert_eq!(got, ["Input(Ok)"]);

        // The input test: names, today's action, and the pad sends nothing else.
        shared.set_context(Context::Home);
        shared.set_testing(true);
        assert!(route_event(&mut r, &shared, a, 40, &tx));
        assert!(route_event(&mut r, &shared, key(vk::BROWSER_HOME), 50, &tx));
        let got: Vec<Incoming> = rx.try_iter().collect();
        assert_eq!(got.len(), 3, "{got:?}");
        match &got[0] {
            Incoming::RawPress(p) => {
                assert_eq!((p.device_id.as_str(), p.button.as_str(), p.action), ("xinput-1", "a", Some(Action::Ok)))
            }
            other => panic!("{other:?}"),
        }
        match &got[1] {
            Incoming::RawPress(p) => assert_eq!(p.button, format!("key:{}", vk::BROWSER_HOME)),
            other => panic!("{other:?}"),
        }
        assert!(matches!(got[2], Incoming::Input(Action::Home)));
        assert_eq!(
            shared.devices().iter().map(|d| d.id.as_str()).collect::<Vec<_>>(),
            ["keyboard", "xinput-1", "mouse"]
        );

        shared.request_reload();
        assert!(shared.take_reload() && !shared.take_reload());
    }

    #[test]
    fn the_voice_button_sends_voice_and_in_hold_mode_its_release() {
        let up = |vk| RawEvent::Key { vk, down: false };
        let voice_hid = RawEvent::Hid { page: map::PAGE_CONSUMER, usage: map::USAGE_VOICE_COMMAND };
        let release = RawEvent::HidRelease { page: map::PAGE_CONSUMER };
        let mut r = InputRouter::new(InputMap::default());
        assert_eq!(r.handle(key(vk::BROWSER_SEARCH), Context::Home, 0), act(Action::Voice, true));
        assert!(r.handle(up(vk::BROWSER_SEARCH), Context::Home, 10).is_empty(), "tap mode: no release");
        assert_eq!(r.handle(voice_hid, Context::Home, 20), act(Action::Voice, true));
        assert!(r.handle(release, Context::Home, 30).is_empty());

        let file = map::InputFile {
            voice_mode: map::VoiceMode::Hold,
            gamepad: vec![map::PadBinding { button: PadButton::X, slot: Some(1), action: Some(Action::Voice) }],
            ..map::InputFile::default()
        };
        let mut r = InputRouter::new(InputMap::from_file(&file));
        assert_eq!(r.handle(key(vk::BROWSER_SEARCH), Context::Home, 0), act(Action::Voice, true));
        assert_eq!(r.handle(up(vk::BROWSER_SEARCH), Context::Home, 10), act(Action::VoiceEnd, true));
        assert!(r.handle(up(vk::ENTER), Context::Home, 15).is_empty(), "other keys' releases are nothing");
        assert_eq!(r.handle(voice_hid, Context::Home, 20), act(Action::Voice, true));
        assert_eq!(r.handle(release, Context::Home, 30), act(Action::VoiceEnd, true));
        assert!(r.handle(release, Context::Home, 40).is_empty(), "once");
        // Controller 2's X only.
        let x = PadState { buttons: bits::X, ..PadState::default() };
        assert!(r.handle(RawEvent::Pad { slot: 0, state: x }, Context::Home, 50).is_empty());
        assert_eq!(r.handle(RawEvent::Pad { slot: 1, state: x }, Context::Home, 50), act(Action::Voice, true));
        let none = PadState::default();
        assert_eq!(r.handle(RawEvent::Pad { slot: 1, state: none }, Context::Home, 60), act(Action::VoiceEnd, true));
        // In an app the voice button is the app's.
        assert!(r.handle(key(vk::BROWSER_SEARCH), Context::App, 70).is_empty());
    }

    #[test]
    fn the_input_test_reports_releases() {
        let mut r = InputRouter::new(InputMap::default());
        let presses = r.raw_presses(RawEvent::Key { vk: vk::BROWSER_SEARCH, down: false });
        assert_eq!(presses.len(), 1);
        assert!(presses[0].released && presses[0].action == Some(Action::Voice));
        let hid = RawEvent::Hid { page: map::PAGE_CONSUMER, usage: 0x0123 };
        r.handle(hid, Context::Home, 0);
        let p = r.raw_presses(RawEvent::HidRelease { page: map::PAGE_CONSUMER });
        assert_eq!((p[0].button.as_str(), p[0].released), ("hid:12:291", true));
        let x = PadState { buttons: bits::X, ..PadState::default() };
        assert!(!r.raw_presses(RawEvent::Pad { slot: 0, state: x })[0].released);
        let p = r.raw_presses(RawEvent::Pad { slot: 0, state: PadState::default() });
        assert_eq!((p[0].button.as_str(), p[0].released), ("x", true));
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
    fn the_windows_key_alone_is_home_at_home() {
        let mut r = InputRouter::new(InputMap::default());
        let up = |vk| RawEvent::Key { vk, down: false };
        // Press, auto-repeat, release: one Home, on the release.
        assert!(r.handle(key(vk::LWIN), Context::Home, 0).is_empty());
        assert!(r.handle(key(vk::LWIN), Context::Home, 30).is_empty());
        assert_eq!(r.handle(up(vk::LWIN), Context::Home, 60), act(Action::Home, true));
        assert_eq!(r.handle(key(vk::RWIN), Context::Home, 70), vec![]);
        assert_eq!(r.handle(up(vk::RWIN), Context::Home, 80), act(Action::Home, true));

        // Win+Alt+Enter (the green button) is Home once, not twice.
        r.handle(key(vk::LWIN), Context::Home, 100);
        r.handle(key(vk::ALT), Context::Home, 110);
        assert_eq!(r.handle(key(vk::ENTER), Context::Home, 120), act(Action::Home, true));
        r.handle(up(vk::ENTER), Context::Home, 130);
        r.handle(up(vk::ALT), Context::Home, 140);
        assert!(r.handle(up(vk::LWIN), Context::Home, 150).is_empty());

        // A remote button or a pad while Win is held also makes it a combination.
        r.handle(key(vk::LWIN), Context::Home, 200);
        r.handle(RawEvent::Hid { page: map::PAGE_CONSUMER, usage: 0x41 }, Context::Home, 210);
        assert!(r.handle(up(vk::LWIN), Context::Home, 220).is_empty());

        // Inside an app the Windows key is Windows' own.
        r.handle(key(vk::LWIN), Context::App, 300);
        assert!(r.handle(up(vk::LWIN), Context::App, 310).is_empty());
        // Pressed in an app, released at home (the app closed meanwhile):
        // Windows saw the press, so this is not Home.
        r.handle(key(vk::LWIN), Context::App, 400);
        assert!(r.handle(up(vk::LWIN), Context::Home, 410).is_empty());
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

    /// Saturday list items 1 to 3: with the desktop in front only Home and the
    /// desktop key count; Alt+Tab is reported; combinations reach the input test.
    #[test]
    fn holding_esc_goes_home_and_a_short_press_stays_with_the_app() {
        let mut r = InputRouter::new(InputMap::default());
        let esc = |down| RawEvent::Key { vk: vk::ESCAPE, down };
        // Home outside home goes to the run loop by itself (`deliver`).
        let home = act(Action::Home, false);
        // A short press in an app: nothing for Tenfoot (the app has its Esc).
        assert!(r.handle(esc(true), Context::App, 0).is_empty());
        assert!(r.handle(esc(false), Context::App, 200).is_empty());
        // Held, with the keyboard's repeats: Home once, at one second.
        assert!(r.handle(esc(true), Context::App, 1_000).is_empty());
        assert!(r.handle(esc(true), Context::App, 1_500).is_empty());
        assert_eq!(r.handle(esc(true), Context::App, 2_000), home);
        assert!(r.handle(esc(true), Context::App, 2_500).is_empty(), "once per hold");
        assert!(r.handle(esc(false), Context::App, 2_600).is_empty());
        // A remote with no repeats: the release says how long it was held.
        r.handle(esc(true), Context::Desktop, 3_000);
        assert_eq!(r.handle(esc(false), Context::Desktop, 4_200), home);
        // At home a short Esc is still Back.
        assert_eq!(r.handle(esc(true), Context::Home, 5_000), act(Action::Back, false));
        // Switched off: holding does nothing.
        let mut off = InputRouter::new(InputMap::from_file(&launcher_core::buttons::InputFile {
            hold_for_home: false,
            ..Default::default()
        }));
        off.handle(esc(true), Context::App, 0);
        assert!(off.handle(esc(true), Context::App, 1_500).is_empty());
        assert!(off.handle(esc(false), Context::App, 1_600).is_empty());
    }

    #[test]
    fn on_the_desktop_only_home_and_the_desktop_key_count() {
        let mut r = InputRouter::new(InputMap::default());
        let up = |vk| RawEvent::Key { vk, down: false };
        assert!(r.handle(key(vk::DOWN), Context::Desktop, 0).is_empty(), "arrows are the program's");
        let a = RawEvent::Pad { slot: 0, state: PadState { buttons: bits::A, ..PadState::default() } };
        assert!(r.handle(a, Context::Desktop, 0).is_empty(), "the controller does not drive a hidden home screen");
        assert_eq!(r.handle(key(vk::BROWSER_HOME), Context::Desktop, 0), act(Action::Home, false));
        // Ctrl+Alt+D: the desktop key, at home and on the desktop.
        for ctx in [Context::Home, Context::Desktop] {
            r.handle(key(vk::CONTROL), ctx, 0);
            r.handle(key(vk::ALT), ctx, 0);
            assert_eq!(r.handle(key(vk::D), ctx, 0), act(Action::Desktop, ctx == Context::Home));
            r.handle(up(vk::D), ctx, 0);
            r.handle(up(vk::ALT), ctx, 0);
            r.handle(up(vk::CONTROL), ctx, 0);
        }
        // The Windows key on the desktop is Windows' own (the Start menu).
        r.handle(key(vk::LWIN), Context::Desktop, 10);
        assert!(r.handle(up(vk::LWIN), Context::Desktop, 20).is_empty());
        // Alt+Tab is reported in every context; Tab alone and Ctrl+Alt+Tab are not.
        r.handle(key(vk::ALT), Context::App, 30);
        assert_eq!(r.handle(key(vk::TAB), Context::App, 40), vec![Routed::AltTab]);
        r.handle(up(vk::ALT), Context::App, 50);
        assert!(r.handle(key(vk::TAB), Context::Home, 60).is_empty());
        // Delivery: the desktop key always reaches the run loop.
        let (tx, rx) = std::sync::mpsc::channel();
        assert!(deliver(Routed::Action { action: Action::Desktop, forward: false }, &tx));
        assert!(deliver(Routed::AltTab, &tx));
        let got: Vec<String> = rx.try_iter().map(|m| format!("{m:?}")).collect();
        assert_eq!(got, ["Input(Desktop)", "AltTab"]);
        // The input test names combinations with their modifiers.
        r.handle(key(vk::CONTROL), Context::Home, 70);
        r.handle(key(vk::ALT), Context::Home, 70);
        let p = r.raw_presses(key(vk::D));
        assert_eq!((p[0].button.as_str(), p[0].action), ("key:68:3", Some(Action::Desktop)));
        // The shared context knows the desktop.
        let shared = InputShared::default();
        shared.set_context(Context::Desktop);
        assert_eq!(shared.context(), Context::Desktop);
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
                vk: vk::PAGE_DOWN,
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
        assert_eq!(r.handle(key(vk::PAGE_DOWN), Context::Home, 20), act(Action::Up, true));
    }
}
