//! Where the core draws the focus ring over a shell pack.
//!
//! A pack's Focusable keeps the core's ring in its tree but transparent
//! (load.rs serves packs that copy of ui/core/focus.slint); the visible ring
//! is the core's, in ui/pack-host/on, drawn over the whole pack. This module
//! finds the focused item in the live item tree, as the focus walk does
//! (src/core/walk.rs), and reads its place on screen now, plus the corner
//! radius and width of its transparent ring, so the core's ring sits exactly
//! where the item's own would have been. runtime.rs calls it after every
//! focus move and on every frame while something moves (a tile that grows, a
//! row that slides), so the ring moves with the item.

use std::ops::ControlFlow;

use i_slint_core::accessibility::AccessibleStringProperty;
use i_slint_core::item_tree::{ItemRc, ParentItemTraversalMode};
use i_slint_core::items::{BasicBorderRectangle, BorderRectangle, Clip};
use i_slint_core::window::WindowInner;
use slint::ComponentHandle;

use crate::{AppWindow, PackHostData, Tokens};

/// The element name of the ring inside Focusable (ui/core/focus.slint).
const PACK_RING: &str = "FocusRing::ring";

/// The focused item, in window coordinates, and the shape of its own ring.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shape {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    /// The ring's outer corner radius and its width, when the item has its
    /// (transparent) ring; the core's defaults otherwise.
    pub ring: Option<(f32, f32)>,
}

/// Hidden by `visible: false` on the item or an ancestor (Slint lowers it to
/// a visibility clip). The walk skips such items too.
fn hidden(item: &ItemRc) -> bool {
    let mut current = Some(item.clone());
    while let Some(i) = current {
        if let Some(clip) = i.downcast::<Clip>() {
            let clip = clip.as_pin_ref();
            if clip.is_visibility_clip() && clip.clip() {
                return true;
            }
        }
        current = i.parent_item(ParentItemTraversalMode::StopAtPopups);
    }
    false
}

fn is_pack_ring(item: &ItemRc) -> bool {
    (0..item.element_count().unwrap_or(0))
        .any(|i| item.element_type_names_and_ids(i).is_some_and(|names| names.iter().any(|(_, id)| id == PACK_RING)))
}

/// The outer radius and the width of a ring rectangle.
fn ring_of(item: &ItemRc) -> Option<(f32, f32)> {
    if let Some(r) = item.downcast::<BasicBorderRectangle>() {
        let r = r.as_pin_ref();
        return Some((r.border_radius().get(), r.border_width().get()));
    }
    let r = item.downcast::<BorderRectangle>()?;
    let r = r.as_pin_ref();
    Some((r.border_top_left_radius().get(), r.border_width().get()))
}

/// The first item on screen whose focus id is `focused`, where it is now.
pub fn locate(ui: &AppWindow, focused: &str) -> Option<Shape> {
    if focused.is_empty() {
        return None;
    }
    let root = ItemRc::new_root(WindowInner::from_pub(ui.window()).component());
    let item = root.visit_descendants(|item| {
        let id = item.accessible_string_property(AccessibleStringProperty::Id);
        if id.is_some_and(|id| id == focused) && !hidden(item) {
            ControlFlow::Break(item.clone())
        } else {
            ControlFlow::Continue(())
        }
    })?;
    let geometry = item.geometry();
    let at = item.map_to_window(geometry.origin);
    let ring = item.visit_descendants(|child| match is_pack_ring(child).then(|| ring_of(child)).flatten() {
        Some(ring) => ControlFlow::Break(ring),
        None => ControlFlow::Continue(()),
    });
    Some(Shape { x: at.x, y: at.y, width: geometry.size.width, height: geometry.size.height, ring })
}

/// Puts the core's ring at `shape` (or takes it away).
pub fn show(ui: &AppWindow, shape: Option<Shape>) {
    let host = ui.global::<PackHostData>();
    let Some(s) = shape else {
        host.set_ring_shown(false);
        return;
    };
    let tokens = ui.global::<Tokens>();
    // The item's radius is the ring's outer radius less the gap and the
    // ring (FocusRing: radius + gap + ring).
    let (radius, line) = match s.ring {
        Some((outer, line)) => ((outer - tokens.get_focus_gap() - line).max(0.0), line),
        None => (tokens.get_radius_card(), tokens.get_focus_width()),
    };
    host.set_ring_x(s.x);
    host.set_ring_y(s.y);
    host.set_ring_width(s.width);
    host.set_ring_height(s.height);
    host.set_ring_radius(radius);
    host.set_ring_asked(line);
    host.set_ring_shown(true);
}
