//! The kiosk lock (plan §4.6): with `config.kioskLock` on, a low-level
//! keyboard hook swallows the keys that would leave TV mode. Ctrl+Alt+Del
//! cannot be blocked and stays the administrator's way out; Ctrl+Shift+Esc
//! (Task Manager) is left alone for the same reason.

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

#[cfg(test)]
mod tests {
    use super::*;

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
