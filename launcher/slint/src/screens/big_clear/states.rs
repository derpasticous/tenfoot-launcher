//! Pictures of Big & Clear in the states the shared screenshots do not reach
//! (Settings focused, a long line with the "more" arrows, an app in use,
//! the network chip on Wi-Fi and focused, offline with a USB stick, a notice). Ignored by default; run with
//!
//!   cargo test -p tenfoot-ui --lib big_clear::states -- --ignored
//!
//! Pictures go to shots/slint/ (gitignored). Driven from inside the program:
//! nothing is sent to the desktop.

use std::path::PathBuf;
use std::time::Duration;

use i_slint_backend_testing::{TestingBackend, TestingBackendOptions, mock_elapsed_time};
use launcher_core::protocol::{Action, ConnectionKind, DaemonMessage, NetworkStatus};
use slint::ComponentHandle;

use crate::BigClearState;
use crate::HomeData;
use crate::app::{AppRc, Options};
use crate::data::{line_model, sample_rows};
use crate::skin::Display;

/// A `network` message from the daemon (the chip's icon and words).
fn network(app: &AppRc, kind: ConnectionKind, internet: bool) {
    let wifi = kind == ConnectionKind::Wifi;
    let status = NetworkStatus {
        kind,
        internet,
        ssid: wifi.then(|| "Home-5G".into()),
        signal: wifi.then_some(55),
        wifi_adapter: true,
    };
    app.borrow_mut().receive(DaemonMessage::Network { status });
    settle();
}

fn settle() {
    for _ in 0..4 {
        mock_elapsed_time(Duration::from_millis(150));
        slint::platform::update_timers_and_animations();
    }
}

fn save(app: &AppRc, name: &str) {
    let out = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../shots/slint");
    std::fs::create_dir_all(&out).expect("shots/slint");
    let buf = app.borrow().ui().window().take_snapshot().expect("a snapshot");
    let file = std::fs::File::create(out.join(format!("{name}.png"))).expect("the picture file");
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), buf.width(), buf.height());
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header().and_then(|mut w| w.write_image_data(buf.as_bytes())).expect("the picture is written");
}

fn press(app: &AppRc, action: Action) {
    app.borrow_mut().action(action);
    settle();
}

#[test]
#[ignore = "writes pictures; run with --ignored"]
fn big_clear_states() {
    let _ = slint::platform::set_platform(Box::new(TestingBackend::new(TestingBackendOptions {
        mock_time: true,
        threading: false,
        renderer_name: Some("software".into()),
    })));
    let app = crate::offline_app(Options::default(), (1920, 1080)).expect("the window");
    settle();
    app.borrow_mut().set_home("big-clear");
    settle();
    app.borrow_mut().refresh_focus(true);
    settle();

    for (scale, text) in [("1x", 1.0), ("1.5x", 1.5)] {
        app.borrow_mut().set_display(Display { text_scale: text, reduce_motion: false, lite: false });
        settle();
        app.borrow_mut().refresh_focus(false);
        settle();
        // Up from the line reaches the network chip, then Right Settings, top right.
        assert!(app.borrow_mut().focus("tile-0"));
        settle();
        press(&app, Action::Up);
        assert_eq!(app.borrow().focused().as_deref(), Some(super::NETWORK));
        press(&app, Action::Right);
        assert_eq!(app.borrow().focused().as_deref(), Some(super::SETTINGS));
        save(&app, &format!("big-clear-state-settings-{scale}"));
        press(&app, Action::Down);
        assert!(app.borrow().focused().is_some_and(|f| f.starts_with("tile-")));
    }
    app.borrow_mut().set_display(Display { text_scale: 1.0, reduce_motion: false, lite: false });
    settle();

    // An app in use.
    app.borrow_mut().receive(DaemonMessage::Running { app_ids: vec!["roku".into()], background: vec![] });
    settle();
    assert!(app.borrow_mut().focus("tile-1"));
    settle();
    save(&app, "big-clear-state-in-use");
    app.borrow_mut().receive(DaemonMessage::Running { app_ids: vec![], background: vec![] });
    settle();

    // On Wi-Fi with the network chip focused.
    network(&app, ConnectionKind::Wifi, true);
    assert!(app.borrow_mut().focus(super::NETWORK));
    settle();
    save(&app, "big-clear-state-wifi-chip");

    // Offline with a USB stick, and a notice in the weather's place.
    network(&app, ConnectionKind::None, false);
    app.borrow().ui().global::<HomeData>().set_usb(true);
    app.borrow_mut().receive(DaemonMessage::Notice { message: "YouTube did not open.".into() });
    settle();
    save(&app, "big-clear-state-offline-notice");
    app.borrow().ui().global::<HomeData>().set_usb(false);
    network(&app, ConnectionKind::Wired, true);

    // A long line: the line jumps to keep the focused tile in view, and the arrows show.
    // (One group: the screen's own line, which focus_changed reads, still holds the sample.)
    let mut rows = sample_rows();
    let more: Vec<_> = rows.iter().flat_map(|r| r.tiles.clone()).collect();
    rows.truncate(1);
    rows[0].tiles.extend(more);
    {
        let a = app.borrow();
        let state = a.ui().global::<BigClearState>();
        state.set_line(line_model(a.ui(), &rows));
        state.set_groups(0);
    }
    settle();
    app.borrow_mut().refresh_focus(false);
    assert!(app.borrow_mut().focus("tile-0"));
    settle();
    for _ in 0..6 {
        press(&app, Action::Right);
    }
    save(&app, "big-clear-state-long-line");
}
