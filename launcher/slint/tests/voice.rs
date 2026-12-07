//! Voice to text in the window: where the heard words go (the open keyboard,
//! else a command), the Speak key, the listening overlay's keys and the
//! Settings Voice view. The daemon is the offline link (it answers `voice`
//! requests like launcherd, with no microphone) or messages given straight
//! to the window. Nothing reaches the desktop and nothing is recorded.
//!
//!   cargo test -p tenfoot-ui --test voice

mod common;

use launcher_core::protocol::{Action, DaemonMessage, UiMessage, VoiceRequest, VoiceState};
use slint::ComponentHandle;
use tenfoot_ui::app::AppRc;
use tenfoot_ui::core::keyboard::{TextMode, TextRequest};
use tenfoot_ui::{Voice, VoiceSettings};

#[test]
fn voice() {
    common::init();
    let app = common::app();
    words_go_into_the_open_keyboard(&app);
    the_speak_key_starts_and_stops_listening(&app);
    listening_keys(&app);
    commands_outside_a_text_field(&app);
    search_opens_the_app_library_with_the_words(&app);
    the_settings_voice_view(&app);
}

// ----- Helpers -----

fn heard(app: &AppRc, text: &str) {
    app.borrow_mut().receive(DaemonMessage::Voice { state: VoiceState::Heard { text: text.into() } });
    common::settle();
}

fn phase(app: &AppRc) -> String {
    app.borrow().ui().global::<Voice>().get_phase().to_string()
}

fn outcome(app: &AppRc) -> String {
    app.borrow().ui().global::<Voice>().get_outcome().to_string()
}

fn voice_sent(app: &AppRc) -> Vec<VoiceRequest> {
    app.borrow().sent().into_iter().filter_map(|m| if let UiMessage::Voice(v) = m { Some(v) } else { None }).collect()
}

fn home(app: &AppRc) {
    app.borrow_mut().action(Action::Home);
    app.borrow_mut().receive(DaemonMessage::Voice { state: VoiceState::Idle });
    common::settle();
    assert_eq!(app.borrow().current_screen(), app.borrow().home_screen());
}

fn open_keyboard(app: &AppRc) {
    app.borrow_mut().show_view("settings", "general");
    common::settle();
    app.borrow_mut().request_text_for_test(TextRequest {
        key: "general-weather-name".into(),
        mode: TextMode::Text,
        title: "Town or city".into(),
        initial: String::new(),
    });
    common::settle();
    assert!(app.borrow().keyboard_open(), "the keyboard is open");
}

// ----- Scenarios -----

fn words_go_into_the_open_keyboard(app: &AppRc) {
    open_keyboard(app);
    heard(app, "New York.");
    assert_eq!(app.borrow().keyboard_text(), "New York", "the words are typed, without the full stop");
    assert_eq!(phase(app), "heard");
    heard(app, "City");
    assert_eq!(app.borrow().keyboard_text(), "New York City", "a second phrase goes after a space");
    assert!(app.borrow().keyboard_open(), "the keyboard stays open for Done");
    assert_eq!(app.borrow().current_screen(), "settings", "words in a field are never commands");
    heard(app, "go home");
    assert_eq!(app.borrow().current_screen(), "settings", "not even 'go home'");
    home(app);
}

fn the_speak_key_starts_and_stops_listening(app: &AppRc) {
    open_keyboard(app);
    let speak = app.borrow().keyboard().keys().into_iter().find(|k| k.label == "Speak").map(|k| k.id);
    let speak = speak.expect("a Speak key on a text field");
    assert!(app.borrow_mut().focus(&speak));
    common::settle();
    app.borrow_mut().action(Action::Ok);
    common::settle();
    // The offline daemon has no model yet: it says so, plainly.
    assert_eq!(voice_sent(app).last(), Some(&VoiceRequest::Start));
    assert_eq!(phase(app), "failed");
    assert!(app.borrow().ui().global::<Voice>().get_heard().contains("Download it in Settings"));
    app.borrow_mut().send(UiMessage::Voice(VoiceRequest::Download));
    app.borrow_mut().pump();
    app.borrow_mut().action(Action::Ok);
    common::settle();
    assert!(app.borrow().listening(), "listening once the model is there");
    assert_eq!(phase(app), "listening");
    assert!(app.borrow().keyboard_open(), "the keyboard stays under the overlay");
    // OK on Speak again stops; the offline daemon "hears" "Open YouTube."
    app.borrow_mut().action(Action::Ok);
    common::settle();
    assert_eq!(voice_sent(app).last(), Some(&VoiceRequest::Stop));
    assert!(!app.borrow().listening());
    assert_eq!(app.borrow().keyboard_text(), "Open YouTube", "typed into the field");
    home(app);
}

fn listening_keys(app: &AppRc) {
    app.borrow_mut().receive(DaemonMessage::Voice { state: VoiceState::Listening { hold: false } });
    common::settle();
    let before = app.borrow().focused();
    app.borrow_mut().action(Action::Back);
    common::settle();
    assert_eq!(voice_sent(app).last(), Some(&VoiceRequest::Cancel), "Back cancels");
    assert_eq!(phase(app), "", "and the overlay goes");
    assert_eq!(app.borrow().focused(), before, "the focus did not move");
    app.borrow_mut().receive(DaemonMessage::Voice { state: VoiceState::Listening { hold: true } });
    common::settle();
    assert!(app.borrow().ui().global::<Voice>().get_hold());
    app.borrow_mut().action(Action::Right);
    common::settle();
    assert_ne!(app.borrow().focused(), before, "arrows still move under the overlay");
    app.borrow_mut().receive(DaemonMessage::Voice { state: VoiceState::Idle });
    common::settle();
}

fn commands_outside_a_text_field(app: &AppRc) {
    heard(app, "Open YouTube.");
    let launched = app.borrow().sent().iter().any(|m| matches!(m, UiMessage::Launch { app_id } if app_id == "youtube"));
    assert!(launched, "open YouTube starts the YouTube tile");
    assert_eq!(outcome(app), "Opening YouTube.");
    home(app);
    heard(app, "Settings");
    assert_eq!(app.borrow().current_screen(), "settings");
    assert_eq!(outcome(app), "Opening Settings.");
    heard(app, "go home");
    assert_eq!(app.borrow().current_screen(), app.borrow().home_screen());
    heard(app, "What is the weather like?");
    assert_eq!(outcome(app), "Try 'open' and an app name.");
    assert_eq!(app.borrow().ui().global::<Voice>().get_heard(), "What is the weather like", "what was heard is shown");
    heard(app, "open the dishwasher");
    assert!(outcome(app).contains("no app called"), "{}", outcome(app));
}

fn search_opens_the_app_library_with_the_words(app: &AppRc) {
    heard(app, "search for cooking");
    // The app library sits behind the settings code (1234 offline).
    assert_eq!(app.borrow().current_screen(), "settings");
    for d in [Action::Digit1, Action::Digit2, Action::Digit3, Action::Digit4] {
        app.borrow_mut().action(d);
        common::settle();
    }
    assert_eq!(app.borrow().current_screen(), "add-app");
    let query = app.borrow().ui().global::<tenfoot_ui::AddAppState>().get_query().to_string();
    assert_eq!(query, "cooking", "the words are in the search");
    home(app);
}

fn the_settings_voice_view(app: &AppRc) {
    app.borrow_mut().show_view("settings", "voice");
    common::settle();
    app.borrow_mut().pump();
    common::settle();
    let (model, mic) = {
        let a = app.borrow();
        let v = a.ui().global::<VoiceSettings>();
        (v.get_model(), v.get_microphone())
    };
    assert_eq!(model, "ready", "downloaded earlier in this run");
    assert_eq!(mic, "auto");
    assert!(app.borrow_mut().focus("voice-mic-1"));
    app.borrow_mut().action(Action::Ok);
    app.borrow_mut().pump();
    common::settle();
    let chose = voice_sent(app).last().cloned();
    assert!(matches!(&chose, Some(VoiceRequest::Settings { microphone: Some(m), .. }) if !m.is_empty()), "{chose:?}");
    assert_eq!(app.borrow().ui().global::<VoiceSettings>().get_microphone(), "1");
    assert!(app.borrow_mut().focus("voice-on"));
    app.borrow_mut().action(Action::Ok);
    app.borrow_mut().pump();
    common::settle();
    assert!(!app.borrow().ui().global::<VoiceSettings>().get_enabled(), "voice turned off");
    app.borrow_mut().action(Action::Ok);
    app.borrow_mut().pump();
    common::settle();
    assert!(app.borrow().ui().global::<VoiceSettings>().get_enabled(), "and on again");
    assert!(app.borrow_mut().focus("voice-buttons"));
    app.borrow_mut().action(Action::Ok);
    common::settle();
    assert_eq!(app.borrow().current_screen(), "buttons", "the link to the voice button");
    home(app);
}
