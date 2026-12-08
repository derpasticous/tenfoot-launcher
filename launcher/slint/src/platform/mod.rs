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

/// The system's fonts that draw emoji and symbols in one colour (the text's),
/// tried before the colour emoji font (`crate::fonts`).
pub fn symbol_fonts() -> &'static [&'static str] {
    #[cfg(windows)]
    return &["Segoe UI Symbol"];
    #[cfg(not(windows))]
    &[]
}

/// Hidden behind an app (plan §3.3): give memory back to the system: the
/// room the heap keeps for freed blocks, then the working set.
pub fn trim_memory() {
    #[cfg(windows)]
    {
        release_heap();
        windows::trim_working_set();
    }
}

/// Gives the room of freed heap blocks back to the system (committed memory
/// the heap kept for later). False when the system refused or has no such call.
pub fn release_heap() -> bool {
    #[cfg(windows)]
    return windows::release_heap();
    #[cfg(not(windows))]
    false
}

/// This process's memory in bytes: (working set, committed private bytes).
/// The soak test logs both.
pub fn memory() -> Option<(usize, usize)> {
    #[cfg(windows)]
    return windows::memory();
    #[cfg(not(windows))]
    None
}

/// The process heap in bytes: (in use, committed). Every heap block of the
/// window is there: Rust's allocator and the Windows libraries both use it.
/// The memory test and the soak tell a leak (in use keeps rising) from a heap
/// that keeps freed room committed (committed above in use).
pub fn heap() -> Option<(usize, usize)> {
    #[cfg(windows)]
    return windows::heap();
    #[cfg(not(windows))]
    None
}

/// The memory this process has committed, in bytes (the pack self-check's cap).
#[cfg(feature = "shell-packs")]
pub fn private_memory() -> Option<usize> {
    memory().map(|(_, private)| private)
}

/// A hard cap on this process's committed memory (the pack self-check runs
/// in a process of its own). False when it could not be set.
#[cfg(feature = "shell-packs")]
pub fn cap_memory(bytes: usize) -> bool {
    #[cfg(windows)]
    return windows::cap_memory(bytes);
    #[cfg(not(windows))]
    {
        let _ = bytes;
        false
    }
}
