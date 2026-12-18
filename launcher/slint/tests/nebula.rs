//! The Nebula home screen (the owner's design) with the remote: Home lands on
//! the first tile; Left from it goes to the glass menu, where Up and Down
//! choose a row and the tiles follow; Right, OK and Back go between them;
//! Settings at the menu's foot; many rows and apps slide into view; what
//! plays stands in the header; the owner's places at 1080p; words readable
//! on the picture. The shell contract test covers the rest.
//!
//!   cargo test -p tenfoot-ui --test nebula
//!
//! `nebula_pictures` (ignored) draws it. Pictures go to shots/slint/nebula/ or
//! `TENFOOT_SHOTS_DIR`; with `TENFOOT_SHOTS_CONFIG` the rows and icons are a
//! copy of that folder's.
//!
//!   cargo test -p tenfoot-ui --test nebula -- --ignored

mod common;
mod random;

use std::path::{Path, PathBuf};

use launcher_core::protocol::{self, Action, DaemonMessage, UiMessage};
use slint::{ComponentHandle, Model};
use tenfoot_ui::app::{AppRc, Options};
use tenfoot_ui::{HomeData, NebulaState, NowPlaying, Tokens};

const SHELL: &str = "nebula";
const SETTINGS: &str = "nebula-settings";

fn entry(r: usize) -> String {
    format!("nebula-row-{r}")
}

/// The design's menu as rows; the first ends in "Add an app".
const ROWS: &[(&str, &[&str])] = &[
    ("Watch", &["YouTube", "Jellyfin", "Stremio", "Netflix", "Plex"]),
    ("Listen", &["Spotify", "Bandcamp"]),
    ("Play", &["Steam"]),
    ("Browse", &["Brave", "Wikipedia", "Maps"]),
];

const MANY_ROWS: &[(&str, &[&str])] = &[
    ("Watch", &["YouTube", "Jellyfin", "Stremio", "The Roku Channel", "Netflix", "Plex", "Kodi", "Pluto TV", "Tubi"]),
    ("Listen", &["Spotify", "Aleksandra Wiśniewska-Kowalczyk's Films", "Bandcamp", "Tidal", "SoundCloud"]),
    ("A row with a very long name for one card", &["Steam"]),
    ("Four", &["One"]),
    ("Five", &["One"]),
    ("Six", &["One"]),
];

fn act(app: &AppRc, action: Action) {
    app.borrow_mut().action(action);
    common::settle();
    app.borrow_mut().refresh_focus(false);
}

fn focused(app: &AppRc) -> String {
    app.borrow().focused().unwrap_or_default()
}

fn state<T>(app: &AppRc, read: impl Fn(&NebulaState) -> T) -> T {
    let a = app.borrow();
    read(&a.ui().global::<NebulaState>())
}

fn on_nebula(app: &AppRc, text: f64, lite: bool) {
    {
        let mut a = app.borrow_mut();
        a.set_display(common::display(lite, text));
        a.set_home(SHELL);
    }
    common::settle();
    app.borrow_mut().refresh_focus(false);
    act(app, Action::Home);
}

fn rect_of(app: &AppRc, id: &str) -> (f32, f32, f32, f32) {
    let a = app.borrow();
    let r = a.items().iter().find(|i| i.id == id).map(|i| i.rect).unwrap_or_else(|| panic!("{id} is on the screen"));
    (r.x, r.y, r.width, r.height)
}

fn focused_in_view(app: &AppRc, (w, h): (u32, u32)) -> bool {
    let (x, y, iw, ih) = rect_of(app, &focused(app));
    x >= -0.5 && y >= -0.5 && x + iw <= w as f32 + 0.5 && y + ih <= h as f32 + 0.5
}

fn now_playing(app: &AppRc, title: &str, artist: &str, playing: bool) {
    app.borrow_mut().receive(DaemonMessage::UiSettings {
        on_screen_keyboard: Default::default(),
        home_widgets: Default::default(),
        code_asks: Default::default(),
        show_now_playing: true,
        ui_sounds: false,
        screen_mode: Some(launcher_core::config::ScreenMode::SharedPc),
    });
    app.borrow_mut().receive(DaemonMessage::NowPlaying {
        session: Some(protocol::NowPlaying {
            source: Some("Spotify".into()),
            title: Some(title.into()),
            artist: Some(artist.into()),
            playing,
            ..protocol::NowPlaying::default()
        }),
    });
    common::settle();
}

#[test]
fn nebula_with_the_remote() {
    common::init();
    let rig = random::Rig::named(ROWS, Options::default());
    let app = &rig.app;
    for (text, lite) in [(1.0, false), (1.0, true), (1.5, false), (2.0, false)] {
        on_nebula(app, text, lite);
        let what = format!("{text}x{}", if lite { " lite" } else { "" });
        assert_eq!(focused(app), "tile-0-0", "{what}: Home lands on the first tile");
        assert_eq!(state(app, |s| s.get_menu().row_count()), 4, "{what}: one entry per row");
        assert_eq!(state(app, |s| s.get_tiles().row_count()), 6, "{what}: five apps and Add an app");

        // Along the tiles; the last one stays, and nothing is over or under them.
        for c in 1..6 {
            act(app, Action::Right);
            assert_eq!(focused(app), format!("tile-0-{c}"), "{what}: Right");
            assert!(focused_in_view(app, common::SIZE), "{what}: tile {c} is in view");
        }
        for stay in [Action::Right, Action::Down, Action::Up] {
            act(app, stay);
            assert_eq!(focused(app), "tile-0-5", "{what}: {stay:?} stays");
        }

        // Left to the menu; the tiles follow the row.
        for _ in 0..6 {
            act(app, Action::Left);
        }
        assert_eq!(focused(app), entry(0), "{what}: Left from the first tile");
        act(app, Action::Down);
        assert_eq!(focused(app), entry(1), "{what}");
        assert_eq!(state(app, |s| s.get_tiles().row_count()), 2, "{what}: Listen's apps");
        act(app, Action::Right);
        assert_eq!(focused(app), "tile-1-0", "{what}: Right to its tiles");
        act(app, Action::Right);
        act(app, Action::Back);
        assert_eq!(focused(app), entry(1), "{what}: Back to the menu");
        act(app, Action::Ok);
        assert_eq!(focused(app), "tile-1-1", "{what}: OK goes to the tile it was on");
        act(app, Action::Back);
        act(app, Action::Down);
        act(app, Action::Down);
        act(app, Action::Down);
        assert_eq!(focused(app), SETTINGS, "{what}: Settings after the last row");
        act(app, Action::Down);
        assert_eq!(focused(app), SETTINGS, "{what}: Down stays");
        act(app, Action::Right);
        assert_eq!(focused(app), "tile-3-0", "{what}: Right from Settings to the tiles");
        act(app, Action::Left);
        act(app, Action::Down);
        act(app, Action::Up);
        assert_eq!(focused(app), entry(3), "{what}: Up from Settings");

        // Home, and Home from Settings.
        act(app, Action::Home);
        assert_eq!(focused(app), "tile-0-0", "{what}: Home");
        assert_eq!(state(app, |s| s.get_chosen()), 0, "{what}: the first row");
        assert!(app.borrow().sent().iter().any(|m| matches!(m, UiMessage::Home)), "{what}: Home tells the daemon");
        assert!(common::focus(app, &entry(2)));
        assert!(common::focus(app, SETTINGS));
        act(app, Action::Ok);
        assert_eq!(app.borrow().current_screen(), "settings", "{what}");
        act(app, Action::Home);
        assert_eq!(focused(app), "tile-0-0", "{what}: Home from Settings");
    }
}

#[test]
fn back_from_a_menu_returns_to_the_item() {
    common::init();
    let rig = random::Rig::named(ROWS, Options::default());
    let app = &rig.app;
    on_nebula(app, 1.0, false);
    for at in [entry(1), "tile-1-1".to_string()] {
        act(app, Action::Home);
        act(app, Action::Left);
        act(app, Action::Down);
        if at.starts_with("tile") {
            act(app, Action::Ok);
            act(app, Action::Right);
        }
        assert_eq!(focused(app), at);
        act(app, Action::Menu);
        assert_ne!(app.borrow().current_screen(), SHELL, "{at}: its menu is open");
        for _ in 0..4 {
            if app.borrow().current_screen() == SHELL {
                break;
            }
            act(app, Action::Back);
        }
        assert_eq!(focused(app), at, "back where it was");
    }
}

#[test]
fn the_header_says_what_plays() {
    common::init();
    let rig = random::Rig::named(ROWS, Options::default());
    let app = &rig.app;
    for text in [1.0, 2.0] {
        on_nebula(app, text, false);
        let drawn = |app: &AppRc, want: &str| {
            let a = app.borrow();
            i_slint_backend_testing::ElementHandle::find_by_accessible_label(a.ui(), want).count() > 0
        };
        now_playing(app, "Night Drive", "The Band", true);
        assert!(drawn(app, "Playing: Night Drive by The Band"), "{text}x");
        now_playing(app, "Night Drive", "", false);
        assert!(drawn(app, "Paused: Night Drive"), "{text}x");
        app.borrow_mut().receive(DaemonMessage::NowPlaying { session: None });
        common::settle();
        assert!(!drawn(app, "Paused: Night Drive"), "{text}x: gone when nothing plays");
    }
}

#[test]
fn no_apps_offers_add_an_app() {
    common::init();
    let rig = random::Rig::named(&[], Options::default());
    let app = &rig.app;
    on_nebula(app, 1.0, false);
    assert_eq!(focused(app), "tile-0-0", "Add an app is the only tile");
    assert_eq!(state(app, |s| s.get_tiles().row_count()), 1);
    act(app, Action::Ok);
    assert_eq!(app.borrow().current_screen(), "add-app");
    act(app, Action::Home);
    assert_eq!(focused(app), "tile-0-0");
}

/// Every tile and every row is reached and shown whole, at every size and
/// text size.
#[test]
fn many_rows_and_apps_stay_in_view() {
    common::init();
    for size in [(1920, 1080), (1024, 768), (640, 480), (2560, 1080), (3840, 2160)] {
        let rig = random::Rig::named(MANY_ROWS, Options::default());
        let app = &rig.app;
        app.borrow().ui().window().set_size(slint::PhysicalSize::new(size.0, size.1));
        common::settle();
        for text in [1.0, 2.0] {
            on_nebula(app, text, false);
            for c in 0..10 {
                assert_eq!(focused(app), format!("tile-0-{c}"), "{size:?} {text}x");
                assert!(focused_in_view(app, size), "{size:?} {text}x: tile {c} in view");
                let (_, _, w, _) = rect_of(app, &focused(app));
                assert!(w > 0.08 * size.0 as f32, "{size:?} {text}x: a tile keeps its width: {w}");
                act(app, Action::Right);
            }
            act(app, Action::Back);
            for r in 0..6 {
                assert_eq!(focused(app), entry(r), "{size:?} {text}x");
                assert!(focused_in_view(app, size), "{size:?} {text}x: row {r} in view");
                let (_, y, _, h) = rect_of(app, &entry(r));
                let (_, sy, _, _) = rect_of(app, SETTINGS);
                assert!(y + h <= sy + 0.5, "{size:?} {text}x: row {r} stays over Settings: {} {sy}", y + h);
                act(app, Action::Down);
            }
            assert_eq!(focused(app), SETTINGS, "{size:?} {text}x");
            assert!(focused_in_view(app, size), "{size:?} {text}x: Settings in view");
        }
    }
}

#[test]
fn the_page_is_the_owners_at_1080p() {
    common::init();
    let rig = random::Rig::named(ROWS, Options::default());
    let app = &rig.app;
    on_nebula(app, 1.0, false);
    let near = |what: &str, got: f32, want: f32, by: f32| {
        assert!((got - want).abs() <= by, "{what}: {got}, the design {want}");
    };
    // nebula.html at 1920 x 1080: the menu 300 px wide, its entries 20 px in,
    // 97 px down and 72 px apart; six tiles from 364 to 1848, 792 to 1008.
    let (x, y, w, h) = rect_of(app, &entry(0));
    near("the first entry's left edge", x, 20.0, 1.0);
    near("its top", y, 96.0, 1.5);
    near("its width", w, 259.0, 1.5);
    near("its height", h, 62.0, 1.5);
    near("the next entry", rect_of(app, &entry(1)).1 - y, 72.0, 1.5);
    let (_, sy, _, sh) = rect_of(app, SETTINGS);
    near("Settings' foot", sy + sh, 1024.0, 1.5);
    let (x, y, w, h) = rect_of(app, "tile-0-1");
    near("the second tile's left edge", x, 614.7, 1.5);
    near("its top", y, 792.0, 1.0);
    near("its width", w, 226.7, 1.0);
    near("its height", h, 216.0, 1.0);
    let (x, _, w, _) = rect_of(app, "tile-0-5");
    near("the sixth tile's right edge", x + w, 1848.0, 1.0);
    // The focused tile with its frame: 5 % larger, 358 to 596, 787 to 1013.
    let (x, y, w, h) = rect_of(app, "tile-0-0");
    // The frame is the core's ring, as wide as the focus style makes it.
    let frame = {
        let a = app.borrow();
        let t = a.ui().global::<Tokens>();
        t.get_focus_gap() + t.get_focus_width()
    };
    near("the focused tile's left edge", x - frame, 358.3, 1.5);
    near("its right edge", x + w + frame, 596.3, 1.5);
    near("its top", y - frame, 786.6, 1.5);
    near("its bottom", y + h + frame, 1013.4, 1.5);
}

// ----- Words on the picture -----

fn snapshot(app: &AppRc) -> slint::SharedPixelBuffer<slint::Rgba8Pixel> {
    app.borrow().ui().window().take_snapshot().expect("a snapshot")
}

/// The brightest background of a box: its words are the text colour, so every
/// pixel at least this dark is behind them.
fn worst_contrast(buf: &slint::SharedPixelBuffer<slint::Rgba8Pixel>, (x0, y0, x1, y1): (u32, u32, u32, u32)) -> f64 {
    let px = buf.as_slice();
    let mut light: Vec<f64> = Vec::new();
    for y in y0..y1 {
        for x in x0..x1 {
            let p = px[(y * buf.width() + x) as usize];
            light.push(common::appearance::luminance([p.r, p.g, p.b]));
        }
    }
    light.sort_by(f64::total_cmp);
    // 97 of 100: a speck of cloud is not what a letter lies on.
    let behind = light[light.len() * 97 / 100];
    1.05 / (behind + 0.05)
}

#[test]
fn words_are_readable_on_the_picture() {
    common::init();
    let rig = random::Rig::named(ROWS, Options::default());
    let app = &rig.app;
    on_nebula(app, 1.0, false);
    // Without the words over the bare picture, and with no names on the glass.
    {
        let a = app.borrow();
        let s = a.ui().global::<NebulaState>();
        s.set_slot_clock("".into());
        s.set_slot_under("".into());
        s.set_slot_side("".into());
    }
    common::settle();
    let buf = snapshot(app);
    for (what, area, least) in [
        ("the clock and the date", (364, 64, 620, 210), 7.0),
        ("the weather and what plays", (640, 80, 1500, 190), 7.0),
        ("the menu", (8, 240, 18, 900), 7.0),
        ("a tile's lower part", (640, 970, 820, 1000), 7.0),
        ("the focused tile's lower part", (390, 970, 560, 995), 7.0),
    ] {
        let got = worst_contrast(&buf, area);
        println!("{what}: {got:.2}");
        assert!(got >= least, "{what}: {got:.2}, under {least}");
    }
}

// ----- Pictures -----

fn out_dir() -> PathBuf {
    let dir = std::env::var_os("TENFOOT_SHOTS_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../shots/slint/nebula"));
    std::fs::create_dir_all(&dir).expect("the pictures folder");
    dir
}

fn save(app: &AppRc, out: &Path, name: &str) {
    let buf = snapshot(app);
    let file = std::fs::File::create(out.join(format!("nebula-{name}.png"))).expect("the picture file");
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), buf.width(), buf.height());
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header().and_then(|mut w| w.write_image_data(buf.as_bytes())).expect("the picture is written");
}

/// The design's time and weather (DEMO data).
fn owners_page(app: &AppRc) {
    let a = app.borrow();
    let ui = a.ui();
    let home = ui.global::<HomeData>();
    home.set_has_weather(true);
    let ink = tenfoot_ui::icons::WeatherInk { text: "#ffffff", sun: "#ffffff", rain: "#ffffff" };
    home.set_now_icon(tenfoot_ui::icons::image(&tenfoot_ui::icons::weather_at(
        launcher_core::weather::WeatherKind::Clear,
        true,
        &ink,
    )));
    home.set_temperature("68°".into());
    home.set_time("8:42".into());
    home.set_period("PM".into());
    home.set_date_short("Thu, Dec 8".into());
    ui.global::<NebulaState>().set_weather_unit("F".into());
    ui.global::<NebulaState>().set_weather_words("Clear skies".into());
}

fn rig(rows: &[(&str, &[&str])]) -> random::Rig {
    match std::env::var_os("TENFOOT_SHOTS_CONFIG") {
        Some(dir) => random::Rig::copied(Path::new(&dir), Options::default()),
        None => random::Rig::named(rows, Options::default()),
    }
}

#[test]
#[ignore = "writes pictures; run with --ignored"]
fn nebula_pictures() {
    common::init();
    let out = out_dir();
    let real = rig(ROWS);
    let app = &real.app;
    for (name, text, lite) in [("1x", 1.0, false), ("lite", 1.0, true), ("1.5x", 1.5, false), ("2x", 2.0, false)] {
        on_nebula(app, text, lite);
        owners_page(app);
        common::settle();
        save(app, &out, &format!("DEMO-home-{name}"));
        act(app, Action::Left);
        act(app, Action::Down);
        owners_page(app);
        common::settle();
        save(app, &out, &format!("DEMO-menu-{name}"));
    }
    for (style_name, style) in common::FOCUS_STYLES {
        on_nebula(app, 1.0, false);
        owners_page(app);
        common::set_focus_style(app, style);
        assert!(common::focus(app, "tile-0-1"));
        save(app, &out, &format!("DEMO-focus-{style_name}"));
    }
    common::set_focus_style(app, tenfoot_ui::FocusStyle::Lift);
    on_nebula(app, 1.0, false);
    assert!(common::focus(app, SETTINGS));
    act(app, Action::Ok);
    save(app, &out, "settings");
    on_nebula(app, 1.0, false);
    now_playing(app, "Night Drive", "The Band", true);
    owners_page(app);
    common::settle();
    save(app, &out, "DEMO-playing");
    assert!(app.borrow().ui().global::<NowPlaying>().get_shown());
    on_nebula(app, 2.0, false);
    owners_page(app);
    common::settle();
    save(app, &out, "DEMO-playing-2x");

    let many = random::Rig::named(MANY_ROWS, Options::default());
    on_nebula(&many.app, 1.0, false);
    for _ in 0..7 {
        act(&many.app, Action::Right);
    }
    save(&many.app, &out, "many-apps");
    let empty = random::Rig::named(&[], Options::default());
    on_nebula(&empty.app, 1.0, false);
    save(&empty.app, &out, "no-apps");

    for (w, h) in [(1024, 768), (640, 480), (2560, 1080), (3840, 2160)] {
        app.borrow().ui().window().set_size(slint::PhysicalSize::new(w, h));
        common::settle();
        on_nebula(app, 1.0, false);
        owners_page(app);
        common::settle();
        save(app, &out, &format!("DEMO-{w}x{h}"));
        on_nebula(app, 2.0, false);
        save(app, &out, &format!("{w}x{h}-2x"));
    }
}

/// The shell contract's checks on this screen, at the text sizes and in Lite.
#[test]
fn the_shell_contract_holds() {
    common::init();
    let app = common::app();
    let mut failures = Vec::new();
    for (name, text, lite) in [("1x", 1.0, false), ("lite", 1.0, true), ("2x", 2.0, false)] {
        for view in ["", tenfoot_ui::screens::find(SHELL).expect("registered").views[1]] {
            let name = format!("{SHELL}-{view} {name}");
            common::show(&app, SHELL, view, common::display(lite, text));
            common::checks::check_view(&app, &name, SHELL, view, lite, &mut failures);
            common::show(&app, SHELL, view, common::display(lite, text));
            common::checks::reachable(&app, &name, SHELL, view, &mut failures);
            common::show(&app, SHELL, view, common::display(lite, text));
            common::checks::no_clipped_text(&app, SHELL, view, text, &mut failures);
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
