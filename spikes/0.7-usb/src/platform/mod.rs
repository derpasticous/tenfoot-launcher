//! What the USB test needs from the system. Windows (device broadcasts and
//! volume IOCTLs) is written now; Linux (udisks2) can implement it later.

use std::sync::mpsc::Sender;

#[derive(Clone, Debug)]
pub enum DriveEvent {
    /// `present` is true for drives that were already plugged in at start.
    Arrived {
        root: String,
        label: String,
        file_system: String,
        removable: bool,
        present: bool,
    },
    Removed {
        root: String,
    },
}

/// One step of making a drive safe to remove, and whether it worked.
pub struct EjectStep {
    pub name: &'static str,
    pub ok: bool,
    pub detail: String,
}

#[cfg(windows)]
mod windows;

/// Starts watching for drives in the background. Drives already present are
/// reported first.
#[cfg(windows)]
pub fn watch(tx: Sender<DriveEvent>) -> Result<(), String> {
    windows::watch(tx)
}

/// Makes the drive safe to remove. Stops at the first step that fails.
#[cfg(windows)]
pub fn eject(root: &str) -> Vec<EjectStep> {
    windows::eject(root)
}

/// Whether the system refuses writes to removable drives (Some(true)), allows
/// them (Some(false)), or the setting could not be read (None).
#[cfg(windows)]
pub fn deny_write_policy() -> Option<bool> {
    windows::deny_write_policy()
}

#[cfg(not(windows))]
pub fn watch(_tx: Sender<DriveEvent>) -> Result<(), String> {
    Err("spike 0.7 is written for Windows only in Phase 0; the Linux (udisks2) version comes later".into())
}

#[cfg(not(windows))]
pub fn eject(_root: &str) -> Vec<EjectStep> {
    Vec::new()
}

#[cfg(not(windows))]
pub fn deny_write_policy() -> Option<bool> {
    None
}
