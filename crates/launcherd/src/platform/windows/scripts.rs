//! `setup::Scripts` on Windows: Windows PowerShell 5.1, hidden (no console
//! window flashes on the TV), `-NoProfile -ExecutionPolicy Bypass`.

use std::io::{BufRead, BufReader};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::setup::Scripts;

/// `CREATE_NO_WINDOW`: the child gets no console window.
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub struct HiddenPowerShell;

fn powershell() -> PathBuf {
    std::env::var_os("SystemRoot")
        .map(|root| Path::new(&root).join(r"System32\WindowsPowerShell\v1.0\powershell.exe"))
        .filter(|p| p.is_file())
        .unwrap_or_else(|| PathBuf::from("powershell.exe"))
}

impl Scripts for HiddenPowerShell {
    fn run(&self, script: &Path, args: &[String], line: &mut dyn FnMut(&str)) -> Result<i32, String> {
        let mut child = Command::new(powershell())
            .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File"])
            .arg(script)
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(|e| format!("Windows PowerShell could not start ({e})"))?;
        if let Some(out) = child.stdout.take() {
            for text in BufReader::new(out).lines().map_while(Result::ok) {
                line(text.trim_end_matches('\r'));
            }
        }
        let status = child.wait().map_err(|e| e.to_string())?;
        Ok(status.code().unwrap_or(-1))
    }

    fn open(&self, target: &str) -> Result<(), String> {
        // `start` goes through ShellExecute, which opens settings pages and
        // addresses without starting Explorer as the shell (shell mode).
        // Needs device test on Tiny10.
        if target.contains(['"', '&', '|', '^', '<', '>', '%', ' ']) {
            return Err(format!("{target} is not something that can be opened"));
        }
        Command::new("cmd.exe")
            .raw_arg(format!("/d /c start \"\" {target}"))
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map(|_| ())
            .map_err(|e| format!("{target} could not be opened ({e})"))
    }
}
