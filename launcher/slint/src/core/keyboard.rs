//! Tenfoot's on-screen keyboard (the core's; ui/core/keyboard.slint draws
//! it). A screen never shows it itself: it asks the core for text with
//! `Ctx::request_text`, and the core decides how the text is typed
//! ([`choice`]). The answer comes back through `Screen::text_entered`.
//!
//! Remote first: a QWERTY grid of five rows where the arrows wrap (left of
//! the first key is the last key of the row, up from the top row is the
//! bottom row), Shift (one letter) and Caps (sticks), a symbols page with
//! every ASCII punctuation mark, Space, Delete, Clear and Done, and for
//! passwords a Show/Hide toggle (dots otherwise). The focus comes back to the
//! last key used when the keyboard opens again. A real keyboard types into it
//! too. Pure logic: the tests below and tests/keyboard.rs drive it.

use launcher_core::config::OnScreenKeyboard;

/// What kind of text a screen asks for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TextMode {
    #[default]
    Text,
    /// Shown as dots unless "Show" is on.
    Password,
    /// A web or server address (no Show toggle; the same keys).
    Address,
}

/// A screen's request for text (`Ctx::request_text`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TextRequest {
    /// Given back in `Screen::text_entered`, so a screen can ask for several fields.
    pub key: String,
    pub mode: TextMode,
    /// What is being typed, said and shown above the field ("Password for Home-5G").
    pub title: String,
    /// The text the field starts with.
    pub initial: String,
}

/// How text is typed: the one place the core decides it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyboardChoice {
    /// Tenfoot's own keyboard (this file).
    Tenfoot,
    /// The system's on-screen keyboard: the daemon opens it (`systemKeyboard`;
    /// Windows' now, later whatever a Linux install provides) and it types
    /// into the field like a real keyboard ([`Typing`]).
    System,
    /// No on-screen keyboard: a real keyboard types into the field ([`Typing`]).
    Off,
}

/// Which keyboard opens when a screen asks for text: config.json's
/// `onScreenKeyboard` (setup's Look step and Settings set it).
pub fn choice(setting: OnScreenKeyboard) -> KeyboardChoice {
    match setting {
        OnScreenKeyboard::Tenfoot => KeyboardChoice::Tenfoot,
        OnScreenKeyboard::System => KeyboardChoice::System,
        OnScreenKeyboard::Off => KeyboardChoice::Off,
    }
}

/// The words for each choice, as setup and Settings show them.
pub const CHOICES: [(OnScreenKeyboard, &str, &str); 3] = [
    (OnScreenKeyboard::Tenfoot, "tenfoot", "Tenfoot keyboard"),
    (OnScreenKeyboard::System, "system", "Windows keyboard"),
    (OnScreenKeyboard::Off, "off", "None, I use a real keyboard"),
];

/// The value name of a choice ("tenfoot", "system", "off").
pub fn value_of(setting: OnScreenKeyboard) -> &'static str {
    CHOICES.iter().find(|(s, _, _)| *s == setting).map_or("tenfoot", |(_, v, _)| v)
}

/// The choice with this value name.
pub fn from_value(value: &str) -> Option<OnScreenKeyboard> {
    CHOICES.iter().find(|(_, v, _)| *v == value).map(|(s, _, _)| *s)
}

/// The one-line hint while text is typed in place with no on-screen keyboard,
/// after the remote's OK: how to turn a keyboard back on with the remote.
pub const OFF_HINT: &str =
    "No on-screen keyboard is on. Type on a keyboard and press Enter, or turn one on in Settings, On-screen keyboard.";
/// While the system's keyboard types.
pub const SYSTEM_HINT: &str = "Type with the Windows keyboard, then press Enter. Back stops typing.";
/// When typing on a real keyboard started it.
pub const TYPING_HINT: &str = "Type on the keyboard, then press Enter. Back stops typing.";

/// Text typed in place, without Tenfoot's keyboard: with `off` or `system`,
/// or when a real keyboard types into a focused field. The keys go to the
/// field that asked; the screen hears every change (`text_entered`, not
/// done) and Enter or OK ends it (done).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Typing {
    pub request: TextRequest,
    pub text: String,
    /// The item that asked (the focus stays on it while typing).
    pub field: Option<String>,
    /// The daemon opened the system keyboard for it (closed again at the end).
    pub system: bool,
    pub hint: &'static str,
}

impl Typing {
    pub fn new(request: TextRequest, field: Option<String>, system: bool, hint: &'static str) -> Typing {
        let text = request.initial.chars().take(MAX_LEN).collect();
        Typing { request, text, field, system, hint }
    }

    /// A character (control characters are ignored).
    pub fn type_char(&mut self, c: char) {
        if !c.is_control() && self.text.chars().count() < MAX_LEN {
            self.text.push(c);
        }
    }

    pub fn backspace(&mut self) {
        self.text.pop();
    }

    /// Dots for a password (no Show toggle without the keyboard).
    pub fn shown(&self) -> String {
        if self.request.mode == TextMode::Password {
            "•".repeat(self.text.chars().count())
        } else {
            self.text.clone()
        }
    }

    pub fn spoken(&self) -> String {
        let count = self.text.chars().count();
        let title = &self.request.title;
        if count == 0 {
            format!("{title}: empty")
        } else if self.request.mode == TextMode::Password {
            let s = if count == 1 { "" } else { "s" };
            format!("{title}: {count} character{s}, hidden")
        } else {
            format!("{title}: {}", self.text)
        }
    }
}

/// The voice-to-text key ("Speak", bottom row). Never on a password field:
/// a password said aloud is heard by the room.
pub const VOICE_KEY: bool = true;
/// Every key's focus id starts with this (the core keeps the focus on them while open).
pub const KEY_PREFIX: &str = "kb-";
/// Longest text the keyboard takes (a Wi-Fi password is at most 64 characters).
pub const MAX_LEN: usize = 256;
/// Each row is this many half-key units wide.
pub const ROW_UNITS: usize = 24;
pub const ROWS: usize = 5;

/// What a key does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyAct {
    Char(char),
    Delete,
    Shift,
    Caps,
    /// To the symbols page and back.
    Page,
    Space,
    Clear,
    /// Show or hide the password.
    Show,
    Done,
    /// Voice to text: the daemon listens and the words are typed here.
    Voice,
}

/// One key as it is drawn: row, position and width in half-key units.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Key {
    pub id: String,
    pub row: usize,
    pub x: usize,
    pub span: usize,
    pub act: KeyAct,
    /// What the key shows.
    pub label: String,
    /// What a screen reader says ("Letter Q", "Shift").
    pub name: String,
    /// A word rather than one character (drawn smaller).
    pub word: bool,
    /// A toggle (Shift, Caps, Show), and whether it is on.
    pub toggle: bool,
    pub on: bool,
    /// Drawn in the accent colour (Done).
    pub primary: bool,
}

/// What a press means for the screen that asked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    None,
    Done(String),
    /// The Speak key: listen (or stop listening).
    Speak,
}

const SYMBOLS: [&str; 3] = ["!@#$%^&*()-_", "=+[]{};:'\",.", "<>/?\\|`~"];
const LETTERS: [&str; 3] = ["qwertyuiop-@", "asdfghjkl:", "zxcvbnm,./"];

/// The spoken name of a character key.
fn char_name(c: char) -> String {
    let word = match c {
        '!' => "Exclamation mark",
        '@' => "At sign",
        '#' => "Hash",
        '$' => "Dollar",
        '%' => "Percent",
        '^' => "Caret",
        '&' => "Ampersand",
        '*' => "Star",
        '(' => "Left bracket",
        ')' => "Right bracket",
        '-' => "Dash",
        '_' => "Underscore",
        '=' => "Equals",
        '+' => "Plus",
        '[' => "Left square bracket",
        ']' => "Right square bracket",
        '{' => "Left curly bracket",
        '}' => "Right curly bracket",
        ';' => "Semicolon",
        ':' => "Colon",
        '\'' => "Apostrophe",
        '"' => "Quotation mark",
        ',' => "Comma",
        '.' => "Full stop",
        '<' => "Less than",
        '>' => "Greater than",
        '/' => "Slash",
        '?' => "Question mark",
        '\\' => "Backslash",
        '|' => "Vertical bar",
        '`' => "Backtick",
        '~' => "Tilde",
        c if c.is_ascii_digit() => return format!("Digit {c}"),
        c if c.is_ascii_uppercase() => return format!("Capital letter {c}"),
        c => return format!("Letter {}", c.to_ascii_uppercase()),
    };
    word.to_string()
}

#[derive(Default)]
pub struct Keyboard {
    request: Option<TextRequest>,
    text: String,
    shift: bool,
    caps: bool,
    symbols: bool,
    show: bool,
    /// The key the focus was on last (kept across openings).
    last: Option<String>,
}

impl Keyboard {
    /// Opens for a request; the focus goes to [`Keyboard::start_key`].
    pub fn open(&mut self, request: TextRequest) {
        self.text = request.initial.chars().take(MAX_LEN).collect();
        self.shift = false;
        self.symbols = false;
        self.show = false;
        self.request = Some(request);
    }

    /// Closes; returns the request and the text typed so far.
    pub fn close(&mut self) -> Option<(TextRequest, String)> {
        let request = self.request.take()?;
        Some((request, std::mem::take(&mut self.text)))
    }

    pub fn is_open(&self) -> bool {
        self.request.is_some()
    }

    pub fn request(&self) -> Option<&TextRequest> {
        self.request.as_ref()
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn showing_password(&self) -> bool {
        self.show
    }

    pub fn shift(&self) -> bool {
        self.shift
    }

    pub fn caps(&self) -> bool {
        self.caps
    }

    pub fn symbols(&self) -> bool {
        self.symbols
    }

    fn mode(&self) -> TextMode {
        self.request.as_ref().map(|r| r.mode).unwrap_or_default()
    }

    /// What the field shows: the text, or a dot per character for a hidden password.
    pub fn shown(&self) -> String {
        if self.mode() == TextMode::Password && !self.show {
            "•".repeat(self.text.chars().count())
        } else {
            self.text.clone()
        }
    }

    /// What a screen reader says for the field.
    pub fn spoken(&self) -> String {
        let title = self.request.as_ref().map(|r| r.title.as_str()).unwrap_or("Text");
        let count = self.text.chars().count();
        if count == 0 {
            format!("{title}: empty")
        } else if self.mode() == TextMode::Password && !self.show {
            let s = if count == 1 { "" } else { "s" };
            format!("{title}: {count} character{s}, hidden")
        } else {
            format!("{title}: {}", self.text)
        }
    }

    /// The key the focus starts on: the last key used, or the first letter.
    pub fn start_key(&self) -> String {
        let keys = self.keys();
        match &self.last {
            Some(id) if keys.iter().any(|k| &k.id == id) => id.clone(),
            _ => keys.iter().find(|k| k.row == 1).map(|k| k.id.clone()).unwrap_or_default(),
        }
    }

    /// The focus moved to this key.
    pub fn remember(&mut self, id: &str) {
        if self.keys().iter().any(|k| k.id == id) {
            self.last = Some(id.to_string());
        }
    }

    fn upper(&self) -> bool {
        self.shift != self.caps
    }

    /// Every visible key of the page shown now.
    pub fn keys(&self) -> Vec<Key> {
        let mut rows: Vec<Vec<(KeyAct, usize)>> = Vec::with_capacity(ROWS);
        let chars = |s: &str, span| s.chars().map(|c| (KeyAct::Char(c), span)).collect::<Vec<_>>();
        let mut digits = chars("1234567890", 2);
        digits.push((KeyAct::Delete, 4));
        rows.push(digits);
        if self.symbols {
            rows.push(chars(SYMBOLS[0], 2));
            rows.push(chars(SYMBOLS[1], 2));
            rows.push(chars(SYMBOLS[2], 3));
        } else {
            rows.push(chars(LETTERS[0], 2));
            let mut home = vec![(KeyAct::Caps, 4)];
            home.extend(chars(LETTERS[1], 2));
            rows.push(home);
            let mut bottom = vec![(KeyAct::Shift, 4)];
            bottom.extend(chars(LETTERS[2], 2));
            rows.push(bottom);
        }
        let password = self.mode() == TextMode::Password;
        let voice = if VOICE_KEY && !password { 4 } else { 0 };
        let space = ROW_UNITS - 4 - voice - 8 - if password { 4 } else { 0 };
        let mut last = vec![(KeyAct::Page, 4)];
        if voice > 0 {
            last.push((KeyAct::Voice, voice));
        }
        last.push((KeyAct::Space, space));
        if password {
            last.push((KeyAct::Show, 4));
        }
        last.extend([(KeyAct::Clear, 4), (KeyAct::Done, 4)]);
        rows.push(last);

        let mut keys = Vec::new();
        for (row, acts) in rows.into_iter().enumerate() {
            let mut x = 0;
            for (col, (act, span)) in acts.into_iter().enumerate() {
                keys.push(self.key(row, col, x, span, act));
                x += span;
            }
        }
        keys
    }

    fn key(&self, row: usize, col: usize, x: usize, span: usize, act: KeyAct) -> Key {
        let word = |label: &str, name: &str| (label.to_string(), name.to_string(), true);
        let (label, name, is_word) = match act {
            KeyAct::Char(c) => {
                let c = if self.upper() { c.to_ascii_uppercase() } else { c };
                (c.to_string(), char_name(c), false)
            }
            KeyAct::Delete => word("Delete", "Delete"),
            KeyAct::Shift => word("Shift", "Shift"),
            KeyAct::Caps => word("Caps", "Caps lock"),
            KeyAct::Page if self.symbols => word("ABC", "Letters"),
            KeyAct::Page => word("#+=", "Symbols"),
            KeyAct::Space => word("Space", "Space"),
            KeyAct::Clear => word("Clear", "Clear all"),
            KeyAct::Show if self.show => word("Hide", "Hide password"),
            KeyAct::Show => word("Show", "Show password"),
            KeyAct::Done => word("Done", "Done"),
            KeyAct::Voice => word("Speak", "Speak instead of typing"),
        };
        let on = match act {
            KeyAct::Shift => self.shift,
            KeyAct::Caps => self.caps,
            KeyAct::Show => self.show,
            _ => false,
        };
        Key {
            id: format!("{KEY_PREFIX}r{row}-c{col}"),
            row,
            x,
            span,
            act,
            label,
            name,
            word: is_word,
            toggle: matches!(act, KeyAct::Shift | KeyAct::Caps | KeyAct::Show),
            on,
            primary: act == KeyAct::Done,
        }
    }

    /// The key an arrow leads to from `from` (wrapping in both directions).
    pub fn neighbour(&self, from: &str, dx: i32, dy: i32) -> Option<String> {
        let keys = self.keys();
        let here = keys.iter().find(|k| k.id == from)?;
        if dy == 0 {
            let row: Vec<&Key> = keys.iter().filter(|k| k.row == here.row).collect();
            let at = row.iter().position(|k| k.id == here.id)? as i32;
            let n = row.len() as i32;
            return Some(row[(at + dx).rem_euclid(n) as usize].id.clone());
        }
        let target = (here.row as i32 + dy).rem_euclid(ROWS as i32) as usize;
        Some(nearest(&keys, target, 2 * here.x + here.span)?.id.clone())
    }

    /// A key at about the same place on the page shown now (after a page switch).
    pub fn same_place(&self, old: &Key) -> Option<String> {
        let keys = self.keys();
        if let Some(k) = keys.iter().find(|k| k.id == old.id) {
            return Some(k.id.clone());
        }
        nearest(&keys, old.row, 2 * old.x + old.span).map(|k| k.id.clone())
    }

    /// The key with this id, as it is now.
    pub fn find(&self, id: &str) -> Option<Key> {
        self.keys().into_iter().find(|k| k.id == id)
    }

    /// OK or a click on a key.
    pub fn press(&mut self, id: &str) -> Outcome {
        let Some(key) = self.find(id) else { return Outcome::None };
        match key.act {
            KeyAct::Char(c) => {
                let c = if self.upper() { c.to_ascii_uppercase() } else { c };
                self.push(c);
                self.shift = false;
            }
            KeyAct::Delete => {
                self.text.pop();
            }
            KeyAct::Shift => self.shift = !self.shift,
            KeyAct::Caps => {
                self.caps = !self.caps;
                self.shift = false;
            }
            KeyAct::Page => self.symbols = !self.symbols,
            KeyAct::Space => self.push(' '),
            KeyAct::Clear => self.text.clear(),
            KeyAct::Show => self.show = !self.show,
            KeyAct::Done => return Outcome::Done(self.text.clone()),
            KeyAct::Voice => return Outcome::Speak,
        }
        Outcome::None
    }

    /// A character from a real keyboard (typed as it is; Shift and Caps are its own).
    pub fn type_char(&mut self, c: char) {
        if !c.is_control() {
            self.push(c);
        }
    }

    /// Backspace on a real keyboard.
    pub fn backspace(&mut self) {
        self.text.pop();
    }

    fn push(&mut self, c: char) {
        if self.text.chars().count() < MAX_LEN {
            self.text.push(c);
        }
    }
}

/// The key in `row` whose centre (in quarter units, `2x + span`) is nearest.
fn nearest(keys: &[Key], row: usize, centre: usize) -> Option<&Key> {
    keys.iter().filter(|k| k.row == row).min_by_key(|k| (2 * k.x + k.span).abs_diff(centre))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn open(mode: TextMode) -> Keyboard {
        let mut k = Keyboard::default();
        k.open(TextRequest { key: "f".into(), mode, title: "Password for Home-5G".into(), initial: String::new() });
        k
    }

    fn id_of(k: &Keyboard, act: KeyAct) -> String {
        k.keys().into_iter().find(|key| key.act == act).map(|key| key.id).unwrap()
    }

    #[test]
    fn rows_fill_the_width() {
        for mode in [TextMode::Text, TextMode::Password, TextMode::Address] {
            let mut k = open(mode);
            for _ in 0..2 {
                for row in 0..ROWS {
                    let width: usize = k.keys().iter().filter(|key| key.row == row).map(|key| key.span).sum();
                    assert_eq!(width, ROW_UNITS, "{mode:?} row {row}, symbols {}", k.symbols);
                }
                k.press(&id_of(&k, KeyAct::Page));
            }
        }
    }

    #[test]
    fn the_two_pages_hold_every_printable_ascii_character() {
        let mut k = open(TextMode::Text);
        let mut seen: Vec<char> = Vec::new();
        for page in 0..2 {
            for key in k.keys() {
                if let KeyAct::Char(c) = key.act {
                    seen.push(c);
                    if c.is_ascii_lowercase() {
                        seen.push(c.to_ascii_uppercase());
                    }
                }
            }
            if page == 0 {
                k.press(&id_of(&k, KeyAct::Page));
            }
        }
        seen.push(' ');
        for c in ' '..='~' {
            assert!(seen.contains(&c), "{c:?} cannot be typed");
        }
    }

    #[test]
    fn the_setting_decides_the_keyboard_and_round_trips() {
        assert_eq!(choice(OnScreenKeyboard::Tenfoot), KeyboardChoice::Tenfoot);
        assert_eq!(choice(OnScreenKeyboard::System), KeyboardChoice::System);
        assert_eq!(choice(OnScreenKeyboard::Off), KeyboardChoice::Off);
        for (setting, value, _) in CHOICES {
            assert_eq!(from_value(value), Some(setting));
            assert_eq!(value_of(setting), value);
        }
        assert_eq!(from_value("nope"), None);
    }

    #[test]
    fn typing_in_place_keeps_passwords_hidden() {
        let request =
            TextRequest { key: "p".into(), mode: TextMode::Password, title: "Password".into(), initial: "ab".into() };
        let mut t = Typing::new(request, Some("field".into()), false, OFF_HINT);
        t.type_char('c');
        t.type_char('\u{7}');
        assert_eq!(t.text, "abc");
        assert_eq!(t.shown(), "•••");
        assert_eq!(t.spoken(), "Password: 3 characters, hidden");
        t.backspace();
        assert_eq!(t.text, "ab");
    }

    #[test]
    fn speak_is_there_except_for_passwords() {
        let mut k = open(TextMode::Text);
        let speak = id_of(&k, KeyAct::Voice);
        assert_eq!(k.press(&speak), Outcome::Speak);
        assert_eq!(k.text(), "", "the key types nothing itself");
        assert!(k.keys().iter().filter(|key| key.row == ROWS - 1).map(|key| key.span).sum::<usize>() == ROW_UNITS);
        let p = open(TextMode::Password);
        assert!(!p.keys().iter().any(|key| key.act == KeyAct::Voice));
        assert!(p.keys().iter().filter(|key| key.row == ROWS - 1).map(|key| key.span).sum::<usize>() == ROW_UNITS);
    }

    #[test]
    fn spoken_names() {
        assert_eq!(char_name('q'), "Letter Q");
        assert_eq!(char_name('Q'), "Capital letter Q");
        assert_eq!(char_name('7'), "Digit 7");
        assert_eq!(char_name('\\'), "Backslash");
        let mut k = open(TextMode::Password);
        k.press(&id_of(&k, KeyAct::Space));
        assert_eq!(k.spoken(), "Password for Home-5G: 1 character, hidden");
        assert_eq!(k.shown(), "•");
    }
}
