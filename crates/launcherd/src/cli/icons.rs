//! `launcherctl icons …` (icons agent, Wave 2, feature A).

pub const HELP: &str =
    "  launcherctl icons set <id> <file|bundled:name> | reset <id> | refresh [<id>] | extract <id> <exe>";

pub fn run(_args: &[String]) -> Result<(), String> {
    super::not_built("icons")
}
