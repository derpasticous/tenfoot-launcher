//! The two process-wide Windows calls of `launcherd`'s entry point: one
//! launcherd per session, and printing to the console that started it.

#![allow(unsafe_code)] // Two Win32 calls; each block has a SAFETY comment.

use windows_sys::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError, INVALID_HANDLE_VALUE};
use windows_sys::Win32::System::Console::{
    ATTACH_PARENT_PROCESS, AttachConsole, GetStdHandle, STD_ERROR_HANDLE, STD_OUTPUT_HANDLE, SetStdHandle,
};
use windows_sys::Win32::System::Threading::CreateMutexW;

/// Per session, so another user's launcher is not affected.
const MUTEX_NAME: &str = r"Local\tv-launcher-launcherd";

/// Takes the session-wide launcherd mutex; `false` when another copy holds it.
/// The handle is kept open for the life of the process on purpose.
pub fn first_instance() -> bool {
    let name: Vec<u16> = MUTEX_NAME.encode_utf16().chain(Some(0)).collect();
    // SAFETY: `name` is a NUL-terminated UTF-16 string that outlives the
    // call; null security attributes give the default descriptor.
    let handle = unsafe { CreateMutexW(std::ptr::null(), 0, name.as_ptr()) };
    // SAFETY: reads this thread's last error, set by CreateMutexW just above.
    let error = unsafe { GetLastError() };
    // A failed call (null handle) does not block the daemon: the pipes'
    // FILE_FLAG_FIRST_PIPE_INSTANCE still stops a second copy.
    handle.is_null() || error != ERROR_ALREADY_EXISTS
}

/// In a GUI-subsystem build, prints go to the console that started us, if any.
/// Returns whether a console was attached (a console build already has one).
pub fn attach_parent_console() -> bool {
    if cfg!(debug_assertions) {
        return false;
    }
    // SAFETY: plain call with a constant; fails harmlessly when there is
    // no parent console (started by the scheduled task or as the shell).
    unsafe { AttachConsole(ATTACH_PARENT_PROCESS) != 0 }
}

/// Started without a console and without redirected output (the scheduled
/// task, the shell, the installer's last page): send everything the daemon
/// prints, panics included, to `<config>/logs/launcherd.log`, so a problem on
/// the TV leaves a record. The file is kept under 1 MiB: a bigger one becomes
/// `launcherd.old.log` at start.
pub fn log_to_file_without_console(dir: &std::path::Path) {
    use std::os::windows::io::IntoRawHandle;
    // SAFETY: plain call with a constant; the handle is only compared.
    let current = unsafe { GetStdHandle(STD_ERROR_HANDLE) };
    if !current.is_null() && current != INVALID_HANDLE_VALUE {
        return;
    }
    if std::fs::create_dir_all(dir).is_err() {
        return;
    }
    let path = dir.join("launcherd.log");
    if std::fs::metadata(&path).map(|m| m.len() > 1 << 20).unwrap_or(false) {
        let _ = std::fs::rename(&path, dir.join("launcherd.old.log"));
    }
    let Ok(file) = std::fs::OpenOptions::new().create(true).append(true).open(&path) else { return };
    let handle = file.into_raw_handle();
    // SAFETY: `handle` is a valid file handle that is deliberately never
    // closed, so it stays valid for the life of the process.
    unsafe {
        SetStdHandle(STD_OUTPUT_HANDLE, handle);
        SetStdHandle(STD_ERROR_HANDLE, handle);
    }
}
