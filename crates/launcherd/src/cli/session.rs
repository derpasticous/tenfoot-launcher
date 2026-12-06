//! `launcherctl autolaunch …` and `launcherctl shell …` (autolaunch-and-shell
//! agent, Wave 2, features B and D).

pub const AUTOLAUNCH_HELP: &str = "  launcherctl autolaunch on | off | status";
pub const SHELL_HELP: &str = "  launcherctl shell on | off | status | check";

pub fn run_autolaunch(_args: &[String]) -> Result<(), String> {
    super::not_built("autolaunch")
}

pub fn run_shell(_args: &[String]) -> Result<(), String> {
    super::not_built("shell")
}
