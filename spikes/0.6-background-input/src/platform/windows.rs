//! Windows input readers (plan §4.6, S25, S26).
//!
//! - Keyboards, consumer-control remotes and MCE remotes through Raw Input,
//!   registered with RIDEV_INPUTSINK so input arrives while another program is
//!   in front. Nothing is blocked: the app in front still gets every key.
//! - Gamepads through XInput polling, which needs no focused window.
#![allow(unsafe_code)] // Win32 calls on buffers sized by Windows' own answers.

use super::{Action, GAMEPAD_BACK, GAMEPAD_START, InputEvent, Source};
use phase0_common::win::{WindowSpec, create_window, run_message_loop};
use std::collections::HashMap;
use std::sync::OnceLock;
use std::sync::mpsc::Sender;
use std::time::Duration;
use windows_sys::Win32::Foundation::{HANDLE, HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::VK_BROWSER_HOME;
use windows_sys::Win32::UI::Input::XboxController::{XINPUT_STATE, XInputGetState};
use windows_sys::Win32::UI::Input::{
    GetRawInputData, GetRawInputDeviceInfoW, HRAWINPUT, RAWINPUT, RAWINPUTDEVICE, RAWINPUTHEADER, RID_INPUT,
    RIDEV_INPUTSINK, RIDI_DEVICENAME, RIM_TYPEHID, RIM_TYPEKEYBOARD, RegisterRawInputDevices,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{DefWindowProcW, HWND_MESSAGE, WM_INPUT};

const RI_KEY_BREAK: u16 = 1;
/// HID consumer page usage "AC Home".
const CONSUMER_AC_HOME: u16 = 0x0223;
/// The green Windows Media Center button on MCE remotes (vendor page 0xFFBC).
const MCE_GREEN_BUTTON: u8 = 0x0D;
const XINPUT_SLOTS: u32 = 4;
const ERROR_SUCCESS: u32 = 0;

struct Shared {
    tx: Sender<InputEvent>,
    home_keys: Vec<u32>,
}

static SHARED: OnceLock<Shared> = OnceLock::new();

pub fn start(tx: Sender<InputEvent>, extra_home_keys: Vec<u32>) -> Result<(), String> {
    let mut home_keys = vec![u32::from(VK_BROWSER_HOME)];
    home_keys.extend(extra_home_keys);
    SHARED.set(Shared { tx: tx.clone(), home_keys }).map_err(|_| "input already started")?;

    std::thread::spawn(move || poll_gamepads(tx));

    let (ready_tx, ready_rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let result = raw_input_thread_setup();
        let ok = result.is_ok();
        let _ = ready_tx.send(result);
        if ok {
            run_message_loop();
        }
    });
    ready_rx.recv().map_err(|_| "raw input thread ended".to_string())?
}

fn raw_input_thread_setup() -> Result<(), String> {
    let hwnd = create_window(&WindowSpec {
        class: "Phase0SpikeInputSink",
        title: "Phase 0 input sink",
        style: 0,
        ex_style: 0,
        x: 0,
        y: 0,
        width: 0,
        height: 0,
        background: 0,
        parent: HWND_MESSAGE,
        proc: Some(sink_proc),
    });
    if hwnd.is_null() {
        return Err("could not create the hidden input window".into());
    }
    // Keyboard; consumer control (remotes' media and Home keys); MCE remote vendor page.
    let wanted: [(u16, u16); 3] = [(0x01, 0x06), (0x0C, 0x01), (0xFFBC, 0x88)];
    let devices: Vec<RAWINPUTDEVICE> = wanted
        .iter()
        .map(|&(page, usage)| RAWINPUTDEVICE {
            usUsagePage: page,
            usUsage: usage,
            dwFlags: RIDEV_INPUTSINK,
            hwndTarget: hwnd,
        })
        .collect();
    // SAFETY: slice of plain structs with its exact length and element size.
    let ok = unsafe {
        RegisterRawInputDevices(devices.as_ptr(), devices.len() as u32, std::mem::size_of::<RAWINPUTDEVICE>() as u32)
    };
    if ok == 0 {
        return Err("RegisterRawInputDevices failed".into());
    }
    Ok(())
}

unsafe extern "system" fn sink_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if msg == WM_INPUT {
        handle_raw_input(lparam as HRAWINPUT);
    }
    // SAFETY: forwards the arguments Windows gave us (DefWindowProc must see WM_INPUT for cleanup).
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

fn handle_raw_input(handle: HRAWINPUT) {
    let Some(shared) = SHARED.get() else { return };
    let header_size = std::mem::size_of::<RAWINPUTHEADER>() as u32;
    let mut size = 0u32;
    // SAFETY: first call asks for the size only; second call fills a buffer of
    // exactly that size, aligned for RAWINPUT by using a u64 vector.
    let event = unsafe {
        GetRawInputData(handle, RID_INPUT, std::ptr::null_mut(), &mut size, header_size);
        if size == 0 {
            return;
        }
        let mut buffer = vec![0u64; (size as usize).div_ceil(8)];
        let got = GetRawInputData(handle, RID_INPUT, buffer.as_mut_ptr().cast(), &mut size, header_size);
        if got == u32::MAX || got == 0 {
            return;
        }
        let raw = &*(buffer.as_ptr() as *const RAWINPUT);
        let device = device_name(raw.header.hDevice);
        if raw.header.dwType == RIM_TYPEKEYBOARD {
            let kb = raw.data.keyboard;
            let vk = u32::from(kb.VKey);
            InputEvent {
                source: Source::Keyboard,
                device,
                action: if kb.Flags & RI_KEY_BREAK != 0 { Action::Up } else { Action::Down },
                code: vk,
                label: format!("VK 0x{vk:02X} (scan 0x{:02X})", kb.MakeCode),
                is_home_button: shared.home_keys.contains(&vk),
            }
        } else if raw.header.dwType == RIM_TYPEHID {
            let hid = &raw.data.hid;
            let total = (hid.dwSizeHid * hid.dwCount) as usize;
            let bytes = std::slice::from_raw_parts(hid.bRawData.as_ptr(), total);
            let (is_home, what) = classify_hid(bytes);
            InputEvent {
                source: Source::Remote,
                device,
                action: Action::Report,
                code: u32::from(bytes.get(1).copied().unwrap_or(0))
                    | (u32::from(bytes.get(2).copied().unwrap_or(0)) << 8),
                label: format!("{what} report {}", hex(bytes)),
                is_home_button: is_home,
            }
        } else {
            return;
        }
    };
    let _ = shared.tx.send(event);
}

/// Recognises the Home buttons of consumer-control and MCE remotes in a raw report.
fn classify_hid(bytes: &[u8]) -> (bool, &'static str) {
    // Consumer control: report id, then 16-bit usages, little-endian.
    let consumer_home = bytes
        .get(1..)
        .unwrap_or(&[])
        .as_chunks::<2>()
        .0
        .iter()
        .any(|pair| u16::from_le_bytes(*pair) == CONSUMER_AC_HOME);
    if consumer_home {
        return (true, "consumer AC Home");
    }
    if bytes.first() == Some(&0x02) && bytes.get(1) == Some(&MCE_GREEN_BUTTON) {
        return (true, "MCE green button");
    }
    (false, "HID")
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02X}")).collect::<Vec<_>>().join(" ")
}

fn device_name(device: HANDLE) -> String {
    thread_local! {
        static NAMES: std::cell::RefCell<HashMap<usize, String>> = std::cell::RefCell::new(HashMap::new());
    }
    NAMES.with(|names| {
        names
            .borrow_mut()
            .entry(device as usize)
            .or_insert_with(|| {
                let mut chars = 0u32;
                // SAFETY: first call gets the length in characters; second fills a buffer of that size.
                unsafe {
                    GetRawInputDeviceInfoW(device, RIDI_DEVICENAME, std::ptr::null_mut(), &mut chars);
                    if chars == 0 {
                        return "(unknown device)".to_string();
                    }
                    let mut buf = vec![0u16; chars as usize];
                    GetRawInputDeviceInfoW(device, RIDI_DEVICENAME, buf.as_mut_ptr().cast(), &mut chars);
                    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
                    short_device_name(&String::from_utf16_lossy(&buf[..end]))
                }
            })
            .clone()
    })
}

/// `\\?\HID#VID_045E&PID_0800&MI_00#...` becomes `HID VID_045E&PID_0800&MI_00`.
fn short_device_name(full: &str) -> String {
    let parts: Vec<&str> = full.trim_start_matches(r"\\?\").split('#').collect();
    match parts.as_slice() {
        [bus, id, ..] => format!("{bus} {id}"),
        _ => full.to_string(),
    }
}

fn poll_gamepads(tx: Sender<InputEvent>) {
    let mut last: [Option<u16>; XINPUT_SLOTS as usize] = [None; XINPUT_SLOTS as usize];
    loop {
        for slot in 0..XINPUT_SLOTS {
            // SAFETY: XINPUT_STATE is plain data filled by XInputGetState.
            let (status, buttons) = unsafe {
                let mut state: XINPUT_STATE = std::mem::zeroed();
                let status = XInputGetState(slot, &mut state);
                (status, state.Gamepad.wButtons)
            };
            let index = slot as usize;
            let buttons = if status == ERROR_SUCCESS { Some(buttons) } else { None };
            if buttons == last[index] {
                continue;
            }
            let before = last[index].unwrap_or(0);
            let now = buttons.unwrap_or(0);
            let device = format!("XInput pad {}", slot + 1);
            if last[index].is_none() && buttons.is_some() {
                let _ = tx.send(gamepad_event(&device, Action::Report, 0, "connected".into()));
            }
            for bit in 0..16u32 {
                let mask = 1u16 << bit;
                if (before ^ now) & mask != 0 {
                    let action = if now & mask != 0 { Action::Down } else { Action::Up };
                    let _ =
                        tx.send(gamepad_event(&device, action, u32::from(mask), button_name(u32::from(mask)).into()));
                }
            }
            if last[index].is_some() && buttons.is_none() {
                let _ = tx.send(gamepad_event(&device, Action::Report, 0, "disconnected".into()));
            }
            last[index] = buttons;
        }
        std::thread::sleep(Duration::from_millis(16));
    }
}

fn gamepad_event(device: &str, action: Action, code: u32, label: String) -> InputEvent {
    InputEvent { source: Source::Gamepad, device: device.to_string(), action, code, label, is_home_button: false }
}

fn button_name(mask: u32) -> &'static str {
    match mask {
        0x0001 => "D-pad up",
        0x0002 => "D-pad down",
        0x0004 => "D-pad left",
        0x0008 => "D-pad right",
        GAMEPAD_START => "Start",
        GAMEPAD_BACK => "Back",
        0x0040 => "Left stick press",
        0x0080 => "Right stick press",
        0x0100 => "Left bumper",
        0x0200 => "Right bumper",
        0x1000 => "A",
        0x2000 => "B",
        0x4000 => "X",
        0x8000 => "Y",
        _ => "other",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognises_remote_home_reports() {
        assert!(classify_hid(&[0x03, 0x23, 0x02]).0);
        assert!(classify_hid(&[0x02, 0x0D, 0x00]).0);
        assert!(!classify_hid(&[0x03, 0xE9, 0x00]).0);
    }

    #[test]
    fn shortens_device_names() {
        assert_eq!(short_device_name(r"\\?\HID#VID_045E&PID_0800&MI_00#7&1&0#{884b}"), "HID VID_045E&PID_0800&MI_00");
    }
}
