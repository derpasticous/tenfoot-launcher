//! `FullscreenControl` for Windows: borderless fullscreen on the TV's monitor,
//! maximise, F11 and hiding the taskbar. Launch-and-fullscreen agent.
#![allow(unsafe_code)] // Win32 calls on window handles; each block has a SAFETY comment.

use windows_sys::Win32::Foundation::{POINT, RECT};
use windows_sys::Win32::Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTOPRIMARY, MONITORINFO, MonitorFromPoint};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, SendInput, VK_F11,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumWindows, FindWindowW, GWL_EXSTYLE, GWL_STYLE, GetForegroundWindow, GetWindowLongPtrW, GetWindowRect, HWND_TOP,
    IsIconic, IsZoomed, SW_HIDE, SW_MAXIMIZE, SW_RESTORE, SW_SHOWNA, SWP_FRAMECHANGED, SWP_NOOWNERZORDER,
    SWP_SHOWWINDOW, SetWindowLongPtrW, SetWindowPos, ShowWindow, ShowWindowAsync, WS_CAPTION, WS_EX_CLIENTEDGE,
    WS_EX_DLGMODALFRAME, WS_EX_STATICEDGE, WS_EX_WINDOWEDGE, WS_MAXIMIZEBOX, WS_MINIMIZEBOX, WS_SYSMENU, WS_THICKFRAME,
};

use super::window_list::{hwnd, window_alive};
use crate::platform::{FullscreenControl, Rect};
use crate::watchdog::WindowId;

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn rect_of(r: RECT) -> Rect {
    Rect { left: r.left, top: r.top, width: r.right - r.left, height: r.bottom - r.top }
}

#[derive(Default)]
pub struct WinFullscreen;

impl WinFullscreen {
    pub fn new() -> WinFullscreen {
        WinFullscreen
    }
}

/// Every taskbar window (the main one and one per extra monitor).
fn taskbars() -> Vec<windows_sys::Win32::Foundation::HWND> {
    use windows_sys::Win32::Foundation::{HWND, LPARAM};
    use windows_sys::Win32::UI::WindowsAndMessaging::GetClassNameW;
    unsafe extern "system" fn collect(h: HWND, lparam: LPARAM) -> windows_sys::core::BOOL {
        // SAFETY: lparam is the &mut Vec passed below, alive for the whole EnumWindows call;
        // the class buffer's length is passed.
        unsafe {
            let mut buf = [0u16; 64];
            let n = GetClassNameW(h, buf.as_mut_ptr(), buf.len() as i32);
            if String::from_utf16_lossy(&buf[..n.max(0) as usize]) == "Shell_SecondaryTrayWnd" {
                (*(lparam as *mut Vec<HWND>)).push(h);
            }
        }
        1
    }
    let mut list = Vec::new();
    let class = wide("Shell_TrayWnd");
    // SAFETY: `class` is a live NUL-terminated buffer.
    let main = unsafe { FindWindowW(class.as_ptr(), std::ptr::null()) };
    if !main.is_null() {
        list.push(main);
    }
    // SAFETY: the callback only touches `list`, which outlives the call.
    unsafe { EnumWindows(Some(collect), &mut list as *mut Vec<HWND> as LPARAM) };
    list
}

impl FullscreenControl for WinFullscreen {
    fn tv_monitor(&self) -> Rect {
        // SAFETY: MONITORINFO is plain data with cbSize set; the monitor handle
        // comes from Windows and needs no release.
        unsafe {
            let monitor = MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY);
            let mut info: MONITORINFO = std::mem::zeroed();
            info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
            if GetMonitorInfoW(monitor, &mut info) == 0 {
                return Rect { left: 0, top: 0, width: 1920, height: 1080 };
            }
            rect_of(info.rcMonitor)
        }
    }

    fn window_rect(&self, id: WindowId) -> Option<Rect> {
        let h = hwnd(id);
        if !window_alive(h) {
            return None;
        }
        let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        // SAFETY: writes the rectangle into `r`.
        (unsafe { GetWindowRect(h, &mut r) } != 0).then(|| rect_of(r))
    }

    fn is_fullscreen(&self, id: WindowId) -> bool {
        let h = hwnd(id);
        let Some(r) = self.window_rect(id) else { return false };
        let m = self.tv_monitor();
        let covers = r.left <= m.left
            && r.top <= m.top
            && r.left + r.width >= m.left + m.width
            && r.top + r.height >= m.top + m.height;
        // SAFETY: reads the style of a live window.
        let style = unsafe { GetWindowLongPtrW(h, GWL_STYLE) } as u32;
        // SAFETY: as above.
        let iconic = unsafe { IsIconic(h) } != 0;
        covers && style & WS_CAPTION != WS_CAPTION && !iconic
    }

    fn make_borderless_fullscreen(&mut self, id: WindowId, monitor: Rect) -> Result<(), String> {
        let h = hwnd(id);
        if !window_alive(h) {
            return Err("the window is gone".into());
        }
        // SAFETY: style changes and a move of a live top-level window; SetWindowPos
        // with SWP_FRAMECHANGED makes Windows apply the new frame.
        unsafe {
            if IsZoomed(h) != 0 || IsIconic(h) != 0 {
                ShowWindow(h, SW_RESTORE);
            }
            let style = GetWindowLongPtrW(h, GWL_STYLE) as u32;
            let frame = WS_CAPTION | WS_THICKFRAME | WS_MINIMIZEBOX | WS_MAXIMIZEBOX | WS_SYSMENU;
            SetWindowLongPtrW(h, GWL_STYLE, (style & !frame) as isize);
            let ex = GetWindowLongPtrW(h, GWL_EXSTYLE) as u32;
            let edges = WS_EX_DLGMODALFRAME | WS_EX_CLIENTEDGE | WS_EX_STATICEDGE | WS_EX_WINDOWEDGE;
            SetWindowLongPtrW(h, GWL_EXSTYLE, (ex & !edges) as isize);
            let ok = SetWindowPos(
                h,
                HWND_TOP,
                monitor.left,
                monitor.top,
                monitor.width,
                monitor.height,
                SWP_FRAMECHANGED | SWP_SHOWWINDOW | SWP_NOOWNERZORDER,
            );
            if ok == 0 {
                return Err("Windows refused to move the window".into());
            }
        }
        Ok(())
    }

    fn maximise(&mut self, id: WindowId) -> Result<(), String> {
        let h = hwnd(id);
        if !window_alive(h) {
            return Err("the window is gone".into());
        }
        // SAFETY: asynchronous show command on a live window.
        unsafe { ShowWindowAsync(h, SW_MAXIMIZE) };
        Ok(())
    }

    fn send_f11(&mut self, id: WindowId) -> Result<(), String> {
        let h = hwnd(id);
        // SAFETY: no arguments.
        if unsafe { GetForegroundWindow() } != h {
            return Err("the window is not in front, so F11 would go elsewhere".into());
        }
        let key = |flags| INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VK_F11, wScan: 0, dwFlags: flags, time: 0, dwExtraInfo: 0 } },
        };
        let inputs = [key(0), key(KEYEVENTF_KEYUP)];
        // SAFETY: a live array of two INPUT structs with their size passed.
        let sent = unsafe { SendInput(inputs.len() as u32, inputs.as_ptr(), std::mem::size_of::<INPUT>() as i32) };
        if sent as usize == inputs.len() { Ok(()) } else { Err("Windows blocked the F11 key press".into()) }
    }

    fn set_taskbar_hidden(&mut self, hidden: bool) {
        // In shell mode there is no taskbar: nothing to do.
        for bar in taskbars() {
            // SAFETY: asynchronous show command on a taskbar handle from Windows.
            unsafe { ShowWindowAsync(bar, if hidden { SW_HIDE } else { SW_SHOWNA }) };
        }
    }
}
