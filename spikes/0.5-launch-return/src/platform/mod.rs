//! What the launch-and-return test needs from the desktop. Windows is written
//! now; a Linux (X11) version can implement the same trait later.

use std::time::Duration;

/// How an app is made to end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ending {
    /// Ask the app's windows to close, then end the tree after the grace time.
    Close,
    /// End only the main process with a crash exit code, as a crash would.
    Crash,
    /// End the whole process tree at once.
    Kill,
    /// Keep the app running in the background, go home, resume the app, then
    /// close it. Tests the "keep open in the background" option.
    Background,
}

impl Ending {
    pub fn parse(text: &str) -> Option<Ending> {
        match text.trim() {
            "close" => Some(Ending::Close),
            "crash" => Some(Ending::Crash),
            "kill" => Some(Ending::Kill),
            "background" => Some(Ending::Background),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Ending::Close => "close",
            Ending::Crash => "crash",
            Ending::Kill => "kill",
            Ending::Background => "background",
        }
    }
}

/// Which rung of the plan's §4.3 ladder brought the home window to the front.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RaiseStep {
    /// The home window was shown and raised itself after the daemon allowed it.
    HomeRaisedItself,
    /// The daemon raised the home window directly.
    DaemonRaised,
    /// The window in front was minimized, which activated the home window.
    MinimizedIntruder,
    /// The window in front was closed.
    ClosedIntruder,
    /// The home window never came to the front.
    Failed,
}

impl RaiseStep {
    pub fn name(self) -> &'static str {
        match self {
            RaiseStep::HomeRaisedItself => "home-raised-itself",
            RaiseStep::DaemonRaised => "daemon-raised",
            RaiseStep::MinimizedIntruder => "minimized-intruder",
            RaiseStep::ClosedIntruder => "closed-intruder",
            RaiseStep::Failed => "failed",
        }
    }
}

/// The first window that appeared for a launched app.
pub struct AppWindow {
    /// True if the window's process is inside the app's process tree (job).
    pub in_tree: bool,
    pub title: String,
}

pub struct EndOutcome {
    /// True if the tree had to be ended by force after the grace time.
    pub forced: bool,
    /// True if something of the app was still running afterwards (a process
    /// that escaped the tree).
    pub leftover: bool,
}

pub trait Desktop {
    /// Starts the stand-in home window as its own process and waits for it.
    fn start_home(&mut self) -> Result<(), String>;
    /// Starts an app in a fresh process tree.
    fn launch(&mut self, command: &[String]) -> Result<(), String>;
    /// Waits for the launched app's first window.
    fn wait_for_app_window(&mut self, timeout: Duration) -> Option<AppWindow>;
    fn hide_home(&mut self);
    /// Sends the app to the background (minimized, still running).
    fn background_app(&mut self);
    /// Brings a backgrounded app back to the front; true if it got there in time.
    fn resume_app(&mut self, deadline: Duration) -> bool;
    /// Ends the app the given way, with `grace` before force. `Background` is
    /// treated as `Close`.
    fn end_app(&mut self, how: Ending, grace: Duration) -> EndOutcome;
    /// Brings the home window to the front, trying each rung in turn.
    fn return_home(&mut self, deadline: Duration) -> RaiseStep;
    fn stop_home(&mut self);
}

#[cfg(windows)]
mod windows;

#[cfg(windows)]
pub use windows::{dummy_app_main, home_main};

#[cfg(windows)]
pub fn desktop() -> Result<Box<dyn Desktop>, String> {
    Ok(Box::new(windows::WindowsDesktop::new()?))
}

#[cfg(not(windows))]
pub fn desktop() -> Result<Box<dyn Desktop>, String> {
    Err("spike 0.5 is written for Windows only in Phase 0; the Linux version comes later".into())
}

#[cfg(not(windows))]
pub fn home_main() {}

#[cfg(not(windows))]
pub fn dummy_app_main() {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_endings() {
        assert_eq!(Ending::parse("close"), Some(Ending::Close));
        assert_eq!(Ending::parse(" kill "), Some(Ending::Kill));
        assert_eq!(Ending::parse("background"), Some(Ending::Background));
        assert_eq!(Ending::parse("explode"), None);
        assert_eq!(Ending::Crash.name(), "crash");
    }
}
