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
use i_slint_core::items::{AccessibleRole, Clip, ComplexText, Opacity, SimpleText};
use i_slint_core::window::WindowInner;
use slint::ComponentHandle;
use slint::SharedString;

use super::focus::{Item, Place};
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
            let (dx, dy) = glide_left(item);
            items.push(Item {
                id: id.to_string(),
                rect: Rect::new(p.x + dx, p.y + dy, geometry.size.width, geometry.size.height),
                text_field: item.accessible_role() == AccessibleRole::TextInput,
                place: place(item),
            });
        }
        ControlFlow::<()>::Continue(())
    });
    items
}

/// The `Area` (ui/core/glass/parts.slint) the item is in, and what the glass
/// look shows of it; `None` outside one.
fn place(item: &ItemRc) -> Option<Box<Place>> {
    let mut current = item.parent_item(ParentItemTraversalMode::StopAtPopups);
    while let Some(i) = current {
        if let Some(part) = marker(&i).as_deref().and_then(area_part) {
            let said = |what| item.accessible_string_property(what).unwrap_or_default();
            let geometry = i.geometry();
            let p = i.map_to_window(geometry.origin);
            return Some(Box::new(Place {
                side: part == "side",
                room: Rect::new(p.x, p.y, geometry.size.width, geometry.size.height),
                name: said(AccessibleStringProperty::Label).into(),
                hint: said(AccessibleStringProperty::Description).into(),
                chosen: said(AccessibleStringProperty::Checked) == "true",
                enabled: said(AccessibleStringProperty::Enabled) != "false",
            }));
        }
        current = i.parent_item(ParentItemTraversalMode::StopAtPopups);
    }
    None
}

/// The part an `Area` writes in its marker: "tenfoot-area side".
fn area_part(description: &str) -> Option<&str> {
    description.strip_prefix("tenfoot-area ")
}

/// How far the item still has to slide: the sum, over every `Glide` around it
/// (ui/core/focus.slint), of where the glide is heading minus where it is now.
/// The walk measures items where they will be, so a key pressed mid-slide
/// picks the same neighbour as a key pressed after it.
fn glide_left(item: &ItemRc) -> (f32, f32) {
    let (mut dx, mut dy) = (0.0, 0.0);
    let mut current = item.parent_item(ParentItemTraversalMode::StopAtPopups);
    while let Some(i) = current {
        if let Some(marker) = marker(&i)
            && let Some((to_x, to_y)) = glide_target(&marker)
        {
            let now = i.geometry().origin;
            dx += to_x - now.x;
            dy += to_y - now.y;
        }
        current = i.parent_item(ParentItemTraversalMode::StopAtPopups);
    }
    (dx, dy)
}

/// The hidden text a `Glide` or `Fade` (ui/core/focus.slint) keeps as its
/// first child, if the item is one of them.
fn marker(item: &ItemRc) -> Option<SharedString> {
    let mut child = item.first_child()?;
    // `visible: false` wraps the text in a visibility clip.
    if child.downcast::<Clip>().is_some() {
        child = child.first_child()?;
    }
    let text = if let Some(t) = child.downcast::<SimpleText>() {
        t.as_pin_ref().text()
    } else {
        child.downcast::<ComplexText>()?.as_pin_ref().text()
    };
    text.starts_with("tenfoot-").then_some(text)
}

/// The destination a `Glide` writes in its marker: "tenfoot-glide <x> <y>".
fn glide_target(description: &str) -> Option<(f32, f32)> {
    let mut parts = description.strip_prefix("tenfoot-glide ")?.split(' ');
    let x = parts.next()?.parse().ok()?;
    let y = parts.next()?.parse().ok()?;
    Some((x, y))
}

/// The opacity a `Fade` writes in its marker: "tenfoot-fade <opacity>".
fn fade_target(description: &str) -> Option<f32> {
    description.strip_prefix("tenfoot-fade ")?.parse().ok()
}

/// Not hidden by `visible: false` (on the item or an ancestor: Slint lowers it
/// to a visibility clip that clips everything) and not faded out. Ordinary
/// clips (scrolling) do not count.
fn shown(item: &ItemRc) -> bool {
    let mut opacity = 1.0;
    // A Fade around the item (ui/core/focus.slint) decides by where it is heading.
    let mut heading: Option<f32> = None;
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
        if let Some(marker) = marker(&i)
            && let Some(to) = fade_target(&marker)
        {
            heading = Some(heading.map_or(to, |h: f32| h.min(to)));
        }
        current = i.parent_item(ParentItemTraversalMode::StopAtPopups);
    }
    match heading {
        Some(to) => to > MIN_OPACITY,
        None => opacity > MIN_OPACITY,
    }
}

#[cfg(test)]
mod tests {
    use super::{area_part, fade_target, glide_target};

    #[test]
    fn a_glide_destination_reads_back_and_anything_else_is_ignored() {
        assert_eq!(glide_target("tenfoot-glide 12.5 -40"), Some((12.5, -40.0)));
        assert_eq!(glide_target("tenfoot-glide 3"), None);
        assert_eq!(glide_target("Opens YouTube"), None);
        assert_eq!(glide_target(""), None);
        assert_eq!(fade_target("tenfoot-fade 0"), Some(0.0));
        assert_eq!(fade_target("tenfoot-fade 0.5"), Some(0.5));
        assert_eq!(fade_target("tenfoot-glide 1 2"), None);
        assert_eq!(area_part("tenfoot-area side"), Some("side"));
        assert_eq!(area_part("tenfoot-fade 1"), None);
    }
}
