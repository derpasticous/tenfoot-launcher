//! `launcherctl theme …` (theme agent, Wave 2).

pub const HELP: &str = "  launcherctl theme set <skin> | reset | shell <id> | export | import <TVL1-code>";

pub fn run(_args: &[String]) -> Result<(), String> {
    super::not_built("theme")
}
