//! The focus core (the Rust form of launcher/ui/src/core/focus.tsx): which
//! item is focused, where the arrows go, what OK, Back and Home do, and the
//! mouse rules. Plain Rust, unit-tested without a window: the window side
//! (src/core/walk.rs) only reports the items on screen and their rectangles,
//! and draws the ring (ui/core/focus.slint).
//!
//! Rules (input rule, plan §4.1):
//! - one item is always focused: if the focused item goes away, or nothing is
//!   focused, the first item on screen takes the focus;
//! - arrows move by geometry (navigation.rs); rowPrev/rowNext move up/down;
//! - OK chooses the focused item; Back goes to the most recently added back
//!   handler (the most deeply nested sub-screen) first; Home is never given
//!   to a screen;
//! - the mouse: hovering focuses, clicking chooses, right-click is Back, the
//!   wheel moves between rows (one step per burst).

use launcher_core::protocol::Action;

use super::navigation::{Direction, Rect, next_index};

/// One focusable item on screen, in tree order.
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub id: String,
    pub rect: Rect,
    /// A text field (`TextField` in ui/core/focus.slint): a real keyboard types into it.
    pub text_field: bool,
}

/// A sub-screen that takes Back while it is open (React's `useBackHandler`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BackHandler {
    /// The screen that added it (it is told when Back is pressed).
    pub screen: String,
    /// The screen's own name for it ("general", "colour-editor" ...).
    pub key: String,
}

/// What the caller has to do after an action.
#[derive(Clone, Debug, PartialEq)]
pub enum Outcome {
    /// Nothing changed.
    None,
    /// The focus moved; tell the screen and redraw.
    Moved,
    /// OK on this item.
    Select(String),
    /// Back: a sub-screen's handler, or `None` for "close this screen".
    Back(Option<BackHandler>),
    /// Home: go to the home screen's first item and tell the daemon.
    Home,
    /// Any other action (digits, play/pause ...) for the current screen.
    Other(Action),
}

/// Wheel steps closer together than this count as one (a wheel sends bursts).
pub const WHEEL_GAP_MS: u64 = 250;

#[derive(Default)]
pub struct FocusCore {
    items: Vec<Item>,
    focused: Option<String>,
    back: Vec<BackHandler>,
    pointer: bool,
    last_wheel_ms: Option<u64>,
}

impl FocusCore {
    pub fn items(&self) -> &[Item] {
        &self.items
    }

    pub fn focused(&self) -> Option<&str> {
        self.focused.as_deref()
    }

    pub fn first(&self) -> Option<&str> {
        self.items.first().map(|i| i.id.as_str())
    }

    pub fn position(&self, id: &str) -> Option<usize> {
        self.items.iter().position(|i| i.id == id)
    }

    /// The items now on screen. Keeps the focus where it is if that item is
    /// still there; otherwise the first item takes it. True if the focus moved.
    pub fn set_items(&mut self, items: Vec<Item>) -> bool {
        self.items = items;
        let still_there = self.focused.as_deref().is_some_and(|f| self.position(f).is_some());
        if still_there {
            return false;
        }
        let first = self.first().map(str::to_owned);
        let changed = first != self.focused;
        self.focused = first;
        changed
    }

    /// Focuses `id` if it is on screen (`focusItem`). False when it is not.
    pub fn focus(&mut self, id: &str) -> bool {
        if self.position(id).is_none() {
            return false;
        }
        if self.focused.as_deref() != Some(id) {
            self.focused = Some(id.to_owned());
        }
        true
    }

    /// Focuses the first item. True if the focus moved.
    pub fn focus_first(&mut self) -> bool {
        let first = self.first().map(str::to_owned);
        let changed = first != self.focused;
        self.focused = first;
        changed
    }

    fn step(&mut self, direction: Direction) -> Outcome {
        let Some(current) = self.focused.as_deref().and_then(|f| self.position(f)) else {
            return if self.focus_first() { Outcome::Moved } else { Outcome::None };
        };
        let boxes: Vec<Rect> = self.items.iter().map(|i| i.rect).collect();
        let next = next_index(&boxes, current, direction);
        if next == current {
            return Outcome::None;
        }
        self.focused = Some(self.items[next].id.clone());
        Outcome::Moved
    }

    /// One remote button, key or daemon `input` message.
    pub fn handle(&mut self, action: Action) -> Outcome {
        match action {
            Action::Up => self.step(Direction::Up),
            Action::Down => self.step(Direction::Down),
            Action::Left => self.step(Direction::Left),
            Action::Right => self.step(Direction::Right),
            Action::RowPrev => self.step(Direction::Up),
            Action::RowNext => self.step(Direction::Down),
            Action::Ok => match &self.focused {
                Some(id) if self.position(id).is_some() => Outcome::Select(id.clone()),
                _ => Outcome::None,
            },
            Action::Back => Outcome::Back(self.back.last().cloned()),
            Action::Home => Outcome::Home,
            other => Outcome::Other(other),
        }
    }

    /// A sub-screen takes Back until `pop_back` (the most recent goes first).
    pub fn push_back(&mut self, screen: &str, key: &str) {
        self.pop_back(screen, key);
        self.back.push(BackHandler { screen: screen.to_owned(), key: key.to_owned() });
    }

    pub fn pop_back(&mut self, screen: &str, key: &str) {
        self.back.retain(|h| !(h.screen == screen && h.key == key));
    }

    /// A screen that leaves takes its handlers with it.
    pub fn clear_back(&mut self, screen: &str) {
        self.back.retain(|h| h.screen != screen);
    }

    pub fn back_handlers(&self) -> &[BackHandler] {
        &self.back
    }

    /// A mouse is in use (true) or a key was pressed (false). True if it changed.
    pub fn set_pointer(&mut self, on: bool) -> bool {
        let changed = self.pointer != on;
        self.pointer = on;
        changed
    }

    pub fn pointer(&self) -> bool {
        self.pointer
    }

    /// Mouse hover: focus the item under the pointer.
    pub fn hover(&mut self, id: &str) -> bool {
        let changed = self.focused.as_deref() != Some(id);
        self.pointer = true;
        self.focus(id) && changed
    }

    /// The wheel: one row per burst. Slint's delta is positive when the wheel
    /// turns away from the viewer (up).
    pub fn wheel(&mut self, delta_y: f32, now_ms: u64) -> Option<Action> {
        if delta_y == 0.0 {
            return None;
        }
        if self.last_wheel_ms.is_some_and(|last| now_ms.saturating_sub(last) < WHEEL_GAP_MS) {
            return None;
        }
        self.last_wheel_ms = Some(now_ms);
        Some(if delta_y < 0.0 { Action::Down } else { Action::Up })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(id: &str, x: f32, y: f32) -> Item {
        Item { id: id.into(), rect: Rect::new(x, y, 100.0, 80.0), text_field: false }
    }

    /// Two rows of two.
    fn grid() -> Vec<Item> {
        vec![item("a", 0.0, 0.0), item("b", 120.0, 0.0), item("c", 0.0, 100.0), item("d", 120.0, 100.0)]
    }

    #[test]
    fn the_first_item_takes_the_focus() {
        let mut core = FocusCore::default();
        assert!(core.set_items(grid()));
        assert_eq!(core.focused(), Some("a"));
    }

    #[test]
    fn the_focus_stays_when_its_item_stays_and_moves_when_it_goes() {
        let mut core = FocusCore::default();
        core.set_items(grid());
        core.focus("d");
        assert!(!core.set_items(grid()));
        assert_eq!(core.focused(), Some("d"));
        assert!(core.set_items(vec![item("a", 0.0, 0.0), item("b", 120.0, 0.0)]));
        assert_eq!(core.focused(), Some("a"));
        core.set_items(Vec::new());
        assert_eq!(core.focused(), None);
    }

    #[test]
    fn arrows_and_rows_move_by_geometry() {
        let mut core = FocusCore::default();
        core.set_items(grid());
        assert_eq!(core.handle(Action::Right), Outcome::Moved);
        assert_eq!(core.focused(), Some("b"));
        assert_eq!(core.handle(Action::RowNext), Outcome::Moved);
        assert_eq!(core.focused(), Some("d"));
        assert_eq!(core.handle(Action::Down), Outcome::None);
        assert_eq!(core.handle(Action::RowPrev), Outcome::Moved);
        assert_eq!(core.focused(), Some("b"));
    }

    #[test]
    fn ok_chooses_the_focused_item() {
        let mut core = FocusCore::default();
        core.set_items(grid());
        core.focus("c");
        assert_eq!(core.handle(Action::Ok), Outcome::Select("c".into()));
    }

    #[test]
    fn focus_item_needs_the_item_on_screen() {
        let mut core = FocusCore::default();
        core.set_items(grid());
        assert!(!core.focus("zz"));
        assert_eq!(core.focused(), Some("a"));
    }

    #[test]
    fn back_goes_to_the_most_recent_handler_first() {
        let mut core = FocusCore::default();
        assert_eq!(core.handle(Action::Back), Outcome::Back(None));
        core.push_back("settings", "general");
        core.push_back("settings", "picker");
        let top = |s: &str, k: &str| Outcome::Back(Some(BackHandler { screen: s.into(), key: k.into() }));
        assert_eq!(core.handle(Action::Back), top("settings", "picker"));
        core.pop_back("settings", "picker");
        assert_eq!(core.handle(Action::Back), top("settings", "general"));
        core.push_back("themes", "editor");
        core.clear_back("themes");
        assert_eq!(core.handle(Action::Back), top("settings", "general"));
    }

    #[test]
    fn home_is_never_a_screen_action() {
        let mut core = FocusCore::default();
        core.set_items(grid());
        core.push_back("settings", "general");
        assert_eq!(core.handle(Action::Home), Outcome::Home);
        assert_eq!(core.handle(Action::Digit3), Outcome::Other(Action::Digit3));
    }

    #[test]
    fn hover_focuses_and_marks_the_mouse() {
        let mut core = FocusCore::default();
        core.set_items(grid());
        assert!(core.hover("d"));
        assert!(core.pointer());
        assert_eq!(core.focused(), Some("d"));
        assert!(!core.hover("d"));
        assert!(core.set_pointer(false));
    }

    #[test]
    fn the_wheel_moves_one_row_per_burst() {
        let mut core = FocusCore::default();
        assert_eq!(core.wheel(-120.0, 1000), Some(Action::Down));
        assert_eq!(core.wheel(-120.0, 1100), None);
        assert_eq!(core.wheel(120.0, 1300), Some(Action::Up));
        assert_eq!(core.wheel(0.0, 2000), None);
    }

    // Mutation testing (docs/testing/mutants.md): what each call answers.

    #[test]
    fn the_wheel_gap_is_exact() {
        let mut core = FocusCore::default();
        assert_eq!(core.wheel(-1.0, 1000), Some(Action::Down));
        assert_eq!(core.wheel(-1.0, 1000 + WHEEL_GAP_MS - 1), None, "still the same burst");
        assert_eq!(core.wheel(-1.0, 1000 + WHEEL_GAP_MS), Some(Action::Down), "a new burst");
        // A wheel step that does nothing does not start a burst.
        let mut core = FocusCore::default();
        assert_eq!(core.wheel(0.0, 5000), None);
        assert_eq!(core.wheel(1.0, 5001), Some(Action::Up));
    }

    #[test]
    fn calls_report_exactly_what_changed() {
        let mut core = FocusCore::default();
        assert!(!core.set_items(Vec::new()), "nothing to focus, nothing moved");
        assert_eq!(core.focused(), None);
        assert_eq!(core.first(), None);
        assert!(!core.focus_first());
        assert_eq!(core.handle(Action::Right), Outcome::None, "no items: no move");
        assert_eq!(core.handle(Action::Ok), Outcome::None, "no items: nothing to choose");
        assert!(core.set_items(grid()));
        assert_eq!(core.items(), grid().as_slice());
        assert_eq!(core.first(), Some("a"));
        assert_eq!(core.position("a"), Some(0));
        assert_eq!(core.position("c"), Some(2));
        assert_eq!(core.position("zz"), None);
        assert!(!core.focus_first(), "already on the first item");
        assert!(core.focus("c"));
        assert!(core.focus("c"), "focusing the focused item is fine");
        assert_eq!(core.focused(), Some("c"));
        assert!(core.focus_first());
        assert_eq!(core.focused(), Some("a"));
        // Items that change but keep the focused one: no move.
        assert!(!core.set_items(vec![item("x", 0.0, 0.0), item("a", 120.0, 0.0)]));
        assert_eq!(core.focused(), Some("a"));
        // The focused item goes: the first takes it.
        assert!(core.set_items(vec![item("x", 0.0, 0.0)]));
        assert_eq!(core.focused(), Some("x"));
    }

    #[test]
    fn ok_needs_the_focused_item_on_screen() {
        let mut core = FocusCore::default();
        core.set_items(grid());
        core.focus("d");
        core.items.retain(|i| i.id != "d");
        assert_eq!(core.handle(Action::Ok), Outcome::None);
        // An arrow with the focus gone starts again from the first item.
        assert_eq!(core.handle(Action::Down), Outcome::Moved);
        assert_eq!(core.focused(), Some("a"));
    }

    #[test]
    fn back_handlers_are_per_screen_and_key() {
        let mut core = FocusCore::default();
        core.push_back("settings", "general");
        core.push_back("themes", "general");
        core.push_back("settings", "picker");
        core.push_back("settings", "general");
        let keys = |core: &FocusCore| -> Vec<String> {
            core.back_handlers().iter().map(|h| format!("{}/{}", h.screen, h.key)).collect()
        };
        assert_eq!(
            keys(&core),
            ["themes/general", "settings/picker", "settings/general"],
            "pushed again: moved to the top, once"
        );
        core.pop_back("settings", "general");
        assert_eq!(keys(&core), ["themes/general", "settings/picker"]);
        core.pop_back("settings", "editor");
        core.pop_back("icons", "picker");
        assert_eq!(keys(&core), ["themes/general", "settings/picker"], "only that screen's key goes");
        core.clear_back("settings");
        assert_eq!(keys(&core), ["themes/general"]);
    }

    #[test]
    fn the_pointer_flag_follows_the_mouse() {
        let mut core = FocusCore::default();
        core.set_items(grid());
        assert!(!core.pointer());
        assert!(!core.hover("zz"), "nothing there: no move");
        assert!(core.pointer(), "but the mouse is in use");
        assert_eq!(core.focused(), Some("a"));
        assert!(!core.hover("a"), "already focused");
        assert!(!core.set_pointer(true));
        assert!(core.set_pointer(false));
        assert!(!core.pointer());
        assert!(!core.set_pointer(false));
    }
}
