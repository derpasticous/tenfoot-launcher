//! `launcherctl apps …` (launch-and-fullscreen agent, Wave 2).

pub const HELP: &str = "  launcherctl apps list | add --url <address> --name <name> | remove <id>\n  launcherctl apps fullscreen <id> auto|f11|maximise|off";

pub fn run(_args: &[String]) -> Result<(), String> {
    super::not_built("apps")
}
