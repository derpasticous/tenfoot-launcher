//! Tenfoot: the launcher's own window (plan §3.2), in Rust and Slint.
//!
//! It never starts, closes or moves another program (CLAUDE.md rule 1):
//! choosing a tile only sends `launch` to launcherd over
//! `\\.\pipe\tv-launcher-ui`. It reads the config folder to draw the home
//! screen but writes nothing there except the weather cache.
//!
//! tenfoot [--setup] [--safe-theme] [--sample] [--shell living-room|big-clear]
//!         [--skin <skin.json | theme code file>] [--text 1.5] [--lite] [--reduce-motion]
//!         [--size 1920x1080] [--focus-style a|b|c|bold]
//!
//!   --setup        open the setup wizard (launcherd --setup passes it on)
//!   --safe-theme   the default shell with its own look, always on the
//!                  software renderer, even in a femtovg build (launcherd adds
//!                  it after three failed starts in a row)
//!   --sample       offline mode: the sample data, no daemon (screens, demos)
//!   --focus-style  the focus mark (prototypes for the owner): a soft ring,
//!                  b lift, c accent ring, bold the thick yellow (default)
//!
//! Environment:
//!   TV_LAUNCHER_WINDOWED  a 1280x720 window instead of full screen (laptop checks)
//!   TV_LAUNCHER_CONFIG    the config folder (as for launcherd)
//!   TENFOOT_ASSETS        the folder that holds themes/default/wallpapers
//!   SLINT_BACKEND         winit-software (default build) or winit-femtovg

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::cell::RefCell;
use std::collections::VecDeque;
use std::path::PathBuf;
use std::rc::Rc;

use slint::ComponentHandle;
use tenfoot_ui::app::{App, Options};
use tenfoot_ui::link::{DaemonLink, Inbox, offline::OfflineLink, pipe::PipeLink};
use tenfoot_ui::skin::Display;
use tenfoot_ui::{AppWindow, app, platform, skin};

/// The daemon's flags (crates/launcherd/src/supervisor.rs).
const SETUP_FLAG: &str = "--setup";
const SAFE_THEME_FLAG: &str = "--safe-theme";
const WINDOWED_SIZE: (u32, u32) = (1280, 720);

struct Args {
    options: Options,
    size: Option<(u32, u32)>,
}

fn args() -> Result<Args, String> {
    let mut o = Options { manage_window: true, ..Options::default() };
    let mut size = None;
    let mut display = Display::default();
    let mut it = std::env::args().skip(1);
    while let Some(arg) = it.next() {
        let mut value = || it.next().ok_or_else(|| format!("{arg} needs a value"));
        match arg.as_str() {
            SETUP_FLAG => o.setup = true,
            SAFE_THEME_FLAG => o.safe_theme = true,
            "--sample" => o.offline = true,
            "--shell" => o.shell = Some(value()?),
            "--skin" => o.skin = Some(PathBuf::from(value()?)),
            "--text" => display.text_scale = value()?.parse().map_err(|_| "--text takes a number such as 1.5")?,
            "--lite" => display.lite = true,
            "--reduce-motion" => display.reduce_motion = true,
            "--focus-style" => {
                o.focus_style = skin::parse_focus_style(&value()?).ok_or("--focus-style takes a, b, c or bold")?;
            }
            "--size" => {
                let v = value()?;
                let (w, h) = v.split_once('x').ok_or("--size takes WIDTHxHEIGHT")?;
                size = Some((w.parse().map_err(|_| "bad width")?, h.parse().map_err(|_| "bad height")?));
            }
            other => return Err(format!("unknown argument {other}")),
        }
    }
    o.display = display;
    Ok(Args { options: o, size })
}

/// Every program checks what it needs at start and says how to fix it.
fn startup_checks(options: &Options) {
    if skin::find_assets().is_none() {
        println!(
            "MISSING: the wallpapers folder (themes\\default\\wallpapers)  How to fix: install Tenfoot again, or set TENFOOT_ASSETS to the folder that holds themes"
        );
    }
    if !options.offline && launcher_core::config::ConfigPaths::from_env().is_none() {
        println!(
            "MISSING: the config folder (APPDATA is not set)  How to fix: sign in to a normal Windows account, or set TV_LAUNCHER_CONFIG"
        );
    }
}

/// A crash (panic) is written to `<config>/logs/tenfoot.log` before the
/// program ends: the window has no console, so it would leave no trace.
fn log_panics() {
    let Some(dir) = launcher_core::config::ConfigPaths::from_env().map(|p| p.logs_dir()) else { return };
    let default = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        use std::io::Write;
        let _ = std::fs::create_dir_all(&dir);
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(dir.join("tenfoot.log")) {
            let now =
                std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
            let _ = writeln!(f, "tenfoot {} crashed (Unix time {now}): {info}", env!("CARGO_PKG_VERSION"));
        }
        default(info);
    }));
}

fn main() {
    platform::attach_parent_console();
    log_panics();
    let Args { options, size } = match args() {
        Ok(a) => a,
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(2);
        }
    };
    startup_checks(&options);
    if let Err(e) = run(options, size) {
        println!(
            "MISSING: a window for the home screen ({e})  How to fix: check the graphics driver, or try SLINT_BACKEND=winit-software"
        );
        std::process::exit(1);
    }
}

fn run(options: Options, size: Option<(u32, u32)>) -> Result<(), slint::PlatformError> {
    if options.safe_theme {
        // Draws without the GPU whatever the build or SLINT_BACKEND says.
        slint::BackendSelector::new().backend_name("winit".into()).renderer_name("software".into()).select()?;
    }
    let ui = AppWindow::new()?;
    let windowed = std::env::var_os("TV_LAUNCHER_WINDOWED").is_some();
    match size {
        Some((w, h)) => ui.window().set_size(slint::PhysicalSize::new(w, h)),
        None if windowed => ui.window().set_size(slint::PhysicalSize::new(WINDOWED_SIZE.0, WINDOWED_SIZE.1)),
        None => ui.window().set_fullscreen(true),
    }
    ui.window().on_close_requested(|| {
        let _ = slint::quit_event_loop();
        slint::CloseRequestResponse::HideWindow
    });
    let inbox: Inbox = Rc::new(RefCell::new(VecDeque::new()));
    let link: Box<dyn DaemonLink> = if options.offline {
        let d = options.display;
        Box::new(OfflineLink::new(inbox.clone(), d.text_scale, d.reduce_motion, d.lite))
    } else {
        match PipeLink::start(app::deliver, app::link_changed) {
            Ok(link) => Box::new(link),
            Err(e) => {
                println!("MISSING: the daemon connection ({e})  How to fix: restart Tenfoot");
                Box::new(OfflineLink::new(inbox.clone(), 1.0, false, false))
            }
        }
    };
    let app = App::new(ui.clone_strong(), options, link, inbox);
    ui.show()?;
    app.borrow_mut().start();
    slint::run_event_loop_until_quit()
}
