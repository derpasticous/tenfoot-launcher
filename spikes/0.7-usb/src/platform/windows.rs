//! Windows drive watching and safe removal (plan §4.11, S29).
//!
//! Volume arrival and removal are broadcast to top-level windows, so a hidden
//! top-level window (not a message-only one) receives them, whether or not
//! Explorer is running. Safe removal locks, dismounts and ejects the volume.
#![allow(unsafe_code)] // Win32 calls on handles opened and closed in this module.

use super::{DriveEvent, EjectStep};
use phase0_common::win::{WindowSpec, create_window, run_message_loop, wide};
use std::sync::OnceLock;
use std::sync::mpsc::Sender;
use std::time::Duration;
use windows_sys::Win32::Foundation::{
    CloseHandle, GENERIC_READ, GENERIC_WRITE, GetLastError, HANDLE, HWND, INVALID_HANDLE_VALUE, LPARAM, LRESULT, WPARAM,
};
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, FILE_SHARE_READ, FILE_SHARE_WRITE, GetDriveTypeW, GetLogicalDrives, GetVolumeInformationW,
    OPEN_EXISTING,
};
use windows_sys::Win32::System::IO::DeviceIoControl;
use windows_sys::Win32::System::Ioctl::{
    FSCTL_DISMOUNT_VOLUME, FSCTL_LOCK_VOLUME, IOCTL_STORAGE_EJECT_MEDIA, IOCTL_STORAGE_MEDIA_REMOVAL,
};
use windows_sys::Win32::System::Registry::{HKEY_LOCAL_MACHINE, RRF_RT_REG_DWORD, RegGetValueW};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    DBT_DEVICEARRIVAL, DBT_DEVICEREMOVECOMPLETE, DBT_DEVTYP_VOLUME, DEV_BROADCAST_HDR, DEV_BROADCAST_VOLUME,
    DefWindowProcW, WM_DEVICECHANGE,
};

/// Group policy "Removable Disks: Deny write access".
const DENY_WRITE_KEY: &str =
    r"SOFTWARE\Policies\Microsoft\Windows\RemovableStorageDevices\{53f5630d-b6bf-11d0-94f2-00a0c91efb8b}";

/// GetDriveTypeW answer for removable drives.
const DRIVE_REMOVABLE: u32 = 2;

static SENDER: OnceLock<Sender<DriveEvent>> = OnceLock::new();

pub fn watch(tx: Sender<DriveEvent>) -> Result<(), String> {
    for root in drive_roots(current_drive_mask()) {
        if let Some(event) = describe(&root, true) {
            let _ = tx.send(event);
        }
    }
    SENDER.set(tx).map_err(|_| "already watching")?;
    let (ready_tx, ready_rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let hwnd = create_window(&WindowSpec {
            class: "Phase0SpikeUsbWatcher",
            title: "Phase 0 USB watcher",
            style: 0,
            ex_style: 0,
            x: 0,
            y: 0,
            width: 0,
            height: 0,
            background: 0,
            parent: std::ptr::null_mut(),
            proc: Some(watcher_proc),
        });
        let ok = !hwnd.is_null();
        let _ = ready_tx.send(ok);
        if ok {
            run_message_loop();
        }
    });
    match ready_rx.recv() {
        Ok(true) => Ok(()),
        _ => Err("could not create the hidden watcher window".into()),
    }
}

unsafe extern "system" fn watcher_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if msg == WM_DEVICECHANGE && lparam != 0 {
        let kind = wparam as u32;
        // SAFETY: for these two messages lparam points at a DEV_BROADCAST_HDR,
        // and at a DEV_BROADCAST_VOLUME when the header says so.
        unsafe {
            let header = &*(lparam as *const DEV_BROADCAST_HDR);
            if (kind == DBT_DEVICEARRIVAL || kind == DBT_DEVICEREMOVECOMPLETE)
                && header.dbch_devicetype == DBT_DEVTYP_VOLUME
            {
                let volume = &*(lparam as *const DEV_BROADCAST_VOLUME);
                if let Some(tx) = SENDER.get() {
                    for root in drive_roots(volume.dbcv_unitmask) {
                        let event = if kind == DBT_DEVICEARRIVAL {
                            // The file system may need a moment before it answers.
                            std::thread::sleep(Duration::from_millis(300));
                            describe(&root, false)
                        } else {
                            Some(DriveEvent::Removed { root })
                        };
                        if let Some(e) = event {
                            let _ = tx.send(e);
                        }
                    }
                }
            }
        }
    }
    // SAFETY: forwards the arguments Windows gave us.
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

fn current_drive_mask() -> u32 {
    // SAFETY: no arguments.
    unsafe { GetLogicalDrives() }
}

/// Drive roots ("E:\") for every bit set in a unit mask (bit 0 = A).
fn drive_roots(mask: u32) -> Vec<String> {
    (0..26u8).filter(|bit| mask & (1 << bit) != 0).map(|bit| format!("{}:\\", (b'A' + bit) as char)).collect()
}

fn describe(root: &str, present: bool) -> Option<DriveEvent> {
    let root_w = wide(root);
    // SAFETY: buffers are fixed-size arrays with their lengths passed.
    unsafe {
        let drive_type = GetDriveTypeW(root_w.as_ptr());
        let removable = drive_type == DRIVE_REMOVABLE;
        let mut label = [0u16; 261];
        let mut fs = [0u16; 261];
        let ok = GetVolumeInformationW(
            root_w.as_ptr(),
            label.as_mut_ptr(),
            label.len() as u32,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            fs.as_mut_ptr(),
            fs.len() as u32,
        );
        if ok == 0 && !removable {
            return None;
        }
        Some(DriveEvent::Arrived {
            root: root.to_string(),
            label: from_wide(&label),
            file_system: from_wide(&fs),
            removable,
            present,
        })
    }
}

fn from_wide(buf: &[u16]) -> String {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end])
}

pub fn eject(root: &str) -> Vec<EjectStep> {
    let letter = root.trim_end_matches(['\\', ':']);
    let device = wide(&format!(r"\\.\{letter}:"));
    let mut steps = Vec::new();
    // SAFETY: the volume handle is opened here and closed before returning.
    unsafe {
        let handle = CreateFileW(
            device.as_ptr(),
            GENERIC_READ | GENERIC_WRITE,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            std::ptr::null(),
            OPEN_EXISTING,
            0,
            std::ptr::null_mut(),
        );
        if handle == INVALID_HANDLE_VALUE {
            steps.push(failed("open volume", "CreateFileW"));
            return steps;
        }
        steps.push(EjectStep { name: "open volume", ok: true, detail: String::new() });

        let mut locked = false;
        for _ in 0..10 {
            if ioctl(handle, FSCTL_LOCK_VOLUME, std::ptr::null(), 0) {
                locked = true;
                break;
            }
            std::thread::sleep(Duration::from_millis(500));
        }
        steps.push(if locked {
            EjectStep { name: "lock (no program is using it)", ok: true, detail: String::new() }
        } else {
            failed("lock (no program is using it)", "a program still has files open on the drive")
        });
        if locked {
            let dismounted = ioctl(handle, FSCTL_DISMOUNT_VOLUME, std::ptr::null(), 0);
            steps.push(step_result("dismount", dismounted, "FSCTL_DISMOUNT_VOLUME"));
            let allow_removal: u8 = 0; // PREVENT_MEDIA_REMOVAL { PreventMediaRemoval: false }
            let allowed = ioctl(handle, IOCTL_STORAGE_MEDIA_REMOVAL, (&allow_removal as *const u8).cast(), 1);
            steps.push(step_result("allow removal", allowed, "IOCTL_STORAGE_MEDIA_REMOVAL"));
            let ejected = ioctl(handle, IOCTL_STORAGE_EJECT_MEDIA, std::ptr::null(), 0);
            steps.push(step_result("eject", ejected, "IOCTL_STORAGE_EJECT_MEDIA"));
        }
        CloseHandle(handle);
    }
    steps
}

/// Sends a control code with an optional small input buffer; true on success.
unsafe fn ioctl(handle: HANDLE, code: u32, input: *const core::ffi::c_void, input_len: u32) -> bool {
    let mut returned = 0u32;
    // SAFETY: the caller passes a valid handle and an input buffer of input_len bytes.
    unsafe {
        DeviceIoControl(handle, code, input, input_len, std::ptr::null_mut(), 0, &mut returned, std::ptr::null_mut())
            != 0
    }
}

fn step_result(name: &'static str, ok: bool, call: &str) -> EjectStep {
    if ok { EjectStep { name, ok, detail: String::new() } } else { failed(name, call) }
}

fn failed(name: &'static str, call: &str) -> EjectStep {
    // SAFETY: no arguments.
    let code = unsafe { GetLastError() };
    let hint = match code {
        5 => " (access denied: try again from an administrator console, and record that)",
        32 => " (the drive is in use)",
        _ => "",
    };
    EjectStep { name, ok: false, detail: format!("{call} failed, error {code}{hint}") }
}

pub fn deny_write_policy() -> Option<bool> {
    let key = wide(DENY_WRITE_KEY);
    let value = wide("Deny_Write");
    let mut data = 0u32;
    let mut size = std::mem::size_of::<u32>() as u32;
    // SAFETY: reads one DWORD into `data`, whose size is passed.
    let status = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            key.as_ptr(),
            value.as_ptr(),
            RRF_RT_REG_DWORD,
            std::ptr::null_mut(),
            (&mut data as *mut u32).cast(),
            &mut size,
        )
    };
    match status {
        0 => Some(data == 1),
        2 => Some(false), // not set: writes are allowed
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_unit_masks_to_roots() {
        assert_eq!(drive_roots(0b10000), vec!["E:\\".to_string()]);
        assert_eq!(drive_roots(0b101), vec!["A:\\".to_string(), "C:\\".to_string()]);
        assert!(drive_roots(0).is_empty());
    }
}
