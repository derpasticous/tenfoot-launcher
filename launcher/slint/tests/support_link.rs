//! The support link (owner, 13 December 2026): Settings shows a QR code to
//! the Ko-fi page and one quiet line, on the page with the licence. Never a
//! pop-up, never in the way: nothing to focus, nothing locked.
//!
//!   cargo test -p tenfoot-ui --test support_link

mod common;

use i_slint_backend_testing::ElementHandle;
use launcher_core::protocol::Action;
use slint::ComponentHandle;

const LINE: &str = "Tenfoot is free. To support it, scan the code or visit ko-fi.com/derpasticous";

#[test]
fn settings_shows_the_support_code_and_line() {
    common::init();
    let app = common::app();
    app.borrow_mut().show_view("settings", "list");
    common::settle();
    // Go to the end of the list as a viewer would. The list scrolls only as
    // far as its last button, so the support row must sit above it (a note
    // under "Back to home" was never seen: found 14 December).
    for _ in 0..30 {
        app.borrow_mut().action(Action::Down);
        common::settle();
    }
    let ui = app.borrow().ui().clone_strong();
    assert!(ElementHandle::find_by_accessible_label(&ui, LINE).next().is_some(), "the support line shows");
    assert!(
        ElementHandle::find_by_element_id(&ui, "SupportRow::code").next().is_some(),
        "the QR code shows next to it"
    );
    let row = ElementHandle::find_by_accessible_label(&ui, LINE).next().expect("the support row");
    let bottom = row.absolute_position().y + row.size().height;
    assert!(
        bottom <= ui.window().size().to_logical(ui.window().scale_factor()).height,
        "the support row is on screen at the end of the list"
    );
}
