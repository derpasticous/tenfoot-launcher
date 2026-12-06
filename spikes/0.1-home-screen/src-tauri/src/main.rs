//! Spike 0.1: the home screen in the system webview (plan §8.1).
//!
//! The Rust side only opens the window and appends measurement lines sent by the
//! page to a JSON-lines file. CPU and memory are measured from outside by the
//! run script, because the webview runs in separate processes.
//!
//! Environment:
//!   SPIKE_LOG       path of the measurement file (default results/spike-0.1.jsonl)
//!   SPIKE_WINDOWED  set to open a 1280x720 window instead of full screen
//!   SPIKE_AUTOTOUR  set to start the automatic tour of every tile at once
//!   SPIKE_LITE      set to start in Lite mode
//!   SPIKE_ROWS      set to start in the "rows" layout (wallpaper, one row, more below)
//!   SPIKE_BACKGROUND set to open without taking keyboard focus (laptop checks)
#![windows_subsystem = "windows"]

use serde::Serialize;
use std::io::Write;
use std::path::PathBuf;
use std::sync::Mutex;
use tauri::{State, WebviewUrl, WebviewWindowBuilder};

struct MeasurementLog {
    path: PathBuf,
    lock: Mutex<()>,
}

#[derive(Serialize)]
struct SpikeConfig {
    autotour: bool,
    lite: bool,
    rows: bool,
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
fn config() -> SpikeConfig {
    SpikeConfig {
        autotour: std::env::var_os("SPIKE_AUTOTOUR").is_some(),
        lite: std::env::var_os("SPIKE_LITE").is_some(),
        rows: std::env::var_os("SPIKE_ROWS").is_some(),
    }
}

#[tauri::command]
fn quit(app: tauri::AppHandle) {
    app.exit(0);
}

fn main() {
    let path = std::env::var_os("SPIKE_LOG")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("results").join("spike-0.1.jsonl"));
    tauri::Builder::default()
        .manage(MeasurementLog { path, lock: Mutex::new(()) })
        .invoke_handler(tauri::generate_handler![record, config, quit])
        .setup(|app| {
            let windowed = std::env::var_os("SPIKE_WINDOWED").is_some();
            let background = std::env::var_os("SPIKE_BACKGROUND").is_some();
            let builder = WebviewWindowBuilder::new(app, "main", WebviewUrl::default())
                .title("Spike 0.1 home screen")
                .focused(!background);
            let builder =
                if windowed { builder.inner_size(1280.0, 720.0) } else { builder.fullscreen(true).decorations(false) };
            let window = builder.build()?;
            if !background {
                window.set_focus()?;
            }
            Ok(())
        })
        .run(tauri::generate_context!())
        .unwrap_or_else(|e| {
            eprintln!("spike 0.1 could not start: {e}");
            std::process::exit(1);
        });
}
