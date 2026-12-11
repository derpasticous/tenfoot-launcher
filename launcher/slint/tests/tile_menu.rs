//! The tile menu (Saturday list items 5 and 7, owner, 9 December 2026: "how
//! do you delete apps from the main screen"): the Menu button on a home tile
//! opens that tile's page in Tiles (Settings), where it is renamed, its row is
//! renamed, or it is removed from home after one question. The daemon writes
//! the files (`renameApp`, `renameRow`, `deleteApp`); here the offline link
//! records what was sent. Input is driven from inside the program.
//!
//!   cargo test -p tenfoot-ui --test tile_menu

mod common;

use launcher_core::protocol::{Action, UiMessage};
use slint::ComponentHandle;
use tenfoot_ui::IconsState;
use tenfoot_ui::app::AppRc;
use tenfoot_ui::core::input::KeyPress;
use tenfoot_ui::core::keyboard::KeyAct;

#[test]
fn tile_menu() {
    common::init();
    let app = common::app();
    menu_on_a_tile_opens_its_page(&app);
    rename_the_tile_and_its_row(&app);
    a_name_must_fit(&app);
    remove_asks_once(&app);
    back_goes_home(&app);
    menu_on_settings_does_nothing(&app);
}

// ----- Helpers -----

fn act(app: &AppRc, action: Action) {
    app.borrow_mut().action(action);
    common::settle();
}

fn focused(app: &AppRc) -> String {
    app.borrow().focused().unwrap_or_default()
}

fn press(app: &AppRc, id: &str) {
    assert!(common::focus(app, id), "{id} can take the focus");
    common::settle();
    act(app, Action::Ok);
}

fn last_sent(app: &AppRc) -> Option<UiMessage> {
    app.borrow().sent().last().cloned()
}

fn status(app: &AppRc) -> (String, bool) {
    let a = app.borrow();
    let s = a.ui().global::<IconsState>();
    (s.get_status().to_string(), s.get_problem())
}

fn type_into(app: &AppRc, field: &str, text: &str) {
    press(app, field);
    assert!(app.borrow().keyboard_open(), "OK on {field} opens Tenfoot's keyboard");
    let clear = app.borrow().keyboard().keys().into_iter().find(|k| k.act == KeyAct::Clear).expect("Clear").id;
    app.borrow_mut().click(&clear);
    for c in text.chars() {
        app.borrow_mut().key(&KeyPress::text(&c.to_string()));
    }
    let done = app.borrow().keyboard().keys().into_iter().find(|k| k.act == KeyAct::Done).expect("Done").id;
    app.borrow_mut().click(&done);
    common::settle();
}

/// Home, with the focus on Stremio (the first tile of the Watch row).
fn menu_on_stremio(app: &AppRc) {
    act(app, Action::Home);
    assert!(common::focus(app, "tile-0-0"), "Stremio is the first tile");
    common::settle();
    act(app, Action::Menu);
    // The sample's settings code (1234) protects changing apps: asked first,
    // then the tile's page opens.
    if app.borrow().current_screen() == "settings" {
        for digit in [Action::Digit1, Action::Digit2, Action::Digit3, Action::Digit4] {
            act(app, digit);
        }
    }
}

// ----- The menu -----

fn menu_on_a_tile_opens_its_page(app: &AppRc) {
    menu_on_stremio(app);
    assert_eq!(app.borrow().current_screen(), "icons");
    assert_eq!(focused(app), "icons-rename", "Rename comes first");
    let a = app.borrow();
    let s = a.ui().global::<IconsState>();
    assert_eq!((s.get_view().as_str(), s.get_tile().name.as_str()), ("menu", "Stremio"));
    assert_eq!(s.get_row_title(), "Watch", "the row it was chosen in");
}

fn rename_the_tile_and_its_row(app: &AppRc) {
    type_into(app, "icons-rename", "  Films at home ");
    assert_eq!(last_sent(app), Some(UiMessage::RenameApp { app_id: "stremio".into(), name: "Films at home".into() }));
    assert_eq!(status(app), ("The tile is called Films at home now.".into(), false));
    type_into(app, "icons-rename-row", "Evenings");
    assert_eq!(last_sent(app), Some(UiMessage::RenameRow { row_id: "watch".into(), title: "Evenings".into() }));
}

fn a_name_must_fit(app: &AppRc) {
    let before = app.borrow().sent().len();
    type_into(app, "icons-rename", "   ");
    assert_eq!(status(app), ("A name needs at least one letter.".into(), true));
    type_into(app, "icons-rename", &"n".repeat(41));
    assert!(status(app).1, "41 characters are refused");
    assert_eq!(app.borrow().sent().len(), before, "nothing sent");
}

fn remove_asks_once(app: &AppRc) {
    press(app, "icons-remove");
    assert_eq!(focused(app), "icons-remove-no", "the safe answer has the focus");
    act(app, Action::Ok);
    assert_eq!(focused(app), "icons-rename", "Keep it goes back to the menu");
    press(app, "icons-remove");
    act(app, Action::Back);
    assert_eq!(app.borrow().current_screen(), "icons", "Back from the question stays in the menu");
    press(app, "icons-remove");
    press(app, "icons-remove-yes");
    assert_eq!(last_sent(app), Some(UiMessage::DeleteApp { app_id: "stremio".into() }));
    assert_eq!(app.borrow().current_screen(), "living-room", "removed: back home");
}

fn back_goes_home(app: &AppRc) {
    menu_on_stremio(app);
    act(app, Action::Back);
    assert_eq!(app.borrow().current_screen(), "living-room", "Back from a menu opened at home goes home");
    // Opened from Settings > Tiles, Back goes to all tiles.
    app.borrow_mut().show_view("icons", "");
    common::settle();
    press(app, "icons-tile-stremio");
    act(app, Action::Back);
    assert_eq!(app.borrow().current_screen(), "icons");
    assert_eq!(app.borrow().ui().global::<IconsState>().get_view(), "tiles");
}

fn menu_on_settings_does_nothing(app: &AppRc) {
    act(app, Action::Home);
    let home = app.borrow().current_screen();
    let items = app.borrow().items();
    let settings = items.iter().map(|i| i.id.clone()).find(|i| i.contains("settings")).expect("a Settings item");
    assert!(common::focus(app, &settings));
    common::settle();
    act(app, Action::Menu);
    assert_eq!(app.borrow().current_screen(), home, "the Settings tile has no tile menu");
}
