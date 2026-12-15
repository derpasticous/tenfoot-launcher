//! The Blue Bar home screen (the classic media-centre home, 1:1) with the
//! remote: Home lands on the first word, in the middle; Left and Right turn
//! the bar and go round; Up goes to Search, the shelf and the floor; Down to
//! the buttons, the floor and the shelf; OK on a word goes to its shelf;
//! Back goes to the word; nothing has a ring in the default focus style and
//! everything has one in the others. `every_place_is_the_originals` holds
//! the layout to the original's numbers (1 unit = 1.5 px at 1080p). The shell
//! contract test covers the rest.
//!
//!   cargo test -p tenfoot-ui --test blue_bar
//!
//! `blue_bar_pictures` (ignored) draws it with DEMO data for comparing with
//! the original. Pictures go to shots/slint/blue-bar/ or `TENFOOT_SHOTS_DIR`.
//!
//!   cargo test -p tenfoot-ui --test blue_bar -- --ignored

mod common;
mod random;

use std::path::{Path, PathBuf};

use i_slint_backend_testing::ElementHandle;
use launcher_core::protocol::{self, Action, DaemonMessage};
use slint::{ComponentHandle, Model};
use tenfoot_ui::app::{AppRc, Options};
use tenfoot_ui::{BlueBarState, HomeData, NowPlaying};

const SHELL: &str = "blue-bar";
const SEARCH: &str = "blue-bar-search";
const STAR: &str = "blue-bar-star";
const POWER: &str = "blue-bar-power";

fn word(i: usize) -> String {
    format!("blue-bar-menu-{i}")
}

fn sub(i: usize) -> String {
    format!("blue-bar-sub-{i}")
}

const ROWS: &[(&str, &[&str])] = &[
    ("Movies", &["YouTube", "Jellyfin", "The Roku Channel", "Netflix"]),
    ("TV Shows", &["Plex", "Tubi"]),
    ("Music", &["Spotify"]),
    ("Games", &["Steam", "Moonlight", "RetroArch", "Heroic", "Xbox", "GOG", "Itch"]),
];

fn act(app: &AppRc, action: Action) {
    app.borrow_mut().action(action);
    common::settle();
    app.borrow_mut().refresh_focus(false);
}

fn focused(app: &AppRc) -> String {
    app.borrow().focused().unwrap_or_default()
}

fn state<T>(app: &AppRc, read: impl Fn(&BlueBarState) -> T) -> T {
    let a = app.borrow();
    read(&a.ui().global::<BlueBarState>())
}

fn on_blue_bar(app: &AppRc, text: f64, lite: bool) {
    {
        let mut a = app.borrow_mut();
        a.set_display(common::display(lite, text));
        a.set_home(SHELL);
    }
    common::settle();
    app.borrow_mut().refresh_focus(false);
    act(app, Action::Home);
}

/// An item's place in the original's units.
fn place(app: &AppRc, id: &str) -> [f32; 4] {
    let a = app.borrow();
    let r = a.items().iter().find(|i| i.id == id).map(|i| i.rect).unwrap_or_else(|| panic!("{id} is on the screen"));
    [r.x, r.y, r.width, r.height].map(|v| v / 1.5)
}

#[test]
fn blue_bar_with_the_remote() {
    common::init();
    let rig = random::Rig::named(ROWS, Options::default());
    let app = &rig.app;
    for (text, lite) in [(1.0, false), (1.0, true), (1.5, false), (2.0, false)] {
        on_blue_bar(app, text, lite);
        let what = format!("{text}x{}", if lite { " lite" } else { "" });
        assert_eq!(focused(app), word(0), "{what}: Home lands on the first word");
        assert_eq!(state(app, |s| s.get_cards().row_count()), 5, "{what}: four apps and Add an app");
        // The bar goes round, both ways.
        for i in [1, 2, 3, 4, 0, 1] {
            act(app, Action::Right);
            assert_eq!(focused(app), word(i), "{what}: Right");
            let x = place(app, &word(i))[0];
            assert!((x - 498.0).abs() < 0.5, "{what}: word {i} is in the middle: {x}");
        }
        for i in [0, 4] {
            act(app, Action::Left);
            assert_eq!(focused(app), word(i), "{what}: Left");
        }
        assert_eq!(state(app, |s| s.get_cards().row_count()), 0, "{what}: SYSTEM has no shelf");
        act(app, Action::Up);
        assert_eq!(focused(app), SEARCH, "{what}");
        act(app, Action::Up);
        assert_eq!(focused(app), STAR, "{what}: no shelf to stop at");
        // From the floor: down to the shelf (none here: the word).
        act(app, Action::Down);
        assert_eq!(focused(app), word(4), "{what}");
        act(app, Action::Right);
        assert_eq!(focused(app), word(0), "{what}");

        // Up: Search, the shelf, the floor. Down again: the shelf, Search, the bar.
        for to in [SEARCH, "tile-0-0", STAR] {
            act(app, Action::Up);
            assert_eq!(focused(app), to, "{what}: Up");
        }
        for to in ["tile-0-0", SEARCH] {
            act(app, Action::Down);
            assert_eq!(focused(app), to, "{what}: Down");
        }
        act(app, Action::Down);
        assert_eq!(focused(app), word(0), "{what}: Down to the bar");
        // Down: the buttons, the floor.
        for (action, to) in [
            (Action::Down, sub(0)),
            (Action::Left, sub(3)),
            (Action::Right, sub(0)),
            (Action::Down, STAR.to_string()),
            (Action::Right, POWER.to_string()),
            (Action::Right, STAR.to_string()),
            (Action::Up, sub(0)),
            (Action::Up, word(0)),
        ] {
            act(app, action);
            assert_eq!(focused(app), to, "{what}");
        }
    }
}

#[test]
fn ok_goes_to_the_shelf_and_back_to_the_word() {
    common::init();
    let rig = random::Rig::named(ROWS, Options::default());
    let app = &rig.app;
    on_blue_bar(app, 1.0, false);
    for _ in 0..3 {
        act(app, Action::Right);
    }
    act(app, Action::Ok);
    assert_eq!(focused(app), "tile-3-0", "OK on GAMES goes to its first app");
    // Seven apps: the shelf slides and goes round.
    for i in 1..7 {
        act(app, Action::Right);
        assert_eq!(focused(app), format!("tile-3-{i}"));
        let x = place(app, &focused(app))[0];
        assert!((194.0..=916.0).contains(&x), "tile-3-{i} is on the shelf: {x}");
    }
    act(app, Action::Right);
    assert_eq!(focused(app), "tile-3-0", "round to the first");
    act(app, Action::Back);
    assert_eq!(focused(app), word(3), "Back goes to the word");
    act(app, Action::Home);
    assert_eq!(focused(app), word(0), "Home goes to the first word");

    // Away and back: the same item.
    act(app, Action::Down);
    act(app, Action::Left);
    assert_eq!(focused(app), sub(3));
    act(app, Action::Ok);
    assert_eq!(app.borrow().current_screen(), "themes");
    act(app, Action::Back);
    assert_eq!(app.borrow().current_screen(), SHELL);
    assert_eq!(focused(app), sub(3), "back on the button it was on");
    // The power button opens the part of Settings with "Exit to desktop".
    assert!(common::focus(app, POWER));
    act(app, Action::Ok);
    assert_eq!(app.borrow().current_screen(), "settings");
    assert!(common::focus(app, "general-exit"), "Exit to desktop is there");
}

#[test]
fn every_place_is_the_originals() {
    common::init();
    let rig = random::Rig::named(ROWS, Options::default());
    let app = &rig.app;
    on_blue_bar(app, 1.0, false);
    let near = |id: &str, want: [f32; 4]| {
        let got = place(app, id);
        assert!(got.iter().zip(want).all(|(g, w)| (g - w).abs() < 0.4), "{id}: {got:?}, the original {want:?}");
    };
    // The words: the original's 290 x 60, 3 and 2 inside (room for a ring).
    near(&word(0), [498.0, 407.0, 284.0, 56.0]);
    near(&word(1), [798.0, 407.0, 284.0, 56.0]);
    near(&word(4), [198.0, 407.0, 284.0, 56.0]);
    // The cards: the panel as seen, 5 inside its 180 x 220 place.
    for i in 0..5 {
        near(&format!("tile-0-{i}"), [195.0 + 180.0 * i as f32, 55.0, 170.0, 210.0]);
    }
    // Four buttons, 180 x 35, centred, under the bar.
    for i in 0..4 {
        near(&sub(i), [280.0 + 180.0 * i as f32, 470.0, 180.0, 35.0]);
    }
    near(SEARCH, [1135.0, 370.0, 145.0, 35.0]);
    near(STAR, [20.0, 665.0, 45.0, 45.0]);
    near(POWER, [75.0, 665.0, 45.0, 45.0]);
}

#[test]
fn the_focus_is_blue_without_a_ring_unless_a_ring_is_chosen() {
    common::init();
    let rig = random::Rig::named(ROWS, Options::default());
    let app = &rig.app;
    on_blue_bar(app, 1.0, false);
    let count = |id: &str| ElementHandle::find_by_element_id(app.borrow().ui(), id).count();
    for (name, style) in common::FOCUS_STYLES {
        common::set_focus_style(app, style);
        for id in [word(0), sub(1), SEARCH.into(), STAR.into(), "tile-0-1".into()] {
            assert!(common::focus(app, &id), "{id}");
            let (rings, own) = (count("FocusRing::ring"), count("Focusable::own"));
            let want = if style == tenfoot_ui::FocusStyle::Accent { (0, 1) } else { (1, 0) };
            assert_eq!((rings, own), want, "{name}: {id}");
        }
    }
    common::set_focus_style(app, tenfoot_ui::FocusStyle::Accent);
}

// ----- Pictures -----

fn out_dir() -> PathBuf {
    let dir = std::env::var_os("TENFOOT_SHOTS_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../shots/slint/blue-bar"));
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

/// The time and date of the original's picture (DEMO data).
fn demo(app: &AppRc) {
    let a = app.borrow();
    let home = a.ui().global::<HomeData>();
    home.set_time("16:56".into());
    home.set_period("".into());
    home.set_date_short("Mon, Oct 10".into());
    a.ui().global::<BlueBarState>().set_long_date("Monday, 10 October 2016".into());
}

#[test]
#[ignore = "writes pictures; run with --ignored"]
fn blue_bar_pictures() {
    common::init();
    let out = out_dir();
    let rig = random::Rig::named(ROWS, Options::default());
    let app = &rig.app;
    for (name, text, lite) in [("1x", 1.0, false), ("lite-1x", 1.0, true), ("1.5x", 1.5, false), ("2x", 2.0, false)] {
        on_blue_bar(app, text, lite);
        demo(app);
        save(app, &out, &format!("blue-bar-DEMO-{name}"));
    }
    on_blue_bar(app, 1.0, false);
    for (name, id) in [
        ("card", "tile-0-1".to_string()),
        ("button", sub(1)),
        ("search", SEARCH.into()),
        ("star", STAR.into()),
        ("power", POWER.into()),
    ] {
        assert!(common::focus(app, &id));
        demo(app);
        save(app, &out, &format!("blue-bar-DEMO-focus-{name}"));
    }
    for (name, style) in common::FOCUS_STYLES {
        common::set_focus_style(app, style);
        assert!(common::focus(app, "tile-0-1"));
        demo(app);
        save(app, &out, &format!("blue-bar-DEMO-style-{name}"));
    }
    common::set_focus_style(app, tenfoot_ui::FocusStyle::Accent);
    on_blue_bar(app, 1.0, false);
    act(app, Action::Left);
    act(app, Action::Left);
    act(app, Action::Ok);
    act(app, Action::Left);
    demo(app);
    save(app, &out, "blue-bar-DEMO-many-1x");

    // A song plays.
    on_blue_bar(app, 1.0, false);
    app.borrow_mut().receive(DaemonMessage::UiSettings {
        on_screen_keyboard: Default::default(),
        home_widgets: Default::default(),
        code_asks: Default::default(),
        show_now_playing: true,
        screen_mode: Some(launcher_core::config::ScreenMode::SharedPc),
    });
    app.borrow_mut().receive(DaemonMessage::NowPlaying {
        session: Some(protocol::NowPlaying {
            source: Some("Spotify".into()),
            title: Some("The road turns north".into()),
            artist: Some("The Quiet Miles".into()),
            playing: false,
            ..protocol::NowPlaying::default()
        }),
    });
    common::settle();
    {
        let a = app.borrow();
        let p = a.ui().global::<NowPlaying>();
        p.set_position_ms(83_000);
        p.set_duration_ms(254_000);
        p.set_since_ms(0);
    }
    demo(app);
    save(app, &out, "blue-bar-DEMO-playing-1x");

    // The miniature in Themes.
    app.borrow_mut().show_view("themes", "");
    common::settle();
    save(app, &out, "blue-bar-DEMO-themes");
}
