//! Platform layers (plan §9.1). The traits here are the frozen contract
//! (`docs/contracts.md` §8); the Windows code implements them, and
//! `fake` implements them for tests. A Linux version can follow later.
//!
//! Each Windows file has one owner in Wave 2, so no two agents edit one file:
//! - `windows/window_list.rs`, `windows/processes.rs`, `windows/fullscreen.rs`:
//!   launch-and-fullscreen agent
//! - `windows/session.rs`: autolaunch-and-shell-mode agent

use std::collections::BTreeSet;
use std::path::Path;

use launcher_core::protocol::{AutolaunchMethod, AutolaunchStatus, ShellMethod};

use crate::watchdog::{Window, WindowId};

pub mod fake;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(windows)]
pub mod windows;

/// A monitor or window rectangle in screen pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
}

/// Reading and moving other programs' windows (rule 1 of CLAUDE.md: only the
/// daemon does this).
pub trait WindowSystem {
    /// Visible top-level windows, front to back.
    fn windows(&self) -> Vec<Window>;
    fn foreground(&self) -> Option<WindowId>;
    /// One rung of the plan §4.3 ladder: try to bring this window to the front.
    /// True when it is in front afterwards.
    fn raise(&mut self, id: WindowId) -> bool;
    fn minimize(&mut self, id: WindowId);
    /// Ask politely (WM_CLOSE).
    fn close(&mut self, id: WindowId);
    /// Show or hide the launcher's own window.
    fn set_visible(&mut self, id: WindowId, visible: bool);
}

/// Feature C.
pub trait FullscreenControl {
    /// The monitor the TV is on (the primary monitor unless configured).
    fn tv_monitor(&self) -> Rect;
    fn window_rect(&self, id: WindowId) -> Option<Rect>;
    /// True when the window has no frame and covers the whole monitor.
    fn is_fullscreen(&self, id: WindowId) -> bool;
    fn make_borderless_fullscreen(&mut self, id: WindowId, monitor: Rect) -> Result<(), String>;
    fn maximise(&mut self, id: WindowId) -> Result<(), String>;
    fn send_f11(&mut self, id: WindowId) -> Result<(), String>;
    /// Hidden while an app is open; shown again at home.
    fn set_taskbar_hidden(&mut self, hidden: bool);
}

/// Starting apps in their own process tree (job object on Windows).
pub trait AppProcesses {
    /// Starts `program` for `app` and returns the main process ID.
    fn spawn(&mut self, app: &str, program: &Path, args: &[String], working_dir: Option<&Path>) -> Result<u32, String>;
    /// Every process ID currently in the app's tree.
    fn pids(&self, app: &str) -> BTreeSet<u32>;
    /// The main process's exit code once it has ended.
    fn exit_code(&self, app: &str) -> Option<i32>;
    /// Ends the whole tree at once.
    fn kill_tree(&mut self, app: &str);
    /// Apps with at least one process left.
    fn running(&self) -> Vec<String>;
}

/// What the shell-mode self-check needs to know about this computer.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SystemFacts {
    /// Another account with administrator rights exists (the way back in).
    pub admin_account_exists: bool,
    /// The TV account itself is a standard account.
    pub tv_account_is_standard: bool,
    /// Installed WebView2 Runtime version, if any.
    pub webview2_version: Option<String>,
    /// Shell methods this Windows edition offers.
    pub shell_methods: Vec<ShellMethod>,
}

/// Features B and D.
pub trait SessionControl {
    fn autolaunch(&self) -> AutolaunchStatus;
    /// Installs the "at log on" task (falls back to the Run key) for `daemon`.
    fn enable_autolaunch(&mut self, daemon: &Path) -> Result<AutolaunchMethod, String>;
    fn disable_autolaunch(&mut self) -> Result<(), String>;
    /// Opens the Windows screen where automatic sign-in is set up.
    fn open_sign_in_settings(&mut self) -> Result<(), String>;
    fn facts(&self) -> SystemFacts;
    /// The current per-user shell command, `None` for Explorer.
    fn shell(&self, method: ShellMethod) -> Result<Option<String>, String>;
    /// Sets the shell for the TV account; `None` puts Explorer back.
    fn set_shell(&mut self, method: ShellMethod, command: Option<&str>) -> Result<(), String>;
}
