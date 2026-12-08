//! The shell contract test for the Slint build (scripts/shell-contract.mjs in
//! the React build): every screen in the registry, every view, full and Lite.
//!
//! - every item can be reached with the arrows, and exactly one item is
//!   focused (with exactly one ring) after every key;
//! - the focused item is on screen (in the setup wizard: wholly inside its
//!   scrolling body), and its focus mark meets WCAG 2.2 Focus Appearance in
//!   every focus style: the pixels that change by at least 3:1 against the
//!   unfocused picture cover at least a 2 px perimeter (measured on the
//!   rendered pixels, tests/common/appearance.rs), on the default and a light
//!   skin; the ring is at least 2 px wide, and the bold style's ring still at
//!   least 4 px;
//! - Home goes to the home screen's first item and tells the daemon `home`
//!   (in the setup wizard: its list of steps, with the first item focused;
//!   on the startup code screen: its first key, the screen stays);
//! - every view and home shell also at the smallest (0.75×) and largest (2×)
//!   text size: reachable, one item focused, Home;
//! - no text is clipped at 0.75×, 1.5× or 2× text size, and no type role
//!   goes under its readable floor (0.75 rem; 1 rem for labels and larger);
//! - Lite animates only position, scale and opacity;
//! - the mouse rules: hover focuses, click opens, right-click is Back, the
//!   wheel moves between rows, the on-screen Home button shows while a mouse
//!   is in use and goes when a key is pressed.
//!
//! Input is driven from inside the program: the core's entry points and Slint
//! window events dispatched to the app's own window. Nothing reaches the desktop.
//!
//!   cargo test -p tenfoot-ui --test contract

mod common;

use std::cell::RefCell;
use std::collections::{BTreeSet, HashSet, VecDeque};
use std::path::Path;
use std::rc::Rc;

use i_slint_backend_testing::ElementHandle;
use launcher_core::protocol::{Action, DaemonMessage, SessionState, UiMessage};
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition};
use tenfoot_ui::app::AppRc;
use tenfoot_ui::core::input::KeyPress;
use tenfoot_ui::{Diagnostics, Focus, FocusStyle, SetupState, Tokens};

/// The bold style keeps the old rule: a ring at least 4 px wide.
const BOLD_RING: f32 = 4.0;

/// Items measured per view for Focus Appearance (the first, then spread out).
const APPEARANCE_SAMPLES: usize = 4;

const ARROWS: [Action; 4] = [Action::Up, Action::Down, Action::Left, Action::Right];

/// The smallest and largest text sizes (`config::TEXT_SCALES`).
const EXTREMES: [(&str, f64); 2] = [("0.75x", 0.75), ("2x", 2.0)];

/// The text sizes the clipped-text check runs at.
const CLIP_SCALES: [f64; 3] = [0.75, 1.5, 2.0];

/// The properties Lite may animate (plan §6.4 rule 1: transform and opacity).
const MAY_ANIMATE: [&str; 5] = ["x", "y", "opacity", "transform-scale-x", "transform-scale-y"];

#[test]
fn shell_contract() {
    common::init();
    let app = common::app();
    let mut failures = Vec::new();
    lite_animates_only_position_scale_and_opacity(&mut failures);
    for (mode, lite) in common::MODES {
        for (screen, view) in common::views() {
            let name = format!("{} ({mode})", common::label(screen, view));
            common::show(&app, screen, view, common::display(lite, 1.0));
            check_view(&app, &name, screen, view, lite, &mut failures);
        }
    }
    // Large text in the setup wizard, whose body scrolls between a fixed
    // header and footer: every item still reachable and wholly in view.
    for (screen, view) in common::views().into_iter().filter(|(s, _)| *s == SETUP) {
        let name = format!("{} (1.5x)", common::label(screen, view));
        common::show(&app, screen, view, common::display(false, 1.5));
        check_view(&app, &name, screen, view, false, &mut failures);
    }
    // The smallest and the largest text size (owner, 7 December 2026): every
    // screen and every home shell, every item reachable, one item focused.
    for (label, scale) in EXTREMES {
        for (screen, view) in common::views() {
            let name = format!("{} ({label})", common::label(screen, view));
            common::show(&app, screen, view, common::display(false, scale));
            check_view(&app, &name, screen, view, false, &mut failures);
        }
    }
    for (screen, view) in common::views() {
        for scale in CLIP_SCALES {
            no_clipped_text(&app, screen, view, scale, &mut failures);
        }
    }
    text_never_under_the_floor(&app, &mut failures);
    focus_appearance(&app, &mut failures);
    mouse_rules(&app, &mut failures);
    heartbeat_follows_the_session(&app, &mut failures);

    assert!(failures.is_empty(), "{} contract failures:\n  {}", failures.len(), failures.join("\n  "));
}

fn check_view(app: &AppRc, name: &str, screen: &str, view: &str, lite: bool, failures: &mut Vec<String>) {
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
fn one_focus(app: &AppRc, name: &str, when: &str, failures: &mut Vec<String>) {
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
    let rings = ElementHandle::find_by_element_id(a.ui(), "FocusRing::ring").collect::<Vec<_>>();
    if rings.len() != 1 {
        failures.push(format!("{name}: {} focus rings {when} (one expected)", rings.len()));
        return;
    }
    let ring = rings[0].size();
    let t = a.ui().global::<Tokens>();
    let width = (ring.width - item.rect.width) / 2.0 - t.get_focus_gap();
    let least = if t.get_focus_style() == FocusStyle::Bold { BOLD_RING } else { common::appearance::MIN_PERIMETER };
    if width < least - 0.01 {
        failures.push(format!("{name}: the ring on {focused} is {width:.1} px wide (at least {least})"));
    }
    let (w, h) = (common::SIZE.0 as f32, common::SIZE.1 as f32);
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
fn setup_footer(id: &str) -> bool {
    id == "overview-leave" || ["-next", "-skip", "-back"].iter().any(|end| id.ends_with(end))
}

/// WCAG 2.2 Focus Appearance in every focus style, every view, full and
/// Lite, on a sample of items per view; then the Living Room's first row
/// (a dark, a purple and the white YouTube tile) on the light test skin.
fn focus_appearance(app: &AppRc, failures: &mut Vec<String>) {
    for (style_name, style) in common::FOCUS_STYLES {
        common::set_focus_style(app, style);
        for (mode, lite) in common::MODES {
            for (screen, view) in common::views() {
                let name = format!("{} ({mode}, focus {style_name})", common::label(screen, view));
                common::show(app, screen, view, common::display(lite, 1.0));
                let items = app.borrow().items();
                let step = (items.len() / APPEARANCE_SAMPLES).max(1);
                for item in items.iter().step_by(step).take(APPEARANCE_SAMPLES) {
                    // A menu shell shows one row's apps at a time: an earlier
                    // sample may have lit another row, so start again from the
                    // screen as it opens.
                    if !app.borrow().items().iter().any(|i| i.id == item.id) {
                        common::show(app, screen, view, common::display(lite, 1.0));
                    }
                    appearance_of(app, &name, &item.id, failures);
                }
                if screen == "living-room" {
                    common::daylight(app);
                    let first_row: Vec<String> =
                        app.borrow().items().into_iter().map(|i| i.id).filter(|id| id.starts_with("tile-0-")).collect();
                    for id in first_row {
                        appearance_of(app, &format!("{name} on the light skin"), &id, failures);
                    }
                    common::set_home_default(app, screen);
                }
            }
        }
    }
    common::set_focus_style(app, FocusStyle::Bold);
}

fn appearance_of(app: &AppRc, name: &str, id: &str, failures: &mut Vec<String>) {
    if !common::focus(app, id) {
        failures.push(format!("{name}: {id} cannot take the focus"));
        return;
    }
    // Items scrolled out of the window are measured when the core brings them in.
    let Some(item) = app.borrow().items().into_iter().find(|i| i.id == id) else { return };
    let (w, h) = (common::SIZE.0 as f32, common::SIZE.1 as f32);
    let r = item.rect;
    if r.x < 0.0 || r.y < 0.0 || r.x + r.width > w || r.y + r.height > h {
        return;
    }
    match common::appearance::measure(app, id) {
        Some(m) if !m.passes() => failures.push(format!(
            "{name}: the focus mark on {id} changes {:.0} px by 3:1, under the 2 px perimeter ({:.0} px)",
            m.area, m.needed
        )),
        Some(_) => {}
        None => failures.push(format!("{name}: {id} disappeared when its focus was cleared")),
    }
}

/// Every item can be reached with the arrows from the first one.
fn reachable(app: &AppRc, name: &str, screen: &str, view: &str, failures: &mut Vec<String>) {
    let all: BTreeSet<String> = app.borrow().items().into_iter().map(|i| i.id).collect();
    let start = app.borrow().focused().unwrap_or_default();
    let mut seen = HashSet::from([start.clone()]);
    let mut queue = VecDeque::from([start]);
    while let Some(from) = queue.pop_front() {
        for arrow in ARROWS {
            // An item hidden in the current state (the Living Room hides its
            // top chips while a lower row is active) is reached from the view's start.
            if !app.borrow_mut().focus(&from) && app.borrow().focused().as_deref() != Some(from.as_str()) {
                common::show(app, screen, view, current_display(app));
                app.borrow_mut().focus(&from);
            }
            common::settle();
            app.borrow_mut().action(arrow);
            common::settle();
            one_focus(app, name, &format!("after {arrow:?} from {from}"), failures);
            let a = app.borrow();
            if a.current_screen() != screen {
                failures.push(format!("{name}: {arrow:?} from {from} left the screen"));
                drop(a);
                common::show(app, screen, view, current_display(app));
                continue;
            }
            if let Some(to) = a.focused()
                && seen.insert(to.clone())
            {
                queue.push_back(to);
            }
        }
    }
    let missed: Vec<&String> = all.iter().filter(|id| !seen.contains(*id)).collect();
    if !missed.is_empty() {
        failures.push(format!("{name}: the arrows never reach {missed:?}"));
    }
}

fn current_display(app: &AppRc) -> tenfoot_ui::skin::Display {
    let ui = app.borrow().ui().clone_strong();
    let t = ui.global::<Tokens>();
    common::display(t.get_lite(), f64::from(t.get_user_text_scale()))
}

/// The screen whose own Home handling (its step list) is allowed to keep it open.
const SETUP: &str = "setup";

/// Home from anywhere: the home screen, its first item, and `home` sent.
fn home_works(app: &AppRc, name: &str, screen: &str, view: &str, failures: &mut Vec<String>) {
    common::show(app, screen, view, current_display(app));
    let before = app.borrow().sent().iter().filter(|m| matches!(m, UiMessage::Home)).count();
    // A key press goes through Slint's capture handler like the remote's.
    let used = app.borrow_mut().key(&KeyPress::key(Key::Home));
    common::settle();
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
const LOCK: &str = "lock";

/// Home on the startup code screen: it stays, its first key focused, and
/// the daemon hears nothing.
fn lock_home(app: &AppRc, name: &str, before: usize, failures: &mut Vec<String>) {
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
fn setup_home(app: &AppRc, name: &str, before: usize, failures: &mut Vec<String>) {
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
fn no_clipped_text(app: &AppRc, screen: &str, view: &str, scale: f64, failures: &mut Vec<String>) {
    let clipped = Rc::new(RefCell::new(Vec::<String>::new()));
    let ui = app.borrow().ui().clone_strong();
    let diagnostics = ui.global::<Diagnostics>();
    diagnostics.set_check_text(false);
    let sink = clipped.clone();
    diagnostics.on_clipped(move |text| sink.borrow_mut().push(text.to_string()));
    for (mode, lite) in common::MODES {
        common::show(app, screen, view, common::display(lite, scale));
        // The check turns on after the screen has its final size, so every
        // Label that is cut off reports it (a change, not the first value).
        diagnostics.set_check_text(true);
        common::settle();
        // A rendered frame, so every Label has its final size and is evaluated.
        let _ = ui.window().take_snapshot();
        diagnostics.set_check_text(false);
        common::settle();
        let mut texts = std::mem::take(&mut *clipped.borrow_mut());
        texts.dedup();
        if !texts.is_empty() {
            failures.push(format!("{} ({mode}, {scale}x): clipped text {texts:?}", common::label(screen, view)));
        }
    }
}

/// The type roles keep their readable floors after scaling (CLAUDE.md rule
/// 8, visual redesign §3.1): no text under 0.75 rem and no label (nor any
/// larger role) under 1 rem at the smallest sizes; nothing grows below 1x;
/// the clock is fixed at every size.
fn text_never_under_the_floor(app: &AppRc, failures: &mut Vec<String>) {
    let ui = app.borrow().ui().clone_strong();
    let t = ui.global::<Tokens>();
    // (name, size, its floor)
    let sizes = |t: &Tokens| {
        let (any, label) = (t.get_font_size_floor(), t.get_font_size_label_floor());
        [
            ("micro", t.get_font_size_micro(), any),
            ("body", t.get_font_size_body(), any),
            ("label", t.get_font_size_label(), label),
            ("title", t.get_font_size_title(), label),
            ("display", t.get_font_size_display(), label),
        ]
    };
    common::show(app, "living-room", "", common::display(false, 1.0));
    let rem = t.get_rem();
    if (t.get_font_size_floor() - 0.75 * rem).abs() > 0.01 || (t.get_font_size_label_floor() - rem).abs() > 0.01 {
        failures.push(format!(
            "the floors are {} px and {} px, not 0.75 rem and 1 rem",
            t.get_font_size_floor(),
            t.get_font_size_label_floor()
        ));
    }
    let usual = sizes(&t);
    let clock = t.get_font_size_clock();
    for scale in [0.75, 0.85, 2.0] {
        common::show(app, "living-room", "", common::display(false, scale));
        for ((name, size, floor), (_, at_1x, _)) in sizes(&t).into_iter().zip(usual) {
            if size < floor - 0.01 {
                failures.push(format!("the {name} size is {size:.1} px at {scale}x, under its {floor:.1} px floor"));
            }
            if scale < 1.0 && size > at_1x + 0.01 {
                failures.push(format!("the {name} size grew at {scale}x ({size:.1} px > {at_1x:.1} px)"));
            }
        }
        if (t.get_font_size_clock() - clock).abs() > 0.01 {
            failures
                .push(format!("the clock changed size at {scale}x ({} px, {clock} px at 1x)", t.get_font_size_clock()));
        }
    }
}

/// Every `animate` in the UI moves only position, scale or opacity.
fn lite_animates_only_position_scale_and_opacity(failures: &mut Vec<String>) {
    let ui = Path::new(env!("CARGO_MANIFEST_DIR")).join("ui");
    let mut files = Vec::new();
    slint_files(&ui, &mut files);
    for file in files {
        let text = std::fs::read_to_string(&file).unwrap_or_default();
        for (n, line) in text.lines().enumerate() {
            let line = line.trim();
            let Some(rest) = line.strip_prefix("animate ") else { continue };
            let targets = rest.split('{').next().unwrap_or("");
            for target in targets.split(',').map(str::trim).filter(|t| !t.is_empty()) {
                if !MAY_ANIMATE.contains(&target) {
                    failures.push(format!("{}:{}: animates {target}", file.display(), n + 1));
                } else if target.starts_with("transform-scale") {
                    // Allowed by plan §6.4, but Slint's software renderer (the
                    // Wyse build) ignores transforms: grow with x/y/width/height.
                    println!(
                        "WARNING {}:{}: animates {target}, which shows no movement on the software renderer",
                        file.display(),
                        n + 1
                    );
                }
            }
        }
    }
}

fn slint_files(dir: &Path, out: &mut Vec<std::path::PathBuf>) {
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            slint_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "slint") {
            out.push(path);
        }
    }
}

// ----- The mouse -----

fn dispatch(app: &AppRc, event: WindowEvent) {
    let ui = app.borrow().ui().clone_strong();
    ui.window().dispatch_event(event);
    common::settle();
}

fn center_of(app: &AppRc, id: &str) -> Option<LogicalPosition> {
    let item = app.borrow().items().into_iter().find(|i| i.id == id)?;
    let (x, y) = item.rect.center();
    Some(LogicalPosition::new(x, y))
}

fn pointer_home_shown(app: &AppRc) -> bool {
    let ui = app.borrow().ui().clone_strong();
    ui.global::<Focus>().get_pointer() && ElementHandle::find_by_accessible_label(&ui, "Home").next().is_some()
}

fn mouse_rules(app: &AppRc, failures: &mut Vec<String>) {
    common::show(app, "living-room", "", common::display(false, 1.0));
    let items = app.borrow().items();
    let Some(target) = items.iter().find(|i| i.id.starts_with("tile-") && i.id.ends_with("-1")).map(|i| i.id.clone())
    else {
        failures.push("mouse: no second tile in the first row".into());
        return;
    };
    let Some(at) = center_of(app, &target) else { return };

    // Hover focuses, and the on-screen Home button appears.
    dispatch(app, WindowEvent::PointerMoved { position: at });
    if app.borrow().focused().as_deref() != Some(target.as_str()) {
        failures.push(format!("mouse: hovering {target} did not focus it"));
    }
    if !pointer_home_shown(app) {
        failures.push("mouse: the on-screen Home button did not show".into());
    }
    one_focus(app, "mouse", "after hovering", failures);

    // A key hides it again.
    app.borrow_mut().key(&KeyPress::key(Key::LeftArrow));
    common::settle();
    if pointer_home_shown(app) {
        failures.push("mouse: the on-screen Home button stayed after a key".into());
    }

    // The wheel moves between rows.
    let row_of = |id: &str| id.split('-').nth(1).map(str::to_owned);
    app.borrow_mut().focus(&target);
    let row_before = row_of(&target);
    dispatch(app, WindowEvent::PointerScrolled { position: at, delta_x: 0.0, delta_y: -120.0 });
    let now = app.borrow().focused().unwrap_or_default();
    if row_of(&now) == row_before {
        failures.push(format!("mouse: the wheel did not move from {target} to another row (now {now})"));
    }
    one_focus(app, "mouse", "after the wheel", failures);

    // Click opens.
    common::show(app, "living-room", "", common::display(false, 1.0));
    let Some(at) = center_of(app, &target) else { return };
    let launches = |app: &AppRc| app.borrow().sent().iter().filter(|m| matches!(m, UiMessage::Launch { .. })).count();
    let before = launches(app);
    dispatch(app, WindowEvent::PointerMoved { position: at });
    dispatch(app, WindowEvent::PointerPressed { position: at, button: PointerEventButton::Left });
    dispatch(app, WindowEvent::PointerReleased { position: at, button: PointerEventButton::Left });
    if launches(app) != before + 1 {
        failures.push(format!("mouse: clicking {target} did not open it"));
    }
    // Back from the app ("Opening ..." covers the screen until the daemon says home).
    app.borrow_mut().key(&KeyPress::key(Key::Home));
    common::settle();

    // Right-click is Back (Settings closes to the home screen).
    common::show(app, "settings", "code", common::display(false, 1.0));
    let corner = LogicalPosition::new(4.0, 4.0);
    dispatch(app, WindowEvent::PointerMoved { position: corner });
    dispatch(app, WindowEvent::PointerPressed { position: corner, button: PointerEventButton::Right });
    dispatch(app, WindowEvent::PointerReleased { position: corner, button: PointerEventButton::Right });
    if app.borrow().current_screen() != "living-room" {
        failures.push(format!("mouse: right-click left {} open", app.borrow().current_screen()));
    }

    // The on-screen Home button goes home.
    common::show(app, "settings", "code", common::display(false, 1.0));
    dispatch(app, WindowEvent::PointerMoved { position: corner });
    let home = ElementHandle::find_by_accessible_label(app.borrow().ui(), "Home").next();
    match home {
        Some(button) => {
            let p = button.absolute_position();
            let s = button.size();
            let at = LogicalPosition::new(p.x + s.width / 2.0, p.y + s.height / 2.0);
            dispatch(app, WindowEvent::PointerMoved { position: at });
            dispatch(app, WindowEvent::PointerPressed { position: at, button: PointerEventButton::Left });
            dispatch(app, WindowEvent::PointerReleased { position: at, button: PointerEventButton::Left });
            if app.borrow().current_screen() != "living-room" {
                failures.push("mouse: the on-screen Home button did not go home".into());
            }
        }
        None => failures.push("mouse: no on-screen Home button on Settings".into()),
    }
}

/// The heartbeat runs whenever the daemon's session is not `app`, whether
/// the window is visible or not (the Wyse restart-loop fix).
fn heartbeat_follows_the_session(app: &AppRc, failures: &mut Vec<String>) {
    let states = [
        (SessionState::Home, true),
        (SessionState::Launching { app_id: "stremio".into() }, true),
        (SessionState::App { app_ids: vec!["stremio".into()] }, false),
        (SessionState::Returning, true),
        (SessionState::App { app_ids: vec!["stremio".into()] }, false),
        (SessionState::Home, true),
    ];
    for (state, beating) in states {
        let name = format!("{state:?}");
        app.borrow_mut().receive(DaemonMessage::State { state });
        common::settle();
        if app.borrow().heartbeat() != beating {
            failures.push(format!("heartbeat: {} during {name}", if beating { "stopped" } else { "kept going" }));
        }
    }
}
