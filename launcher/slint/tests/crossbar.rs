//! The Crossbar home screen (the owner's design) with the remote: the rows as
//! columns, Left and Right between them, Up and Down along their items, each
//! column remembering its own; Settings, Files, Music and the games of this
//! PC beside them; what plays above the list; Home from anywhere; the owner's
//! places at 1080p. The shell contract test covers the rest, and
//! src/screens/crossbar/paint.rs the contrast of the background.
//!
//!   cargo test -p tenfoot-ui --test crossbar
//!
//! `crossbar_pictures` (ignored) draws it. Pictures go to
//! shots/slint/crossbar/ or `TENFOOT_SHOTS_DIR`; with `TENFOOT_SHOTS_CONFIG`
//! the rows and icons are a copy of that folder's.

mod common;
mod random;

use std::path::{Path, PathBuf};

use launcher_core::games::GameStore;
use launcher_core::protocol::{
    self, Action, DaemonMessage, GameTile, GamesReply, GamesRequest, StoreGames, StoreState, UiMessage,
};
use slint::{ComponentHandle, Model};
use tenfoot_ui::app::{AppRc, Options};
use tenfoot_ui::{CrossbarState, HomeData};

const SHELL: &str = "crossbar";

const ROWS: &[(&str, &[&str])] = &[
    ("Watch", &["YouTube", "Jellyfin", "Stremio", "Netflix"]),
    ("Listen", &["Spotify", "Bandcamp"]),
    ("Play", &["Steam"]),
    ("Browse", &["Brave", "Wikipedia", "Maps"]),
];

fn act(app: &AppRc, action: Action) {
    app.borrow_mut().action(action);
    common::settle();
    app.borrow_mut().refresh_focus(false);
}

fn focused(app: &AppRc) -> String {
    app.borrow().focused().unwrap_or_default()
}

fn state<T>(app: &AppRc, read: impl Fn(&CrossbarState) -> T) -> T {
    let a = app.borrow();
    read(&a.ui().global::<CrossbarState>())
}

fn title(app: &AppRc) -> String {
    state(app, |s| s.get_columns().row_data(s.get_column() as usize).map(|c| c.title.to_string())).unwrap_or_default()
}

/// The names in the chosen column.
fn names(app: &AppRc) -> Vec<String> {
    state(app, |s| s.get_entries().iter().map(|e| e.name.to_string()).collect())
}

fn here(app: &AppRc) -> String {
    let id = focused(app);
    state(app, |s| s.get_entries().iter().find(|e| e.fid == id).map(|e| e.name.to_string())).unwrap_or(id)
}

fn on_crossbar(app: &AppRc, text: f64, lite: bool) {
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

fn games(app: &AppRc, names: &[&str]) {
    let games = names
        .iter()
        .enumerate()
        .map(|(i, name)| GameTile {
            id: format!("@game:steam:{i}"),
            name: (*name).into(),
            store: GameStore::Steam,
            cover: None,
            shown: true,
        })
        .collect::<Vec<_>>();
    let stores = vec![StoreGames { store: GameStore::Steam, state: StoreState::Ready, games: names.len() as u32 }];
    app.borrow_mut().receive(DaemonMessage::Games { reply: GamesReply::List { stores, games } });
    common::settle();
}

fn now_playing(app: &AppRc, title: &str, artist: &str) {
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
            playing: true,
            position_ms: Some(62_000),
            duration_ms: Some(214_000),
            ..protocol::NowPlaying::default()
        }),
    });
    common::settle();
}

#[test]
fn crossbar_with_the_remote() {
    common::init();
    let rig = random::Rig::named(ROWS, Options::default());
    let app = &rig.app;
    for (text, lite) in [(1.0, false), (1.0, true), (1.5, false), (2.0, false)] {
        on_crossbar(app, text, lite);
        let what = format!("{text}x{}", if lite { " lite" } else { "" });
        assert_eq!((title(app).as_str(), here(app).as_str()), ("Watch", "YouTube"), "{what}: Home");
        assert_eq!(names(app), ["YouTube", "Jellyfin", "Stremio", "Netflix", "Add an app", "Edit this row"], "{what}");
        act(app, Action::Up);
        assert_eq!(here(app), "YouTube", "{what}: Up from the first stays");
        act(app, Action::Down);
        act(app, Action::Down);
        assert_eq!(here(app), "Stremio", "{what}");
        // The music and the games belong to their rows.
        act(app, Action::Right);
        assert_eq!((title(app).as_str(), here(app).as_str()), ("Listen", "Spotify"), "{what}");
        assert_eq!(names(app), ["Spotify", "Bandcamp", "Radio", "Favorites", "My music", "Edit this row"], "{what}");
        act(app, Action::Left);
        assert_eq!(here(app), "Stremio", "{what}: a column remembers its item");
        for (want, first) in [("Files", "Files"), ("Settings", "All settings"), ("Settings", "All settings")] {
            act(app, Action::Left);
            assert_eq!((title(app).as_str(), here(app).as_str()), (want, first), "{what}");
        }
        for _ in 0..8 {
            act(app, Action::Right);
        }
        assert_eq!((title(app).as_str(), here(app).as_str()), ("Browse", "Brave"), "{what}: Right stops at the end");
        act(app, Action::Home);
        assert_eq!(here(app), "YouTube", "{what}: Home from another column");
        for _ in 0..9 {
            act(app, Action::Down);
            let (_, y, _, h) = rect_of(app, &focused(app));
            assert!(y > 0.0 && y + h < common::SIZE.1 as f32, "{what}: {} is in view", here(app));
        }
        assert_eq!(here(app), "Edit this row", "{what}: Down stops at the end");
        // Settings and back by Home.
        for _ in 0..2 {
            act(app, Action::Left);
        }
        act(app, Action::Ok);
        assert_eq!(app.borrow().current_screen(), "settings", "{what}");
        act(app, Action::Back);
        assert_eq!((app.borrow().current_screen(), here(app).as_str()), (SHELL, "All settings"), "{what}: Back");
        act(app, Action::Home);
    }
}

#[test]
fn everything_in_settings_opens() {
    common::init();
    let rig = random::Rig::named(ROWS, Options::default());
    let app = &rig.app;
    on_crossbar(app, 1.0, false);
    for (down, want) in [(0, "settings"), (1, "themes"), (2, "add-app"), (3, "icons"), (4, "settings"), (5, "network")]
    {
        act(app, Action::Home);
        act(app, Action::Left);
        act(app, Action::Left);
        for _ in 0..down {
            act(app, Action::Down);
        }
        let item = here(app);
        act(app, Action::Ok);
        assert_eq!(app.borrow().current_screen(), want, "{item}");
        for _ in 0..4 {
            if app.borrow().current_screen() == SHELL {
                break;
            }
            act(app, Action::Back);
        }
        assert_eq!(here(app), item, "Back returns to it");
    }
}

#[test]
fn menus_open_and_return() {
    common::init();
    let rig = random::Rig::named(ROWS, Options::default());
    let app = &rig.app;
    on_crossbar(app, 1.0, false);
    for down in [1, 5] {
        act(app, Action::Home);
        for _ in 0..down {
            act(app, Action::Down);
        }
        let item = here(app);
        act(app, Action::Menu);
        assert_eq!(app.borrow().current_screen(), "icons", "{item}: its menu");
        act(app, Action::Back);
        assert_eq!(here(app), item, "back where it was");
    }
}

#[test]
fn the_games_of_this_pc_are_in_their_column() {
    common::init();
    // A row for games takes them at its end.
    let rig = random::Rig::named(ROWS, Options::default());
    on_crossbar(&rig.app, 1.0, false);
    games(&rig.app, &["Portal 2", "Megabonk"]);
    act(&rig.app, Action::Right);
    act(&rig.app, Action::Right);
    assert_eq!(names(&rig.app), ["Steam", "Portal 2", "Megabonk", "All games", "Edit this row"]);
    act(&rig.app, Action::Down);
    act(&rig.app, Action::Down);
    act(&rig.app, Action::Ok);
    let asked = rig
        .app
        .borrow()
        .sent()
        .iter()
        .any(|m| matches!(m, UiMessage::Games(GamesRequest::Open { id }) if id == "@game:steam:1"));
    assert!(asked, "OK starts the game");
    // Without one they have a column of their own, and none without games.
    let rig = random::Rig::named(&ROWS[..1], Options::default());
    on_crossbar(&rig.app, 1.0, false);
    act(&rig.app, Action::Right);
    assert_eq!(title(&rig.app), "Watch");
    games(&rig.app, &["Portal 2"]);
    assert_eq!(title(&rig.app), "Watch", "the column stays when the games come");
    act(&rig.app, Action::Right);
    assert_eq!((title(&rig.app).as_str(), here(&rig.app).as_str()), ("Games", "Portal 2"));
}

#[test]
fn what_plays_is_above_the_list() {
    common::init();
    let rig = random::Rig::named(ROWS, Options::default());
    let app = &rig.app;
    on_crossbar(app, 1.0, false);
    now_playing(app, "Night Drive", "The Band");
    act(app, Action::Up);
    assert_eq!(focused(app), "now-playing-visualiser");
    act(app, Action::Down);
    assert_eq!(here(app), "YouTube");
    act(app, Action::Right);
    assert_eq!(names(app)[2], "Night Drive", "and first among the music");
    act(app, Action::Up);
    act(app, Action::Ok);
    assert_eq!(app.borrow().current_screen(), "visualiser");
    act(app, Action::Back);
    assert_eq!(focused(app), "now-playing-visualiser", "back to it");
}

#[test]
fn no_apps_offers_add_an_app() {
    common::init();
    let rig = random::Rig::named(&[], Options::default());
    let app = &rig.app;
    on_crossbar(app, 1.0, false);
    assert_eq!(here(app), "Add an app");
    act(app, Action::Ok);
    assert_eq!(app.borrow().current_screen(), "add-app");
}

#[test]
fn every_size_keeps_the_item_in_view() {
    common::init();
    for size in [(1920, 1080), (1024, 768), (640, 480), (2560, 1080), (3840, 2160)] {
        let rig = random::Rig::named(ROWS, Options::default());
        let app = &rig.app;
        app.borrow().ui().window().set_size(slint::PhysicalSize::new(size.0, size.1));
        common::settle();
        for text in [1.0, 2.0] {
            on_crossbar(app, text, false);
            for _ in 0..6 {
                let (x, y, w, h) = rect_of(app, &focused(app));
                let inside = x >= -0.5 && y >= -0.5 && x + w <= size.0 as f32 + 0.5 && y + h <= size.1 as f32 + 0.5;
                assert!(inside, "{size:?} {text}x: {} at {x} {y} {w} {h}", here(app));
                act(app, Action::Down);
            }
        }
    }
}

#[test]
fn the_page_is_the_owners_at_1080p() {
    common::init();
    let rig = random::Rig::named(ROWS, Options::default());
    let app = &rig.app;
    on_crossbar(app, 1.0, false);
    // The design at 1920 x 1080: the axis 384 px in, the icons 346 px down,
    // the chosen item's picture 215 x 121 from 276, 460.
    let (x, y, _, h) = rect_of(app, "tile-0-0");
    for (what, got, want) in [("left", x, 276.3), ("top", y, 460.0), ("height", h, 121.3)] {
        assert!((got - want).abs() <= 3.0, "{what}: {got}, the design {want}");
    }
    let (_, y, _, _) = rect_of(app, "tile-0-1");
    assert!((y - 598.0).abs() <= 6.0, "the next one's top: {y}");
}

// ----- Pictures -----

fn out_dir() -> PathBuf {
    let dir = std::env::var_os("TENFOOT_SHOTS_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../shots/slint/crossbar"));
    std::fs::create_dir_all(&dir).expect("the pictures folder");
    dir
}

fn save(app: &AppRc, out: &Path, name: &str) {
    let buf = app.borrow().ui().window().take_snapshot().expect("a snapshot");
    let file = std::fs::File::create(out.join(format!("crossbar-{name}.png"))).expect("the picture file");
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), buf.width(), buf.height());
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header().and_then(|mut w| w.write_image_data(buf.as_bytes())).expect("the picture is written");
}

fn evening(app: &AppRc) {
    let a = app.borrow();
    let home = a.ui().global::<HomeData>();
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
}

#[test]
#[ignore = "writes pictures; run with --ignored"]
fn crossbar_pictures() {
    common::init();
    let out = out_dir();
    let rig = match std::env::var_os("TENFOOT_SHOTS_CONFIG") {
        Some(dir) => random::Rig::copied(Path::new(&dir), Options::default()),
        None => random::Rig::named(ROWS, Options::default()),
    };
    let app = &rig.app;
    for (name, text, lite) in [("1x", 1.0, false), ("lite", 1.0, true), ("1.5x", 1.5, false), ("2x", 2.0, false)] {
        on_crossbar(app, text, lite);
        evening(app);
        common::settle();
        save(app, &out, name);
        for _ in 0..2 {
            act(app, Action::Down);
        }
        evening(app);
        save(app, &out, &format!("down-{name}"));
    }
    on_crossbar(app, 1.0, false);
    act(app, Action::Left);
    act(app, Action::Left);
    evening(app);
    save(app, &out, "settings");
    act(app, Action::Ok);
    save(app, &out, "settings-screen");
    on_crossbar(app, 1.0, false);
    games(app, &["Portal 2", "Megabonk", "Neon White", "Golf With Your Friends", "Arctic Awakening"]);
    while !names(app).contains(&"All games".to_string()) {
        act(app, Action::Right);
    }
    while here(app) != "Megabonk" {
        act(app, Action::Down);
    }
    evening(app);
    save(app, &out, "games");
    act(app, Action::Home);
    now_playing(app, "Night Drive", "The Band");
    act(app, Action::Down);
    evening(app);
    save(app, &out, "playing");
    act(app, Action::Up);
    act(app, Action::Up);
    evening(app);
    save(app, &out, "playing-focused");
    for (w, h) in [(1024, 768), (640, 480), (2560, 1080), (3840, 2160)] {
        app.borrow().ui().window().set_size(slint::PhysicalSize::new(w, h));
        common::settle();
        on_crossbar(app, 1.0, false);
        act(app, Action::Down);
        evening(app);
        save(app, &out, &format!("{w}x{h}"));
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
