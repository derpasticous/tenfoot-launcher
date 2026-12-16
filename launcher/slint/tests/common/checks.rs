//! The shell contract's checks (tests/contract.rs), shared with the
//! worst-case data test (tests/worst_case.rs): one item focused with one ring
//! on screen, every item reachable with the arrows, Home, and no clipped text.

use std::cell::RefCell;
use std::collections::{BTreeSet, HashSet, VecDeque};
use std::ops::ControlFlow;
use std::rc::Rc;

use i_slint_backend_testing::ElementHandle;
use i_slint_core::accessibility::AccessibleStringProperty;
use i_slint_core::item_tree::ItemRc;
use i_slint_core::items::AccessibleRole;
use i_slint_core::window::WindowInner;
use launcher_core::protocol::{Action, UiMessage};
use slint::ComponentHandle;
use slint::platform::Key;
use tenfoot_ui::app::AppRc;
use tenfoot_ui::core::input::KeyPress;
use tenfoot_ui::{Diagnostics, Focus, FocusStyle, SetupState, Tokens};

/// The bold style keeps the old rule: a ring at least 4 px wide.
pub const BOLD_RING: f32 = 4.0;

pub const ARROWS: [Action; 4] = [Action::Up, Action::Down, Action::Left, Action::Right];

pub fn check_view(app: &AppRc, name: &str, screen: &str, view: &str, lite: bool, failures: &mut Vec<String>) {
    let items = app.borrow().items();
    if items.is_empty() {
        failures.push(format!("{name}: no focusable items"));
        return;
    }
    one_focus(app, name, "after opening", failures);
    if lite && app.borrow().ui().global::<Tokens>().get_shadow_opacity_focused() != 0.0 {
        failures.push(format!("{name}: the focus shadow fades in Lite mode"));
    }
    reachable(app, name, screen, view, failures);
    home_works(app, name, screen, view, failures);
}

/// Exactly one item focused, one ring, at least 4 px, the item on screen.
pub fn one_focus(app: &AppRc, name: &str, when: &str, failures: &mut Vec<String>) {
    // Where the items are now that every move has finished.
    app.borrow_mut().refresh_focus(false);
    let a = app.borrow();
    let items = a.items();
    let Some(focused) = a.focused() else {
        failures.push(format!("{name}: nothing focused {when}"));
        return;
    };
    let Some(item) = items.iter().find(|i| i.id == focused) else {
        failures.push(format!("{name}: the focused item {focused} is not on screen {when}"));
        return;
    };
    if a.ui().global::<Focus>().get_focused() != focused.as_str() {
        failures.push(format!("{name}: Slint shows another focus than the core {when}"));
    }
    let t = a.ui().global::<Tokens>();
    let rings = ElementHandle::find_by_element_id(a.ui(), "FocusRing::ring").collect::<Vec<_>>();
    // A screen that marks the focus its own way (Focusable `own-mark`, the
    // default focus style only) has that one mark and no ring.
    let own = ElementHandle::find_by_element_id(a.ui(), "Focusable::own").count();
    let marked = rings.is_empty() && own == 1 && t.get_focus_style() == FocusStyle::Accent;
    if rings.len() != 1 && !marked {
        failures.push(format!("{name}: {} focus rings {when} (one expected)", rings.len()));
        return;
    }
    let ring = rings.first().map(ElementHandle::size);
    let width = ring.map(|r| (r.width - item.rect.width) / 2.0 - t.get_focus_gap());
    let least = if t.get_focus_style() == FocusStyle::Bold { BOLD_RING } else { super::appearance::MIN_PERIMETER };
    if let Some(width) = width
        && width < least - 0.01
    {
        failures.push(format!("{name}: the ring on {focused} is {width:.1} px wide (at least {least})"));
    }
    // The window's own size: the size tests run at many sizes, not only SIZE.
    let window = a.ui().window();
    let size = window.size().to_logical(window.scale_factor());
    let (w, h) = (size.width, size.height);
    let (cx, cy) = item.rect.center();
    if !(0.0..=w).contains(&cx) || !(0.0..=h).contains(&cy) {
        failures.push(format!("{name}: the focused item {focused} is off screen {when}"));
    }
    // The setup wizard scrolls its own body between a fixed header and
    // footer: an item in the body must be wholly inside it.
    if a.current_screen() == SETUP
        && !setup_footer(&focused)
        && let Some(body) = ElementHandle::find_by_element_id(a.ui(), "SetupScreen::body").next()
    {
        let top = body.absolute_position().y;
        let bottom = top + body.size().height;
        if item.rect.y < top - 1.0 || item.rect.y + item.rect.height > bottom + 1.0 {
            failures.push(format!("{name}: {focused} is cut off by the setup wizard's scrolling body {when}"));
        }
    }
}

/// The setup wizard's footer buttons (outside its scrolling body).
pub fn setup_footer(id: &str) -> bool {
    id == "overview-leave" || ["-next", "-skip", "-back"].iter().any(|end| id.ends_with(end))
}

/// The chosen group of a page in the glass look, "" on every other page.
fn group(app: &AppRc) -> String {
    app.borrow().ui().global::<tenfoot_ui::GlassNav>().get_group().into()
}

/// Every item can be reached with the arrows from the first one.
pub fn reachable(app: &AppRc, name: &str, screen: &str, view: &str, failures: &mut Vec<String>) {
    let all: BTreeSet<String> = app.borrow().items().into_iter().map(|i| i.id).collect();
    let start = app.borrow().focused().unwrap_or_default();
    // Each group on its own: another folder of Files has the same row ids.
    let start = (group(app), start);
    let mut seen = HashSet::from([start.clone()]);
    let mut queue = VecDeque::from([start]);
    while let Some((of, from)) = queue.pop_front() {
        for arrow in ARROWS {
            if group(app) != of {
                super::focus_group(app, &of);
            }
            // An item hidden in the current state (the Living Room hides its
            // top chips while a lower row is active) is reached from the view's start.
            if !app.borrow_mut().focus(&from) && app.borrow().focused().as_deref() != Some(from.as_str()) {
                super::show(app, screen, view, current_display(app));
                app.borrow_mut().focus(&from);
            }
            super::settle();
            app.borrow_mut().action(arrow);
            super::settle();
            one_focus(app, name, &format!("after {arrow:?} from {from}"), failures);
            let a = app.borrow();
            if a.current_screen() != screen {
                failures.push(format!("{name}: {arrow:?} from {from} left the screen"));
                drop(a);
                super::show(app, screen, view, current_display(app));
                continue;
            }
            if let Some(to) = a.focused() {
                let to = (group(app), to);
                if seen.insert(to.clone()) {
                    queue.push_back(to);
                }
            }
        }
    }
    let seen: HashSet<String> = seen.into_iter().map(|(_, id)| id).collect();
    let mut missed: Vec<&String> = all.iter().filter(|id| !seen.contains(*id)).collect();
    if !missed.is_empty() {
        // Where an arrow goes may depend on the way there (Blue Bar: up from
        // Search is the chosen word's shelf), and the walk above jumps from
        // item to item. Walk again with keys only, each way from the start.
        let keyed = reached_by_keys(app, screen, view, &all);
        missed.retain(|id| !keyed.contains(*id));
    }
    if !missed.is_empty() {
        failures.push(format!("{name}: the arrows never reach {missed:?}"));
    }
}

/// The items the arrows reach from the screen as it opens, every way played
/// from the start with key presses only, until all of `wanted` are found.
fn reached_by_keys(app: &AppRc, screen: &str, view: &str, wanted: &BTreeSet<String>) -> HashSet<String> {
    let display = current_display(app);
    super::show(app, screen, view, display);
    let start = app.borrow().focused().unwrap_or_default();
    let mut seen = HashSet::from([(group(app), start)]);
    let mut queue = VecDeque::from([Vec::new()]);
    while let Some(way) = queue.pop_front() {
        if wanted.iter().all(|id| seen.iter().any(|(_, s)| s == id)) {
            break;
        }
        for arrow in ARROWS {
            super::show(app, screen, view, display);
            let mut longer: Vec<_> = way.clone();
            longer.push(arrow);
            for key in &longer {
                app.borrow_mut().action(*key);
                super::settle();
            }
            let to = app.borrow().focused().unwrap_or_default();
            if app.borrow().current_screen() == screen && seen.insert((group(app), to)) {
                queue.push_back(longer);
            }
        }
    }
    seen.into_iter().map(|(_, id)| id).collect()
}

pub fn current_display(app: &AppRc) -> tenfoot_ui::skin::Display {
    let ui = app.borrow().ui().clone_strong();
    let t = ui.global::<Tokens>();
    super::display(t.get_lite(), f64::from(t.get_user_text_scale()))
}

/// The screen whose own Home handling (its step list) is allowed to keep it open.
pub const SETUP: &str = "setup";

/// Home from anywhere: the home screen, its first item, and `home` sent.
pub fn home_works(app: &AppRc, name: &str, screen: &str, view: &str, failures: &mut Vec<String>) {
    super::show(app, screen, view, current_display(app));
    let before = app.borrow().sent().iter().filter(|m| matches!(m, UiMessage::Home)).count();
    // A key press goes through Slint's capture handler like the remote's.
    let used = app.borrow_mut().key(&KeyPress::key(Key::Home));
    super::settle();
    if !used {
        failures.push(format!("{name}: the Home key was not used"));
    }
    // The exceptions: in the setup wizard Home opens its list of steps
    // (`Screen::home`, React's onHome) with the focus on its first item; the
    // wizard stays open and the daemon hears nothing. The startup code screen
    // stays too (nothing opens before the code), its first key focused.
    if screen == SETUP {
        setup_home(app, name, before, failures);
        return;
    }
    if screen == LOCK {
        lock_home(app, name, before, failures);
        return;
    }
    let a = app.borrow();
    if a.current_screen() != a.home_screen() {
        failures.push(format!("{name}: Home stayed on {}", a.current_screen()));
    }
    let first = a.items().first().map(|i| i.id.clone());
    if a.focused() != first {
        failures.push(format!("{name}: Home focused {:?}, not the first item {first:?}", a.focused()));
    }
    let after = a.sent().iter().filter(|m| matches!(m, UiMessage::Home)).count();
    if after != before + 1 {
        failures.push(format!("{name}: Home did not tell the daemon"));
    }
}

/// The startup code screen (config.json `codeAsks.onStartup`).
pub const LOCK: &str = "lock";

/// Home on the startup code screen: it stays, its first key focused, and
/// the daemon hears nothing.
pub fn lock_home(app: &AppRc, name: &str, before: usize, failures: &mut Vec<String>) {
    one_focus(app, name, "after Home on the startup code screen", failures);
    let a = app.borrow();
    if a.current_screen() != LOCK {
        failures.push(format!("{name}: Home left the startup code screen without the code"));
        return;
    }
    let first = a.items().first().map(|i| i.id.clone());
    if a.focused() != first {
        failures.push(format!("{name}: Home focused {:?}, not the first key {first:?}", a.focused()));
    }
    let after = a.sent().iter().filter(|m| matches!(m, UiMessage::Home)).count();
    if after != before {
        failures.push(format!("{name}: Home on the startup code screen told the daemon `home`"));
    }
}

/// Home in the setup wizard: the list of steps, its first item focused.
pub fn setup_home(app: &AppRc, name: &str, before: usize, failures: &mut Vec<String>) {
    one_focus(app, name, "after Home in the setup wizard", failures);
    let a = app.borrow();
    if a.current_screen() != SETUP {
        failures.push(format!("{name}: Home closed the setup wizard (it opens the list of steps)"));
        return;
    }
    let view = a.ui().global::<SetupState>().get_view();
    if view != "overview" {
        failures.push(format!("{name}: Home in the setup wizard showed {view:?}, not the list of steps"));
    }
    let first = a.items().first().map(|i| i.id.clone());
    if a.focused().as_deref() != Some("overview-continue") || a.focused() != first {
        failures
            .push(format!("{name}: Home in the setup wizard focused {:?}, not the first item {first:?}", a.focused()));
    }
    let after = a.sent().iter().filter(|m| matches!(m, UiMessage::Home)).count();
    if after != before {
        failures.push(format!("{name}: Home in the setup wizard told the daemon `home`"));
    }
}

/// No Label is cut off at this text size (ui/core/widgets.slint reports it).
///
/// A name Label (`full-text-elsewhere`) may end in an ellipsis or break a
/// word longer than a whole line; the Label still reports `clipped` if what
/// it draws does not fit or a word breaks because it was squeezed. What it
/// shortened must be said in full: one of the screen's focusable items, or a labelled group, has
/// the whole text in its accessible label (`said_in_full`).
pub fn no_clipped_text(app: &AppRc, screen: &str, view: &str, scale: f64, failures: &mut Vec<String>) {
    let clipped = Rc::new(RefCell::new(Vec::<String>::new()));
    let shortened = Rc::new(RefCell::new(Vec::<String>::new()));
    let ui = app.borrow().ui().clone_strong();
    let diagnostics = ui.global::<Diagnostics>();
    diagnostics.set_check_text(false);
    let sink = clipped.clone();
    diagnostics.on_clipped(move |text| sink.borrow_mut().push(text.to_string()));
    let sink = shortened.clone();
    diagnostics.on_shortened(move |text| sink.borrow_mut().push(text.to_string()));
    for (mode, lite) in super::MODES {
        super::show(app, screen, view, super::display(lite, scale));
        // The check turns on after the screen has its final size, so every
        // Label that is cut off reports it (a change, not the first value).
        diagnostics.set_check_text(true);
        super::settle();
        // A rendered frame, so every Label has its final size and is evaluated.
        let _ = ui.window().take_snapshot();
        diagnostics.set_check_text(false);
        super::settle();
        let mut texts = std::mem::take(&mut *clipped.borrow_mut());
        let mut short = std::mem::take(&mut *shortened.borrow_mut());
        short.sort();
        short.dedup();
        texts.extend(
            short
                .into_iter()
                .filter(|text| !said_in_full(app, text))
                .map(|t| format!("{t} (shortened, not said in full)")),
        );
        texts.dedup();
        if !texts.is_empty() {
            failures.push(format!("{} ({mode}, {scale}x): clipped text {texts:?}", super::label(screen, view)));
        }
    }
}

/// A focusable item on the screen (an element with a focus id, as the walk
/// finds them, src/core/walk.rs) says `text` in full in its accessible label.
/// Hidden items count: the check measures every Label, also those of a row
/// scrolled out of view, and such a tile says its name once it is on show. Read from Slint's item
/// tree as the walk does: the testing crate's search skips items clipped out
/// of view.
pub fn said_in_full(app: &AppRc, text: &str) -> bool {
    let a = app.borrow();
    let root = ItemRc::new_root(WindowInner::from_pub(a.ui().window()).component());
    root.visit_descendants(|item| {
        let id = item.accessible_string_property(AccessibleStringProperty::Id).unwrap_or_default();
        let label = item.accessible_string_property(AccessibleStringProperty::Label).unwrap_or_default();
        // A focusable item, or a labelled group a screen reader reads while
        // browsing (a now-playing banner that is no focus stop). Plain text
        // does not count: its own label is the whole text even when shortened.
        let said = !id.is_empty() || item.accessible_role() == AccessibleRole::Groupbox;
        // A name drawn in capitals (Blue Bar) is said as it is written.
        if said && label.to_lowercase().contains(&text.to_lowercase()) {
            return ControlFlow::Break(());
        }
        ControlFlow::Continue(())
    })
    .is_some()
}
