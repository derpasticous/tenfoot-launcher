//! A daemon error is not an empty answer (code-quality review #5, 12 December
//! 2026): when the daemon cannot list the remotes, check this PC or search
//! for Jellyfin, the screen shows its reason instead of "nothing found". The
//! fake daemon here leaves setup requests unanswered; the test answers them
//! with a failure.
//!
//!   cargo test -p tenfoot-ui --test daemon_errors

mod common;
mod random;

use std::ops::ControlFlow;

use i_slint_core::accessibility::AccessibleStringProperty;
use i_slint_core::item_tree::ItemRc;
use i_slint_core::window::WindowInner;
use launcher_core::protocol::{Action, DaemonMessage, SetupRequest, UiMessage};
use random::Rig;
use slint::ComponentHandle;
use tenfoot_ui::ButtonsState;
use tenfoot_ui::app::Options;

#[test]
fn daemon_errors() {
    common::init();
    buttons_say_why_no_device_is_listed();
    setup_input_says_why();
    setup_apps_says_why();
    setup_jellyfin_says_why();
}

/// A rig whose daemon never answers setup requests by itself.
fn rig() -> Rig {
    let r = Rig::new(1, Options::default());
    r.model.borrow_mut().slow_setup = true;
    r
}

fn show(r: &Rig, screen: &str, view: &str) {
    r.app.borrow_mut().show_view(screen, view);
    r.settled();
}

/// The newest request of this kind, by its ID.
fn request_id(r: &Rig, matches: impl Fn(&SetupRequest) -> bool) -> u64 {
    let sent = r.model.borrow().sent.clone();
    sent.iter()
        .rev()
        .find_map(|m| match m {
            UiMessage::Setup { id, request } if matches(request) => Some(*id),
            _ => None,
        })
        .expect("the request was sent")
}

fn fail(r: &Rig, id: u64, why: &str) {
    r.model.borrow().say(DaemonMessage::setup_failed(id, why));
    r.app.borrow_mut().pump();
    r.settled();
}

/// Some text on screen contains `text` (read from Slint's item tree).
fn shows(r: &Rig, text: &str) -> bool {
    let a = r.app.borrow();
    let root = ItemRc::new_root(WindowInner::from_pub(a.ui().window()).component());
    root.visit_descendants(|item| {
        let label = item.accessible_string_property(AccessibleStringProperty::Label).unwrap_or_default();
        if label.contains(text) { ControlFlow::Break(()) } else { ControlFlow::Continue(()) }
    })
    .is_some()
}

fn buttons_say_why_no_device_is_listed() {
    let r = rig();
    show(&r, "buttons", "");
    let id = request_id(&r, |q| matches!(q, SetupRequest::InputDevices));
    fail(&r, id, "the input helper did not start.");
    let a = r.app.borrow();
    let s = a.ui().global::<ButtonsState>();
    assert_eq!(
        s.get_message().as_str(),
        "The remotes and controllers could not be listed: the input helper did not start."
    );
    assert!(s.get_message_warning(), "shown as a problem");
}

fn setup_input_says_why() {
    let r = rig();
    show(&r, "setup", "input");
    let id = request_id(&r, |q| matches!(q, SetupRequest::InputDevices));
    fail(&r, id, "the input helper did not start.");
    assert!(
        shows(&r, "The remotes and controllers could not be listed: the input helper did not start."),
        "the reason is shown"
    );
    assert!(!shows(&r, "No remote, controller or mouse was found."), "not 'nothing found'");
}

fn setup_apps_says_why() {
    let r = rig();
    show(&r, "setup", "apps");
    let id = request_id(&r, |q| matches!(q, SetupRequest::SystemCheck));
    fail(&r, id, "PowerShell did not answer.");
    assert!(shows(&r, "The check of this PC did not finish: PowerShell did not answer."), "the reason is shown");
}

fn setup_jellyfin_says_why() {
    let r = rig();
    // Setup resumes at Sign in with Jellyfin chosen (its saved progress).
    show(&r, "setup", "");
    let load = request_id(&r, |q| matches!(q, SetupRequest::LoadProgress));
    let saved = serde_json::json!({"schema": 1, "current": "signIn", "apps": ["jellyfin"]});
    r.model.borrow().say(DaemonMessage::setup_ok(load, &saved));
    r.app.borrow_mut().pump();
    r.settled();
    assert!(r.app.borrow_mut().focus("jellyfin-search"), "Find Jellyfin can take the focus");
    r.settled();
    r.app.borrow_mut().action(Action::Ok);
    r.settled();
    let id = request_id(&r, |q| matches!(q, SetupRequest::JellyfinDiscover));
    fail(&r, id, "the network could not be searched.");
    assert!(
        shows(&r, "The search for Jellyfin did not finish: the network could not be searched."),
        "the reason is shown"
    );
    assert!(!shows(&r, "No Jellyfin server answered"), "not 'none answered'");
}
