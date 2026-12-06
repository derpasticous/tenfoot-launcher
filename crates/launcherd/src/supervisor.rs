//! Starting, closing and ending app process trees (plan §3.6), and the daemon's
//! run loop that ties the state machine, the watchdog, the platform layer and
//! IPC together.
//!
//! Owned by the launch-and-fullscreen agent in Wave 2 (feature C).

/// Runs the daemon until the session ends. Returns the process exit code.
pub fn run_daemon(_args: Vec<String>) -> i32 {
    eprintln!("launcherd: the run loop is built in Phase 1 Wave 2 (supervisor.rs).");
    1
}
