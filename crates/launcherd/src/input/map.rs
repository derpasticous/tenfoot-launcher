//! Which key, remote button or gamepad button means which action, and the
//! remapping file `input.json` in the config folder (the setup wizard's input
//! test writes it). Entries in the file override the defaults; `"action": null`
//! switches a key off.
//!
//! ```json
//! {
//!   "schema": 1,
//!   "keyboard": [{ "vk": 166, "action": "back" }, { "vk": 13, "win": true, "alt": true, "action": "home" }],
//!   "hid": [{ "page": 12, "usage": 64, "action": "menu" }],
//!   "gamepad": [{ "button": "y", "action": "menu" }],
//!   "adminSequence": ["up", "up", "down", "down", "left", "right", "left", "right"],
//!   "repeatDelayMs": 400,
//!   "repeatIntervalMs": 120,
//!   "chordHoldMs": 500
//! }
//! ```

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use launcher_core::config::{ConfigPaths, read_json};
use launcher_core::protocol::Action;
use serde::{Deserialize, Serialize};

pub const INPUT_SCHEMA: u32 = 1;

/// Modifier bits for keyboard bindings.
pub const CTRL: u8 = 1;
pub const ALT: u8 = 2;
pub const SHIFT: u8 = 4;
pub const WIN: u8 = 8;

/// HID usage pages the remote reader reports.
pub const PAGE_CONSUMER: u16 = 0x0C;
/// Windows Media Center remotes' vendor page.
pub const PAGE_MCE: u16 = 0xFFBC;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct InputFile {
    pub schema: u32,
    pub keyboard: Vec<KeyBinding>,
    pub hid: Vec<HidBinding>,
    pub gamepad: Vec<PadBinding>,
    /// The hidden admin combination (only at home): opens the admin menu.
    pub admin_sequence: Vec<Action>,
    /// Gamepad: first repeat after this long…
    pub repeat_delay_ms: u64,
    /// …then one every this long.
    pub repeat_interval_ms: u64,
    /// Back+Start held this long = Home.
    pub chord_hold_ms: u64,
}

impl Default for InputFile {
    fn default() -> InputFile {
        InputFile {
            schema: INPUT_SCHEMA,
            keyboard: Vec::new(),
            hid: Vec::new(),
            gamepad: Vec::new(),
            admin_sequence: vec![
                Action::Up,
                Action::Up,
                Action::Down,
                Action::Down,
                Action::Left,
                Action::Right,
                Action::Left,
                Action::Right,
            ],
            repeat_delay_ms: 400,
            repeat_interval_ms: 120,
            chord_hold_ms: 500,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KeyBinding {
    /// Windows virtual-key code.
    pub vk: u16,
    #[serde(default)]
    pub ctrl: bool,
    #[serde(default)]
    pub alt: bool,
    #[serde(default)]
    pub shift: bool,
    #[serde(default)]
    pub win: bool,
    pub action: Option<Action>,
}

impl KeyBinding {
    fn mods(&self) -> u8 {
        (if self.ctrl { CTRL } else { 0 })
            | (if self.alt { ALT } else { 0 })
            | (if self.shift { SHIFT } else { 0 })
            | (if self.win { WIN } else { 0 })
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HidBinding {
    pub page: u16,
    pub usage: u16,
    pub action: Option<Action>,
}

/// Gamepad buttons that can be remapped. The D-pad and the left stick always
/// move, and the Back+Start chord is always Home, so nobody can lock
/// themselves out.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PadButton {
    A,
    B,
    X,
    Y,
    /// Left and right bumpers.
    Lb,
    Rb,
    /// Stick presses.
    Ls,
    Rs,
    Guide,
    /// Back or Start pressed and released alone (not as the chord).
    Back,
    Start,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PadBinding {
    pub button: PadButton,
    pub action: Option<Action>,
}

/// The compiled table the router uses.
#[derive(Clone, Debug, PartialEq)]
pub struct InputMap {
    keys: HashMap<(u16, u8), Action>,
    /// What the UI does with a key by itself (its own table, never remapped).
    ui_keys: HashMap<(u16, u8), Action>,
    hid: HashMap<(u16, u16), Action>,
    pad: HashMap<PadButton, Action>,
    pub admin_sequence: Vec<Action>,
    pub repeat_delay_ms: u64,
    pub repeat_interval_ms: u64,
    pub chord_hold_ms: u64,
}

impl Default for InputMap {
    fn default() -> InputMap {
        InputMap::from_file(&InputFile::default())
    }
}

/// Virtual-key codes used below.
pub mod vk {
    pub const BACKSPACE: u16 = 0x08;
    pub const ENTER: u16 = 0x0D;
    pub const SHIFT: u16 = 0x10;
    pub const CONTROL: u16 = 0x11;
    pub const ALT: u16 = 0x12;
    pub const ESCAPE: u16 = 0x1B;
    pub const SPACE: u16 = 0x20;
    pub const PAGE_UP: u16 = 0x21;
    pub const PAGE_DOWN: u16 = 0x22;
    pub const HOME: u16 = 0x24;
    pub const LEFT: u16 = 0x25;
    pub const UP: u16 = 0x26;
    pub const RIGHT: u16 = 0x27;
    pub const DOWN: u16 = 0x28;
    pub const DIGIT_0: u16 = 0x30;
    pub const LWIN: u16 = 0x5B;
    pub const RWIN: u16 = 0x5C;
    pub const APPS: u16 = 0x5D;
    pub const NUMPAD_0: u16 = 0x60;
    pub const F4: u16 = 0x73;
    pub const F11: u16 = 0x7A;
    pub const LSHIFT: u16 = 0xA0;
    pub const RSHIFT: u16 = 0xA1;
    pub const LCONTROL: u16 = 0xA2;
    pub const RCONTROL: u16 = 0xA3;
    pub const LALT: u16 = 0xA4;
    pub const RALT: u16 = 0xA5;
    pub const BROWSER_BACK: u16 = 0xA6;
    pub const BROWSER_HOME: u16 = 0xAC;
    pub const VOLUME_MUTE: u16 = 0xAD;
    pub const VOLUME_DOWN: u16 = 0xAE;
    pub const VOLUME_UP: u16 = 0xAF;
    pub const NEXT_TRACK: u16 = 0xB0;
    pub const PREV_TRACK: u16 = 0xB1;
    pub const MEDIA_STOP: u16 = 0xB2;
    pub const PLAY_PAUSE: u16 = 0xB3;
    pub const TAB: u16 = 0x09;
    pub const W: u16 = 0x57;
    pub const PLAY: u16 = 0xFA;
}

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

fn default_keys() -> HashMap<(u16, u8), Action> {
    use Action as A;
    let mut keys: HashMap<(u16, u8), Action> = [
        (vk::UP, A::Up),
        (vk::DOWN, A::Down),
        (vk::LEFT, A::Left),
        (vk::RIGHT, A::Right),
        (vk::ENTER, A::Ok),
        (vk::SPACE, A::Ok),
        (vk::ESCAPE, A::Back),
        (vk::BACKSPACE, A::Back),
        (vk::BROWSER_BACK, A::Back),
        (vk::HOME, A::Home),
        (vk::BROWSER_HOME, A::Home),
        (vk::APPS, A::Menu),
        (vk::PAGE_UP, A::RowPrev),
        (vk::PAGE_DOWN, A::RowNext),
        (vk::PLAY_PAUSE, A::PlayPause),
        (vk::PLAY, A::PlayPause),
        (vk::MEDIA_STOP, A::Stop),
        (vk::NEXT_TRACK, A::FastForward),
        (vk::PREV_TRACK, A::Rewind),
        (vk::VOLUME_UP, A::VolumeUp),
        (vk::VOLUME_DOWN, A::VolumeDown),
        (vk::VOLUME_MUTE, A::Mute),
    ]
    .into_iter()
    .map(|(k, a)| ((k, 0), a))
    .collect();
    for (i, digit) in DIGITS.into_iter().enumerate() {
        let i = i as u16;
        keys.insert((vk::DIGIT_0 + i, 0), digit);
        keys.insert((vk::NUMPAD_0 + i, 0), digit);
    }
    // Media Center remotes that act as keyboards send Win+Alt+Enter for the green button.
    keys.insert((vk::ENTER, WIN | ALT), A::Home);
    keys
}

/// Only remote buttons Windows does not already turn into keys: the others
/// (volume, media, AC Home, AC Back) arrive as keyboard events too.
fn default_hid() -> HashMap<(u16, u16), Action> {
    use Action as A;
    [
        ((PAGE_CONSUMER, 0x0040), A::Menu),
        ((PAGE_CONSUMER, 0x0041), A::Ok),
        ((PAGE_CONSUMER, 0x0042), A::Up),
        ((PAGE_CONSUMER, 0x0043), A::Down),
        ((PAGE_CONSUMER, 0x0044), A::Left),
        ((PAGE_CONSUMER, 0x0045), A::Right),
        ((PAGE_CONSUMER, 0x0046), A::Back),
        ((PAGE_MCE, 0x0D), A::Home),
    ]
    .into_iter()
    .collect()
}

fn default_pad() -> HashMap<PadButton, Action> {
    use Action as A;
    [
        (PadButton::A, A::Ok),
        (PadButton::B, A::Back),
        (PadButton::Lb, A::RowPrev),
        (PadButton::Rb, A::RowNext),
        (PadButton::Guide, A::Home),
        (PadButton::Back, A::Back),
        (PadButton::Start, A::Menu),
    ]
    .into_iter()
    .collect()
}

impl InputMap {
    /// Defaults with the file's entries on top. Call [`InputFile::problems`] first.
    pub fn from_file(file: &InputFile) -> InputMap {
        let mut keys = default_keys();
        let ui_keys = keys.iter().filter(|((k, m), _)| ui_reads_key(*k, *m)).map(|(&k, &a)| (k, a)).collect();
        for b in &file.keyboard {
            set(&mut keys, (b.vk, b.mods()), b.action);
        }
        let mut hid = default_hid();
        for b in &file.hid {
            set(&mut hid, (b.page, b.usage), b.action);
        }
        let mut pad = default_pad();
        for b in &file.gamepad {
            set(&mut pad, b.button, b.action);
        }
        InputMap {
            keys,
            ui_keys,
            hid,
            pad,
            admin_sequence: file.admin_sequence.clone(),
            repeat_delay_ms: file.repeat_delay_ms,
            repeat_interval_ms: file.repeat_interval_ms,
            chord_hold_ms: file.chord_hold_ms,
        }
    }

    pub fn key(&self, vk: u16, mods: u8) -> Option<Action> {
        self.keys.get(&(vk, mods)).copied()
    }

    /// True when the UI, in front, already turns this key into `action` itself.
    pub fn ui_does(&self, vk: u16, mods: u8, action: Action) -> bool {
        self.ui_keys.get(&(vk, mods)) == Some(&action)
    }

    pub fn hid(&self, page: u16, usage: u16) -> Option<Action> {
        self.hid.get(&(page, usage)).copied()
    }

    pub fn pad(&self, button: PadButton) -> Option<Action> {
        self.pad.get(&button).copied()
    }
}

fn set<K: std::hash::Hash + Eq>(map: &mut HashMap<K, Action>, key: K, action: Option<Action>) {
    match action {
        Some(a) => map.insert(key, a),
        None => map.remove(&key),
    };
}

impl InputFile {
    /// Plain-words problems; an empty list means the file is usable.
    pub fn problems(&self) -> Vec<String> {
        let mut p = Vec::new();
        if self.schema > INPUT_SCHEMA {
            p.push(format!("input.json is from a newer version (schema {})", self.schema));
        }
        if !(4..=16).contains(&self.admin_sequence.len()) {
            p.push("the admin combination needs 4 to 16 presses".into());
        }
        if self.admin_sequence.contains(&Action::Home) {
            p.push("the admin combination cannot use Home (Home always goes home)".into());
        }
        if !(150..=2_000).contains(&self.repeat_delay_ms) {
            p.push("repeatDelayMs must be 150 to 2000".into());
        }
        if !(50..=1_000).contains(&self.repeat_interval_ms) {
            p.push("repeatIntervalMs must be 50 to 1000".into());
        }
        if !(200..=3_000).contains(&self.chord_hold_ms) {
            p.push("chordHoldMs must be 200 to 3000".into());
        }
        p
    }
}

pub fn input_file_path(paths: &ConfigPaths) -> PathBuf {
    paths.input_file()
}

/// The `button` text of a setup `rawPress` for a gamepad button, and back.
pub fn pad_button_name(button: PadButton) -> &'static str {
    match button {
        PadButton::A => "a",
        PadButton::B => "b",
        PadButton::X => "x",
        PadButton::Y => "y",
        PadButton::Lb => "lb",
        PadButton::Rb => "rb",
        PadButton::Ls => "ls",
        PadButton::Rs => "rs",
        PadButton::Guide => "guide",
        PadButton::Back => "back",
        PadButton::Start => "start",
    }
}

/// The setup wizard's input test: `map` says which button the person pressed
/// for each action (`RawPress::button`). Those buttons are written into
/// `input.json` on top of what is there. D-pad buttons always move and
/// cannot be changed.
pub fn save_test_map(
    paths: &ConfigPaths,
    device_id: &str,
    map: &std::collections::BTreeMap<launcher_core::protocol::TestAction, String>,
) -> Result<(), String> {
    let path = input_file_path(paths);
    let mut file: InputFile = read_json(&path).map_err(|e| e.to_string())?.unwrap_or_default();
    let gamepad = device_id.starts_with("xinput-");
    for (test, button) in map {
        let action = Some(test.action());
        if let Some(code) = button.strip_prefix("key:") {
            let vk: u16 = code.parse().map_err(|_| format!("\"{button}\" is not a key"))?;
            file.keyboard.retain(|b| !(b.vk == vk && b.mods() == 0));
            file.keyboard.push(KeyBinding { vk, ctrl: false, alt: false, shift: false, win: false, action });
        } else if let Some(rest) = button.strip_prefix("hid:") {
            let parsed = rest.split_once(':').and_then(|(p, u)| Some((p.parse().ok()?, u.parse().ok()?)));
            let (page, usage): (u16, u16) = parsed.ok_or_else(|| format!("\"{button}\" is not a remote button"))?;
            file.hid.retain(|b| !(b.page == page && b.usage == usage));
            file.hid.push(HidBinding { page, usage, action });
        } else if gamepad {
            if button.starts_with("dpad") {
                return Err("The D-pad always moves; it cannot be changed.".into());
            }
            let pad: PadButton = serde_json::from_value(serde_json::Value::String(button.clone()))
                .map_err(|_| format!("\"{button}\" is not a controller button"))?;
            file.gamepad.retain(|b| b.button != pad);
            file.gamepad.push(PadBinding { button: pad, action });
        } else {
            return Err(format!("\"{button}\" is not a button of {device_id}"));
        }
    }
    let problems = file.problems();
    if !problems.is_empty() {
        return Err(problems.join("; "));
    }
    launcher_core::config::write_json(&path, &file).map_err(|e| format!("input.json was not saved ({e})"))
}

/// The keyboard keys `input.json` remaps (sorted, once each), for the UI's
/// `inputMap` message. Empty when the file is missing or broken (the daemon
/// then uses the defaults, so nothing is remapped).
pub fn remapped_keys(paths: &ConfigPaths) -> Vec<u16> {
    let Ok(Some(file)) = read_json::<InputFile>(&input_file_path(paths)) else { return Vec::new() };
    if !file.problems().is_empty() {
        return Vec::new();
    }
    let mut keys: Vec<u16> = file.keyboard.iter().map(|b| b.vk).collect();
    keys.sort_unstable();
    keys.dedup();
    keys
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

/// Keys the launcher's own screens read themselves while they are in front
/// (`launcher/ui/src/core/input.ts`): the daemon must not send them again.
fn ui_reads_key(vk: u16, mods: u8) -> bool {
    mods == 0
        && (matches!(
            vk,
            vk::UP
                | vk::DOWN
                | vk::LEFT
                | vk::RIGHT
                | vk::ENTER
                | vk::SPACE
                | vk::ESCAPE
                | vk::BACKSPACE
                | vk::BROWSER_BACK
                | vk::HOME
                | vk::BROWSER_HOME
                | vk::APPS
                | vk::PAGE_UP
                | vk::PAGE_DOWN
                | vk::PLAY_PAUSE
                | vk::MEDIA_STOP
        ) || (vk::DIGIT_0..vk::DIGIT_0 + 10).contains(&vk)
            || (vk::NUMPAD_0..vk::NUMPAD_0 + 10).contains(&vk))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_cover_the_remote() {
        let m = InputMap::default();
        assert_eq!(m.key(vk::UP, 0), Some(Action::Up));
        assert_eq!(m.key(vk::ENTER, 0), Some(Action::Ok));
        assert_eq!(m.key(vk::BROWSER_HOME, 0), Some(Action::Home));
        assert_eq!(m.key(vk::NUMPAD_0 + 7, 0), Some(Action::Digit7));
        assert_eq!(m.key(vk::ENTER, WIN | ALT), Some(Action::Home));
        assert_eq!(m.key(vk::ENTER, CTRL), None, "modifiers must match exactly");
        assert_eq!(m.hid(PAGE_MCE, 0x0D), Some(Action::Home));
        assert_eq!(m.hid(PAGE_CONSUMER, 0x00E9), None, "volume arrives as a key already");
        assert_eq!(m.pad(PadButton::Lb), Some(Action::RowPrev));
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
        assert_eq!(m.key(vk::HOME, 0), None);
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

        let dir = std::env::temp_dir().join(format!("tvl-input-{}", std::process::id()));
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
        assert!(!m.ui_does(vk::VOLUME_UP, 0, Action::VolumeUp));
    }

    #[test]
    fn the_input_test_writes_input_json() {
        use launcher_core::protocol::TestAction;
        let dir = std::env::temp_dir().join(format!("tvl-input-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let paths = ConfigPaths::new(&dir);
        let map = [(TestAction::Ok, "key:13".to_string()), (TestAction::Back, "hid:12:548".to_string())];
        save_test_map(&paths, "keyboard", &map.into_iter().collect()).unwrap();
        let pad = [(TestAction::Home, "y".to_string())];
        save_test_map(&paths, "xinput-0", &pad.into_iter().collect()).unwrap();
        // Saving the same button again replaces it.
        let again = [(TestAction::Back, "y".to_string())];
        save_test_map(&paths, "xinput-1", &again.into_iter().collect()).unwrap();
        let (map, problems) = load_input_map(&input_file_path(&paths));
        assert!(problems.is_empty());
        assert_eq!(map.key(13, 0), Some(Action::Ok));
        assert_eq!(map.hid(12, 548), Some(Action::Back));
        assert_eq!(map.pad(PadButton::Y), Some(Action::Back));
        for (device, button) in [("xinput-0", "dpadUp"), ("xinput-0", "z"), ("keyboard", "a"), ("keyboard", "key:x")] {
            let bad = [(TestAction::Up, button.to_string())];
            assert!(save_test_map(&paths, device, &bad.into_iter().collect()).is_err(), "{button}");
        }
        assert_eq!(pad_button_name(PadButton::Lb), "lb");
        let _ = std::fs::remove_dir_all(dir);
    }
}
