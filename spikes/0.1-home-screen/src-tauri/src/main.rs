//! Spike 0.1: the home screen in the system webview (plan §8.1).
//!
//! The Rust side only opens the window and appends measurement lines sent by the
//! page to a JSON-lines file. CPU and memory are measured from outside by the
//! run script, because the webview runs in separate processes.
//!
//! Options:
//!   --screenshot <file.png>  open behind other windows without focus, let the
//!                            page draw about 120 frames, save a picture, exit
//! Environment:
//!   SPIKE_LOG        path of the measurement file (default results/spike-0.1.jsonl)
//!   SPIKE_WINDOWED   set to open a 1280x720 window instead of full screen
//!   SPIKE_AUTOTOUR   set to start the automatic tour of every tile at once
//!   SPIKE_LITE       set to start in Lite mode
//!   SPIKE_ROWS       set to start in the "rows" layout (wallpaper, one row, more below)
//!   SPIKE_THEME      calm, console, desktop or sunset (default calm)
//!   SPIKE_BACKGROUND set to open without taking keyboard focus (laptop checks)
#![windows_subsystem = "windows"]

mod screenshot;

use serde::Serialize;
use std::io::Write;
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use tauri::{AppHandle, State, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

/// Longest wait for the page's "ready" signal before capturing anyway.
const SCREENSHOT_FALLBACK: Duration = Duration::from_secs(45);
/// Chromium switches Tauri passes by default, plus two that keep a window behind
/// other windows drawing (needed for --screenshot).
const BACKGROUND_BROWSER_ARGS: &str = "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection,CalculateNativeWinOcclusion --disable-backgrounding-occluded-windows";

struct MeasurementLog {
    path: PathBuf,
    lock: Mutex<()>,
}

struct ScreenshotTarget {
    path: Option<PathBuf>,
    taken: AtomicBool,
}

#[derive(Serialize)]
struct SpikeConfig {
    autotour: bool,
    lite: bool,
    rows: bool,
    screenshot: bool,
    theme: String,
}

#[tauri::command]
fn record(line: String, log: State<'_, MeasurementLog>) -> Result<(), String> {
    let _guard = log.lock.lock().map_err(|_| "log lock poisoned")?;
    if let Some(parent) = log.path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let mut file = std::fs::OpenOptions::new().create(true).append(true).open(&log.path).map_err(|e| e.to_string())?;
    writeln!(file, "{}", line.replace('\n', " ")).map_err(|e| e.to_string())
}

#[tauri::command]
fn config(target: State<'_, ScreenshotTarget>) -> SpikeConfig {
    SpikeConfig {
        autotour: std::env::var_os("SPIKE_AUTOTOUR").is_some(),
        lite: std::env::var_os("SPIKE_LITE").is_some(),
        rows: std::env::var_os("SPIKE_ROWS").is_some(),
        screenshot: target.path.is_some(),
        theme: std::env::var("SPIKE_THEME").unwrap_or_default(),
    }
}

#[tauri::command]
fn quit(app: AppHandle) {
    app.exit(0);
}

/// Called by the page after it has drawn about 120 frames in screenshot mode.
#[tauri::command]
fn screenshot_ready(window: WebviewWindow, target: State<'_, ScreenshotTarget>, app: AppHandle) {
    take_screenshot(&window, &target, &app);
}

fn take_screenshot(window: &WebviewWindow, target: &ScreenshotTarget, app: &AppHandle) {
    let Some(path) = &target.path else { return };
    if target.taken.swap(true, Ordering::SeqCst) {
        return;
    }
    let result = window.hwnd().map_err(|e| e.to_string()).and_then(|hwnd| screenshot::capture_window(hwnd.0, path));
    match result {
        Ok(()) => app.exit(0),
        Err(e) => {
            eprintln!("could not save the screenshot to {}: {e}", path.display());
            app.exit(1);
        }
    }
}

fn screenshot_arg() -> Option<PathBuf> {
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--screenshot" {
            return args.next().map(PathBuf::from);
        }
        if let Some(value) = arg.strip_prefix("--screenshot=") {
            return Some(PathBuf::from(value));
        }
    }
    None
}

fn main() {
    let path = std::env::var_os("SPIKE_LOG")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("results").join("spike-0.1.jsonl"));
    let shot = screenshot_arg();
    tauri::Builder::default()
        .manage(MeasurementLog { path, lock: Mutex::new(()) })
        .manage(ScreenshotTarget { path: shot.clone(), taken: AtomicBool::new(false) })
        .invoke_handler(tauri::generate_handler![record, config, quit, screenshot_ready])
        .setup(move |app| {
            let windowed = std::env::var_os("SPIKE_WINDOWED").is_some() || shot.is_some();
            let background = std::env::var_os("SPIKE_BACKGROUND").is_some() || shot.is_some();
            let mut builder = WebviewWindowBuilder::new(app, "main", WebviewUrl::default())
                .title("Spike 0.1 home screen")
                .focused(!background);
            if shot.is_some() {
                builder = builder.additional_browser_args(BACKGROUND_BROWSER_ARGS).skip_taskbar(true);
                #[cfg(windows)]
                {
                    builder = builder.always_on_bottom(true);
                }
            }
            let builder =
                if windowed { builder.inner_size(1280.0, 720.0) } else { builder.fullscreen(true).decorations(false) };
            let window = builder.build()?;
            if !background {
                window.set_focus()?;
            }
            if shot.is_some() {
                let handle = app.handle().clone();
                std::thread::spawn(move || {
                    std::thread::sleep(SCREENSHOT_FALLBACK);
                    let target = tauri::Manager::state::<ScreenshotTarget>(&handle);
                    take_screenshot(&window, &target, &handle);
                });
            }
            Ok(())
        })
        .run(tauri::generate_context!())
        .unwrap_or_else(|e| {
            eprintln!("spike 0.1 could not start: {e}");
            std::process::exit(1);
        });
}
