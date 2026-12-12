//! The setup wizard's daemon side (owner's wizard, 6 December 2026): the
//! component check and installers in `scripts/setup/`, the wizard's progress
//! file and the admin code. Rule 1: the UI asks, the daemon runs things.
//!
//! Scripts run through [`Scripts`], so the tests never start PowerShell or an
//! installer: they use [`FakeScripts`]. On Windows the runner is
//! `platform::windows::scripts::HiddenPowerShell` (Windows PowerShell 5.1,
//! `-NoProfile -ExecutionPolicy Bypass`, no window).
//!
//! Script output contract (`scripts/setup/SetupCommon.psm1`): `STAGE: <stage>`
//! lines, indented info lines, `MISSING:` lines, and a last `RESULT: {json}`
//! line; `Test-Components.ps1` prints one JSON array instead.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use launcher_core::config::{ConfigPaths, read_json, write_json};
use launcher_core::protocol::{ComponentStatus, InstallChoice, InstallResult, InstallStage, SetupEvent};
use serde::Deserialize;

/// Runs the setup scripts and opens settings pages.
pub trait Scripts: Send + Sync {
    /// Runs `script` hidden and hands each line it prints to `line`. Returns
    /// the exit code.
    fn run(&self, script: &Path, args: &[String], line: &mut dyn FnMut(&str)) -> Result<i32, String>;
    /// Opens a Windows settings page or a web address (`ms-settings:…`, `https://…`).
    fn open(&self, target: &str) -> Result<(), String>;
}

/// Where there is no PowerShell (other platforms, a daemon without the hook).
pub struct NoScripts;

impl Scripts for NoScripts {
    fn run(&self, script: &Path, _: &[String], _: &mut dyn FnMut(&str)) -> Result<i32, String> {
        Err(format!("{} cannot run on this computer", script.display()))
    }
    fn open(&self, target: &str) -> Result<(), String> {
        Err(format!("{target} cannot be opened on this computer"))
    }
}

/// For tests: answers each script by file name with canned lines and records
/// every call.
#[derive(Default)]
pub struct FakeScripts {
    /// (script file name, lines it prints, exit code)
    pub answers: Vec<(String, Vec<String>, i32)>,
    pub calls: Mutex<Vec<String>>,
}

impl FakeScripts {
    pub fn answer(mut self, script: &str, lines: &[&str], code: i32) -> FakeScripts {
        self.answers.push((script.into(), lines.iter().map(|l| (*l).to_string()).collect(), code));
        self
    }

    pub fn calls(&self) -> Vec<String> {
        self.calls.lock().map(|c| c.clone()).unwrap_or_default()
    }
}

impl Scripts for FakeScripts {
    fn run(&self, script: &Path, args: &[String], line: &mut dyn FnMut(&str)) -> Result<i32, String> {
        let name = script.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        if let Ok(mut calls) = self.calls.lock() {
            calls.push(format!("{name} {}", args.join(" ")).trim_end().to_string());
        }
        let (_, lines, code) =
            self.answers.iter().find(|(n, _, _)| *n == name).ok_or_else(|| format!("{name} is not set up"))?;
        lines.iter().for_each(|l| line(l));
        Ok(*code)
    }
    fn open(&self, target: &str) -> Result<(), String> {
        if let Ok(mut calls) = self.calls.lock() {
            calls.push(format!("open {target}"));
        }
        Ok(())
    }
}

/// `setup\` next to `launcherd.exe` (installed), or `scripts\setup` in the
/// repository above `target\debug` (development).
pub fn find_scripts_dir() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?;
    let installed = dir.join("setup");
    if installed.join("Test-Components.ps1").is_file() {
        return Some(installed);
    }
    dir.ancestors().map(|a| a.join("scripts").join("setup")).find(|d| d.join("Test-Components.ps1").is_file())
}

/// The script and its arguments for one installer.
pub fn installer_script(choice: InstallChoice) -> (&'static str, Vec<String>) {
    match choice {
        InstallChoice::Webview2 => ("Install-WebView2.ps1", Vec::new()),
        InstallChoice::Helium => ("Install-Browser.ps1", vec!["-Browser".into(), "Helium".into()]),
        InstallChoice::Brave => ("Install-Browser.ps1", vec!["-Browser".into(), "Brave".into()]),
        InstallChoice::Chrome => ("Install-Browser.ps1", vec!["-Browser".into(), "Chrome".into()]),
        InstallChoice::StremioService => ("Install-StremioService.ps1", Vec::new()),
        InstallChoice::Mpv => ("Install-Mpv.ps1", Vec::new()),
        InstallChoice::VacuumTube => ("Install-VacuumTube.ps1", Vec::new()),
        InstallChoice::BackWhenTv => ("Install-BackWhenTV.ps1", Vec::new()),
    }
}

fn missing_dir() -> String {
    "The setup scripts are missing. Reinstall Tenfoot.".into()
}

#[derive(Deserialize)]
struct ScriptResult {
    ok: bool,
    #[serde(default)]
    message: String,
}

/// Runs one installer. Every `STAGE:` line and info line becomes an
/// `installProgress` event; the last `RESULT:` line is the answer.
pub fn install(
    scripts: &dyn Scripts,
    dir: Option<&Path>,
    choice: InstallChoice,
    event: &mut dyn FnMut(SetupEvent),
) -> InstallResult {
    let Some(dir) = dir else { return InstallResult { ok: false, message: missing_dir() } };
    let (file, args) = installer_script(choice);
    let mut stage = InstallStage::Checking;
    let mut result: Option<InstallResult> = None;
    let mut missing: Vec<String> = Vec::new();
    let mut on_line = |line: &str| {
        if let Some(word) = line.strip_prefix("STAGE:") {
            if let Ok(s) = serde_json::from_value::<InstallStage>(serde_json::Value::String(word.trim().into())) {
                stage = s;
                event(SetupEvent::InstallProgress { installer: choice, stage, message: String::new() });
            }
        } else if let Some(json) = line.strip_prefix("RESULT:") {
            result = serde_json::from_str::<ScriptResult>(json.trim())
                .ok()
                .map(|r| InstallResult { ok: r.ok, message: r.message });
        } else if let Some(m) = line.strip_prefix("MISSING:") {
            missing.push(m.trim().to_string());
        } else if let Some(info) = line.strip_prefix("  ").map(str::trim).filter(|t| !t.is_empty()) {
            event(SetupEvent::InstallProgress { installer: choice, stage, message: info.into() });
        }
    };
    let ran = scripts.run(&dir.join(file), &args, &mut on_line);
    match (ran, result) {
        (Ok(_), Some(r)) => r,
        (Ok(code), None) => InstallResult {
            ok: false,
            message: match missing.first() {
                Some(m) => format!("Missing: {m}"),
                None => format!("The installer stopped without an answer (code {code})."),
            },
        },
        (Err(e), _) => InstallResult { ok: false, message: format!("The installer could not start: {e}") },
    }
}

/// `Test-Components.ps1`: what is installed.
pub fn system_check(scripts: &dyn Scripts, dir: Option<&Path>) -> Result<Vec<ComponentStatus>, String> {
    let dir = dir.ok_or_else(missing_dir)?;
    let mut text = String::new();
    let code = scripts.run(&dir.join("Test-Components.ps1"), &[], &mut |line| {
        text.push_str(line);
        text.push('\n');
    })?;
    // ConvertTo-Json prints one item as an object, several as an array.
    let trimmed = text.trim();
    let parsed = if trimmed.starts_with('{') {
        serde_json::from_str::<ComponentStatus>(trimmed).map(|one| vec![one])
    } else {
        serde_json::from_str::<Vec<ComponentStatus>>(trimmed)
    };
    parsed.map_err(|e| format!("The system check gave an answer that could not be read (code {code}): {e}"))
}

/// Opens the graphics-driver help (Windows Update's optional updates).
pub fn driver_help(scripts: &dyn Scripts, dir: Option<&Path>) -> Result<(), String> {
    let dir = dir.ok_or_else(missing_dir)?;
    scripts.run(&dir.join("Get-GraphicsDriverHelp.ps1"), &["-Open".into()], &mut |_| {}).map(|_| ())
}

/// The wizard's saved progress, or `null` before the first save.
pub fn load_progress(paths: &ConfigPaths) -> Result<serde_json::Value, String> {
    read_json(&paths.setup_file()).map(Option::unwrap_or_default).map_err(|e| format!("setup.json: {e}"))
}

pub fn save_progress(paths: &ConfigPaths, progress: &serde_json::Value) -> Result<(), String> {
    write_json(&paths.setup_file(), progress).map_err(|e| format!("The progress could not be saved ({e})."))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir() -> Option<&'static Path> {
        Some(Path::new("C:/setup"))
    }

    #[test]
    fn install_turns_stages_into_events_and_reads_the_result() {
        let scripts = FakeScripts::default().answer(
            "Install-Browser.ps1",
            &[
                "Tenfoot setup: Brave",
                "STAGE: downloading",
                "  BraveBrowserSetup.exe, 1 MB",
                "STAGE: checking",
                "STAGE: installing",
                "STAGE: done",
                r#"RESULT: {"component":"brave","ok":true,"message":"Brave is installed.","dryRun":false}"#,
            ],
            0,
        );
        let mut events = Vec::new();
        let r = install(&scripts, dir(), InstallChoice::Brave, &mut |e| events.push(e));
        assert_eq!(r, InstallResult { ok: true, message: "Brave is installed.".into() });
        assert_eq!(scripts.calls(), ["Install-Browser.ps1 -Browser Brave"]);
        let stages: Vec<(InstallStage, String)> = events
            .into_iter()
            .map(|e| match e {
                SetupEvent::InstallProgress { stage, message, .. } => (stage, message),
                other => panic!("{other:?}"),
            })
            .collect();
        assert_eq!(stages.len(), 5);
        assert_eq!(stages[1], (InstallStage::Downloading, "BraveBrowserSetup.exe, 1 MB".into()));
        assert_eq!(stages[4].0, InstallStage::Done);
    }

    #[test]
    fn install_failures_read_plainly() {
        let scripts =
            FakeScripts::default().answer("Install-Mpv.ps1", &["MISSING: disk space  How to fix: free 200 MB"], 3);
        let r = install(&scripts, dir(), InstallChoice::Mpv, &mut |_| {});
        assert!(!r.ok && r.message.contains("disk space"), "{r:?}");
        let r = install(&scripts, dir(), InstallChoice::Webview2, &mut |_| {});
        assert!(!r.ok && r.message.contains("could not start"));
        let r = install(&scripts, None, InstallChoice::Webview2, &mut |_| {});
        assert!(r.message.contains("Reinstall"));
    }

    #[test]
    fn system_check_reads_one_or_many() {
        let many = FakeScripts::default().answer(
            "Test-Components.ps1",
            &[
                r#"[{"id":"webview2","present":true,"installers":["webview2"],"detail":"WebView2 131"},"#,
                r#"{"id":"mpv","present":false,"installers":["mpv"]}]"#,
            ],
            0,
        );
        let list = system_check(&many, dir()).unwrap();
        assert_eq!(list.len(), 2);
        assert!(!list[1].present);
        let one = FakeScripts::default().answer(
            "Test-Components.ps1",
            &[r#"{"id":"mpv","present":true,"installers":[]}"#],
            0,
        );
        assert_eq!(system_check(&one, dir()).unwrap().len(), 1);
        let bad = FakeScripts::default().answer("Test-Components.ps1", &["oops"], 1);
        assert!(system_check(&bad, dir()).is_err());
    }

    #[test]
    fn progress_round_trip() {
        let root = std::env::temp_dir().join(format!("tvl-setup-progress-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let paths = ConfigPaths::new(&root);
        assert_eq!(load_progress(&paths).unwrap(), serde_json::Value::Null);
        let p = serde_json::json!({"step": "weather", "skipped": ["input"]});
        save_progress(&paths, &p).unwrap();
        assert_eq!(load_progress(&paths).unwrap(), p);
        let _ = std::fs::remove_dir_all(root);
    }
}
