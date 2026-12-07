//! Pictures of the Living Room in the states the shared screenshots do not
//! reach (a lower row, a wide row slid sideways, an app still open, the
//! network chip on Wi-Fi and focused, offline with a USB stick and no weather yet, a notice), for comparing with the
//! React screen. Ignored by default; run with
//!
//!   cargo test -p tenfoot-ui --lib living_room::states -- --ignored
//!
//! Pictures go to shots/slint/ (gitignored). Driven from inside the program:
//! nothing is sent to the desktop.

use std::path::{Path, PathBuf};
use std::time::Duration;

use i_slint_backend_testing::{TestingBackend, TestingBackendOptions, mock_elapsed_time};
use launcher_core::protocol::{ConnectionKind, DaemonMessage, NetworkStatus};
use slint::ComponentHandle;

use crate::app::{AppRc, Options};
use crate::data::{Row, rows_model, sample_rows};
use crate::skin::Display;
use crate::{HomeData, LivingRoomState};

fn settle() {
    for _ in 0..4 {
        mock_elapsed_time(Duration::from_millis(150));
        slint::platform::update_timers_and_animations();
    }
}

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

fn save(app: &AppRc, name: &str) {
    let out = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../shots/slint");
    std::fs::create_dir_all(&out).expect("shots/slint");
    let buf = app.borrow().ui().window().take_snapshot().expect("a snapshot");
    write_png(&out.join(format!("{name}.png")), &buf);
}

fn write_png(path: &Path, buf: &slint::SharedPixelBuffer<slint::Rgba8Pixel>) {
    let file = std::fs::File::create(path).expect("the picture file");
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), buf.width(), buf.height());
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header().and_then(|mut w| w.write_image_data(buf.as_bytes())).expect("the picture is written");
}

fn focus(app: &AppRc, id: &str) {
    assert!(app.borrow_mut().focus(id), "{id} can take the focus");
    settle();
}

fn display(app: &AppRc, text_scale: f64) {
    app.borrow_mut().set_display(Display { text_scale, reduce_motion: false, lite: false });
    settle();
    app.borrow_mut().refresh_focus(false);
    settle();
}

#[test]
#[ignore = "writes pictures; run with --ignored"]
fn living_room_states() {
    let _ = slint::platform::set_platform(Box::new(TestingBackend::new(TestingBackendOptions {
        mock_time: true,
        threading: false,
        renderer_name: Some("software".into()),
    })));
    let app = crate::offline_app(Options::default(), (1920, 1080)).expect("the window");
    settle();
    app.borrow_mut().set_home("living-room");
    settle();

    for (scale, text) in [("1x", 1.0), ("1.5x", 1.5)] {
        display(&app, text);
        // Down from the first row: the second row takes its place, the header steps back.
        focus(&app, "tile-1-0");
        save(&app, &format!("living-room-state-row2-{scale}"));
        // Up from the first row reaches the network chip, then Right Settings.
        focus(&app, "tile-0-0");
        app.borrow_mut().action(launcher_core::protocol::Action::Up);
        settle();
        assert_eq!(app.borrow().focused().as_deref(), Some(super::NETWORK));
        app.borrow_mut().action(launcher_core::protocol::Action::Right);
        settle();
        assert_eq!(app.borrow().focused().as_deref(), Some(super::SETTINGS));
        save(&app, &format!("living-room-state-settings-{scale}"));
    }
    display(&app, 1.0);

    // An app still open: the pill, and ", still open" for screen readers.
    app.borrow_mut().receive(DaemonMessage::Running { app_ids: vec!["roku".into()], background: vec![] });
    settle();
    focus(&app, "tile-0-1");
    save(&app, "living-room-state-running");
    app.borrow_mut().receive(DaemonMessage::Running { app_ids: vec![], background: vec![] });
    settle();

    // On Wi-Fi with the network chip focused.
    network(&app, ConnectionKind::Wifi, true);
    focus(&app, super::NETWORK);
    save(&app, "living-room-state-wifi-chip");

    // Offline, a USB stick, no weather yet, and a notice.
    network(&app, ConnectionKind::None, false);
    {
        let a = app.borrow();
        let home = a.ui().global::<HomeData>();
        home.set_usb(true);
        home.set_has_weather(false);
    }
    app.borrow_mut().receive(DaemonMessage::Notice { message: "YouTube did not open.".into() });
    settle();
    focus(&app, "tile-0-0");
    save(&app, "living-room-state-offline-notice");
    {
        let a = app.borrow();
        let home = a.ui().global::<HomeData>();
        home.set_usb(false);
        home.set_has_weather(true);
    }
    network(&app, ConnectionKind::Wired, true);

    // A wide row slides sideways only as far as the focused tile needs.
    let mut rows: Vec<Row> = sample_rows();
    let extra: Vec<_> = rows[1].tiles.clone();
    rows[0].tiles.retain(|t| !super::is_settings_tile(t));
    rows[0].tiles.extend(extra.into_iter().map(|mut t| {
        t.id.push_str("-again");
        t
    }));
    {
        let a = app.borrow();
        a.ui().global::<LivingRoomState>().set_rows(rows_model(a.ui(), &rows));
    }
    settle();
    app.borrow_mut().refresh_focus(false);
    focus(&app, "tile-0-0");
    for _ in 0..6 {
        app.borrow_mut().action(launcher_core::protocol::Action::Right);
        settle();
    }
    assert_eq!(app.borrow().focused().as_deref(), Some("tile-0-6"));
    save(&app, "living-room-state-wide-right");
    // Back one: the row stays where it is.
    app.borrow_mut().action(launcher_core::protocol::Action::Left);
    settle();
    assert_eq!(app.borrow().focused().as_deref(), Some("tile-0-5"));
    save(&app, "living-room-state-wide-back");
}
