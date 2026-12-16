//! Pages in the glass look (ui/core/glass): the groups in the left column,
//! the options a row opens under itself, and the focused row's explanation.
//! The screens know nothing of it: their focus ids, messages and Back keys
//! are the same in every look.
//!
//! - A group is an item `group-<id>` of the left column. Moving onto it shows
//!   its rows (`GlassNav.group`); a page that is opened starts on the first.
//! - A row with a few options is an item `choice-<prefix>`; OK opens its
//!   options `<prefix>-<value>` under it, choosing one closes them again, and
//!   so does Back.
//! - A screen that asks for an item in another group, or among closed
//!   options, gets it: [`App::focus_id`] opens what holds it.

use launcher_core::protocol::Action;
use slint::{ComponentHandle, Model};

use super::App;
use crate::core::focus::{Item, Outcome};
use crate::{Choices, Focus, GlassNav, Tokens};

const GROUP: &str = "group-";
const CHOICE: &str = "choice-";
/// A page's own Back button: "settings-back". A page with groups has none.
const BACK: &str = "-back";
/// Room kept above and under the focused item of the left column, in rem,
/// and at most this share of the part for the rows.
const SIDE_MARGIN_REM: f32 = 3.0;
const ROWS_MARGIN_SHARE: f32 = 0.15;

impl App {
    pub(super) fn wire_glass(&self) {
        self.ui.global::<Choices>().on_label_of(|choices, value| {
            choices.iter().find(|c| c.value == value).map(|c| c.label).unwrap_or_default()
        });
    }

    /// Are the system screens in the glass look now?
    pub(super) fn glass(&self) -> bool {
        self.ui.global::<Tokens>().get_glass()
    }

    fn nav(&self) -> GlassNav<'_> {
        self.ui.global::<GlassNav>()
    }

    fn set_group(&self, group: &str, items: &[Item]) {
        let name = items.iter().find(|i| i.id == group).and_then(|i| i.place.as_ref()).map(|p| p.name.as_str());
        let nav = self.nav();
        nav.set_group(group.into());
        nav.set_group_name(name.unwrap_or_default().into());
        nav.set_open("".into());
    }

    /// Keeps the chosen group and the open options to what the page has:
    /// `None` when `items` can stay as they are, else the page must be looked
    /// at again.
    pub(super) fn settle_glass(&self, items: &[Item]) -> bool {
        if !self.glass() {
            return false;
        }
        let nav = self.nav();
        let (group, open) = (nav.get_group(), nav.get_open());
        let has = |id: &str| items.iter().any(|i| i.id == id);
        let mut again = false;
        if if group.is_empty() { items.iter().any(|i| i.id.starts_with(GROUP)) } else { !has(&group) } {
            let first = items.iter().map(|i| i.id.as_str()).find(|id| id.starts_with(GROUP));
            self.set_group(first.unwrap_or_default(), items);
            again = true;
        } else if !open.is_empty() && !has(&format!("{CHOICE}{open}")) {
            nav.set_open("".into());
            again = true;
        }
        again
    }

    /// The focus came to `id`: a group shows its rows, from the top.
    pub(super) fn glass_focus_moved(&mut self, id: &str) {
        let place = self.core.items().iter().find(|i| i.id == id).and_then(|i| i.place.clone());
        let Some(place) = place.filter(|p| p.side) else { return };
        self.core.set_side(id);
        self.ui.global::<Focus>().set_scroll_y(0.0);
        if id.starts_with(GROUP) && self.nav().get_group() != id {
            let nav = self.nav();
            nav.set_group(id.into());
            nav.set_group_name(place.name.as_str().into());
            nav.set_open("".into());
        }
        let items = self.look();
        self.core.set_items(items);
    }

    /// The focused item's explanation, at the bottom of the page.
    pub(super) fn show_hint(&self) {
        let focused = self.core.focused().and_then(|id| self.core.items().iter().find(|i| i.id == id));
        if let Some(place) = focused.and_then(|i| i.place.as_ref()) {
            let nav = self.nav();
            if nav.get_hint() != place.hint.as_str() {
                nav.set_hint(place.hint.as_str().into());
            }
        } else if self.glass() {
            self.nav().set_hint("".into());
        }
    }

    /// Scrolls the part the item is in so it stays in its room; true when
    /// something moved.
    pub(super) fn keep_in_room(&self, item: &Item) -> bool {
        let Some(place) = &item.place else { return false };
        let room = place.room;
        let tokens = self.ui.global::<Tokens>();
        let (nav, focus) = (self.nav(), self.ui.global::<Focus>());
        let (scroll, margin) = if place.side {
            (nav.get_side_scroll(), SIDE_MARGIN_REM * tokens.get_rem())
        } else {
            (focus.get_scroll_y(), tokens.get_scroll_margin().min(ROWS_MARGIN_SHARE * room.height))
        };
        let (top, bottom) = (item.rect.y - room.y, item.rect.y + item.rect.height - room.y);
        let next = if bottom > room.height - margin && top > margin {
            // A tall item shows its top.
            scroll + (bottom - (room.height - margin)).min(top - margin)
        } else if top < margin {
            (scroll - (margin - top)).max(0.0)
        } else {
            scroll
        };
        if next == scroll {
            return false;
        }
        if place.side {
            nav.set_side_scroll(next);
        } else {
            focus.set_scroll_y(next);
        }
        true
    }

    /// The focus on `id`, wherever it is on the page: in the glass look it may
    /// be in another group, or among the options of a closed row. False when
    /// the page has no such item.
    pub(super) fn focus_id(&mut self, id: &str) -> bool {
        if self.core.focus(id) {
            return true;
        }
        if !self.glass() {
            return false;
        }
        let (group, name, open) = (self.nav().get_group(), self.nav().get_group_name(), self.nav().get_open());
        let page = self.look();
        let mut groups: Vec<String> = page.iter().filter(|i| i.id.starts_with(GROUP)).map(|i| i.id.clone()).collect();
        if id.ends_with(BACK) && !groups.is_empty() {
            return self.core.focus(&groups[0]);
        }
        // The one on screen first.
        groups.sort_by_key(|g| *g != group.as_str());
        if groups.is_empty() {
            groups.push(String::new());
        }
        for g in &groups {
            self.set_group(g, &page);
            let items = self.look();
            let holders = items.iter().filter_map(|i| i.id.strip_prefix(CHOICE)).filter(|prefix| holds(prefix, id));
            let closed = std::iter::once("").chain(holders).map(str::to_owned).collect::<Vec<_>>();
            for prefix in closed {
                self.nav().set_open(prefix.as_str().into());
                let items = self.look();
                if items.iter().any(|i| i.id == id) {
                    self.core.set_items(items);
                    self.core.set_side(g);
                    return self.core.focus(id);
                }
            }
        }
        let nav = self.nav();
        nav.set_group(group);
        nav.set_group_name(name);
        nav.set_open(open);
        false
    }

    /// OK on a group goes into its rows, as Right does. False when it has none
    /// (yet): the screen hears the press.
    pub(super) fn enter_group(&mut self, id: &str) -> bool {
        if !self.glass() || !id.starts_with(GROUP) {
            return false;
        }
        let moved = self.core.handle(Action::Right) == Outcome::Moved;
        if moved {
            self.focus_moved();
        }
        moved
    }

    /// OK on a row with options opens or closes them. True when it did.
    pub(super) fn open_choice(&mut self, id: &str) -> bool {
        let Some(prefix) = id.strip_prefix(CHOICE).filter(|_| self.glass()) else { return false };
        if self.nav().get_open() == prefix {
            self.nav().set_open("".into());
            self.refresh_focus(false);
            return true;
        }
        // Another row's options close first, so the new ones are what is new.
        self.nav().set_open("".into());
        let before = self.look();
        self.nav().set_open(prefix.into());
        let items = self.look();
        let options: Vec<&Item> = items.iter().filter(|i| before.iter().all(|b| b.id != i.id)).collect();
        let chosen = options.iter().find(|i| i.place.as_ref().is_some_and(|p| p.chosen)).or(options.first());
        let to = chosen.map(|i| i.id.clone());
        self.core.set_items(items);
        if to.is_some_and(|to| self.core.focus(&to)) {
            self.focus_moved();
        }
        true
    }

    /// Back with a row's options open closes them, the focus on their row.
    pub(super) fn close_choice(&mut self) -> bool {
        if !self.glass() || self.nav().get_open().is_empty() {
            return false;
        }
        let row = format!("{CHOICE}{}", self.nav().get_open());
        self.core.focus(&row);
        self.nav().set_open("".into());
        self.refresh_focus(false);
        self.focus_moved();
        true
    }

    /// An option that was chosen closes its row (a step up or down does not,
    /// nor an option that can't be used now).
    pub(super) fn option_chosen(&mut self, id: &str) {
        let open = self.nav().get_open();
        let option = !open.is_empty() && id.strip_prefix(open.as_str()).is_some_and(|rest| rest.starts_with('-'));
        let item = self.core.items().iter().find(|i| i.id == id);
        if option && self.core.focused() == Some(id) && item.and_then(|i| i.place.as_ref()).is_some_and(|p| p.enabled) {
            self.close_choice();
        }
    }
}

/// Could the row `prefix` hold the option `id`? A choice's options start with
/// its name; a stepper is named after the first of its two steps
/// ("general-text-smaller" and "general-text-bigger").
fn holds(prefix: &str, id: &str) -> bool {
    let stem = |s: &str| s.rsplit_once('-').map(|(stem, _)| stem.to_owned()).filter(|stem| stem.contains('-'));
    id.strip_prefix(prefix).is_some_and(|rest| rest.is_empty() || rest.starts_with('-'))
        || stem(prefix).is_some_and(|own| stem(id) == Some(own))
}

#[cfg(test)]
mod tests {
    use super::holds;

    #[test]
    fn a_row_holds_its_own_options() {
        assert!(holds("general-unit", "general-unit-celsius"));
        assert!(holds("general-text-smaller", "general-text-smaller"));
        assert!(holds("general-text-smaller", "general-text-bigger"));
        assert!(!holds("general-unit", "general-units"));
        assert!(!holds("general-unit", "settings-keyboard-off"));
    }
}
