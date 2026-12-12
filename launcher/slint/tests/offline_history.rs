//! Offline mode's launch history (11 December 2026): the sample has a small
//! believable launches.json, so the Recently used row and "Most used first"
//! show something in offline mode, demos and screenshots, as they would with
//! the daemon. Input is driven from inside the program.
//!
//!   cargo test -p tenfoot-ui --test offline_history

mod common;

use launcher_core::apps::RowOrder;
use launcher_core::protocol::{Action, UiMessage};
use slint::{ComponentHandle, Model};
use tenfoot_ui::HomeData;
use tenfoot_ui::app::AppRc;

fn act(app: &AppRc, action: Action) {
    app.borrow_mut().action(action);
    common::settle();
}

fn press(app: &AppRc, id: &str) {
    assert!(common::focus(app, id), "{id} can take the focus");
    common::settle();
    act(app, Action::Ok);
}

/// (title, app tile IDs) of the home row at `at`.
fn row(app: &AppRc, at: usize) -> (String, Vec<String>) {
    let rows = app.borrow().ui().global::<HomeData>().get_rows();
    let row = rows.row_data(at).expect("a row");
    let ids = row.tiles.iter().map(|t| t.id.to_string()).filter(|id| id != "settings").collect();
    (row.title.to_string(), ids)
}

#[test]
fn the_sample_has_a_launch_history() {
    common::init();
    let app = common::app();
    assert_eq!(row(&app, 0).0, "Watch", "off by default: no Recently used row");

    // Settings > Tiles: switch the Recently used row on, then go home.
    app.borrow_mut().show_view("icons", "");
    common::settle();
    press(&app, "icons-recent");
    assert_eq!(app.borrow().sent().last(), Some(&UiMessage::RecentRow { on: true }));
    act(&app, Action::Home);
    assert_eq!(
        row(&app, 0),
        ("Recently used".to_string(), vec!["roku".into(), "youtube".into(), "stremio".into()]),
        "the sample's newest app first"
    );
    assert_eq!(row(&app, 1).1, ["stremio", "roku", "youtube"], "the person's rows follow, in their own order");

    // Most used first: the sample's counts order the row.
    app.borrow_mut().send(UiMessage::SetRowOrder { row_id: "watch".into(), order: RowOrder::MostUsed });
    act(&app, Action::Home);
    assert_eq!(row(&app, 1).1, ["youtube", "stremio", "roku"], "most used first");
    let tiles = app.borrow().ui().global::<HomeData>().get_rows().row_data(1).expect("Watch").tiles;
    assert_eq!(
        tiles.row_data(tiles.row_count() - 1).map(|t| t.id.to_string()),
        Some("settings".into()),
        "Settings keeps its place"
    );

    // And back off.
    app.borrow_mut().send(UiMessage::SetRowOrder { row_id: "watch".into(), order: RowOrder::Own });
    app.borrow_mut().send(UiMessage::RecentRow { on: false });
    act(&app, Action::Home);
    assert_eq!(row(&app, 0), ("Watch".to_string(), vec!["stremio".into(), "roku".into(), "youtube".into()]));
}
