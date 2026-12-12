//! Settings, This computer (brother, 9 December: Brave offered "in Setup and
//! in Settings"): Setup's rows of what this PC has, without Skip, with the
//! remote only. Offline, Setup's pretend daemon answers (Edge is there, Brave
//! is offered until it is added); nothing is installed.
//!
//!   cargo test -p tenfoot-ui --test this_computer

mod common;

use launcher_core::protocol::{Action, InstallChoice, SetupRequest, UiMessage};
use slint::{ComponentHandle, Model};
use tenfoot_ui::app::AppRc;
use tenfoot_ui::{ComputerState, SettingsState};

#[test]
fn this_computer() {
    common::init();
    brave_is_offered_in_settings_too();
}

fn act(app: &AppRc, action: Action) {
    app.borrow_mut().action(action);
    common::settle();
}

fn choose(app: &AppRc, id: &str) {
    assert!(common::focus(app, id), "{id} can take the focus");
    common::settle();
    act(app, Action::Ok);
}

fn focused(app: &AppRc) -> String {
    app.borrow().focused().unwrap_or_default()
}

fn view(app: &AppRc) -> String {
    app.borrow().ui().global::<SettingsState>().get_view().to_string()
}

/// The browser row's buttons: (focus id, words).
fn browser_actions(app: &AppRc) -> Vec<(String, String)> {
    let rows = app.borrow().ui().global::<ComputerState>().get_rows();
    let row = rows.iter().find(|r| r.name.contains("browser")).expect("the browser row");
    row.actions.iter().map(|a| (a.id.to_string(), a.text.to_string())).collect()
}

fn installs_sent(app: &AppRc) -> Vec<InstallChoice> {
    app.borrow()
        .sent()
        .into_iter()
        .filter_map(|m| match m {
            UiMessage::Setup { request: SetupRequest::Install { installer }, .. } => Some(installer),
            _ => None,
        })
        .collect()
}

fn brave_is_offered_in_settings_too() {
    let app = common::app();
    app.borrow_mut().show_view("settings", "list");
    common::settle();
    choose(&app, "settings-computer");
    assert_eq!(view(&app), "computer");
    assert!(
        app.borrow().sent().iter().any(|m| matches!(m, UiMessage::Setup { request: SetupRequest::SystemCheck, .. })),
        "the daemon is asked what this computer has"
    );

    // Edge is there, Helium is not: offered, and there is no Skip in Settings.
    let actions = browser_actions(&app);
    assert_eq!(actions, [("install-helium".to_string(), "Add Helium (blocks ads, recommended)".to_string())]);
    let rows = app.borrow().ui().global::<ComputerState>().get_rows();
    assert!(rows.iter().all(|r| r.actions.iter().all(|a| !a.id.starts_with("skip-"))), "no Skip here");

    // Added: the daemon installs it, the list is checked again and Helium is there.
    choose(&app, "install-helium");
    assert_eq!(installs_sent(&app), [InstallChoice::Helium]);
    assert!(browser_actions(&app).is_empty(), "Helium is there now: nothing more to add");
    let rows = app.borrow().ui().global::<ComputerState>().get_rows();
    let browser = rows.iter().find(|r| r.name.contains("browser")).expect("the browser row");
    assert!(browser.state.contains("Helium"), "{}", browser.state);

    // Back returns to the list, on the entry.
    act(&app, Action::Back);
    assert_eq!(view(&app), "list");
    assert_eq!(focused(&app), "settings-computer");
}
