//! `launcherd` entry point. The run loop (snapshot every 500 ms, state machine,
//! watchdog, feature C, IPC) is in `supervisor.rs`; `launcherd --check` prints
//! what is missing on this computer and exits.
//!
//! A release build is a GUI-subsystem program, so no console window flashes
//! at sign-in; when started from a console (`launcherd --check`), it attaches
//! to that console to print. `launcherctl` stays a console program.
//! Only one launcherd runs per session: in shell mode both the scheduled task
//! and the shell value start it, and the second copy leaves quietly.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    #[cfg(windows)]
    let _console = windows_process::attach_parent_console();
    #[cfg(windows)]
    if !windows_process::first_instance() {
        println!("launcherd is already running; this copy exits.");
        std::process::exit(0);
    }

    #[cfg(windows)]
    let hooks = launcherd::supervisor::Hooks {
        start_input: Some(launcherd::input::daemon_hook()),
        session: Some(launcherd::session::daemon_handler()),
        start_pipes: Some(Box::new(|incoming, outbox| {
            if let Err(e) = launcherd::ipc::pipe::start(incoming, outbox) {
                eprintln!("launcherd: could not open the launcher pipes ({e}); the TV screen cannot reach the daemon");
                std::process::exit(1);
            }
        })),
    };
    #[cfg(not(windows))]
    let hooks = launcherd::supervisor::Hooks::default();
    std::process::exit(launcherd::supervisor::run_daemon_with(std::env::args().skip(1).collect(), hooks));
}

/// The two process-wide Windows calls of the entry point.
#[cfg(windows)]
#[allow(unsafe_code)]
mod windows_process {
    use windows_sys::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError};
    use windows_sys::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole};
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
}
