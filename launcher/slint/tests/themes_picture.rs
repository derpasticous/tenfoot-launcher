//! Saturday item 10: your own picture as the background, in Themes, with the
//! remote only. The offline link lists sample folders (nothing on disk is
//! read) and answers `theme wallpaper` as the daemon does.
//!
//!   cargo test -p tenfoot-ui --test themes_picture

mod common;

use launcher_core::protocol::{Action, ThemeRequest, UiMessage};
use slint::{ComponentHandle, Model};
use tenfoot_ui::ThemesState;
use tenfoot_ui::app::AppRc;

#[test]
fn themes_picture() {
    common::init();
    own_picture_chosen_with_the_remote();
    unsaved_colours_are_never_thrown_away();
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

fn entries(app: &AppRc) -> Vec<String> {
    let list = app.borrow().ui().global::<ThemesState>().get_browser().entries;
    list.iter().map(|e| format!("{} {}", e.action, e.name)).collect()
}

fn wallpapers_sent(app: &AppRc) -> Vec<Option<String>> {
    app.borrow()
        .sent()
        .into_iter()
        .filter_map(|m| match m {
            UiMessage::Theme(ThemeRequest::Wallpaper { file }) => Some(file),
            _ => None,
        })
        .collect()
}

fn own_picture_chosen_with_the_remote() {
    let app = common::app();
    app.borrow_mut().show_view("themes", "");
    common::settle();
    let ui = app.borrow().ui().clone_strong();
    let state = || ui.global::<ThemesState>();
    assert!(!state().get_own_picture());

    // The places first: a folder and a USB stick.
    choose(&app, "themes-own-picture");
    assert!(state().get_browsing());
    assert_eq!(entries(&app), ["Open Pictures", "Open USB stick (E:)"]);
    assert_eq!(focused(&app), "themes-picture-0");

    // Back leaves the browser, not the screen.
    act(&app, Action::Back);
    assert!(!state().get_browsing());
    assert_eq!(app.borrow().current_screen(), "themes");
    assert_eq!(focused(&app), "themes-own-picture");

    // Into the USB stick: Up comes first, then its folder and picture.
    choose(&app, "themes-own-picture");
    choose(&app, "themes-picture-1");
    assert_eq!(focused(&app), "themes-picture-up");
    assert_eq!(entries(&app), ["Open Holiday", "Use beach.jpg"]);
    choose(&app, "themes-picture-up");
    assert_eq!(entries(&app).len(), 2, "back at the places");
    choose(&app, "themes-picture-1");

    // The picture: sent to the daemon, and in use.
    choose(&app, "themes-picture-1");
    assert_eq!(wallpapers_sent(&app), [Some(r"E:\\beach.jpg".to_string())]);
    assert!(!state().get_browsing());
    assert!(state().get_own_picture(), "the daemon's answer shows the picture is in use");
    assert_eq!(state().get_picture_status(), "Your picture is the background now.");
    assert_eq!(focused(&app), "themes-own-picture");

    // And back to the look's own picture.
    choose(&app, "themes-look-picture");
    assert_eq!(wallpapers_sent(&app).last(), Some(&None));
    assert!(!state().get_own_picture());
    assert_eq!(state().get_picture_status(), "The look's own picture is back.");
}

/// Review #9: choosing a picture while colour changes are unsaved would throw
/// them away: it is refused with a plain line, and nothing is sent.
fn unsaved_colours_are_never_thrown_away() {
    let app = common::app();
    app.borrow_mut().show_view("themes", "");
    common::settle();
    let ui = app.borrow().ui().clone_strong();
    let state = || ui.global::<ThemesState>();
    choose(&app, "themes-text-1.25");
    let before = wallpapers_sent(&app).len();
    choose(&app, "themes-own-picture");
    assert!(!state().get_browsing(), "the browser stays shut");
    assert_eq!(state().get_picture_status(), "Save or undo your colour changes first.");
    assert_eq!(focused(&app), "themes-own-picture");
    assert_eq!(wallpapers_sent(&app).len(), before, "nothing sent");

    // Once undone, the browser opens.
    choose(&app, "themes-undo");
    choose(&app, "themes-own-picture");
    assert!(state().get_browsing());
}
