//! The Windows calls of the launcher window. Each unsafe block has a SAFETY
//! comment (CLAUDE.md rule 9).

#![allow(unsafe_code)]

use windows_sys::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole};
use windows_sys::Win32::System::Threading::{GetCurrentProcess, SetProcessWorkingSetSize};

/// In a GUI-subsystem build, prints go to the console that started us, if any.
pub fn attach_parent_console() -> bool {
    // SAFETY: a plain call with a constant; it fails harmlessly when there is
    // no parent console (started by launcherd).
    unsafe { AttachConsole(ATTACH_PARENT_PROCESS) != 0 }
}

/// Asks Windows to trim this process's working set while the window is hidden
/// behind an app (the lightness budget). Pages come back as they are touched.
pub fn trim_working_set() {
    // SAFETY: GetCurrentProcess returns a pseudo-handle that needs no closing;
    // (usize::MAX, usize::MAX) is the documented "trim as far as possible"
    // request and changes no limits.
    let ok = unsafe { SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX) };
    if ok == 0 {
        eprintln!("The memory of the hidden window was not trimmed.");
    }
}
