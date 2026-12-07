//! Calls into the operating system. Unsafe code lives only in the Windows
//! module (CLAUDE.md rule 9); other systems get no-ops until Linux is built.

#[cfg(windows)]
mod windows;

/// Prints go to the console that started us, if any (a GUI-subsystem build
/// has none of its own). True when one was attached.
pub fn attach_parent_console() -> bool {
    #[cfg(windows)]
    return windows::attach_parent_console();
    #[cfg(not(windows))]
    false
}

/// Hidden behind an app (plan §3.3): give memory back to the system.
pub fn trim_memory() {
    #[cfg(windows)]
    windows::trim_working_set();
}
