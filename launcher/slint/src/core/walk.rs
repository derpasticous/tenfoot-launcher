//! The look at the screen: every focusable item now in the window, in tree
//! order, with its rectangle. A Focusable (ui/core/focus.slint) carries its id
//! as `accessible-id`, so the same id is also its UI Automation id.
//!
//! Items that are hidden (`visible: false` on them or an ancestor, or not
//! created by an `if`) or fully transparent (a header faded out) are not on
//! screen and cannot take the focus, as React skipped elements without client
//! rectangles. Items merely scrolled out of view (below a ScreenFrame's fold,
//! or outside the window) are listed: the focus can move to them, and the core
//! then scrolls them into view.
//!
//! The walk reads Slint's item tree directly: the testing crate's
//! `visit_descendants` skips every item clipped out of view, which made items
//! below the fold unreachable.

use std::collections::HashSet;
use std::ops::ControlFlow;

use i_slint_core::accessibility::AccessibleStringProperty;
use i_slint_core::item_tree::{ItemRc, ParentItemTraversalMode};
use i_slint_core::items::{AccessibleRole, Clip, Opacity};
use i_slint_core::window::WindowInner;
use slint::ComponentHandle;

use super::focus::Item;
use super::navigation::Rect;

/// Below this opacity an item counts as gone (a fade on its way out).
const MIN_OPACITY: f32 = 0.01;

pub fn focusable_items(window: &impl ComponentHandle) -> Vec<Item> {
    let mut items = Vec::new();
    let mut seen = HashSet::new();
    let root = ItemRc::new_root(WindowInner::from_pub(window.window()).component());
    root.visit_descendants(|item| {
        if let Some(id) = item.accessible_string_property(AccessibleStringProperty::Id)
            && !id.is_empty()
            && shown(item)
            && seen.insert(id.to_string())
        {
            let geometry = item.geometry();
            let p = item.map_to_window(geometry.origin);
            items.push(Item {
                id: id.to_string(),
                rect: Rect::new(p.x, p.y, geometry.size.width, geometry.size.height),
                text_field: item.accessible_role() == AccessibleRole::TextInput,
            });
        }
        ControlFlow::<()>::Continue(())
    });
    items
}

/// Not hidden by `visible: false` (on the item or an ancestor: Slint lowers it
/// to a visibility clip that clips everything) and not faded out. Ordinary
/// clips (scrolling) do not count.
fn shown(item: &ItemRc) -> bool {
    let mut opacity = 1.0;
    let mut current = Some(item.clone());
    while let Some(i) = current {
        if let Some(clip) = i.downcast::<Clip>() {
            let clip = clip.as_pin_ref();
            if clip.is_visibility_clip() && clip.clip() {
                return false;
            }
        }
        if let Some(o) = i.downcast::<Opacity>() {
            opacity *= o.as_pin_ref().opacity();
        }
        current = i.parent_item(ParentItemTraversalMode::StopAtPopups);
    }
    opacity > MIN_OPACITY
}
