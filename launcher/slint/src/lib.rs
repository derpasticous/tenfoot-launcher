//! Tenfoot's window in Rust and Slint (the Slint rebuild). `main.rs` starts
//! it; the contract test and the screenshots (tests/) drive it headless.
//!
//! - `core`: focus, input and the look at the screen (lead-only);
//! - `app`: routes keys, clicks and daemon messages (lead-only);
//! - `screens`: the registry and one folder per screen;
//! - `link`: the daemon pipe, or offline mode;
//! - `skin`, `style`, `icons`, `data`, `fonts`: the look and what the home screens draw;
//! - `platform`: the few Windows calls (the only unsafe code).

slint::include_modules!();

pub mod app;
pub mod core;
pub mod data;
pub mod fonts;
pub mod icons;
pub mod link;
pub mod look;
#[cfg(feature = "shell-packs")]
pub mod packs;
pub mod platform;
pub mod screens;
pub mod skin;
pub mod sounds;
pub mod style;

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;

/// Builds a window in offline mode (sample data, no daemon) and shows its
/// first screen: what `--sample`, the contract test and the screenshots use.
pub fn offline_app(options: app::Options, size: (u32, u32)) -> Result<app::AppRc, slint::PlatformError> {
    offline_app_with(options, size, link::offline::Replies::default())
}

/// As `offline_app`, with daemon answers a test scripts.
pub fn offline_app_with(
    options: app::Options,
    size: (u32, u32),
    replies: link::offline::Replies,
) -> Result<app::AppRc, slint::PlatformError> {
    use slint::ComponentHandle;
    let ui = AppWindow::new()?;
    ui.window().set_size(slint::PhysicalSize::new(size.0, size.1));
    ui.show()?;
    let inbox: link::Inbox = Rc::new(RefCell::new(VecDeque::new()));
    let d = options.display;
    let link =
        Box::new(link::offline::OfflineLink::scripted(inbox.clone(), d.text_scale, d.reduce_motion, d.lite, replies));
    let app = app::App::new(ui, app::Options { offline: true, ..options }, link, inbox);
    app.borrow_mut().start();
    Ok(app)
}
