//! The Lavender home screen (the owner's design, 8 December 2026) with the
//! remote: Down from the last row reaches "Add an app" and "Settings", Up
//! goes back, Home lands on the first app, and a row longer than the screen
//! keeps the focused app in view with the next one peeking. The shell
//! contract test covers the rest (every item reachable, one ring, Lite,
//! text sizes, the mouse).
//!
//!   cargo test -p tenfoot-ui --test lavender
//!
//! `lavender_pictures` (ignored) draws the owner's two states with their own
//! app names for comparing with the design: the default, Lite, 1.5x text, a
//! long row, a long name, and the now-playing banner with DEMO data (there
//! is no now-playing source yet). Pictures go to shots/slint/lavender/ or
//! `TENFOOT_SHOTS_DIR`.
//!
//!   cargo test -p tenfoot-ui --test lavender -- --ignored

mod common;
mod random;

use std::path::{Path, PathBuf};

use launcher_core::protocol::{Action, UiMessage};
use slint::ComponentHandle;
use tenfoot_ui::app::{AppRc, Options};
use tenfoot_ui::{HomeData, LavenderState};

/// The owner's rows.
const OWNER_ROWS: &[(&str, &[&str])] = &[
    ("Watch", &["YouTube", "Jellyfin", "Stremio", "The Roku Channel"]),
    ("Listen", &["Spotify", "Bandcamp"]),
    ("Play", &["Steam"]),
];

/// A row longer than the screen, and a name too long for one line.
const LONG_ROWS: &[(&str, &[&str])] = &[
    (
        "Watch",
        &[
            "YouTube",
            "Jellyfin",
            "Stremio",
            "The Roku Channel",
            "Netflix",
            "Plex",
            "Kodi",
            "Pluto TV",
            "Tubi",
            "Crunchyroll",
            "Disney+",
            "Prime Video",
        ],
    ),
    ("Listen", &["Spotify", "Aleksandra Wiśniewska-Kowalczyk's Films", "Bandcamp"]),
    ("Play", &["Steam"]),
];

fn act(app: &AppRc, action: Action) {
    app.borrow_mut().action(action);
    common::settle();
    app.borrow_mut().refresh_focus(false);
}

fn focused(app: &AppRc) -> String {
    app.borrow().focused().unwrap_or_default()
}

fn on_lavender(rig: &random::Rig, text: f64, lite: bool) {
    {
        let mut a = rig.app.borrow_mut();
        a.set_display(common::display(lite, text));
        a.set_home("lavender");
    }
    common::settle();
    rig.app.borrow_mut().refresh_focus(false);
    act(&rig.app, Action::Home);
}

/// The TV safe area at the sides (96 px at 1920 px).
const SAFE_X: f32 = 96.0;

/// Is the focused item wholly in its row's window: its words inside the
/// safe area (the fill may reach a little past them, never off the screen)?
fn focused_in_view(app: &AppRc) -> bool {
    let id = focused(app);
    app.borrow().items().iter().find(|i| i.id == id).is_some_and(|i| {
        let w = common::SIZE.0 as f32;
        i.rect.x >= SAFE_X && i.rect.x + i.rect.width <= w - SAFE_X + 1.0
    })
}

#[test]
fn lavender_with_the_remote() {
    common::init();
    let rig = random::Rig::named(OWNER_ROWS, Options::default());
    let app = &rig.app;
    for (text, lite) in [(1.0, false), (1.0, true), (1.5, false), (2.0, false)] {
        on_lavender(&rig, text, lite);
        let what = format!("{text}x{}", if lite { " lite" } else { "" });
        assert_eq!(focused(app), "tile-0-0", "{what}: Home lands on the first app");
        let state = || app.borrow().ui().global::<LavenderState>().get_focus_name().to_string();
        assert_eq!(state(), "YouTube", "{what}: the big name");
        act(app, Action::Right);
        act(app, Action::Right);
        assert_eq!(focused(app), "tile-0-2");
        assert_eq!(state(), "Stremio", "{what}");
        // Down from the long name at the end of the row: the next row, not past it.
        assert!(common::focus(app, "tile-0-3"));
        act(app, Action::Down);
        assert_eq!(focused(app), "tile-1-1", "{what}: Down from The Roku Channel");
        act(app, Action::Up);
        assert!(focused(app).starts_with("tile-0-"), "{what}: Up from Bandcamp: {}", focused(app));
        assert!(common::focus(app, "tile-0-2"));
        // Down through the rows to the bottom line.
        act(app, Action::Down);
        assert!(focused(app).starts_with("tile-1-"), "{what}: {}", focused(app));
        act(app, Action::Down);
        assert_eq!(focused(app), "tile-2-0", "{what}");
        act(app, Action::Down);
        let footer = focused(app);
        assert!(
            footer == "lavender-add-app" || footer == "lavender-settings",
            "{what}: Down from the last row: {footer}"
        );
        act(app, Action::Right);
        assert_eq!(focused(app), "lavender-settings", "{what}");
        assert_eq!(state(), "Settings", "{what}");
        act(app, Action::Left);
        assert_eq!(focused(app), "lavender-add-app", "{what}");
        assert_eq!(state(), "Add an app", "{what}");
        act(app, Action::Up);
        assert_eq!(focused(app), "tile-2-0", "{what}: Up goes back to the last row");
        // Home from the bottom line.
        act(app, Action::Down);
        act(app, Action::Home);
        assert_eq!(focused(app), "tile-0-0", "{what}: Home");
        assert!(app.borrow().sent().iter().any(|m| matches!(m, UiMessage::Home)), "{what}: Home tells the daemon");
        // OK on Settings opens it.
        assert!(common::focus(app, "lavender-settings"));
        act(app, Action::Ok);
        assert_eq!(app.borrow().current_screen(), "settings", "{what}");
        act(app, Action::Home);
    }

    // A long row: every app reachable with Right, the focused one in view.
    let rig = random::Rig::named(LONG_ROWS, Options::default());
    let app = &rig.app;
    for text in [1.0, 2.0] {
        on_lavender(&rig, text, false);
        for c in 1..LONG_ROWS[0].1.len() {
            act(app, Action::Right);
            assert_eq!(focused(app), format!("tile-0-{c}"), "{text}x: Right along the long row");
            assert!(focused_in_view(app), "{text}x: tile-0-{c} is in view");
        }
        for c in (0..LONG_ROWS[0].1.len() - 1).rev() {
            act(app, Action::Left);
            assert_eq!(focused(app), format!("tile-0-{c}"), "{text}x: Left back");
            assert!(focused_in_view(app), "{text}x: tile-0-{c} is in view");
        }
    }
}

fn out_dir() -> PathBuf {
    let dir = std::env::var_os("TENFOOT_SHOTS_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../shots/slint/lavender"));
    std::fs::create_dir_all(&dir).expect("the pictures folder");
    dir
}

fn save(app: &AppRc, out: &Path, name: &str) {
    let buf = app.borrow().ui().window().take_snapshot().expect("a snapshot");
    let file = std::fs::File::create(out.join(format!("{name}.png"))).expect("the picture file");
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), buf.width(), buf.height());
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header().and_then(|mut w| w.write_image_data(buf.as_bytes())).expect("the picture is written");
}

/// "Show the Tenfoot name" (Themes, Lavender's own setting): off by default,
/// on shows the wordmark, off hides it again; the choice is saved per shell.
#[test]
fn the_tenfoot_name_is_a_setting() {
    common::init();
    let app = common::app();
    common::show(&app, "themes", "", common::display(false, 1.0));
    let choose = |id: &str| {
        assert!(common::focus(&app, id), "{id} can take the focus");
        app.borrow_mut().action(Action::Ok);
        common::settle();
    };
    let shown = || app.borrow().ui().global::<LavenderState>().get_show_name();
    choose("themes-shell-lavender");
    assert_eq!(app.borrow().home_screen(), "lavender");
    assert!(!shown(), "the name is hidden by default");
    choose("themes-opt-name-on");
    assert!(shown(), "on shows the name");
    let saved = app.borrow().sent().iter().any(|m| {
        matches!(m, UiMessage::ShellSettings { shell, options }
            if shell == "lavender" && options.get("name").map(String::as_str) == Some("on"))
    });
    assert!(saved, "the choice goes to the daemon to be saved");
    choose("themes-opt-name-off");
    assert!(!shown(), "off hides it again");
}

/// The weather of the owner's picture (the rigs have no weather cache).
fn owners_weather(app: &AppRc) {
    let a = app.borrow();
    let home = a.ui().global::<HomeData>();
    home.set_has_weather(true);
    home.set_temperature("34°F".into());
    home.set_summary("Clear".into());
    home.set_condition("clear".into());
}

#[test]
#[ignore = "writes pictures; run with --ignored"]
fn lavender_pictures() {
    common::init();
    let out = out_dir();
    let rig = random::Rig::named(OWNER_ROWS, Options::default());
    let app = &rig.app;
    for (name, text, lite) in [("1x", 1.0, false), ("lite-1x", 1.0, true), ("1.5x", 1.5, false), ("2x", 2.0, false)] {
        on_lavender(&rig, text, lite);
        owners_weather(app);
        // The owner's first picture: Stremio focused.
        assert!(common::focus(app, "tile-0-2"));
        save(app, &out, &format!("lavender-default-{name}"));
        assert!(common::focus(app, "lavender-settings"));
        save(app, &out, &format!("lavender-settings-{name}"));
    }

    // "Show the Tenfoot name" on (off in every other picture, the default).
    on_lavender(&rig, 1.0, false);
    owners_weather(app);
    app.borrow().ui().global::<LavenderState>().set_show_name(true);
    assert!(common::focus(app, "tile-0-2"));
    save(app, &out, "lavender-name-shown-1x");
    app.borrow().ui().global::<LavenderState>().set_show_name(false);

    // The owner's second picture: the now-playing banner, with DEMO data
    // (nothing in the product sets it until Windows media sessions exist).
    on_lavender(&rig, 1.0, false);
    owners_weather(app);
    {
        let a = app.borrow();
        let s = a.ui().global::<LavenderState>();
        s.set_playing_source("Now playing on Spotify".into());
        s.set_playing_title("Stillwater Tides".into());
        s.set_playing_artist("Klara Lind".into());
        s.set_playing_art(s.get_backdrop());
        s.set_playing_shown(true);
        // Paused at 48 %: the line stays still for the pictures.
        let g = a.ui().global::<tenfoot_ui::NowPlaying>();
        g.set_playing(false);
        g.set_duration_ms(215_000);
        g.set_position_ms(103_200);
        g.set_since_ms(0);
    }
    common::settle();
    app.borrow_mut().refresh_focus(false);
    assert!(common::focus(app, "tile-1-0"));
    save(app, &out, "lavender-DEMO-banner-1x");
    act(app, Action::Up);
    save(app, &out, "lavender-DEMO-banner-player-1x");
    for (name, text, lite) in [("lite-1x", 1.0, true), ("1.5x", 1.5, false)] {
        app.borrow_mut().set_display(common::display(lite, text));
        common::settle();
        assert!(common::focus(app, "tile-1-0"));
        save(app, &out, &format!("lavender-DEMO-banner-{name}"));
    }
    app.borrow().ui().global::<LavenderState>().set_playing_shown(false);

    // A long row and a long name.
    let rig = random::Rig::named(LONG_ROWS, Options::default());
    let app = &rig.app;
    for (name, text) in [("1x", 1.0), ("1.5x", 1.5)] {
        on_lavender(&rig, text, false);
        owners_weather(app);
        for _ in 0..7 {
            act(app, Action::Right);
        }
        save(app, &out, &format!("lavender-long-row-{name}"));
        assert!(common::focus(app, "tile-1-1"));
        save(app, &out, &format!("lavender-long-name-{name}"));
    }
}
