//! `launcherctl status | inject | launch | weather | doctor`: talk to the
//! running daemon over the control pipe (app-shell agent, Wave 2).

pub const STATUS_HELP: &str = "  launcherctl status            state, foreground window, running apps (JSON)";
pub const INJECT_HELP: &str = "  launcherctl inject <action>   press a remote button, e.g. home, ok, down";
pub const LAUNCH_HELP: &str = "  launcherctl launch <id>       start an app as if its tile was chosen";
pub const WEATHER_HELP: &str = "  launcherctl weather set <place>";
pub const DOCTOR_HELP: &str = "  launcherctl doctor            check browser, network, weather, disk";

pub fn run_status(_args: &[String]) -> Result<(), String> {
    super::not_built("status")
}

pub fn run_inject(_args: &[String]) -> Result<(), String> {
    super::not_built("inject")
}

pub fn run_launch(_args: &[String]) -> Result<(), String> {
    super::not_built("launch")
}

pub fn run_weather(_args: &[String]) -> Result<(), String> {
    super::not_built("weather")
}

pub fn run_doctor(_args: &[String]) -> Result<(), String> {
    super::not_built("doctor")
}
