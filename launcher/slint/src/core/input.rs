//! Keyboard keys to the plan §4.6 actions (launcher/ui/src/core/input.ts).
//! Remotes that act as keyboards send these keys; the daemon sends the rest
//! as `input` messages, which take the same path in the core.

use std::collections::HashSet;

use launcher_core::protocol::Action;
use slint::platform::Key;

/// What a key press carries (Slint's `KeyEvent`, reduced to what the core reads).
#[derive(Clone, Debug, Default)]
pub struct KeyPress {
    /// Slint's key text: a character, or one of `slint::platform::Key`'s codes.
    pub text: String,
    pub alt: bool,
    pub control: bool,
    pub meta: bool,
}

impl KeyPress {
    pub fn key(key: Key) -> KeyPress {
        KeyPress { text: char::from(key).to_string(), ..KeyPress::default() }
    }

    pub fn text(text: &str) -> KeyPress {
        KeyPress { text: text.to_string(), ..KeyPress::default() }
    }
}

fn is(text: &str, key: Key) -> bool {
    let mut chars = text.chars();
    chars.next() == Some(char::from(key)) && chars.next().is_none()
}

const KEYS: [(Key, Action); 12] = [
    (Key::UpArrow, Action::Up),
    (Key::DownArrow, Action::Down),
    (Key::LeftArrow, Action::Left),
    (Key::RightArrow, Action::Right),
    (Key::Return, Action::Ok),
    (Key::Space, Action::Ok),
    (Key::Escape, Action::Back),
    (Key::Backspace, Action::Back),
    (Key::Back, Action::Back),
    (Key::Home, Action::Home),
    (Key::PageUp, Action::RowPrev),
    (Key::PageDown, Action::RowNext),
];

/// Windows virtual-key codes of the keys above, for `inputMap`: a key the
/// daemon remaps (input.json) arrives as an `input` message, so the UI must
/// not also give it its own meaning.
fn virtual_key(text: &str) -> Option<u16> {
    let table: [(Key, u16); 13] = [
        (Key::UpArrow, 0x26),
        (Key::DownArrow, 0x28),
        (Key::LeftArrow, 0x25),
        (Key::RightArrow, 0x27),
        (Key::Return, 0x0d),
        (Key::Space, 0x20),
        (Key::Escape, 0x1b),
        (Key::Backspace, 0x08),
        (Key::Back, 0xa6),
        (Key::Home, 0x24),
        (Key::PageUp, 0x21),
        (Key::PageDown, 0x22),
        (Key::Menu, 0x5d),
    ];
    if let Some((_, vk)) = table.iter().find(|(k, _)| is(text, *k)) {
        return Some(*vk);
    }
    let mut chars = text.chars();
    match (chars.next(), chars.next()) {
        // Digits and letters: the VK code is the upper-case ASCII code.
        (Some(c), None) if c.is_ascii_alphanumeric() => Some(c.to_ascii_uppercase() as u16),
        _ => None,
    }
}

/// The keys `input.json` remaps (from the daemon's `inputMap` message).
#[derive(Default)]
pub struct KeyMap {
    remapped: HashSet<u16>,
}

impl KeyMap {
    pub fn set_remapped(&mut self, vks: &[u16]) {
        self.remapped = vks.iter().copied().collect();
    }

    /// The action for a key press, or `None` if the key is not one of ours.
    /// `typing`: a text field has the keyboard, so Space and Backspace type.
    pub fn action(&self, press: &KeyPress, typing: bool) -> Option<Action> {
        if press.alt || press.control || press.meta {
            return None;
        }
        if let Some(vk) = virtual_key(&press.text)
            && self.remapped.contains(&vk)
        {
            return None;
        }
        if typing && (is(&press.text, Key::Space) || is(&press.text, Key::Backspace)) {
            return None;
        }
        let mut chars = press.text.chars();
        if let (Some(c), None) = (chars.next(), chars.next())
            && c.is_ascii_digit()
        {
            return digit(c);
        }
        KEYS.iter().find(|(k, _)| is(&press.text, *k)).map(|(_, a)| *a)
    }
}

fn digit(c: char) -> Option<Action> {
    Some(match c {
        '0' => Action::Digit0,
        '1' => Action::Digit1,
        '2' => Action::Digit2,
        '3' => Action::Digit3,
        '4' => Action::Digit4,
        '5' => Action::Digit5,
        '6' => Action::Digit6,
        '7' => Action::Digit7,
        '8' => Action::Digit8,
        '9' => Action::Digit9,
        _ => return None,
    })
}

/// The digit an action stands for (`digit3` -> 3).
pub fn digit_of(action: Action) -> Option<u8> {
    let all = [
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
    all.iter().position(|a| *a == action).map(|i| i as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arrows_ok_back_home_and_rows() {
        let map = KeyMap::default();
        assert_eq!(map.action(&KeyPress::key(Key::UpArrow), false), Some(Action::Up));
        assert_eq!(map.action(&KeyPress::key(Key::Return), false), Some(Action::Ok));
        assert_eq!(map.action(&KeyPress::key(Key::Escape), false), Some(Action::Back));
        assert_eq!(map.action(&KeyPress::key(Key::Home), false), Some(Action::Home));
        assert_eq!(map.action(&KeyPress::key(Key::PageDown), false), Some(Action::RowNext));
        assert_eq!(map.action(&KeyPress::text("7"), false), Some(Action::Digit7));
        assert_eq!(map.action(&KeyPress::text("x"), false), None);
    }

    #[test]
    fn modifiers_leave_the_key_alone() {
        let map = KeyMap::default();
        let press = KeyPress { control: true, ..KeyPress::key(Key::Home) };
        assert_eq!(map.action(&press, false), None);
    }

    #[test]
    fn remapped_keys_are_left_to_the_daemon() {
        let mut map = KeyMap::default();
        map.set_remapped(&[0x24, 0x31]);
        assert_eq!(map.action(&KeyPress::key(Key::Home), false), None);
        assert_eq!(map.action(&KeyPress::text("1"), false), None);
        assert_eq!(map.action(&KeyPress::key(Key::UpArrow), false), Some(Action::Up));
    }

    #[test]
    fn typing_keeps_space_and_backspace() {
        let map = KeyMap::default();
        assert_eq!(map.action(&KeyPress::key(Key::Space), true), None);
        assert_eq!(map.action(&KeyPress::key(Key::Backspace), true), None);
        assert_eq!(map.action(&KeyPress::key(Key::Home), true), Some(Action::Home));
    }

    #[test]
    fn digits_round_trip() {
        assert_eq!(digit_of(Action::Digit4), Some(4));
        assert_eq!(digit_of(Action::Ok), None);
    }
}
