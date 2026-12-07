//! The look at the screen: every focusable item now in the window, in tree
//! order, with its rectangle. A Focusable (ui/core/focus.slint) carries its id
//! as `accessible-id`, so the same id is also its UI Automation id.
//!
//! Items that are hidden (`visible: false`, or not created by an `if`) or
//! fully transparent (a header faded out) are not on screen and cannot take
//! the focus, as React skipped elements without client rectangles.

use std::collections::HashSet;
use std::ops::ControlFlow;

use i_slint_backend_testing::ElementRoot;

use super::focus::Item;
use super::navigation::Rect;

/// Below this opacity an item counts as gone (a fade on its way out).
const MIN_OPACITY: f32 = 0.01;

pub fn focusable_items(root: &impl ElementRoot) -> Vec<Item> {
    let mut items = Vec::new();
    let mut seen = HashSet::new();
    root.root_element().visit_descendants(|element| {
        if let Some(id) = element.accessible_id()
            && !id.is_empty()
            && element.computed_opacity() > MIN_OPACITY
            && seen.insert(id.to_string())
        {
            let p = element.absolute_position();
            let s = element.size();
            items.push(Item { id: id.to_string(), rect: Rect::new(p.x, p.y, s.width, s.height) });
        }
        ControlFlow::<()>::Continue(())
    });
    items
}
