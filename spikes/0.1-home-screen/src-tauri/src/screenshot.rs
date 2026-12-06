//! `--screenshot <file.png>`: saves a picture of the spike window and exits.
//!
//! Used by automated checks on the laptop. The page signals when it has drawn
//! about 120 frames; the window is then captured with PrintWindow and
//! PW_RENDERFULLCONTENT, which also captures the webview's composited content
//! of a window that is behind other windows.
#![allow(unsafe_code)] // Win32 GDI calls on handles created and released in this module.

use std::path::Path;

#[cfg(windows)]
pub fn capture_window(hwnd: *mut std::ffi::c_void, path: &Path) -> Result<(), String> {
    use windows_sys::Win32::Foundation::RECT;
    use windows_sys::Win32::Graphics::Gdi::{
        BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleBitmap, CreateCompatibleDC, DIB_RGB_COLORS, DeleteDC,
        DeleteObject, GetDC, GetDIBits, ReleaseDC, SelectObject,
    };
    use windows_sys::Win32::Storage::Xps::PrintWindow;
    use windows_sys::Win32::UI::WindowsAndMessaging::GetClientRect;

    const PW_CLIENTONLY: u32 = 1;
    const PW_RENDERFULLCONTENT: u32 = 2;

    // SAFETY: every GDI object created here is selected out and deleted before
    // returning; the pixel buffer is sized for the bitmap's exact dimensions.
    let (width, height, mut pixels) = unsafe {
        let mut rect: RECT = std::mem::zeroed();
        if GetClientRect(hwnd, &mut rect) == 0 {
            return Err("GetClientRect failed".into());
        }
        let (w, h) = (rect.right - rect.left, rect.bottom - rect.top);
        if w <= 0 || h <= 0 {
            return Err("the window has no size".into());
        }
        let screen = GetDC(std::ptr::null_mut());
        let memory = CreateCompatibleDC(screen);
        let bitmap = CreateCompatibleBitmap(screen, w, h);
        let previous = SelectObject(memory, bitmap);
        let printed = PrintWindow(hwnd, memory, PW_CLIENTONLY | PW_RENDERFULLCONTENT);
        let mut info: BITMAPINFO = std::mem::zeroed();
        info.bmiHeader = BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -h, // top-down rows
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            ..std::mem::zeroed()
        };
        let mut buffer = vec![0u8; (w as usize) * (h as usize) * 4];
        let rows = GetDIBits(memory, bitmap, 0, h as u32, buffer.as_mut_ptr().cast(), &mut info, DIB_RGB_COLORS);
        SelectObject(memory, previous);
        DeleteObject(bitmap);
        DeleteDC(memory);
        ReleaseDC(std::ptr::null_mut(), screen);
        if printed == 0 || rows == 0 {
            return Err("PrintWindow could not capture the window".into());
        }
        (w as u32, h as u32, buffer)
    };
    // GDI gives BGRA with an undefined alpha; PNG wants RGBA.
    for px in pixels.as_chunks_mut::<4>().0 {
        px.swap(0, 2);
        px[3] = 255;
    }
    let (rgba, _) = pixels.as_chunks::<4>();
    if rgba.iter().all(|p| *p == rgba[0]) {
        return Err("the captured picture is blank".into());
    }
    write_png(path, width, height, &pixels)
}

#[cfg(not(windows))]
pub fn capture_window(_hwnd: *mut std::ffi::c_void, _path: &Path) -> Result<(), String> {
    Err("--screenshot is implemented for Windows only".into())
}

fn write_png(path: &Path, width: u32, height: u32, rgba: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let file = std::fs::File::create(path).map_err(|e| e.to_string())?;
    let mut encoder = png::Encoder::new(std::io::BufWriter::new(file), width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().map_err(|e| e.to_string())?;
    writer.write_image_data(rgba).map_err(|e| e.to_string())
}
