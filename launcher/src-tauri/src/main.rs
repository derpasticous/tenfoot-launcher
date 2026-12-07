//! Tenfoot: the launcher's own window (plan §3.2).
//!
//! A borderless full-screen window that shows the built UI (embedded, no
//! development server). It never starts, closes or moves another program
//! (CLAUDE.md rule 1): choosing a tile only sends `launch` to `launcherd`
//! over `\\.\pipe\tv-launcher-ui` (bridge.rs). It reads the config folder to
//! draw the home screen (home.rs) but writes nothing there except the weather
//! cache; settings changes go to the daemon as messages.
//!
//! Environment:
//!   TV_LAUNCHER_WINDOWED  open a 1280x720 window instead of full screen (laptop checks)
//!   TV_LAUNCHER_CONFIG    config folder (as for launcherd)
#![windows_subsystem = "windows"]

mod bridge;
mod home;
#[cfg(windows)]
mod memory;

use tauri::{Manager, WebviewUrl, WebviewWindowBuilder};

fn main() {
    tauri::Builder::default()
        .manage(bridge::Bridge::new())
        .register_uri_scheme_protocol("tvl", |ctx, request| home::serve_file(ctx.app_handle(), request))
        .invoke_handler(tauri::generate_handler![
            bridge::daemon_send,
            bridge::daemon_connected,
            home::load_home,
            home::load_apps,
            home::refresh_weather,
            home::check_admin_code,
        ])
        .setup(|app| {
            let windowed = std::env::var_os("TV_LAUNCHER_WINDOWED").is_some();
            let builder = WebviewWindowBuilder::new(app, bridge::WINDOW, WebviewUrl::default()).title("Tenfoot");
            let builder =
                if windowed { builder.inner_size(1280.0, 720.0) } else { builder.fullscreen(true).decorations(false) };
            let window = builder.build()?;
            window.set_focus()?;
            bridge::start(app.handle().clone(), app.state::<bridge::Bridge>().inner().clone());
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("the launcher window could not start");
}
