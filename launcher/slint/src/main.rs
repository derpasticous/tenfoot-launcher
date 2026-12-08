//! Tenfoot: the launcher's own window (plan §3.2), in Rust and Slint.
//!
//! It never starts, closes or moves another program (CLAUDE.md rule 1):
//! choosing a tile only sends `launch` to launcherd over
//! `\\.\pipe\tv-launcher-ui`. It reads the config folder to draw the home
//! screen but writes nothing there except the weather cache (and, with shell
//! packs, the list of packs that stopped working).
//!
//! tenfoot [--setup] [--safe-theme] [--sample] [--shell living-room|big-clear|reactor|meadow|marquee]
//!         [--skin <skin.json | theme code file>] [--text 1.5] [--lite] [--reduce-motion]
//!         [--size 1920x1080] [--focus-style a|b|c|bold]
//!         [--shell-pack <folder>] [--pack-set <id>=<value>] [--check-pack <folder>]   (feature shell-packs)
//!
//!   --setup        open the setup wizard (launcherd --setup passes it on)
//!   --safe-theme   the default shell with its own look, always on the
//!                  software renderer, even in a femtovg build (launcherd adds
//!                  it after three failed starts in a row)
//!   --sample       offline mode: the sample data, no daemon (screens, demos)
//!   --shell-pack   a shell pack folder as the home screen (spike 0.14); a pack
//!                  that does not load is reported and the built-in shell used
//!   --pack-set     a pack setting or widget slot, e.g. tile-width=14 (repeatable)
//!   --check-pack   run the pack self-check headless, print it, exit 0 or 1
//!   --focus-style  the focus mark: c the accent ring (default), bold the thick
//!                  yellow outline, a a soft ring, b a lift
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
    packs: PackArgs,
}

/// Spike 0.14's flags (they do nothing without the `shell-packs` feature).
#[derive(Default)]
struct PackArgs {
    shell_pack: Option<PathBuf>,
    check_pack: Option<PathBuf>,
    settings: Vec<(String, String)>,
}

fn args() -> Result<Args, String> {
    let mut o = Options { manage_window: true, ..Options::default() };
    let mut size = None;
    let mut display = Display::default();
    let mut packs = PackArgs::default();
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
            "--shell-pack" => packs.shell_pack = Some(PathBuf::from(value()?)),
            "--check-pack" => packs.check_pack = Some(PathBuf::from(value()?)),
            "--pack-set" => {
                let v = value()?;
                let (k, val) = v.split_once('=').ok_or("--pack-set takes id=value")?;
                packs.settings.push((k.to_string(), val.to_string()));
            }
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
    Ok(Args { options: o, size, packs })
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
    let Args { mut options, size, packs } = match args() {
        Ok(a) => a,
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(2);
        }
    };
    startup_checks(&options);
    use_shell_pack(&mut options, packs);
    if let Err(e) = run(options, size) {
        println!(
            "MISSING: a window for the home screen ({e})  How to fix: check the graphics driver, or try SLINT_BACKEND=winit-software"
        );
        std::process::exit(1);
    }
}

/// Spike 0.14: `--check-pack` checks a pack and exits; `--shell-pack` loads one
/// as the home screen, or says why not and keeps the built-in shell.
#[cfg(feature = "shell-packs")]
fn use_shell_pack(options: &mut Options, packs: PackArgs) {
    use tenfoot_ui::packs;
    if let Some(folder) = packs.check_pack {
        std::process::exit(if packs::check::run_headless(&folder) { 0 } else { 1 });
    }
    let Some(folder) = packs.shell_pack else { return };
    let choices: packs::manifest::Choices = packs
        .settings
        .into_iter()
        .map(|(k, v)| {
            let value = serde_json::from_str(&v).unwrap_or(serde_json::Value::String(v));
            (k, value)
        })
        .collect();
    // A pack that stopped working is remembered in the config folder
    // (packs::failures) and skipped until it changes.
    if packs::runtime::start(&folder, &choices, packs::failures::store()) {
        options.shell = Some(packs::SCREEN.into());
    }
}

/// The notice for a pack that was skipped or did not load (spike 0.14).
#[cfg(feature = "shell-packs")]
fn start_notice(app: &app::AppRc) {
    if let Some(message) = tenfoot_ui::packs::runtime::take_start_notice() {
        app.borrow_mut().receive(launcher_core::protocol::DaemonMessage::Notice { message });
    }
}

#[cfg(not(feature = "shell-packs"))]
fn start_notice(_app: &app::AppRc) {}

#[cfg(not(feature = "shell-packs"))]
fn use_shell_pack(_options: &mut Options, packs: PackArgs) {
    if packs.shell_pack.is_some() || packs.check_pack.is_some() || !packs.settings.is_empty() {
        println!("MISSING: shell packs in this build  How to fix: build with --features shell-packs");
    }
}

fn run(options: Options, size: Option<(u32, u32)>) -> Result<(), slint::PlatformError> {
    if options.safe_theme {
        // Draws without the GPU whatever the build or SLINT_BACKEND says.
        slint::BackendSelector::new().backend_name("winit".into()).renderer_name("software".into()).select()?;
    }
    let ui = AppWindow::new()?;
    if !tenfoot_ui::fonts::prefer_monochrome_symbols() {
        println!(
            "MISSING: the Segoe UI Symbol font (emoji in names show in colour and may be hard to read)  How to fix: install Windows' optional fonts, or rename rows and apps without emoji"
        );
    }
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
    start_notice(&app);
    slint::run_event_loop_until_quit()
}
