//! Settings when the daemon's answer never comes (review of 12 December
//! 2026: IPC, keyboard, Settings, Setup). The pipe link drops what is sent
//! while the daemon is away, so a screen that waits for an answer must stop
//! waiting when the link drops or after a while:
//!
//! - #1: a new code or its removal left unanswered never locks the code
//!   view; a new visit to Settings types the code as usual.
//! - #5: This computer is never left "busy" by an install or a check that
//!   was not answered.
//! - #8: how an app fills the screen is saved from the app as it is now, and
//!   a refused save shows the app as it is on disk again.
//! - #11: a switch shown before the daemon confirms it goes back to what is
//!   saved when the link drops or the save fails; two quick presses turn it
//!   twice.
//!
//!   cargo test -p tenfoot-ui --test settings_link

mod common;

use std::cell::RefCell;
use std::collections::VecDeque;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

use i_slint_backend_testing::mock_elapsed_time;
use launcher_core::config::{ConfigPaths, OnScreenKeyboard};
use launcher_core::protocol::{
    Action, ComponentId, ComponentStatus, ConfigFile, DaemonMessage, InstallChoice, InstallStage, SetupEvent,
    SetupRequest, UiMessage,
};
use slint::{ComponentHandle, Model};
use tenfoot_ui::app::{App, AppRc, Options};
use tenfoot_ui::link::Inbox;
use tenfoot_ui::link::offline::{OfflineLink, Replies};
use tenfoot_ui::{AppWindow, ComputerState, SettingsState};

// ----- Helpers -----

fn act(app: &AppRc, action: Action) {
    app.borrow_mut().action(action);
    common::settle();
}

fn choose(app: &AppRc, id: &str) {
    assert!(common::focus(app, id), "{id} can take the focus on {}", app.borrow().current_screen());
    common::settle();
    act(app, Action::Ok);
}

fn view(app: &AppRc) -> String {
    app.borrow().ui().global::<SettingsState>().get_view().to_string()
}

fn code_status(app: &AppRc) -> String {
    app.borrow().ui().global::<SettingsState>().get_code_status().to_string()
}

fn type_code(app: &AppRc, code: &str) {
    const DIGITS: [Action; 10] = [
        Action::Digit0,
        Action::Digit1,
        Action::Digit2,
        Action::Digit3,
        Action::Digit4,
        Action::Digit5,
        Action::Digit6,
        Action::Digit7,
        Action::Digit8,
        Action::Digit9,
    ];
    for c in code.chars() {
        act(app, DIGITS[c.to_digit(10).expect("a digit") as usize]);
    }
}

/// Mock time passes (the screens' own waits run out).
fn wait(_app: &AppRc, how_long: Duration) {
    mock_elapsed_time(how_long);
    slint::platform::update_timers_and_animations();
    common::settle();
}

fn offline(replies: &Replies) -> AppRc {
    common::init();
    let app = tenfoot_ui::offline_app_with(Options::default(), common::SIZE, replies.clone()).expect("the window");
    common::settle();
    app
}

/// A window that talks to a daemon (not offline), with its own config
/// folder; the scripted link stands in for the daemon.
fn online(replies: &Replies, name: &str) -> (AppRc, ConfigPaths) {
    common::init();
    let root: PathBuf = std::env::temp_dir().join(format!("tenfoot-settings-link-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let paths = ConfigPaths::new(&root);
    std::fs::create_dir_all(paths.apps_dir()).expect("the apps folder");
    let ui = AppWindow::new().expect("the window");
    ui.window().set_size(slint::PhysicalSize::new(common::SIZE.0, common::SIZE.1));
    ui.show().expect("shown");
    let inbox: Inbox = Rc::new(RefCell::new(VecDeque::new()));
    let link = Box::new(OfflineLink::scripted(inbox.clone(), 1.0, false, false, replies.clone()));
    let options = Options {
        config_dir: Some(root),
        weather_get: Some(|_| Err("no weather in tests".into())),
        ..Options::default()
    };
    let app = App::new(ui, options, link, inbox);
    app.borrow_mut().start();
    common::settle();
    (app, paths)
}

fn last_setup_id(app: &AppRc) -> u64 {
    app.borrow()
        .sent()
        .iter()
        .rev()
        .find_map(|m| match m {
            UiMessage::Setup { id, .. } => Some(*id),
            _ => None,
        })
        .expect("a setup request")
}

fn idle(app: &AppRc) -> bool {
    app.borrow().ui().global::<ComputerState>().get_idle()
}

fn checks_sent(app: &AppRc) -> usize {
    app.borrow()
        .sent()
        .iter()
        .filter(|m| matches!(m, UiMessage::Setup { request: SetupRequest::SystemCheck, .. }))
        .count()
}

// ----- #1: the code view -----

/// Starts a new code (5678) the daemon never answers.
fn unanswered_new_code(app: &AppRc, replies: &Replies) {
    app.borrow_mut().show_view("settings", "code-asks");
    common::settle();
    replies.push("setup", vec![]);
    choose(app, "code-new");
    type_code(app, "5678");
    type_code(app, "5678");
    assert_eq!(view(app), "code-asks");
    assert_eq!(code_status(app), "Saving the new code…");
}

#[test]
fn a_dropped_link_does_not_lock_the_code_view() {
    let replies = Replies::default();
    let app = offline(&replies);
    unanswered_new_code(&app, &replies);

    app.borrow_mut().link_lost();
    common::settle();
    assert!(code_status(&app).contains("did not answer"), "{}", code_status(&app));

    // The code can be chosen again (the offline link answers this time).
    choose(&app, "code-new");
    type_code(&app, "5678");
    type_code(&app, "5678");
    assert_eq!(code_status(&app), "The new code is saved.");
}

#[test]
fn an_unanswered_code_stops_waiting() {
    let replies = Replies::default();
    let app = offline(&replies);
    unanswered_new_code(&app, &replies);

    wait(&app, Duration::from_secs(31));
    assert!(code_status(&app).contains("did not answer"), "{}", code_status(&app));
}

#[test]
fn a_new_visit_types_the_code_while_a_save_is_unanswered() {
    let replies = Replies::default();
    let app = offline(&replies);
    unanswered_new_code(&app, &replies);

    app.borrow_mut().show_view("settings", "");
    common::settle();
    assert_eq!(view(&app), "code");
    type_code(&app, "1234");
    assert_eq!(view(&app), "list", "the right code opens Settings");
}

// ----- #5: This computer -----

/// This computer with Brave missing, and Brave being added with no answer.
fn adding_brave(app: &AppRc, replies: &Replies) {
    replies.push("setup", vec![]);
    app.borrow_mut().show_view("settings", "computer");
    common::settle();
    let id = last_setup_id(app);
    let browser = ComponentStatus {
        id: ComponentId::Browser,
        present: false,
        detail: None,
        path: None,
        download_mb: None,
        installers: vec![InstallChoice::Brave],
    };
    app.borrow_mut().receive(DaemonMessage::setup_ok(id, &vec![browser]));
    common::settle();
    replies.push("setup", vec![]);
    choose(app, "install-brave");
    assert!(!idle(app), "Brave is being added");
}

#[test]
fn a_dropped_link_frees_this_computer() {
    let replies = Replies::default();
    let (app, _paths) = online(&replies, "drop");
    adding_brave(&app, &replies);

    app.borrow_mut().link_lost();
    common::settle();
    assert!(idle(&app), "nothing waits for the lost install");
    let before = checks_sent(&app);
    choose(&app, "computer-check");
    assert_eq!(checks_sent(&app), before + 1, "Check works again");
}

#[test]
fn an_install_with_no_answer_ends() {
    let replies = Replies::default();
    let (app, _paths) = online(&replies, "install");
    adding_brave(&app, &replies);

    wait(&app, Duration::from_secs(14 * 60));
    assert!(!idle(&app), "an install may take a while");
    wait(&app, Duration::from_secs(61));
    assert!(idle(&app), "after 15 minutes it is given up");
}

/// The install given up after 15 minutes may still be running on a slow PC
/// (review of 12 December, fixes #5): its progress makes the view busy again,
/// so the same install is not started twice, and its end frees it and checks.
#[test]
fn an_install_given_up_on_is_followed_when_it_reports() {
    let replies = Replies::default();
    let (app, _paths) = online(&replies, "install-late");
    adding_brave(&app, &replies);
    wait(&app, Duration::from_secs(15 * 60 + 1));
    assert!(idle(&app), "given up after 15 minutes");
    let progress = |stage| DaemonMessage::SetupEvent {
        event: SetupEvent::InstallProgress { installer: InstallChoice::Brave, stage, message: String::new() },
    };
    app.borrow_mut().receive(progress(InstallStage::Installing));
    common::settle();
    assert!(!idle(&app), "the install still running keeps the view busy");
    let before = checks_sent(&app);
    replies.push("setup", vec![]);
    app.borrow_mut().receive(progress(InstallStage::Done));
    common::settle();
    assert!(idle(&app), "its end frees the view");
    assert_eq!(checks_sent(&app), before + 1, "and this computer is checked again");
}

#[test]
fn a_check_with_no_answer_ends() {
    let replies = Replies::default();
    let (app, _paths) = online(&replies, "check");
    replies.push("setup", vec![]);
    app.borrow_mut().show_view("settings", "computer");
    common::settle();
    wait(&app, Duration::from_secs(31));
    let lines = app.borrow().ui().global::<ComputerState>().get_lines();
    assert!(lines.iter().any(|l| l.text.contains("did not finish")), "the check is said to have failed");
}

// ----- #8: how an app fills the screen -----

fn write_app(paths: &ConfigPaths, name: &str) {
    let json = format!(
        r#"{{"schema":1,"id":"stremio","name":"{name}","launch":{{"kind":"program","command":"stremio.exe"}}}}"#
    );
    std::fs::write(paths.app_file("stremio"), json).expect("the app file");
}

fn shown_mode(app: &AppRc) -> String {
    let apps = app.borrow().ui().global::<SettingsState>().get_apps();
    apps.iter().find(|a| a.id == "stremio").map(|a| a.mode.to_string()).expect("Stremio is listed")
}

#[test]
fn a_fullscreen_change_saves_the_app_as_it_is_now() {
    let replies = Replies::default();
    let (app, paths) = online(&replies, "fullscreen");
    write_app(&paths, "Stremio");
    app.borrow_mut().show_view("settings", "general");
    common::settle();

    // Renamed elsewhere while General is open.
    write_app(&paths, "Stremio TV");
    app.borrow_mut().receive(DaemonMessage::ConfigChanged { what: ConfigFile::Apps });
    common::settle();

    replies.push("saveApp", vec![]);
    choose(&app, "general-fullscreen-stremio-sendF11");
    let saved = app.borrow().sent().iter().rev().find_map(|m| match m {
        UiMessage::SaveApp { app } => Some(app.clone()),
        _ => None,
    });
    let saved = saved.expect("the app is saved");
    assert_eq!(saved.name, "Stremio TV", "the rename is kept");
    assert_eq!(shown_mode(&app), "sendF11", "shown before the answer");

    // The daemon writes the file and says so: the list is the file's.
    let json = serde_json::to_string(&saved).expect("the app as JSON");
    std::fs::write(paths.app_file("stremio"), json).expect("the app file");
    app.borrow_mut().receive(DaemonMessage::ConfigChanged { what: ConfigFile::Apps });
    common::settle();
    assert_eq!(shown_mode(&app), "sendF11");
}

#[test]
fn a_refused_fullscreen_change_is_undone() {
    let replies = Replies::default();
    let (app, paths) = online(&replies, "refused");
    write_app(&paths, "Stremio");
    app.borrow_mut().show_view("settings", "general");
    common::settle();
    assert_eq!(shown_mode(&app), "auto");

    let refusal = "There was a problem saving the app Stremio: the disk is full".to_string();
    replies.push("saveApp", vec![DaemonMessage::Notice { message: refusal }]);
    choose(&app, "general-fullscreen-stremio-sendF11");
    assert_eq!(shown_mode(&app), "auto", "the app as it is on disk");
}

// ----- #11: switches shown before the daemon confirms them -----

#[test]
fn two_quick_presses_turn_a_switch_twice() {
    let replies = Replies::default();
    let app = offline(&replies);
    app.borrow_mut().show_view("settings", "widgets");
    common::settle();
    replies.push("uiSettings", vec![]);
    replies.push("uiSettings", vec![]);
    choose(&app, "widgets-now-playing");
    choose(&app, "widgets-now-playing");
    let sent: Vec<Option<bool>> = app
        .borrow()
        .sent()
        .iter()
        .filter_map(|m| match m {
            UiMessage::UiSettings { show_now_playing: Some(on), .. } => Some(Some(*on)),
            _ => None,
        })
        .collect();
    assert_eq!(sent, [Some(true), Some(false)]);
}

#[test]
fn unconfirmed_switches_go_back_when_the_link_drops() {
    let replies = Replies::default();
    let app = offline(&replies);
    let s = |app: &AppRc| {
        let a = app.borrow();
        let s = a.ui().global::<SettingsState>();
        (s.get_show_now_playing(), s.get_keyboard().to_string(), s.get_asks_look(), s.get_unit().to_string())
    };
    let saved = s(&app);

    app.borrow_mut().show_view("settings", "widgets");
    common::settle();
    replies.push("uiSettings", vec![]);
    choose(&app, "widgets-now-playing");
    app.borrow_mut().show_view("settings", "list");
    common::settle();
    replies.push("uiSettings", vec![]);
    choose(&app, "settings-keyboard-off");
    app.borrow_mut().show_view("settings", "code-asks");
    common::settle();
    replies.push("uiSettings", vec![]);
    choose(&app, "asks-look");
    app.borrow_mut().show_view("settings", "general");
    common::settle();
    replies.push("weather", vec![]);
    choose(&app, "general-unit-celsius");
    assert_ne!(s(&app), saved, "the choices show at once");

    app.borrow_mut().link_lost();
    common::settle();
    assert_eq!(s(&app), saved, "what is saved shows again");
}

#[test]
fn a_failed_save_shows_the_saved_keyboard() {
    let replies = Replies::default();
    let app = offline(&replies);
    app.borrow_mut().show_view("settings", "list");
    common::settle();
    let keyboard = |app: &AppRc| app.borrow().ui().global::<SettingsState>().get_keyboard().to_string();
    let saved = keyboard(&app);
    assert_eq!(saved, tenfoot_ui::core::keyboard::value_of(OnScreenKeyboard::default()));
    replies.push(
        "uiSettings",
        vec![DaemonMessage::Notice { message: "The settings could not be saved (the disk is full).".into() }],
    );
    choose(&app, "settings-keyboard-off");
    assert_eq!(keyboard(&app), saved);
}
