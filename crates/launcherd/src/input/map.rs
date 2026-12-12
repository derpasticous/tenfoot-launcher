//! Which key, remote button or gamepad button means which action: the model
//! and its rules are `launcher_core::buttons` (shared with the UI's Buttons
//! screen); this file reads and writes `input.json` in the config folder (the
//! setup wizard's input test and the Buttons screen change it).

use std::path::{Path, PathBuf};

use launcher_core::config::{ConfigPaths, read_json};
use launcher_core::protocol::{ButtonsRequest, DaemonMessage};

pub use launcher_core::buttons::*;

pub fn input_file_path(paths: &ConfigPaths) -> PathBuf {
    paths.input_file()
}

/// The `button` text of a setup `rawPress` for a gamepad button.
pub fn pad_button_name(button: PadButton) -> &'static str {
    button.name()
}

/// The file as it is, or the defaults with the reason it could not be used.
fn read_file(paths: &ConfigPaths) -> (InputFile, Option<String>) {
    match read_json::<InputFile>(&input_file_path(paths)) {
        Ok(None) => (InputFile::default(), None),
        Ok(Some(file)) => {
            let problems = file.problems();
            if problems.is_empty() { (file, None) } else { (InputFile::default(), Some(problems.join("; "))) }
        }
        Err(e) => (InputFile::default(), Some(e.to_string())),
    }
}

fn write_file(paths: &ConfigPaths, file: &InputFile) -> Result<(), String> {
    launcher_core::config::write_json(&input_file_path(paths), file)
        .map_err(|e| format!("input.json was not saved ({e})"))
}

/// The setup wizard's input test: `map` says which button the person pressed
/// for each action (`RawPress::button`). Those buttons are written into
/// `input.json` on top of what is there, with the Buttons screen's rules
/// ([`InputFile::assign`]): the D-pad always moves, the locked keys and the
/// Home buttons keep their meaning.
pub fn save_test_map(
    paths: &ConfigPaths,
    device_id: &str,
    map: &std::collections::BTreeMap<launcher_core::protocol::TestAction, String>,
) -> Result<(), String> {
    let (mut file, _) = read_file(paths);
    // One device id for every controller slot that took the test.
    for (test, button) in map {
        let parsed: Button = button.parse().map_err(|e: ButtonError| e.to_string())?;
        let fits = match parsed {
            Button::Pad(_) => is_controller(device_id),
            _ => device_id == KEYBOARD,
        };
        if !fits {
            return Err(format!("\"{button}\" is not a button of {device_id}"));
        }
        // The input test changes every controller, as it always has.
        let device = if is_controller(device_id) { EVERY_CONTROLLER } else { device_id };
        file.assign(device, button, Some(test.action()))?;
    }
    write_file(paths, &file)
}

/// One `buttons` request from the Buttons screen: the answer, and whether
/// `input.json` changed (the router then reads it again and the UI gets a new
/// `inputMap`).
pub fn buttons_request(paths: &ConfigPaths, request: &ButtonsRequest) -> (DaemonMessage, bool) {
    let (mut file, broken) = read_file(paths);
    let before = file.clone();
    let result = match request {
        ButtonsRequest::Get => Ok(broken
            .as_ref()
            .map(|why| format!("Your button changes could not be read ({why}), so the buttons work as they came."))),
        ButtonsRequest::Set { device, button, to } => file.assign(device, button, *to).map(|()| {
            let name = button.parse::<Button>().map(|b| button_name(&b)).unwrap_or_default();
            Some(match to {
                Some(a) => format!("The {name} now does {}.", action_name(*a)),
                None => format!("The {name} now does nothing."),
            })
        }),
        ButtonsRequest::Reset { device } => {
            file.reset(device.as_deref());
            Ok(Some("The buttons work as they came again.".into()))
        }
        ButtonsRequest::VoiceMode { mode } => {
            file.voice_mode = *mode;
            Ok(None)
        }
        ButtonsRequest::HoldForHome { on } => {
            file.hold_for_home = *on;
            Ok(None)
        }
    };
    match result {
        Ok(message) if file != before || (broken.is_some() && !matches!(request, ButtonsRequest::Get)) => {
            match write_file(paths, &file) {
                Ok(()) => (DaemonMessage::Buttons { file, ok: true, message }, true),
                Err(e) => (DaemonMessage::Buttons { file: before, ok: false, message: Some(e) }, false),
            }
        }
        Ok(message) => (DaemonMessage::Buttons { file, ok: true, message }, false),
        Err(why) => (DaemonMessage::Buttons { file: before, ok: false, message: Some(why) }, false),
    }
}

/// The keyboard keys `input.json` remaps (sorted, once each), for the UI's
/// `inputMap` message. Empty when the file is missing or broken (the daemon
/// then uses the defaults, so nothing is remapped).
pub fn remapped_keys(paths: &ConfigPaths) -> Vec<u16> {
    match read_file(paths) {
        (file, None) => file.remapped_keys(),
        (_, Some(_)) => Vec::new(),
    }
}

/// The map from `input.json`, or the defaults with the reason when the file is
/// broken. A missing file is not a problem.
pub fn load_input_map(path: &Path) -> (InputMap, Vec<String>) {
    match read_json::<InputFile>(path) {
        Ok(None) => (InputMap::default(), Vec::new()),
        Ok(Some(file)) => {
            let problems = file.problems();
            if problems.is_empty() { (InputMap::from_file(&file), problems) } else { (InputMap::default(), problems) }
        }
        Err(e) => (InputMap::default(), vec![e.to_string()]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use launcher_core::protocol::Action;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("tvl-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn the_file_overrides_and_switches_off() {
        let json = r#"{"schema":1,
            "keyboard":[{"vk":166,"action":"home"},{"vk":36,"action":null},{"vk":80,"ctrl":true,"shift":true,"action":"playPause"}],
            "hid":[{"page":12,"usage":64,"action":null}],
            "gamepad":[{"button":"y","action":"menu"}],
            "unknownKey": 1}"#;
        let file: InputFile = serde_json::from_str(json).unwrap();
        assert!(file.problems().is_empty());
        let m = InputMap::from_file(&file);
        assert_eq!(m.key(vk::BROWSER_BACK, 0), Some(Action::Home));
        assert_eq!(m.key(vk::HOME, 0), Some(Action::Home), "the Home key is locked");
        assert_eq!(m.key(0x50, CTRL | SHIFT), Some(Action::PlayPause));
        assert_eq!(m.hid(PAGE_CONSUMER, 0x40), None);
        assert_eq!(m.pad(PadButton::Y), Some(Action::Menu));
        assert_eq!(m.repeat_delay_ms, 400, "missing fields keep their defaults");
    }

    #[test]
    fn bad_files_fall_back_to_the_defaults_with_a_reason() {
        let file =
            InputFile { admin_sequence: vec![Action::Home, Action::Up], repeat_interval_ms: 5, ..InputFile::default() };
        assert_eq!(file.problems().len(), 3);

        let dir = temp("input");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("input.json");
        assert_eq!(load_input_map(&path), (InputMap::default(), vec![]));
        std::fs::write(&path, serde_json::to_string(&file).unwrap()).unwrap();
        let (map, problems) = load_input_map(&path);
        assert_eq!(map, InputMap::default());
        assert_eq!(problems.len(), 3);
        std::fs::write(&path, "{ nope").unwrap();
        assert_eq!(load_input_map(&path).1.len(), 1);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn keys_the_ui_reads_itself() {
        let m = InputMap::default();
        assert!(m.ui_does(vk::DOWN, 0, Action::Down));
        assert!(m.ui_does(vk::DIGIT_0 + 3, 0, Action::Digit3));
        assert!(!m.ui_does(vk::DOWN, CTRL, Action::Down));
        assert!(!m.ui_does(vk::DOWN, 0, Action::Up), "a remapped key is the daemon's to send");
        assert!(!m.ui_does(vk::NEXT_TRACK, 0, Action::FastForward), "the UI has no key for fast-forward");
        assert!(!m.ui_does(vk::BROWSER_SEARCH, 0, Action::Voice), "the daemon sends voice");
    }

    #[test]
    fn the_input_test_writes_input_json() {
        use launcher_core::protocol::TestAction;
        let dir = temp("input-test");
        let paths = ConfigPaths::new(&dir);
        let map = [(TestAction::Ok, "key:32".to_string()), (TestAction::Back, "hid:12:548".to_string())];
        save_test_map(&paths, "keyboard", &map.into_iter().collect()).unwrap();
        let pad = [(TestAction::Ok, "y".to_string())];
        save_test_map(&paths, "xinput-0", &pad.into_iter().collect()).unwrap();
        // Saving the same button again replaces it.
        let again = [(TestAction::Back, "y".to_string())];
        save_test_map(&paths, "xinput-1", &again.into_iter().collect()).unwrap();
        let (map, problems) = load_input_map(&input_file_path(&paths));
        assert!(problems.is_empty());
        assert_eq!(map.key(32, 0), Some(Action::Ok));
        assert_eq!(map.hid(12, 548), Some(Action::Back));
        assert_eq!(map.pad(PadButton::Y), Some(Action::Back));
        for (device, button) in [("xinput-0", "dpadUp"), ("xinput-0", "z"), ("keyboard", "a"), ("keyboard", "key:x")] {
            let bad = [(TestAction::Up, button.to_string())];
            assert!(save_test_map(&paths, device, &bad.into_iter().collect()).is_err(), "{button}");
        }
        assert_eq!(pad_button_name(PadButton::Lb), "lb");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_buttons_screen_changes_input_json() {
        let dir = temp("buttons");
        let paths = ConfigPaths::new(&dir);
        let set =
            |device: &str, button: &str, to| ButtonsRequest::Set { device: device.into(), button: button.into(), to };
        let (m, changed) = buttons_request(&paths, &ButtonsRequest::Get);
        assert!(!changed);
        assert!(matches!(m, DaemonMessage::Buttons { ok: true, message: None, .. }), "{m:?}");

        let (m, changed) = buttons_request(&paths, &set("keyboard", "key:116", Some(Action::Voice)));
        assert!(changed);
        let DaemonMessage::Buttons { file, ok: true, message: Some(said) } = m else { panic!("{m:?}") };
        assert_eq!(said, "The F5 key now does Voice.");
        assert_eq!(file.map().key(116, 0), Some(Action::Voice));
        assert_eq!(remapped_keys(&paths), vec![116]);

        let (m, changed) = buttons_request(&paths, &set("keyboard", "key:27", Some(Action::Menu)));
        assert!(!changed, "Escape is locked");
        assert!(matches!(m, DaemonMessage::Buttons { ok: false, message: Some(_), .. }), "{m:?}");

        let (_, changed) = buttons_request(&paths, &ButtonsRequest::VoiceMode { mode: VoiceMode::Hold });
        assert!(changed);
        assert_eq!(load_input_map(&input_file_path(&paths)).0.voice_mode, VoiceMode::Hold);

        let (_, changed) = buttons_request(&paths, &ButtonsRequest::Reset { device: None });
        assert!(changed);
        assert!(remapped_keys(&paths).is_empty());

        // A broken file: the defaults are shown with the reason, and a change starts from them.
        std::fs::write(input_file_path(&paths), "{ nope").unwrap();
        let (m, _) = buttons_request(&paths, &ButtonsRequest::Get);
        assert!(matches!(m, DaemonMessage::Buttons { ok: true, message: Some(_), .. }), "{m:?}");
        let (_, changed) = buttons_request(&paths, &set("xinput-0", "x", Some(Action::Menu)));
        assert!(changed);
        assert!(load_input_map(&input_file_path(&paths)).1.is_empty(), "the file is good again");
        let _ = std::fs::remove_dir_all(dir);
    }
}
