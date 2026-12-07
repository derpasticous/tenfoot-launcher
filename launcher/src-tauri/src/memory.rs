//! WebView2's memory target (the lightness budget): `Low` while the window is
//! hidden behind an app, so WebView2 can trim its working set, and `Normal`
//! again when the home screen comes back. Windows only; a WebView2 Runtime
//! older than the `ICoreWebView2_19` interface simply keeps its default.

use tauri::WebviewWindow;
use webview2_com::Microsoft::Web::WebView2::Win32::{
    COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL, ICoreWebView2_19,
};
use windows_core::Interface;

/// `low`: the window is hidden while an app runs; otherwise back to normal.
pub fn set_low(window: &WebviewWindow, low: bool) {
    let level =
        if low { COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW } else { COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL };
    // with_webview runs the closure on the window's own thread, where WebView2 must be called.
    let _ = window.with_webview(move |webview| {
        #[allow(unsafe_code)]
        // SAFETY: the controller comes from Tauri's live webview on its own UI
        // thread (with_webview); CoreWebView2 and the cast are plain COM calls
        // whose results are checked, and SetMemoryUsageTargetLevel takes an
        // enum value by copy. Nothing is kept after the closure returns.
        let result = unsafe {
            webview
                .controller()
                .CoreWebView2()
                .and_then(|core| core.cast::<ICoreWebView2_19>())
                .and_then(|core| core.SetMemoryUsageTargetLevel(level))
        };
        if let Err(e) = result {
            eprintln!("WebView2 memory target not set: {e}");
        }
    });
}
