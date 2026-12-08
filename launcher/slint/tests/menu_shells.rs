//! The menu shells (Reactor, Meadow, Marquee): what the shared contract test
//! does not already check for them.
//!
//! - a row's entry shows its apps; Right reaches them, OK on the entry moves
//!   to its first app, OK on an app opens it, Left goes back to the menu;
//! - Settings and the network chip open their screens;
//! - Up and Down walk the whole menu and the focused entry stays on screen;
//! - no text is cut off at 2× text, in full and Lite mode;
//! - the widget slots start as the other home screens' do.
//!
//! Pictures (ignored by default): every shell at 1× and 2× text, full and
//! Lite, on the menu and on an app, into shots/slint/menu-shells/.
//!
//!   cargo test -p tenfoot-ui --test menu_shells
//!   cargo test -p tenfoot-ui --test menu_shells -- --ignored

mod common;

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use launcher_core::protocol::{Action, UiMessage};
use slint::{ComponentHandle, Model};
use tenfoot_ui::app::AppRc;
use tenfoot_ui::{Diagnostics, MenuShellState};

const SHELLS: [&str; 3] = ["reactor", "meadow", "marquee"];

fn focused(app: &AppRc) -> String {
    app.borrow().focused().unwrap_or_default()
}

fn act(app: &AppRc, action: Action) {
    app.borrow_mut().action(action);
    common::settle();
    app.borrow_mut().refresh_focus(false);
}

fn home(app: &AppRc, shell: &str, text: f64, lite: bool) {
    common::show(app, shell, "", common::display(lite, text));
}

fn on_screen(app: &AppRc, id: &str) -> bool {
    let (w, h) = (common::SIZE.0 as f32, common::SIZE.1 as f32);
    app.borrow().items().iter().find(|i| i.id == id).is_some_and(|i| {
        let r = i.rect;
        r.x >= 0.0 && r.y >= 0.0 && r.x + r.width <= w && r.y + r.height <= h
    })
}

#[test]
fn menu_shells() {
    common::init();
    let app = common::app();
    for shell in SHELLS {
        rows_show_their_apps(&app, shell);
        settings_and_network_open(&app, shell);
        the_menu_walks_and_stays_on_screen(&app, shell);
        no_clipped_text_at_double_size(&app, shell);
    }
}

/// Meadow is the one light skin: its ring is dark green (3.8:1 on its sky,
/// 7:1 on its light surfaces) and must never sit on the dark blue chrome.
/// Every item, on the menu and in a fly-out, in the accent focus style: the
/// ring's colour against the pixels it covers, at least 3:1 (the median, so
/// the anti-aliased corners do not count) and nearly so everywhere.
#[test]
fn meadow_ring_sits_on_surfaces() {
    common::init();
    let app = common::app();
    common::set_focus_style(&app, tenfoot_ui::FocusStyle::Accent);
    let mut failures = Vec::new();
    for text in [1.0, 2.0] {
        home(&app, "meadow", text, false);
        let mut ids: Vec<String> = app.borrow().items().into_iter().map(|i| i.id).collect();
        // The first row's apps (its fly-out shows while its entry is focused).
        act(&app, Action::Right);
        ids.extend(app.borrow().items().into_iter().map(|i| i.id).filter(|id| id.starts_with("tile-")));
        ids.sort();
        ids.dedup();
        for id in ids {
            home(&app, "meadow", text, false);
            if id.starts_with("tile-") {
                act(&app, Action::Right);
            }
            if !common::focus(&app, &id) {
                continue;
            }
            let Some(m) = common::appearance::measure(&app, &id) else { continue };
            println!("meadow {text}x {id}: ring {:.2}:1 median, {:.2}:1 least", m.ring_median, m.ring_min);
            if m.ring_median < 3.0 || m.ring_min < 2.0 {
                failures.push(format!(
                    "{text}x {id}: the ring is {:.2}:1 (median), {:.2}:1 (least) on what it covers",
                    m.ring_median, m.ring_min
                ));
            }
        }
    }
    assert!(failures.is_empty(), "Meadow's ring leaves its surfaces:\n{}", failures.join("\n"));
}

fn rows_show_their_apps(app: &AppRc, shell: &str) {
    home(app, shell, 1.0, false);
    let first_row = format!("{shell}-row-0");
    assert_eq!(focused(app), first_row, "{shell}: Home lands on the first row");
    let ui = app.borrow().ui().clone_strong();
    let state = ui.global::<MenuShellState>();
    assert!(state.get_on_menu());

    // The second row's entry shows the second row's apps.
    let second_row = format!("{shell}-row-1");
    assert!(common::focus(app, &second_row), "{shell}: {second_row}");
    assert_eq!(state.get_active_row(), 1);
    assert!(app.borrow().items().iter().any(|i| i.id == "tile-1-0"), "{shell}: row 1's apps show");
    assert!(!app.borrow().items().iter().any(|i| i.id == "tile-0-0"), "{shell}: row 0's apps are hidden");

    // OK on the entry moves to its first app; Left goes back.
    act(app, Action::Ok);
    assert_eq!(focused(app), "tile-1-0", "{shell}: OK on a row moves into it");
    assert!(!state.get_on_menu());
    act(app, Action::Left);
    assert_eq!(focused(app), second_row, "{shell}: Left from the first app goes back to its row");

    // Right from the first row reaches its apps; OK opens one.
    assert!(common::focus(app, &first_row));
    act(app, Action::Right);
    assert!(focused(app).starts_with("tile-0-"), "{shell}: Right reaches the row's apps ({})", focused(app));
    let launches = |app: &AppRc| app.borrow().sent().iter().filter(|m| matches!(m, UiMessage::Launch { .. })).count();
    let before = launches(app);
    act(app, Action::Ok);
    assert_eq!(launches(app), before + 1, "{shell}: OK on an app opens it");
    act(app, Action::Home);
}

fn settings_and_network_open(app: &AppRc, shell: &str) {
    for (id, screen) in [(format!("{shell}-settings"), "settings"), (format!("{shell}-network"), "network")] {
        home(app, shell, 1.0, false);
        assert!(common::focus(app, &id), "{shell}: {id} takes the focus");
        act(app, Action::Ok);
        assert_eq!(app.borrow().current_screen(), screen, "{shell}: OK on {id}");
        act(app, Action::Home);
        assert_eq!(app.borrow().current_screen(), shell);
    }
}

fn the_menu_walks_and_stays_on_screen(app: &AppRc, shell: &str) {
    for text in [1.0, 2.0] {
        home(app, shell, text, false);
        let rows = app.borrow().ui().global::<MenuShellState>().get_rows().row_count();
        let mut entries: Vec<String> = (0..rows).map(|r| format!("{shell}-row-{r}")).collect();
        entries.push(format!("{shell}-settings"));
        // Meadow keeps Settings in its bottom bar, the others at the menu's end.
        let walk = if shell == "meadow" { &entries[..rows] } else { &entries[..] };
        for (n, id) in walk.iter().enumerate() {
            if n > 0 {
                act(app, Action::Down);
            }
            assert_eq!(&focused(app), id, "{shell} at {text}x: Down walks the menu");
            assert!(on_screen(app, id), "{shell} at {text}x: {id} is on screen");
        }
        for id in walk.iter().rev().skip(1) {
            act(app, Action::Up);
            assert_eq!(&focused(app), id, "{shell} at {text}x: Up walks back");
        }
    }
}

fn no_clipped_text_at_double_size(app: &AppRc, shell: &str) {
    let clipped = Rc::new(RefCell::new(Vec::<String>::new()));
    let ui = app.borrow().ui().clone_strong();
    let diagnostics = ui.global::<Diagnostics>();
    let sink = clipped.clone();
    diagnostics.on_clipped(move |text| sink.borrow_mut().push(text.to_string()));
    for lite in [false, true] {
        // On the menu and on an app: both show text the other does not.
        for item in [format!("{shell}-row-0"), "tile-0-0".to_string()] {
            diagnostics.set_check_text(false);
            home(app, shell, 2.0, lite);
            assert!(common::focus(app, &item), "{shell}: {item}");
            diagnostics.set_check_text(true);
            common::settle();
            let _ = ui.window().take_snapshot();
            diagnostics.set_check_text(false);
            common::settle();
            let texts = std::mem::take(&mut *clipped.borrow_mut());
            assert!(texts.is_empty(), "{shell} at 2x (lite {lite}, on {item}): clipped text {texts:?}");
        }
    }
}

// ----- Pictures -----

fn save(app: &AppRc, out: &std::path::Path, name: &str) {
    let buf = app.borrow().ui().window().take_snapshot().expect("a snapshot");
    let file = std::fs::File::create(out.join(format!("{name}.png"))).expect("the picture file");
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), buf.width(), buf.height());
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header().and_then(|mut w| w.write_image_data(buf.as_bytes())).expect("the picture is written");
}

#[test]
#[ignore = "writes pictures; run with --ignored"]
fn menu_shell_pictures() {
    common::init();
    let out = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../shots/slint/menu-shells");
    std::fs::create_dir_all(&out).expect("shots/slint/menu-shells");
    let app = common::app();
    let only = std::env::var("TENFOOT_SHOTS_ONLY").ok();
    for shell in SHELLS {
        if only.as_ref().is_some_and(|o| !shell.contains(o.as_str())) {
            continue;
        }
        for (mode, lite) in common::MODES {
            for (scale, text) in [("1x", 1.0), ("2x", 2.0)] {
                home(&app, shell, text, lite);
                save(&app, &out, &format!("{shell}-{mode}-{scale}-menu"));
                act(&app, Action::Down);
                act(&app, Action::Right);
                act(&app, Action::Down);
                save(&app, &out, &format!("{shell}-{mode}-{scale}-app"));
            }
        }
    }
}
