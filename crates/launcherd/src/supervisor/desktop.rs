//! Sharing the screen with the Windows desktop (Saturday list items 1 to 3,
//! owner and the owner's brother, 9 December 2026).
//!
//! Tenfoot "steps aside" when the desktop is in front on purpose:
//! - **Shared PC** (`screenMode`, the default): another program has been in
//!   front for a moment (Alt+Tab, a click on the taskbar);
//! - **TV box**: only when the person asks: Alt+Tab, the desktop key
//!   (Ctrl+Alt+D by default) or Settings > General > Go to the desktop;
//! - in both: the desktop key and Go to the desktop minimise Tenfoot's window.
//!
//! While aside, nothing is pushed back (watchdog rules 2, 3 and 6 rest), the
//! input context is the desktop's (keys and the Windows key are Windows' own;
//! only Home and the desktop key count), and during an app the taskbar is
//! shown. Tenfoot is back as soon as its window (or the open app) is in front
//! again: Home, the desktop key, a click on it, Alt+Tab back. TV-only mode has
//! no desktop, so it never steps aside.

use launcher_core::config::ScreenMode;

use super::{Daemon, Desktop, State, apps_of};
use crate::state::Millis;
use crate::watchdog::{DEFAULT_EXCEPTIONS, Window, WindowId};

/// After Alt+Tab, how long Tenfoot waits for another program to come in front
/// before it counts the switch as cancelled.
pub const SWITCH_WAIT: Millis = 10_000;

/// Tenfoot has stepped aside for the desktop.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Aside {
    since: Millis,
    /// Another window has been in front since (so Tenfoot in front again means it is back).
    away: bool,
    /// The taskbar was shown for it (during an app, where it is otherwise hidden).
    taskbar: bool,
}

impl<D: Desktop> Daemon<D> {
    /// Whether Tenfoot has stepped aside for the desktop.
    pub fn aside(&self) -> bool {
        self.aside.is_some()
    }

    /// Go to the desktop (Settings, or the desktop key at home): Tenfoot's
    /// window is minimised and stays running.
    pub(super) fn go_to_desktop(&mut self, now: Millis) {
        if self.config.shell_mode {
            self.log("go to the desktop: TV-only mode has no desktop");
            return;
        }
        if *self.session.state() != State::Home {
            return;
        }
        self.log("stepping aside for the desktop (Home or the desktop key brings Tenfoot back)");
        if let Some(ui) = self.ui_window {
            self.desk.minimize(ui);
        }
        self.step_aside(now, false);
    }

    /// Alt+Tab: the person is switching programs on purpose. Tenfoot waits
    /// for the switch without pushing it back.
    pub(super) fn alt_tab(&mut self, now: Millis) {
        let switchable = matches!(self.session.state(), State::Home | State::App { .. });
        if !self.config.shell_mode && switchable && self.aside.is_none() {
            self.step_aside(now, false);
        }
    }

    fn step_aside(&mut self, now: Millis, away: bool) {
        let in_app = matches!(self.session.state(), State::App { .. });
        if in_app {
            self.desk.set_taskbar_hidden(false);
        }
        self.aside = Some(Aside { since: now, away, taskbar: in_app });
        self.aside_seen = None;
        self.sync_input_context();
    }

    /// Home or the desktop key while aside: Tenfoot comes back in front.
    pub(super) fn come_back(&mut self, now: Millis) {
        self.leave_aside(now);
        self.raise_ui();
    }

    fn leave_aside(&mut self, now: Millis) {
        let Some(aside) = self.aside.take() else { return };
        if aside.taskbar && matches!(self.session.state(), State::App { .. }) {
            self.desk.set_taskbar_hidden(true);
        }
        // The window may have gone quiet while it was hidden: its heartbeat clock starts again.
        if self.last_heartbeat.is_some() {
            self.last_heartbeat = Some(now);
        }
        self.sync_input_context();
    }

    /// The session moved on (an app opened, Tenfoot went home): whatever was
    /// aside is over.
    pub(super) fn session_changed(&mut self) {
        self.aside = None;
        self.aside_seen = None;
    }

    /// Each tick, before the watchdog: is Tenfoot back, or (Shared PC) has
    /// another program come in front?
    pub(super) fn check_aside(&mut self, windows: &[Window], foreground: Option<WindowId>, now: Millis) {
        if self.config.shell_mode {
            if self.aside.is_some() {
                self.leave_aside(now);
            }
            return;
        }
        let state = self.session.state().clone();
        let mut ours = self.ui_window.into_iter().collect::<Vec<_>>();
        if matches!(state, State::App { .. }) {
            for app in apps_of(&state) {
                ours.extend(self.app_windows(&app));
            }
        }
        let ours_in_front = foreground.is_some_and(|f| ours.contains(&f));
        if let Some(aside) = &mut self.aside {
            if !ours_in_front {
                aside.away = true;
            } else if aside.away || now.saturating_sub(aside.since) >= SWITCH_WAIT {
                self.leave_aside(now);
            }
            return;
        }
        // Shared PC: another program in front at two ticks in a row.
        let shared = self.config.screen_mode() == ScreenMode::SharedPc;
        let other = foreground
            .filter(|f| !ours.contains(f))
            .and_then(|f| windows.iter().find(|w| w.id == f))
            .filter(|w| !DEFAULT_EXCEPTIONS.contains(&w.process.as_str()))
            .map(|w| w.id);
        let watching = shared && self.ui_window.is_some() && matches!(state, State::Home | State::App { .. });
        match other.filter(|_| watching) {
            Some(id) if self.aside_seen == Some(id) => self.step_aside(now, true),
            seen => self.aside_seen = seen,
        }
    }
}
