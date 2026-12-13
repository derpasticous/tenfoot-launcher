//! The Pop Sticker home screen (the owner's design, sent 8 December 2026)
//! with the remote: Home lands on the first app, Left and Right go along the
//! one row and stop at its ends, the focused app is the large tile and the
//! hint says what OK opens, Up reaches Settings and Down comes back to the
//! app, and many apps slide to keep the focused one in view. The shell
//! contract test covers the rest (every item reachable, one ring, Lite,
//! text sizes, the mouse).
//!
//!   cargo test -p tenfoot-ui --test pop_sticker
//!
//! `pop_sticker_pictures` (ignored) draws the owner's picture with their
//! mock's app names, colours and pictures (DEMO data) for comparing with the
//! design: the default, Lite, 1.5x and 2x text, Settings focused, a running
//! app and many apps. Pictures go to shots/slint/pop-sticker/ or
//! `TENFOOT_SHOTS_DIR`.
//!
//!   cargo test -p tenfoot-ui --test pop_sticker -- --ignored

mod common;
mod random;

use std::path::{Path, PathBuf};

use launcher_core::protocol::{Action, UiMessage};
use slint::{Color, ComponentHandle, Model};
use tenfoot_ui::app::{AppRc, Options};
use tenfoot_ui::data::{Row, Tile, TileAction, TileColors, TileIcon};
use tenfoot_ui::{HomeData, PopStickerState};

const ID: &str = "pop-sticker";
const SETTINGS: &str = "pop-sticker-settings";

/// The owner's rows from the Split design: six apps in three rows.
const ROWS: &[(&str, &[&str])] =
    &[("Watch", &["YouTube", "Jellyfin", "Stremio"]), ("Listen", &["Spotify", "Bandcamp"]), ("Play", &["Steam"])];

/// More apps than fit on one line, and a name too long for a tile.
const MANY_ROWS: &[(&str, &[&str])] = &[
    ("Watch", &["YouTube", "Jellyfin", "Stremio", "The Roku Channel", "Netflix", "Plex", "Kodi", "Pluto TV", "Tubi"]),
    ("Listen", &["Spotify", "Aleksandra Wiśniewska-Kowalczyk's Films", "Bandcamp"]),
];

fn act(app: &AppRc, action: Action) {
    app.borrow_mut().action(action);
    common::settle();
    app.borrow_mut().refresh_focus(false);
}

fn focused(app: &AppRc) -> String {
    app.borrow().focused().unwrap_or_default()
}

fn state<T>(app: &AppRc, read: impl Fn(&PopStickerState) -> T) -> T {
    let a = app.borrow();
    read(&a.ui().global::<PopStickerState>())
}

fn on_pop_sticker(app: &AppRc, text: f64, lite: bool) {
    {
        let mut a = app.borrow_mut();
        a.set_display(common::display(lite, text));
        a.set_home(ID);
    }
    common::settle();
    app.borrow_mut().refresh_focus(false);
    act(app, Action::Home);
}

/// Is the focused item wholly on the screen?
fn focused_in_view(app: &AppRc) -> bool {
    let id = focused(app);
    app.borrow().items().iter().find(|i| i.id == id).is_some_and(|i| {
        let (w, h) = (common::SIZE.0 as f32, common::SIZE.1 as f32);
        i.rect.x >= 0.0 && i.rect.x + i.rect.width <= w && i.rect.y >= 0.0 && i.rect.y + i.rect.height <= h
    })
}

#[test]
fn pop_sticker_with_the_remote() {
    common::init();
    let rig = random::Rig::named(ROWS, Options::default());
    let app = &rig.app;
    for (text, lite) in [(1.0, false), (1.0, true), (1.5, false), (2.0, false)] {
        on_pop_sticker(app, text, lite);
        let what = format!("{text}x{}", if lite { " lite" } else { "" });
        assert_eq!(focused(app), "tile-0-0", "{what}: Home lands on the first app");
        assert_eq!(state(app, |s| s.get_tiles().row_count()), 6, "{what}: every app once");
        assert_eq!(state(app, |s| s.get_count_text().to_string()), "6 apps pinned", "{what}");
        assert_eq!(state(app, |s| s.get_ok_hint().to_string()), "Open YouTube", "{what}");
        // Left at the start stays; Right goes along the row.
        act(app, Action::Left);
        assert_eq!(focused(app), "tile-0-0", "{what}: Left from the first app");
        for (i, name) in ["Jellyfin", "Stremio", "Spotify", "Bandcamp", "Steam"].iter().enumerate() {
            act(app, Action::Right);
            assert_eq!(focused(app), format!("tile-0-{}", i + 1), "{what}: Right to {name}");
            assert_eq!(state(app, |s| s.get_active()), i as i32 + 1, "{what}: {name} is the large tile");
            assert_eq!(state(app, |s| s.get_ok_hint().to_string()), format!("Open {name}"), "{what}");
            assert!(focused_in_view(app), "{what}: {name} is in view");
        }
        act(app, Action::Right);
        assert_eq!(focused(app), "tile-0-5", "{what}: Right from the last app stays");
        // Up to Settings (every tile at rest), Down back to the app.
        act(app, Action::Up);
        assert_eq!(focused(app), SETTINGS, "{what}: Up from an app");
        assert_eq!(state(app, |s| s.get_active()), -1, "{what}: no large tile");
        assert_eq!(state(app, |s| s.get_ok_hint().to_string()), "Open Settings", "{what}");
        act(app, Action::Down);
        assert_eq!(focused(app), "tile-0-5", "{what}: Down from Settings");
        // Home from Settings.
        assert!(common::focus(app, SETTINGS));
        act(app, Action::Home);
        assert_eq!(focused(app), "tile-0-0", "{what}: Home");
        assert!(app.borrow().sent().iter().any(|m| matches!(m, UiMessage::Home)), "{what}: Home tells the daemon");
        // OK on Settings opens it.
        assert!(common::focus(app, SETTINGS));
        act(app, Action::Ok);
        assert_eq!(app.borrow().current_screen(), "settings", "{what}");
        act(app, Action::Home);
    }

    // Many apps: every one reachable going right, and the focused one in view.
    let rig = random::Rig::named(MANY_ROWS, Options::default());
    let app = &rig.app;
    for text in [1.0, 2.0] {
        on_pop_sticker(app, text, false);
        let count = state(app, |s| s.get_tiles().row_count());
        assert_eq!(count, 12, "{text}x");
        for i in 1..count {
            act(app, Action::Right);
            assert_eq!(focused(app), format!("tile-0-{i}"), "{text}x");
            assert!(focused_in_view(app), "{text}x: tile-0-{i} is in view");
        }
        act(app, Action::Home);
        assert!(focused_in_view(app), "{text}x: back at the start, in view");
    }
}

// ----- Pictures -----

fn out_dir() -> PathBuf {
    let dir = std::env::var_os("TENFOOT_SHOTS_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../shots/slint/pop-sticker"));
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

/// One of the mock's apps: (row, name, colour, the design's 24-unit glyph).
type OwnerApp = (&'static str, &'static str, (u8, u8, u8), &'static str);

const OWNER_APPS: [OwnerApp; 6] = [
    ("Music", "Tunes", (0xf7, 0x8f, 0xb3), "M12 3v10.55A4 4 0 1 0 14 17V7h4V3h-6Z"),
    (
        "Games",
        "Arcade",
        (0x9c, 0xe8, 0x7a),
        "M6 7h12a4 4 0 0 1 3.92 4.78l-.7 3.5A3 3 0 0 1 18.28 18c-1.18 0-2.25-.68-2.74-1.75L14.5 14h-5l-1.04 2.25A3.01 3.01 0 0 1 5.72 18a3 3 0 0 1-2.94-2.72l-.7-3.5A4 4 0 0 1 6 7Zm2 2.5v2H6v1.5h2v2h1.5v-2h2v-1.5h-2v-2H8Zm8.5 1.5a1 1 0 1 0 0 2 1 1 0 0 0 0-2Zm2 2a1 1 0 1 0 0 2 1 1 0 0 0 0-2Z",
    ),
    (
        "Films & series",
        "Reel",
        (0xee, 0x52, 0x36),
        "M4 4a2 2 0 0 0-2 2v12a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2V6a2 2 0 0 0-2-2H4Zm2 2h2v2H6V6Zm10 0h2v2h-2V6Zm-6 0h4v5h-4V6ZM6 10h2v2H6v-2Zm10 0h2v2h-2v-2Zm-6 3h4v5h-4v-5Zm-4 1h2v2H6v-2Zm10 0h2v2h-2v-2Z",
    ),
    (
        "Home",
        "Kitchen",
        (0xb3, 0x9d, 0xf3),
        "M8 2v9a3 3 0 0 1-2 2.83V22H4v-8.17A3 3 0 0 1 2 11V2h2v6h1.5V2h2v6H9V2h1v9a3 3 0 0 1-2 2.83V22H6v-8.17Zm9 0c2.2 0 4 2.24 4 5v6h-3v9h-2V2h1Z",
    ),
    (
        "Home",
        "Photos",
        (0xff, 0xb0, 0x45),
        "M4 5a2 2 0 0 0-2 2v10a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2V7a2 2 0 0 0-2-2H4Zm4.5 3.5a1.5 1.5 0 1 1 0 3 1.5 1.5 0 0 1 0-3ZM5 16l4-5 3 3.5L15.5 11l3.5 5H5Z",
    ),
    (
        "Home",
        "Kids",
        (0xff, 0xfd, 0xf5),
        "M12 3a2.5 2.5 0 1 0 0 5 2.5 2.5 0 0 0 0-5Zm-5 6 5 2 5-2 1 2-4 2v7h-2v-4h-2v4H8v-7l-4-2 3-2Z",
    ),
];

/// The mock's rows, each app with its colour and its glyph as a picture.
fn owner_rows(dir: &Path, many: usize) -> Vec<Row> {
    std::fs::create_dir_all(dir).expect("the pictures folder");
    let mut rows: Vec<Row> = Vec::new();
    for n in 0..many {
        for (i, (row, name, (r, g, b), glyph)) in OWNER_APPS.iter().enumerate() {
            let id = format!("{}-{n}", name.to_lowercase());
            // A cached icon is a PNG (the daemon's icon cache): the glyph drawn
            // the way the cache draws an SVG.
            let picture = dir.join(format!("{id}.png"));
            let svg = format!(
                r##"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24"><path fill="#1a1625" d="{glyph}"/></svg>"##
            );
            let drawn = launcher_core::icons::picture::render_svg(svg.as_bytes(), 256).expect("the glyph");
            let file = std::fs::File::create(&picture).expect("a picture");
            let mut enc = png::Encoder::new(std::io::BufWriter::new(file), drawn.width(), drawn.height());
            enc.set_color(png::ColorType::Rgba);
            enc.set_depth(png::BitDepth::Eight);
            enc.write_header().and_then(|mut w| w.write_image_data(drawn.as_raw())).expect("the picture is written");
            let tile = Tile {
                id,
                name: if n == 0 { (*name).to_string() } else { format!("{name} {}", n + 1) },
                icon: TileIcon::Picture(picture),
                colors: TileColors::Own { face: Color::from_rgb_u8(*r, *g, *b) },
                action: TileAction::App,
                running: n == 0 && i == 2,
            };
            match rows.iter_mut().find(|x| x.title == *row) {
                Some(x) => x.tiles.push(tile),
                None => {
                    rows.push(Row { id: row.to_lowercase(), title: (*row).into(), tiles: vec![tile], most_used: false })
                }
            }
        }
    }
    rows
}

/// The time and the weather of the owner's picture (offline mode has its own sample).
fn owners_top_line(app: &AppRc) {
    let a = app.borrow();
    let home = a.ui().global::<HomeData>();
    home.set_has_weather(true);
    home.set_temperature("12°".into());
    home.set_time("7:42".into());
    home.set_period("PM".into());
    home.set_date("Thursday, December 11".into());
    a.ui().global::<PopStickerState>().set_weather_words("Rain".into());
}

#[test]
#[ignore = "writes pictures; run with --ignored"]
fn pop_sticker_pictures() {
    common::init();
    let out = out_dir();
    let dir = std::env::temp_dir().join(format!("tenfoot-pop-sticker-{}", std::process::id()));
    let app = common::app();
    app.borrow_mut().set_rows_for_test(owner_rows(&dir, 1));
    for (name, text, lite) in [("1x", 1.0, false), ("lite-1x", 1.0, true), ("1.5x", 1.5, false), ("2x", 2.0, false)] {
        on_pop_sticker(&app, text, lite);
        owners_top_line(&app);
        common::settle();
        // The owner's picture: Reel focused (and still open: the corner sticker).
        assert!(common::focus(&app, "tile-0-2"));
        save(&app, &out, &format!("pop-sticker-DEMO-{name}"));
        assert!(common::focus(&app, SETTINGS));
        save(&app, &out, &format!("pop-sticker-DEMO-settings-{name}"));
    }
    // Every focus style on the focused tile.
    for (style_name, style) in common::FOCUS_STYLES {
        on_pop_sticker(&app, 1.0, false);
        owners_top_line(&app);
        common::set_focus_style(&app, style);
        assert!(common::focus(&app, "tile-0-1"));
        save(&app, &out, &format!("pop-sticker-DEMO-focus-{style_name}"));
    }
    common::set_focus_style(&app, tenfoot_ui::FocusStyle::Accent);

    // Many apps: the row slides.
    app.borrow_mut().set_rows_for_test(owner_rows(&dir, 3));
    on_pop_sticker(&app, 1.0, false);
    owners_top_line(&app);
    assert!(common::focus(&app, "tile-0-9"));
    let tiles = app.borrow().ui().global::<PopStickerState>().get_tiles().row_count();
    assert_eq!(tiles, 18);
    save(&app, &out, "pop-sticker-DEMO-many-1x");
    let _ = std::fs::remove_dir_all(&dir);
}
