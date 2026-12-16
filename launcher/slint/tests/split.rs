//! The Split home screen (the owner's design, 11 December 2026) with the
//! remote: Home lands on the first app, the arrows move through the two
//! columns and from one category to the next, Down from the last one reaches
//! "Add an app" and "Settings", many apps scroll to keep the focused one in
//! view, and the photo's foot names the focused app while nothing plays. The
//! shell contract test covers the rest (every item reachable, one ring,
//! Lite, text sizes, the mouse).
//!
//!   cargo test -p tenfoot-ui --test split
//!
//! `split_pictures` (ignored) draws the owner's picture with their own app
//! names and what plays (DEMO data: there is no position from Windows yet)
//! for comparing with the design: the default, Lite, 1.5x and 2x text,
//! nothing playing, and many apps. Pictures go to shots/slint/split/ or
//! `TENFOOT_SHOTS_DIR`.
//!
//!   cargo test -p tenfoot-ui --test split -- --ignored

mod common;
mod random;

use std::path::{Path, PathBuf};

use launcher_core::protocol::{Action, UiMessage};
use slint::ComponentHandle;
use tenfoot_ui::app::{AppRc, Options};
use tenfoot_ui::{HomeData, SplitState};

/// The owner's rows.
const OWNER_ROWS: &[(&str, &[&str])] = &[
    ("Watch", &["YouTube", "Jellyfin", "Stremio", "The Roku Channel"]),
    ("Listen", &["Spotify", "Bandcamp"]),
    ("Play", &["Steam"]),
];

/// More apps than fit, and a name too long for one line.
const MANY_ROWS: &[(&str, &[&str])] = &[
    ("Watch", &["YouTube", "Jellyfin", "Stremio", "The Roku Channel", "Netflix", "Plex", "Kodi", "Pluto TV", "Tubi"]),
    ("Listen", &["Spotify", "Aleksandra Wiśniewska-Kowalczyk's Films", "Bandcamp"]),
    ("Play", &["Steam", "RetroArch", "itch"]),
    ("Learn", &["Khan Academy", "TED"]),
];

fn act(app: &AppRc, action: Action) {
    app.borrow_mut().action(action);
    common::settle();
    app.borrow_mut().refresh_focus(false);
}

fn focused(app: &AppRc) -> String {
    app.borrow().focused().unwrap_or_default()
}

fn on_split(rig: &random::Rig, text: f64, lite: bool) {
    {
        let mut a = rig.app.borrow_mut();
        a.set_display(common::display(lite, text));
        a.set_home("split");
    }
    common::settle();
    rig.app.borrow_mut().refresh_focus(false);
    act(&rig.app, Action::Home);
}

/// Is the focused item wholly on the screen, above the bottom line?
fn focused_in_view(app: &AppRc) -> bool {
    let id = focused(app);
    app.borrow().items().iter().find(|i| i.id == id).is_some_and(|i| {
        let (w, h) = (common::SIZE.0 as f32, common::SIZE.1 as f32);
        i.rect.x >= 0.0 && i.rect.x + i.rect.width <= w && i.rect.y >= 0.0 && i.rect.y + i.rect.height <= h * 0.86
    })
}

#[test]
fn split_with_the_remote() {
    common::init();
    let rig = random::Rig::named(OWNER_ROWS, Options::default());
    let app = &rig.app;
    for (text, lite) in [(1.0, false), (1.0, true), (1.5, false), (2.0, false)] {
        on_split(&rig, text, lite);
        let what = format!("{text}x{}", if lite { " lite" } else { "" });
        assert_eq!(focused(app), "tile-0-0", "{what}: Home lands on the first app");
        let foot = || {
            let a = app.borrow();
            let s = a.ui().global::<SplitState>();
            (s.get_focus_row().to_string(), s.get_focus_name().to_string())
        };
        assert_eq!(foot(), ("Watch".into(), "YouTube".into()), "{what}: the photo's foot");
        if text < 1.75 {
            // Two columns: Right, then Down within the category.
            act(app, Action::Right);
            assert_eq!(focused(app), "tile-0-1", "{what}: Right from YouTube");
            act(app, Action::Down);
            assert_eq!(focused(app), "tile-0-3", "{what}: Down from Jellyfin");
            assert_eq!(foot().1, "The Roku Channel", "{what}");
            act(app, Action::Left);
            assert_eq!(focused(app), "tile-0-2", "{what}: Left from The Roku Channel");
        } else {
            // One column at the largest text: Down goes through every app.
            for c in 1..4 {
                act(app, Action::Down);
                assert_eq!(focused(app), format!("tile-0-{c}"), "{what}: Down the one column");
                assert!(focused_in_view(app), "{what}: tile-0-{c} is in view");
            }
        }
        // Down into the next categories, then the bottom line.
        act(app, Action::Down);
        assert_eq!(focused(app), "tile-1-0", "{what}: Down into Listen");
        assert_eq!(foot(), ("Listen".into(), "Spotify".into()), "{what}");
        if text >= 1.75 {
            act(app, Action::Down);
            assert_eq!(focused(app), "tile-1-1", "{what}: Down to Bandcamp");
        }
        act(app, Action::Down);
        assert_eq!(focused(app), "tile-2-0", "{what}: Down into Play");
        act(app, Action::Down);
        let bottom = focused(app);
        assert_eq!(bottom, "split-settings", "{what}: Down from Steam: Add an app waits behind Settings");
        act(app, Action::Left);
        assert_eq!(focused(app), "split-add-app", "{what}");
        act(app, Action::Right);
        assert_eq!(focused(app), "split-settings", "{what}");
        act(app, Action::Left);
        assert_eq!(focused(app), "split-add-app", "{what}");
        act(app, Action::Up);
        assert!(focused(app).starts_with("tile-2-"), "{what}: Up from the bottom line: {}", focused(app));
        // Home from the bottom line.
        assert!(common::focus(app, "split-settings"));
        act(app, Action::Home);
        assert_eq!(focused(app), "tile-0-0", "{what}: Home");
        assert!(app.borrow().sent().iter().any(|m| matches!(m, UiMessage::Home)), "{what}: Home tells the daemon");
        // OK on Settings opens it.
        assert!(common::focus(app, "split-settings"));
        act(app, Action::Ok);
        assert_eq!(app.borrow().current_screen(), "settings", "{what}");
        act(app, Action::Home);
    }

    // Many apps: every one reachable going down the left column, and the
    // focused one scrolled into view.
    let rig = random::Rig::named(MANY_ROWS, Options::default());
    let app = &rig.app;
    for text in [1.0, 2.0] {
        on_split(&rig, text, false);
        let mut seen = vec![focused(app)];
        for _ in 0..30 {
            act(app, Action::Down);
            let now = focused(app);
            if !now.starts_with("tile-") {
                break;
            }
            assert!(focused_in_view(app), "{text}x: {now} is in view");
            seen.push(now);
        }
        assert!(seen.iter().any(|id| id.starts_with("tile-3-")), "{text}x: Down reaches the last category: {seen:?}");
        assert!(common::focus(app, "tile-0-0"));
        act(app, Action::Down);
        act(app, Action::Up);
        assert!(focused_in_view(app), "{text}x: back at the top, in view");
    }
}

fn out_dir() -> PathBuf {
    let dir = std::env::var_os("TENFOOT_SHOTS_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../shots/slint/split"));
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

/// The weather and the time of the owner's picture (the rigs have no
/// weather cache).
fn owners_top_line(app: &AppRc) {
    let a = app.borrow();
    let home = a.ui().global::<HomeData>();
    home.set_has_weather(true);
    home.set_temperature("34°F".into());
    home.set_summary("Clear".into());
    home.set_condition("clear".into());
    home.set_time("8:42".into());
    home.set_period("PM".into());
}

/// What plays in the owner's picture: DEMO data (the line at 47 %, from the
/// NowPlaying global's position).
fn owners_song(app: &AppRc, shown: bool) {
    let a = app.borrow();
    let s = a.ui().global::<SplitState>();
    s.set_playing_title("Stillwater Tides".into());
    s.set_playing_artist("Klara Lind".into());
    let p = a.ui().global::<tenfoot_ui::NowPlaying>();
    p.set_position_ms(47_000);
    p.set_duration_ms(100_000);
    p.set_since_ms(0);
    s.set_playing_shown(shown);
}

#[test]
#[ignore = "writes pictures; run with --ignored"]
fn split_pictures() {
    common::init();
    let out = out_dir();
    let rig = random::Rig::named(OWNER_ROWS, Options::default());
    let app = &rig.app;
    for (name, text, lite) in [("1x", 1.0, false), ("lite-1x", 1.0, true), ("1.5x", 1.5, false), ("2x", 2.0, false)] {
        on_split(&rig, text, lite);
        owners_top_line(app);
        owners_song(app, true);
        common::settle();
        // The owner's picture: Spotify focused, a song playing.
        assert!(common::focus(app, "tile-1-0"));
        save(app, &out, &format!("split-DEMO-playing-{name}"));
        assert!(common::focus(app, "split-settings"));
        save(app, &out, &format!("split-DEMO-settings-{name}"));
    }

    // Nothing playing: the foot names the focused app.
    on_split(&rig, 1.0, false);
    owners_top_line(app);
    owners_song(app, false);
    assert!(common::focus(app, "tile-0-2"));
    save(app, &out, "split-idle-1x");

    // Many apps and a long name.
    let rig = random::Rig::named(MANY_ROWS, Options::default());
    let app = &rig.app;
    for (name, text) in [("1x", 1.0), ("1.5x", 1.5)] {
        on_split(&rig, text, false);
        owners_top_line(app);
        assert!(common::focus(app, "tile-1-1"));
        save(app, &out, &format!("split-long-name-{name}"));
        assert!(common::focus(app, "tile-3-1"));
        save(app, &out, &format!("split-many-{name}"));
    }
}
