//! The Windows on-screen keyboard for `onScreenKeyboard: system`
//! (slint-rebuild, owner's request). Needs a device test on the Wyse.
//!
//! - The touch keyboard (`TabTip.exe` in Common Files\microsoft shared\ink)
//!   when it is there; Tiny10 may have removed it.
//! - Otherwise On-Screen Keyboard (`osk.exe`), started through `cmd /c start`
//!   because it asks for UI Access, which a plain CreateProcess refuses.
//!
//! Either one types into the window in front, the launcher's, where the
//! focused field takes the keys. With `TV_LAUNCHER_LAPTOP_TEST` set nothing is
//! shown (a working PC keeps its desktop as it is); the call is only logged.
//! No unsafe code: both are started as ordinary programs.

use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};

use crate::platform::SystemKeyboard;

/// `CREATE_NO_WINDOW`: `cmd` gets no console window.
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Default)]
pub struct WinSystemKeyboard;

/// `TabTip.exe`, if this Windows has it.
fn touch_keyboard() -> Option<PathBuf> {
    ["CommonProgramW6432", "CommonProgramFiles"]
        .iter()
        .filter_map(std::env::var_os)
        .map(|dir| PathBuf::from(dir).join("microsoft shared").join("ink").join("TabTip.exe"))
        .find(|p| p.is_file())
}

fn laptop_test() -> bool {
    std::env::var_os("TV_LAUNCHER_LAPTOP_TEST").is_some()
}

impl SystemKeyboard for WinSystemKeyboard {
    fn show(&self) -> Result<(), String> {
        if laptop_test() {
            eprintln!("launcherd: the Windows on-screen keyboard would open now (not on a laptop test)");
            return Ok(());
        }
        let started = match touch_keyboard() {
            Some(tabtip) => Command::new(tabtip).stdin(Stdio::null()).spawn(),
            None => Command::new("cmd")
                .args(["/c", "start", "", "osk.exe"])
                .stdin(Stdio::null())
                .creation_flags(CREATE_NO_WINDOW)
                .spawn(),
        };
        started.map(|_| ()).map_err(|e| {
            format!("The Windows on-screen keyboard did not open ({e}). Choose Tenfoot's keyboard in Settings.")
        })
    }

    fn hide(&self) -> Result<(), String> {
        // The touch keyboard hides itself when the typing ends; On-Screen
        // Keyboard stays until it is closed, as a person who chose it expects.
        Ok(())
    }
}
