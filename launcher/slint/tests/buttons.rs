//! The Buttons screen (Settings), driven like the remote on the offline link,
//! which keeps `input.json` in memory with the daemon's rules
//! (`launcher_core::buttons`). The daemon's raw presses are given as it sends
//! them (`setupEvent {rawPress}`); nothing reaches the desktop.
//!
//! - Settings lists it; Back closes it.
//! - "Press the button you want to use": OK and Back are recorded, not acted
//!   on; the new button is sent and shown; a button that does something else
//!   asks first; a locked key is refused with the reason and the capture keeps
//!   listening; a capture with no press ends after 10 s with nothing changed;
//!   Home always ends a capture and goes home, and the daemon leaves test mode.
//! - The voice button: a press with a release is "hold", without one "tap";
//!   a `voice` action from the daemon reaches the screen on top.
//! - Reset asks first, then sends `buttons {reset}`.
//! - The setup wizard's input test offers the voice step.
//!
//!   cargo test -p tenfoot-ui --test buttons
//!   cargo test -p tenfoot-ui --test buttons -- --ignored    # pictures at 1x and 2x text

mod common;

use std::path::PathBuf;
use std::time::Duration;

use i_slint_backend_testing::mock_elapsed_time;
use launcher_core::buttons::VoiceMode;
use launcher_core::protocol::{Action, ButtonsRequest, DaemonMessage, RawPress, SetupEvent, SetupRequest, UiMessage};
use slint::ComponentHandle;
use tenfoot_ui::ButtonsState;
use tenfoot_ui::app::AppRc;

#[test]
fn buttons() {
    common::init();
    settings_opens_it_and_back_closes_it();
    a_new_button_for_an_action();
    a_button_that_does_something_else_asks_first();
    locked_keys_are_refused_and_listening_goes_on();
    nothing_pressed_changes_nothing();
    the_countdown_ticks_only_while_listening();
    home_ends_a_capture();
    the_voice_button_hold_and_tap();
    holding_esc_for_home_can_be_switched_off();
    reset_asks_first();
    the_setup_wizard_offers_the_voice_step();
}

// ----- Helpers -----

fn act(app: &AppRc, action: Action) {
    app.borrow_mut().action(action);
    common::settle();
}

fn choose(app: &AppRc, id: &str) {
    assert!(common::focus(app, id), "{id} can take the focus");
    act(app, Action::Ok);
}

fn focused(app: &AppRc) -> String {
    app.borrow().focused().unwrap_or_default()
}

fn view(app: &AppRc) -> String {
    app.borrow().ui().global::<ButtonsState>().get_view().to_string()
}

fn message(app: &AppRc) -> String {
    app.borrow().ui().global::<ButtonsState>().get_message().to_string()
}

fn press(app: &AppRc, device: &str, button: &str, released: bool) {
    let press = RawPress { device_id: device.into(), button: button.into(), action: None, released };
    app.borrow_mut().receive(DaemonMessage::SetupEvent { event: SetupEvent::RawPress { press } });
    common::settle();
}

fn sent_buttons(app: &AppRc) -> Vec<ButtonsRequest> {
    app.borrow()
        .sent()
        .into_iter()
        .filter_map(|m| match m {
            UiMessage::Buttons(r) => Some(r),
            _ => None,
        })
        .collect()
}

fn test_mode(app: &AppRc) -> Option<bool> {
    app.borrow().sent().into_iter().rev().find_map(|m| match m {
        UiMessage::Setup { request: SetupRequest::InputTest { on }, .. } => Some(on),
        _ => None,
    })
}

fn open() -> AppRc {
    let app = common::app();
    app.borrow_mut().show_view("buttons", "");
    common::settle();
    app.borrow_mut().refresh_focus(false);
    app
}

/// The row of an action: `buttons-action-<i>` in `ASSIGNABLE` order.
fn row(action: Action) -> String {
    let i = launcher_core::buttons::ASSIGNABLE.iter().position(|a| *a == action).expect("assignable");
    format!("buttons-action-{i}")
}

fn row_text(app: &AppRc, action: Action) -> String {
    let i = launcher_core::buttons::ASSIGNABLE.iter().position(|a| *a == action).expect("assignable");
    let rows = app.borrow().ui().global::<ButtonsState>().get_rows();
    slint::Model::row_data(&rows, i).map(|r| r.buttons.to_string()).unwrap_or_default()
}

// ----- Scenarios -----

fn settings_opens_it_and_back_closes_it() {
    let app = common::app();
    app.borrow_mut().show_view("settings", "list");
    common::settle();
    choose(&app, "settings-buttons");
    assert_eq!(app.borrow().current_screen(), "buttons");
    assert_eq!(focused(&app), "buttons-back");
    assert_eq!(sent_buttons(&app), [ButtonsRequest::Get]);
    assert!(row_text(&app, Action::Voice).contains("Search key"), "the default voice codes");
    act(&app, Action::Back);
    assert_eq!(app.borrow().current_screen(), "settings");
}

fn a_new_button_for_an_action() {
    let app = open();
    choose(&app, &row(Action::Menu));
    assert_eq!(view(&app), "capture");
    assert_eq!(test_mode(&app), Some(true), "the daemon sends raw presses");
    assert_eq!(focused(&app), "buttons-cancel");
    // OK and Back are recorded, not acted on.
    act(&app, Action::Back);
    act(&app, Action::Ok);
    assert_eq!((app.borrow().current_screen(), view(&app).as_str()), ("buttons", "capture"));
    // The F5 key does nothing today: it is taken at once.
    press(&app, "keyboard", "key:116", false);
    assert_eq!(view(&app), "list");
    assert_eq!(test_mode(&app), Some(false));
    assert_eq!(
        sent_buttons(&app).last(),
        Some(&ButtonsRequest::Set { device: "keyboard".into(), button: "key:116".into(), to: Some(Action::Menu) })
    );
    assert_eq!(message(&app), "The F5 key now does Menu.");
    assert!(row_text(&app, Action::Menu).contains("F5 key"), "{}", row_text(&app, Action::Menu));
    assert_eq!(focused(&app), row(Action::Menu));
    // The arrows act again.
    act(&app, Action::Up);
    assert_ne!(focused(&app), row(Action::Menu));
}

fn a_button_that_does_something_else_asks_first() {
    let app = open();
    choose(&app, &row(Action::Menu));
    // Backspace is a Back key today.
    press(&app, "keyboard", "key:8", false);
    assert_eq!(view(&app), "confirm");
    assert_eq!(focused(&app), "buttons-yes");
    let text = app.borrow().ui().global::<ButtonsState>().get_confirm_text().to_string();
    assert!(text.contains("Backspace key does Back now"), "{text}");
    // Back on the question keeps it.
    act(&app, Action::Back);
    assert_eq!(view(&app), "list");
    assert!(!sent_buttons(&app).iter().any(|r| matches!(r, ButtonsRequest::Set { .. })));
    // Yes changes it.
    choose(&app, &row(Action::Menu));
    press(&app, "keyboard", "key:8", false);
    act(&app, Action::Ok);
    assert!(row_text(&app, Action::Menu).contains("Backspace"));
    assert!(!row_text(&app, Action::Back).contains("Backspace"));
}

fn locked_keys_are_refused_and_listening_goes_on() {
    let app = open();
    choose(&app, &row(Action::Voice));
    press(&app, "keyboard", "key:27", false);
    assert_eq!(view(&app), "capture");
    let hint = app.borrow().ui().global::<ButtonsState>().get_capture_hint().to_string();
    assert!(hint.contains("Escape key always means Back"), "{hint}");
    press(&app, "xinput-0", "dpadUp", false);
    assert_eq!(view(&app), "capture");
    // A controller's last OK button.
    press(&app, "xinput-0", "a", false);
    let hint = app.borrow().ui().global::<ButtonsState>().get_capture_hint().to_string();
    assert!(hint.contains("last OK"), "{hint}");
    // A controller button that is free is taken, for that controller.
    press(&app, "xinput-0", "x", false);
    assert_eq!(view(&app), "list");
    assert_eq!(app.borrow().ui().global::<ButtonsState>().get_device(), "xinput-0");
    assert!(row_text(&app, Action::Voice).contains("Controller X"));
}

fn nothing_pressed_changes_nothing() {
    let app = open();
    choose(&app, &row(Action::Stop));
    for _ in 0..11 {
        mock_elapsed_time(Duration::from_secs(1));
        slint::platform::update_timers_and_animations();
    }
    common::settle();
    assert_eq!(view(&app), "list");
    assert_eq!(message(&app), "No button was pressed, so nothing changed.");
    assert_eq!(test_mode(&app), Some(false));
    assert_eq!(focused(&app), row(Action::Stop));
    assert!(!sent_buttons(&app).iter().any(|r| matches!(r, ButtonsRequest::Set { .. })));
}

/// The capture card counts down once a second (a text update, redesign
/// §3.6) and stops when the capture ends: nothing ticks on an idle screen.
fn the_countdown_ticks_only_while_listening() {
    let app = open();
    let countdown = |app: &AppRc| app.borrow().ui().global::<ButtonsState>().get_countdown().to_string();
    choose(&app, &row(Action::Stop));
    assert_eq!(countdown(&app), "10");
    for _ in 0..3 {
        mock_elapsed_time(Duration::from_secs(1));
        slint::platform::update_timers_and_animations();
    }
    assert_eq!(countdown(&app), "7");
    // OK is recorded as a press while listening, so the capture ends by
    // running out of time.
    for _ in 0..8 {
        mock_elapsed_time(Duration::from_secs(1));
        slint::platform::update_timers_and_animations();
    }
    common::settle();
    assert_eq!(view(&app), "list");
    assert_eq!(countdown(&app), "", "the countdown stopped with the capture");
}

fn home_ends_a_capture() {
    let app = open();
    choose(&app, &row(Action::Menu));
    act(&app, Action::Home);
    assert_eq!(app.borrow().current_screen(), app.borrow().home_screen());
    assert_eq!(test_mode(&app), Some(false), "the daemon leaves test mode");
    // A press that arrives late changes nothing.
    press(&app, "keyboard", "key:116", false);
    assert!(!sent_buttons(&app).iter().any(|r| matches!(r, ButtonsRequest::Set { .. })));
    // The arrows work at home.
    let before = focused(&app);
    act(&app, Action::Right);
    assert_ne!(focused(&app), before);
}

/// Saturday item 8: "Hold Esc or Back to go home", on by default, off and on
/// again with OK; the daemon's answer turns the switch.
fn holding_esc_for_home_can_be_switched_off() {
    let app = open();
    let on = || app.borrow().ui().global::<tenfoot_ui::ButtonsState>().get_hold_home();
    assert!(on(), "on by default");
    choose(&app, "buttons-hold-home");
    assert_eq!(sent_buttons(&app).last(), Some(&ButtonsRequest::HoldForHome { on: false }));
    assert!(!on());
    choose(&app, "buttons-hold-home");
    assert_eq!(sent_buttons(&app).last(), Some(&ButtonsRequest::HoldForHome { on: true }));
    assert!(on());
}

fn the_voice_button_hold_and_tap() {
    let app = open();
    choose(&app, "buttons-voice");
    assert_eq!(view(&app), "capture");
    press(&app, "keyboard", "key:117", false);
    // Repeats of the held key change nothing; the release says "hold".
    press(&app, "keyboard", "key:117", false);
    press(&app, "keyboard", "key:117", true);
    assert_eq!(view(&app), "list");
    let sent = sent_buttons(&app);
    assert!(sent.contains(&ButtonsRequest::Set {
        device: "keyboard".into(),
        button: "key:117".into(),
        to: Some(Action::Voice)
    }));
    assert_eq!(sent.last(), Some(&ButtonsRequest::VoiceMode { mode: VoiceMode::Hold }));
    assert_eq!(app.borrow().ui().global::<ButtonsState>().get_voice_mode(), "hold");
    assert!(app.borrow().ui().global::<ButtonsState>().get_voice_buttons().contains("F6 key"));
    assert_eq!(focused(&app), "buttons-voice");

    // A remote code with no release: tap, after the wait.
    choose(&app, "buttons-voice");
    press(&app, "keyboard", "hid:12:205", false);
    for _ in 0..3 {
        mock_elapsed_time(Duration::from_secs(1));
        slint::platform::update_timers_and_animations();
    }
    common::settle();
    assert_eq!(view(&app), "list");
    assert_eq!(sent_buttons(&app).last(), Some(&ButtonsRequest::VoiceMode { mode: VoiceMode::Tap }));
    assert!(app.borrow().ui().global::<ButtonsState>().get_voice_buttons().contains("Remote button 12:205"));

    // The mode can be changed by hand.
    choose(&app, "buttons-voice-mode-hold");
    assert_eq!(app.borrow().ui().global::<ButtonsState>().get_voice_mode(), "hold");

    // A voice action from the daemon goes through the core without moving anything.
    let before = focused(&app);
    app.borrow_mut().receive(DaemonMessage::Input { action: Action::Voice });
    app.borrow_mut().receive(DaemonMessage::Input { action: Action::VoiceEnd });
    common::settle();
    assert_eq!(focused(&app), before);
}

fn reset_asks_first() {
    let app = open();
    choose(&app, "buttons-reset");
    assert_eq!(view(&app), "confirm");
    assert_eq!(focused(&app), "buttons-no", "the safe answer first");
    act(&app, Action::Ok);
    assert_eq!(view(&app), "list");
    assert!(!sent_buttons(&app).iter().any(|r| matches!(r, ButtonsRequest::Reset { .. })));
    choose(&app, "buttons-reset");
    choose(&app, "buttons-yes");
    assert_eq!(sent_buttons(&app).last(), Some(&ButtonsRequest::Reset { device: Some("keyboard".into()) }));
    assert_eq!(message(&app), "The buttons work as they came again.");
    assert_eq!(focused(&app), "buttons-reset");
}

fn the_setup_wizard_offers_the_voice_step() {
    let app = common::app();
    app.borrow_mut().show_view("setup", "input");
    // The wizard's offline answers arrive on timers.
    for _ in 0..6 {
        common::settle();
        app.borrow_mut().refresh_focus(false);
    }
    if !common::focus(&app, "input-voice") {
        let ids: Vec<String> = app.borrow().items().into_iter().map(|i| i.id).collect();
        panic!("no voice step in the input test: {ids:?}");
    }
    act(&app, Action::Ok);
    assert_eq!(app.borrow().current_screen(), "buttons");
    assert_eq!(view(&app), "capture");
    act(&app, Action::Home);
}

// ----- Pictures -----

#[test]
#[ignore = "writes pictures; run with --ignored"]
fn pictures() {
    common::init();
    let out = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../shots/slint/buttons");
    std::fs::create_dir_all(&out).expect("shots/slint/buttons");
    let app = common::app();
    let save = |name: &str| {
        let buf = app.borrow().ui().window().take_snapshot().expect("a snapshot");
        let file = std::fs::File::create(out.join(format!("buttons-{name}.png"))).expect("the file");
        let mut enc = png::Encoder::new(std::io::BufWriter::new(file), buf.width(), buf.height());
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        enc.write_header().and_then(|mut w| w.write_image_data(buf.as_bytes())).expect("written");
    };
    for view in tenfoot_ui::screens::buttons::VIEWS {
        for (scale, text) in [("1x", 1.0), ("2x", 2.0)] {
            common::show(&app, "buttons", view, common::display(false, text));
            let name = if view.is_empty() { "list" } else { view };
            save(&format!("{name}-{scale}"));
            if view.is_empty() {
                common::focus(&app, &row(Action::Voice));
                save(&format!("list-actions-{scale}"));
            }
            app.borrow_mut().action(Action::Home);
        }
    }
}
