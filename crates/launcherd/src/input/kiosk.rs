//! The low-level keyboard hook's decisions (pure; `windows.rs` asks them).
//!
//! - The kiosk lock (plan §4.6): with `config.kioskLock` on, the hook
//!   swallows the keys that would leave TV mode. Ctrl+Alt+Del cannot be
//!   blocked and stays the administrator's way out; Ctrl+Shift+Esc (Task
//!   Manager) is left alone for the same reason.
//! - The Windows key at home (the owner's Wyse test, 6 December 2026: "the
//!   windows button starts the start menu"): while the launcher is in front
//!   (home, settings, the setup wizard), Win never reaches Explorer, whether
//!   or not the kiosk lock is on. It goes to the input router instead, which
//!   makes Win pressed alone mean Home and keeps Win+Alt+Enter (a Media
//!   Center remote's green button) working. Inside an app nothing changes:
//!   Win reaches Windows unless the kiosk lock is on, as before.
//!
//! Every Win key the hook swallows is forwarded to the router, also under the
//! kiosk lock: Raw Input never sees a key a low-level hook swallowed, and the
//! router needs Win as a modifier for Win+Alt+Enter.

use super::map::vk;

/// What the hook knows about one key event.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HookKey {
    pub vk: u16,
    pub alt: bool,
    pub ctrl: bool,
    pub shift: bool,
    /// Sent by a program (`SendInput`), e.g. the daemon's own F11 for fullscreen.
    pub injected: bool,
}

/// True when the lock swallows this key (both its press and its release).
pub fn swallow(key: HookKey) -> bool {
    if key.injected {
        return false;
    }
    match key.vk {
        // Start menu, Win+D, Win+Tab, Win+R …
        vk::LWIN | vk::RWIN => true,
        // Alt+Tab, Alt+Esc, Alt+F4.
        vk::TAB | vk::ESCAPE | vk::F4 if key.alt => true,
        // Ctrl+Esc (Start menu), but not Ctrl+Shift+Esc (Task Manager).
        vk::ESCAPE if key.ctrl && !key.shift => true,
        // The browser's Ctrl+W and Ctrl+F4 (close tab).
        vk::W | vk::F4 if key.ctrl => true,
        // The browser's own fullscreen key.
        vk::F11 => true,
        _ => false,
    }
}

/// When the hook swallows keys.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HookMode {
    /// `config.kioskLock`.
    pub kiosk_lock: bool,
    /// Keep the Windows key from Explorer while the launcher is in front (off
    /// with `TV_LAUNCHER_LAPTOP_TEST`, so a working PC keeps its Start menu).
    pub home_keys: bool,
    /// The launcher is in front (the input context is `Home`).
    pub at_home: bool,
}

impl HookMode {
    /// Whether the hook needs to be installed at all.
    pub fn needs_hook(self) -> bool {
        self.kiosk_lock || self.home_keys
    }
}

/// What the hook does with one key event.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// Windows handles it as usual.
    Pass,
    /// Nobody sees it.
    Swallow,
    /// Windows does not see it; the input router does (as a `RawEvent::Key`).
    Forward,
}

/// The Windows keys whose press the hook swallowed, so their release is
/// swallowed too (even if the launcher left the front in between).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HookState {
    win_down: u8,
}

fn win_bit(vk: u16) -> Option<u8> {
    match vk {
        vk::LWIN => Some(1),
        vk::RWIN => Some(2),
        _ => None,
    }
}

/// One key event through the hook. `down` is a press (or its auto-repeat).
pub fn decide(key: HookKey, down: bool, mode: HookMode, state: &mut HookState) -> Verdict {
    if key.injected {
        return Verdict::Pass;
    }
    // A remote's Home button: Tenfoot's Home, never also the default browser
    // (Windows opens it for VK_BROWSER_HOME), at home and inside apps.
    if key.vk == vk::BROWSER_HOME && mode.needs_hook() {
        return Verdict::Forward;
    }
    if let Some(bit) = win_bit(key.vk) {
        let held = state.win_down & bit != 0;
        return if down {
            if held || (mode.home_keys && mode.at_home) || mode.kiosk_lock {
                state.win_down |= bit;
                Verdict::Forward
            } else {
                Verdict::Pass
            }
        } else if held {
            state.win_down &= !bit;
            Verdict::Forward
        } else {
            Verdict::Pass
        };
    }
    if mode.kiosk_lock && swallow(key) { Verdict::Swallow } else { Verdict::Pass }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOME: HookMode = HookMode { kiosk_lock: false, home_keys: true, at_home: true };
    const IN_APP: HookMode = HookMode { kiosk_lock: false, home_keys: true, at_home: false };

    #[test]
    fn the_windows_key_never_reaches_explorer_at_home() {
        let mut s = HookState::default();
        for vk in [vk::LWIN, vk::RWIN] {
            assert_eq!(decide(key(vk), true, HOME, &mut s), Verdict::Forward, "press");
            assert_eq!(decide(key(vk), true, HOME, &mut s), Verdict::Forward, "auto-repeat");
            assert_eq!(decide(key(vk), false, HOME, &mut s), Verdict::Forward, "release");
        }
        assert_eq!(s, HookState::default());
        // Other keys at home are left alone (Alt+Tab is the kiosk lock's business).
        assert_eq!(decide(HookKey { alt: true, ..key(vk::TAB) }, true, HOME, &mut s), Verdict::Pass);
        assert_eq!(decide(key(vk::ENTER), true, HOME, &mut s), Verdict::Pass);
    }

    #[test]
    fn inside_an_app_the_windows_key_is_left_to_windows() {
        let mut s = HookState::default();
        assert_eq!(decide(key(vk::LWIN), true, IN_APP, &mut s), Verdict::Pass);
        assert_eq!(decide(key(vk::LWIN), false, IN_APP, &mut s), Verdict::Pass);
        // Unless the kiosk lock is on: then it is swallowed and still forwarded.
        let locked = HookMode { kiosk_lock: true, ..IN_APP };
        assert_eq!(decide(key(vk::LWIN), true, locked, &mut s), Verdict::Forward);
        assert_eq!(decide(key(vk::LWIN), false, locked, &mut s), Verdict::Forward);
        assert_eq!(decide(HookKey { alt: true, ..key(vk::F4) }, true, locked, &mut s), Verdict::Swallow);
    }

    #[test]
    fn the_browser_home_key_goes_to_tenfoot_not_the_default_browser() {
        // A remote's Home button often sends VK_BROWSER_HOME, which Windows
        // also answers by opening the default browser.
        let mut s = HookState::default();
        for mode in [HOME, IN_APP] {
            assert_eq!(decide(key(vk::BROWSER_HOME), true, mode, &mut s), Verdict::Forward, "press");
            assert_eq!(decide(key(vk::BROWSER_HOME), false, mode, &mut s), Verdict::Forward, "release");
        }
        let laptop = HookMode { home_keys: false, ..HOME };
        assert_eq!(decide(key(vk::BROWSER_HOME), true, laptop, &mut s), Verdict::Pass);
    }

    #[test]
    fn a_release_follows_its_press() {
        // Pressed at home, released after an app came to the front: swallowed
        // too, or Explorer would see a lone release.
        let mut s = HookState::default();
        assert_eq!(decide(key(vk::LWIN), true, HOME, &mut s), Verdict::Forward);
        assert_eq!(decide(key(vk::LWIN), false, IN_APP, &mut s), Verdict::Forward);
        // Pressed in an app, released at home: Windows saw the press, so it gets the release.
        assert_eq!(decide(key(vk::RWIN), true, IN_APP, &mut s), Verdict::Pass);
        assert_eq!(decide(key(vk::RWIN), false, HOME, &mut s), Verdict::Pass);
    }

    #[test]
    fn the_laptop_test_and_programs_keep_the_windows_key() {
        let mut s = HookState::default();
        let laptop = HookMode { home_keys: false, ..HOME };
        assert!(!laptop.needs_hook());
        assert_eq!(decide(key(vk::LWIN), true, laptop, &mut s), Verdict::Pass);
        assert_eq!(decide(HookKey { injected: true, ..key(vk::LWIN) }, true, HOME, &mut s), Verdict::Pass);
        assert!(HOME.needs_hook());
    }

    fn key(vk: u16) -> HookKey {
        HookKey { vk, ..HookKey::default() }
    }

    #[test]
    fn swallows_the_ways_out() {
        assert!(swallow(key(vk::LWIN)));
        assert!(swallow(HookKey { alt: true, ..key(vk::TAB) }));
        assert!(swallow(HookKey { alt: true, ..key(vk::F4) }));
        assert!(swallow(HookKey { ctrl: true, ..key(vk::ESCAPE) }));
        assert!(swallow(HookKey { ctrl: true, ..key(vk::W) }));
        assert!(swallow(key(vk::F11)));
    }

    #[test]
    fn leaves_everything_else_and_the_daemons_own_keys() {
        assert!(!swallow(key(vk::TAB)));
        assert!(!swallow(key(vk::ESCAPE)), "Esc alone is Back");
        assert!(!swallow(key(vk::W)));
        assert!(!swallow(key(vk::F4)));
        assert!(!swallow(HookKey { injected: true, ..key(vk::F11) }));
        assert!(!swallow(HookKey { ctrl: true, shift: true, ..key(vk::ESCAPE) }), "Ctrl+Shift+Esc opens Task Manager");
    }
}
