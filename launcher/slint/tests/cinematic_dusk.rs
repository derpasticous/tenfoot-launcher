//! The Cinematic Dusk home screen (the owner's design) with the remote: the
//! rows as painted cards, OK opens a row in the same place, Back returns to
//! it; Up to Settings and Down back; Home from anywhere lands on the first
//! card; many rows and apps slide into view; nothing invented in the line
//! under the heading; the owner's places at 1080p; words readable on the
//! painting. The shell contract test covers the rest.
//!
//!   cargo test -p tenfoot-ui --test cinematic_dusk
//!
//! `cinematic_dusk_pictures` (ignored) draws it. Pictures go to
//! shots/slint/cinematic-dusk/ or `TENFOOT_SHOTS_DIR`; with
//! `TENFOOT_SHOTS_CONFIG` the rows and icons are a copy of that folder's.
//!
//!   cargo test -p tenfoot-ui --test cinematic_dusk -- --ignored

mod common;
mod random;

use std::path::{Path, PathBuf};

use launcher_core::protocol::{self, Action, DaemonMessage, UiMessage};
use slint::{ComponentHandle, Model};
use tenfoot_ui::app::{AppRc, Options};
use tenfoot_ui::{CinematicDuskState, HomeData, NowPlaying};

const SHELL: &str = "cinematic-dusk";
const SETTINGS: &str = "cinematic-dusk-settings";

fn row(r: usize) -> String {
    format!("cinematic-dusk-row-{r}")
}

/// The design's four cards as rows; the first ends in "Add an app".
const ROWS: &[(&str, &[&str])] = &[
    ("Watch", &["YouTube", "Jellyfin", "Stremio", "Netflix"]),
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

fn state<T>(app: &AppRc, read: impl Fn(&CinematicDuskState) -> T) -> T {
    let a = app.borrow();
    read(&a.ui().global::<CinematicDuskState>())
}

fn on_dusk(app: &AppRc, text: f64, lite: bool) {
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
fn cinematic_dusk_with_the_remote() {
    common::init();
    let rig = random::Rig::named(ROWS, Options::default());
    let app = &rig.app;
    for (text, lite) in [(1.0, false), (1.0, true), (1.5, false), (2.0, false)] {
        on_dusk(app, text, lite);
        let what = format!("{text}x{}", if lite { " lite" } else { "" });
        assert_eq!(focused(app), row(0), "{what}: Home lands on the first row");
        assert_eq!(state(app, |s| s.get_cards().row_count()), 4, "{what}: one card per row");
        assert_eq!(state(app, |s| s.get_heading()), "TONIGHT", "{what}");
        assert_eq!(state(app, |s| s.get_line()), "4 apps", "{what}: the apps, not Add an app");

        act(app, Action::Left);
        assert_eq!(focused(app), row(0), "{what}: Left from the first card stays");
        for (r, line) in [(1, "2 apps"), (2, "1 app"), (3, "3 apps")] {
            act(app, Action::Right);
            assert_eq!(focused(app), row(r), "{what}: Right");
            assert_eq!(state(app, |s| s.get_line()), line, "{what}");
            assert!(focused_in_view(app, common::SIZE), "{what}: row {r} is in view");
        }
        act(app, Action::Right);
        assert_eq!(focused(app), row(3), "{what}: Right from the last card stays");
        act(app, Action::Down);
        assert_eq!(focused(app), row(3), "{what}: nothing under the cards");

        // Up to Settings, Down back to the same card.
        act(app, Action::Up);
        assert_eq!(focused(app), SETTINGS, "{what}");
        act(app, Action::Left);
        assert_eq!(focused(app), SETTINGS, "{what}: nothing left of Settings by default");
        act(app, Action::Down);
        assert_eq!(focused(app), row(3), "{what}: back to the card");

        // OK opens the row in the same place; Back returns to it.
        act(app, Action::Ok);
        assert_eq!(focused(app), "tile-3-0", "{what}: the row's first app");
        assert_eq!(state(app, |s| s.get_heading()), "BROWSE", "{what}");
        assert_eq!(state(app, |s| s.get_cards().row_count()), 3, "{what}");
        assert!(state(app, |s| s.get_opened()), "{what}: the keys say how to get back");
        act(app, Action::Right);
        act(app, Action::Up);
        assert_eq!(focused(app), SETTINGS, "{what}: Settings from an app too");
        act(app, Action::Down);
        assert_eq!(focused(app), "tile-3-1", "{what}: back to the app");
        act(app, Action::Back);
        assert_eq!(focused(app), row(3), "{what}: Back to the row's card");
        assert_eq!(state(app, |s| s.get_heading()), "TONIGHT", "{what}");
        act(app, Action::Back);
        assert_eq!(focused(app), row(3), "{what}: Back on the rows does nothing");

        // Home from an open row, and from Settings over an open row.
        act(app, Action::Ok);
        act(app, Action::Home);
        assert_eq!(focused(app), row(0), "{what}: Home");
        assert!(app.borrow().sent().iter().any(|m| matches!(m, UiMessage::Home)), "{what}: Home tells the daemon");
        act(app, Action::Right);
        act(app, Action::Ok);
        act(app, Action::Up);
        act(app, Action::Ok);
        assert_eq!(app.borrow().current_screen(), "settings", "{what}");
        act(app, Action::Home);
        assert_eq!(focused(app), row(0), "{what}: Home from Settings");
        assert!(!state(app, |s| s.get_opened()), "{what}: the rows again");
    }
}

#[test]
fn back_from_a_menu_returns_to_the_card() {
    common::init();
    let rig = random::Rig::named(ROWS, Options::default());
    let app = &rig.app;
    on_dusk(app, 1.0, false);
    for (open, at) in [(false, row(1)), (true, "tile-1-1".to_string())] {
        act(app, Action::Home);
        act(app, Action::Right);
        if open {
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
        if open {
            act(app, Action::Back);
            assert_eq!(focused(app), row(1), "Back still closes the row");
        }
    }
}

#[test]
fn the_line_says_what_plays() {
    common::init();
    let rig = random::Rig::named(ROWS, Options::default());
    let app = &rig.app;
    on_dusk(app, 1.0, false);
    let drawn = |app: &AppRc, want: &str| {
        let a = app.borrow();
        i_slint_backend_testing::ElementHandle::find_by_accessible_label(a.ui(), want).count() > 0
    };
    assert!(drawn(app, "4 apps"));
    now_playing(app, "Night Drive", "The Band", true);
    assert!(drawn(app, "Playing: Night Drive · The Band"));
    now_playing(app, "Night Drive", "", false);
    assert!(drawn(app, "Paused: Night Drive"));
}

#[test]
fn no_apps_offers_add_an_app() {
    common::init();
    let rig = random::Rig::named(&[], Options::default());
    let app = &rig.app;
    on_dusk(app, 1.0, false);
    assert_eq!(focused(app), "tile-0-0", "Add an app is the only card");
    assert_eq!(state(app, |s| s.get_line()), "No apps yet");
    assert!(!state(app, |s| s.get_opened()));
    act(app, Action::Ok);
    assert_eq!(app.borrow().current_screen(), "add-app");
    act(app, Action::Home);
    assert_eq!(focused(app), "tile-0-0");
}

/// Every card is reached and shown whole, at every size and text size.
#[test]
fn many_rows_and_apps_stay_in_view() {
    common::init();
    for size in [(1920, 1080), (1024, 768), (640, 480), (2560, 1080), (3840, 2160)] {
        let rig = random::Rig::named(MANY_ROWS, Options::default());
        let app = &rig.app;
        app.borrow().ui().window().set_size(slint::PhysicalSize::new(size.0, size.1));
        common::settle();
        for text in [1.0, 2.0] {
            on_dusk(app, text, false);
            for r in 0..6 {
                assert_eq!(focused(app), row(r), "{size:?} {text}x");
                assert!(focused_in_view(app, size), "{size:?} {text}x: row {r} in view: {:?}", rect_of(app, &row(r)));
                act(app, Action::Right);
            }
            act(app, Action::Home);
            act(app, Action::Ok);
            for c in 0..10 {
                assert_eq!(focused(app), format!("tile-0-{c}"), "{size:?} {text}x");
                assert!(focused_in_view(app, size), "{size:?} {text}x: app {c} in view");
                act(app, Action::Right);
            }
            let (_, y, _, h) = rect_of(app, &focused(app));
            assert!(h > 0.12 * size.1 as f32, "{size:?} {text}x: a card keeps its height: {h}");
            let (_, sy, _, sh) = rect_of(app, SETTINGS);
            assert!(y > sy + sh, "{size:?} {text}x: the cards stay under the top line");
        }
    }
}

#[test]
fn the_page_is_the_owners_at_1080p() {
    common::init();
    let rig = random::Rig::named(ROWS, Options::default());
    let app = &rig.app;
    on_dusk(app, 1.0, false);
    assert!(common::focus(app, &row(2)));
    let near = |what: &str, got: f32, want: f32, by: f32| {
        assert!((got - want).abs() <= by, "{what}: {got}, the design {want}");
    };
    // The picture at 1920 x 1080: four cards from 104 to 1817, 562 to 781
    // px down; the focused one 980 to 1389 by 533 to 811 with its frame.
    let (x, y, w, h) = rect_of(app, &row(0));
    near("the first card's left edge", x, 104.0, 2.0);
    near("its top", y, 562.0, 6.0);
    near("its width", w, 394.0, 4.0);
    near("its height", h, 219.0, 4.0);
    let (x, _, w, _) = rect_of(app, &row(3));
    near("the last card's right edge", x + w, 1817.0, 2.0);
    let (x, y, w, h) = rect_of(app, &row(2));
    let frame = 11.0;
    near("the focused card's left edge", x - frame, 980.0, 6.0);
    near("its right edge", x + w + frame, 1389.0, 6.0);
    near("its top", y - frame, 533.0, 6.0);
    near("its bottom", y + h + frame, 811.0, 6.0);
    let (x, y, w, h) = rect_of(app, SETTINGS);
    near("Settings' words' right edge", x + w - 16.0, 1822.0, 8.0);
    near("Settings' middle", y + h / 2.0, 90.0, 3.0);
}

// ----- Words on the painting -----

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
fn words_are_readable_on_the_painting() {
    common::init();
    let rig = random::Rig::named(ROWS, Options::default());
    let app = &rig.app;
    on_dusk(app, 1.0, false);
    // Without the words: the same boxes with everything that is text gone.
    {
        let a = app.borrow();
        let s = a.ui().global::<CinematicDuskState>();
        s.set_heading("".into());
        s.set_line("".into());
        s.set_slot_clock("".into());
        s.set_slot_line("".into());
    }
    common::settle();
    let buf = snapshot(app);
    for (what, area, least) in [
        ("the clock and the weather", (104, 60, 560, 120), 7.0),
        ("the heading", (104, 290, 560, 385), 7.0),
        ("the line under it", (104, 410, 700, 460), 7.0),
        ("the end of a long line", (700, 410, 904, 460), 4.5),
        ("left of the Settings button", (1600, 60, 1660, 120), 4.5),
        ("beside the keys", (420, 940, 700, 1000), 7.0),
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
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../shots/slint/cinematic-dusk"));
    std::fs::create_dir_all(&dir).expect("the pictures folder");
    dir
}

fn save(app: &AppRc, out: &Path, name: &str) {
    let buf = snapshot(app);
    let file = std::fs::File::create(out.join(format!("cinematic-dusk-{name}.png"))).expect("the picture file");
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
    home.set_now_icon(tenfoot_ui::icons::image(&tenfoot_ui::icons::weather(
        launcher_core::weather::WeatherKind::Clear,
        &ink,
    )));
    home.set_temperature("68°".into());
    home.set_time("8:42".into());
    home.set_period("PM".into());
    ui.global::<CinematicDuskState>().set_weather_words("Clear".into());
}

fn rig(rows: &[(&str, &[&str])]) -> random::Rig {
    match std::env::var_os("TENFOOT_SHOTS_CONFIG") {
        Some(dir) => random::Rig::copied(Path::new(&dir), Options::default()),
        None => random::Rig::named(rows, Options::default()),
    }
}

#[test]
#[ignore = "writes pictures; run with --ignored"]
fn cinematic_dusk_pictures() {
    common::init();
    let out = out_dir();
    let target = random::Rig::named(ROWS, Options::default());
    on_dusk(&target.app, 1.0, false);
    owners_page(&target.app);
    assert!(common::focus(&target.app, &row(2)));
    common::settle();
    save(&target.app, &out, "DEMO-home");

    let real = rig(ROWS);
    let app = &real.app;
    for (name, text, lite) in [("1x", 1.0, false), ("lite", 1.0, true), ("1.5x", 1.5, false), ("2x", 2.0, false)] {
        on_dusk(app, text, lite);
        owners_page(app);
        common::settle();
        save(app, &out, &format!("DEMO-rows-{name}"));
        act(app, Action::Ok);
        act(app, Action::Right);
        owners_page(app);
        common::settle();
        save(app, &out, &format!("DEMO-open-{name}"));
    }
    for (style_name, style) in common::FOCUS_STYLES {
        on_dusk(app, 1.0, false);
        owners_page(app);
        common::set_focus_style(app, style);
        assert!(common::focus(app, &row(1)));
        save(app, &out, &format!("DEMO-focus-{style_name}"));
    }
    common::set_focus_style(app, tenfoot_ui::FocusStyle::Accent);
    on_dusk(app, 1.0, false);
    act(app, Action::Up);
    owners_page(app);
    common::settle();
    save(app, &out, "DEMO-settings-focused");
    act(app, Action::Ok);
    save(app, &out, "settings");
    on_dusk(app, 1.0, false);
    now_playing(app, "Night Drive", "The Band", true);
    owners_page(app);
    common::settle();
    save(app, &out, "DEMO-playing");
    assert!(app.borrow().ui().global::<NowPlaying>().get_shown());

    let many = random::Rig::named(MANY_ROWS, Options::default());
    on_dusk(&many.app, 1.0, false);
    assert!(common::focus(&many.app, &row(2)));
    for _ in 0..2 {
        act(&many.app, Action::Right);
    }
    save(&many.app, &out, "many-rows");
    let empty = random::Rig::named(&[], Options::default());
    on_dusk(&empty.app, 1.0, false);
    save(&empty.app, &out, "no-apps");

    for (w, h) in [(1024, 768), (640, 480), (2560, 1080), (3840, 2160)] {
        app.borrow().ui().window().set_size(slint::PhysicalSize::new(w, h));
        common::settle();
        on_dusk(app, 1.0, false);
        owners_page(app);
        common::settle();
        save(app, &out, &format!("DEMO-{w}x{h}"));
        act(app, Action::Ok);
        save(app, &out, &format!("open-{w}x{h}"));
        on_dusk(app, 2.0, false);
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
