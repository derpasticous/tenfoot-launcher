//! Windows window helpers for the spike programs.
#![allow(unsafe_code)] // Win32 calls; each block only passes handles this module created or received.

use std::ffi::c_void;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::CreateSolidBrush;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, IDC_ARROW, LoadCursorW, MSG, PM_REMOVE,
    PeekMessageW, RegisterClassW, TranslateMessage, WNDCLASSW,
};

pub type WndProc = unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT;

/// A NUL-terminated UTF-16 copy of `text`.
pub fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Colour in the Win32 COLORREF layout (0x00BBGGRR).
pub const fn rgb(r: u8, g: u8, b: u8) -> u32 {
    (r as u32) | ((g as u32) << 8) | ((b as u32) << 16)
}

pub struct WindowSpec<'a> {
    pub class: &'a str,
    pub title: &'a str,
    pub style: u32,
    pub ex_style: u32,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub background: u32,
    pub parent: HWND,
    pub proc: Option<WndProc>,
}

/// Registers the class (once per name is fine; a repeat registration fails
/// harmlessly) and creates the window. Returns a null handle on failure.
pub fn create_window(spec: &WindowSpec) -> HWND {
    let class = wide(spec.class);
    let title = wide(spec.title);
    // SAFETY: all pointers point at live, NUL-terminated buffers owned by this
    // function for the duration of the calls.
    unsafe {
        let instance = GetModuleHandleW(std::ptr::null());
        let wc = WNDCLASSW {
            style: 0,
            lpfnWndProc: Some(spec.proc.unwrap_or(default_proc)),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: instance,
            hIcon: std::ptr::null_mut(),
            hCursor: LoadCursorW(std::ptr::null_mut(), IDC_ARROW),
            hbrBackground: CreateSolidBrush(spec.background),
            lpszMenuName: std::ptr::null(),
            lpszClassName: class.as_ptr(),
        };
        RegisterClassW(&wc);
        CreateWindowExW(
            spec.ex_style,
            class.as_ptr(),
            title.as_ptr(),
            spec.style,
            spec.x,
            spec.y,
            spec.width,
            spec.height,
            spec.parent,
            std::ptr::null_mut(),
            instance,
            std::ptr::null::<c_void>(),
        )
    }
}

unsafe extern "system" fn default_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    // SAFETY: forwards the arguments Windows gave us unchanged.
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

/// Runs the message loop of the current thread until WM_QUIT.
pub fn run_message_loop() {
    // SAFETY: MSG is plain data; the calls only read and write it.
    unsafe {
        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

/// Handles every waiting message of the current thread, without blocking.
pub fn pump_messages() {
    // SAFETY: as in run_message_loop.
    unsafe {
        let mut msg: MSG = std::mem::zeroed();
        while PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}
