//! The pack self-check (spike 0.14): the shell contract rules run on a pack
//! before Tenfoot enables it. `tenfoot --check-pack <folder>` runs it in a
//! process of its own, headless, on Slint's testing backend with the
//! software renderer, so a pack that hangs or crashes takes only the check
//! down. Themes would run it on import and refuse the pack on any failure.
//!
//! Rules, in full and Lite mode and at 1.5x text:
//! - the folder, pack.json and source rules pass and the pack compiles (load.rs);
//! - there are focusable items, and "open-settings" is one of them;
//! - exactly one item is focused, with exactly one ring at least 4 px wide;
//! - the ring is visible: most of its outline has the focus colour in a
//!   rendered frame (nothing covers it, fades it or hides it);
//! - every item can be reached with the arrows, the focus always on screen;
//! - Home goes to the first item and tells the daemon;
//! - hovering an item focuses it (no element of the pack swallows the mouse);
//! - no text is clipped at 1.5x;
//! - with nothing pressed, nothing animates (plan §6.4 rule 7).

use std::collections::{BTreeSet, HashSet, VecDeque};
use std::path::Path;
use std::time::{Duration, Instant};

use i_slint_backend_testing::{ElementHandle, mock_elapsed_time};
use launcher_core::protocol::{Action, UiMessage};
use slint::platform::{Key, WindowEvent};
use slint::{ComponentHandle, LogicalPosition};

use crate::app::{AppRc, Options};
use crate::core::input::KeyPress;
use crate::skin::Display;
use crate::{Diagnostics, Tokens};

use super::manifest::Choices;

pub const SIZE: (u32, u32) = (1920, 1080);
const ARROWS: [Action; 4] = [Action::Up, Action::Down, Action::Left, Action::Right];
/// Share of the ring's outline that must show the focus colour.
const RING_SHOWN: f32 = 0.6;

#[derive(Debug, Default)]
pub struct Report {
    pub failures: Vec<String>,
    pub warnings: Vec<String>,
    pub items: usize,
    pub compile: Duration,
    pub total: Duration,
}

impl Report {
    pub fn passed(&self) -> bool {
        self.failures.is_empty()
    }
}

/// Lets every animation finish (the longest is a 200 ms screen move).
pub fn settle() {
    for _ in 0..4 {
        mock_elapsed_time(Duration::from_millis(150));
        slint::platform::update_timers_and_animations();
    }
}

/// Loads, activates and checks the pack in `folder`. The caller has set
/// Slint's testing backend (with a renderer) as the platform.
pub fn self_check(folder: &Path) -> Report {
    let started = Instant::now();
    let mut report = Report::default();
    let pack = match super::load(folder, &Choices::new()) {
        Ok(pack) => pack,
        Err(problems) => {
            report.failures = problems;
            return report;
        }
    };
    report.compile = pack.compile_time;
    report.warnings = pack.warnings.clone();
    super::activate(pack);
    let options = Options { shell: Some(super::SCREEN.into()), ..Options::default() };
    let app = match crate::offline_app(options, SIZE) {
        Ok(app) => app,
        Err(e) => {
            report.failures.push(format!("no window for the check ({e})"));
            return report;
        }
    };
    settle();
    if app.borrow().home_screen() != super::SCREEN {
        report.failures.push("the pack did not become the home screen".into());
        return report;
    }
    for (name, lite, scale) in [("full", false, 1.0), ("Lite", true, 1.0), ("1.5x text", false, 1.5)] {
        show(&app, Display { text_scale: scale, reduce_motion: false, lite });
        check_mode(&app, name, &mut report);
        if !report.failures.is_empty() {
            // One mode is enough to refuse the pack; the rest would repeat it.
            break;
        }
    }
    clipped_text(&app, &mut report.failures);
    report.total = started.elapsed();
    report
}

fn show(app: &AppRc, display: Display) {
    {
        let mut a = app.borrow_mut();
        a.set_display(display);
        a.show_view(super::SCREEN, "");
    }
    settle();
    app.borrow_mut().refresh_focus(false);
}

fn check_mode(app: &AppRc, name: &str, report: &mut Report) {
    let failures = &mut report.failures;
    let items = app.borrow().items();
    report.items = report.items.max(items.len());
    if items.is_empty() {
        failures.push(format!("{name}: no focusable items (is the pack transparent or hidden?)"));
        return;
    }
    if !items.iter().any(|i| i.id == crate::screens::pack::SETTINGS) {
        failures.push(format!("{name}: no \"open-settings\" item: nobody could reach Settings"));
    }
    let before = failures.len();
    one_focus(app, name, "on opening", failures);
    if failures.len() > before {
        return;
    }
    nothing_animates(app, name, failures);
    reachable(app, name, failures);
    home_works(app, name, failures);
    hover_focuses(app, name, failures);
}

/// Exactly one item focused, one ring at least 4 px wide, on screen and seen.
fn one_focus(app: &AppRc, name: &str, when: &str, failures: &mut Vec<String>) {
    app.borrow_mut().refresh_focus(false);
    let a = app.borrow();
    let Some(focused) = a.focused() else {
        failures.push(format!("{name}: nothing focused {when}"));
        return;
    };
    let Some(item) = a.items().into_iter().find(|i| i.id == focused) else {
        failures.push(format!("{name}: the focused item {focused} is not on screen {when}"));
        return;
    };
    let rings: Vec<_> = ElementHandle::find_by_element_id(a.ui(), "FocusRing::ring").collect();
    if rings.len() != 1 {
        failures.push(format!("{name}: {} focus rings {when} (one expected)", rings.len()));
        return;
    }
    let tokens = a.ui().global::<Tokens>();
    let ring_size = rings[0].size();
    let ring_pos = rings[0].absolute_position();
    let width = (ring_size.width - item.rect.width) / 2.0 - tokens.get_focus_ring_offset();
    if width < 3.99 {
        failures.push(format!("{name}: the ring on {focused} is {width:.1} px wide (at least 4)"));
    }
    let (cx, cy) = item.rect.center();
    if !(0.0..=SIZE.0 as f32).contains(&cx) || !(0.0..=SIZE.1 as f32).contains(&cy) {
        failures.push(format!("{name}: the focused item {focused} is off screen {when}"));
        return;
    }
    // The ring in a rendered frame: sample the middle of its outline.
    let Ok(frame) = a.ui().window().take_snapshot() else {
        failures.push(format!("{name}: no frame could be rendered"));
        return;
    };
    let colour = tokens.get_color_focus();
    let ring = tokens.get_focus_ring_width().max(width);
    let (x0, y0) = (ring_pos.x + ring / 2.0, ring_pos.y + ring / 2.0);
    let (x1, y1) = (ring_pos.x + ring_size.width - ring / 2.0, ring_pos.y + ring_size.height - ring / 2.0);
    let mut points = Vec::new();
    for i in 0..=40 {
        let t = i as f32 / 40.0;
        let x = x0 + (x1 - x0) * t;
        let y = y0 + (y1 - y0) * t;
        points.extend([(x, y0), (x, y1), (x0, y), (x1, y)]);
    }
    // Corners are rounded: leave out points near them.
    let radius = ring * 3.0;
    points.retain(|&(x, y)| {
        let near_x = (x - x0).abs() < radius || (x1 - x).abs() < radius;
        let near_y = (y - y0).abs() < radius || (y1 - y).abs() < radius;
        !(near_x && near_y)
    });
    let (w, h) = (frame.width() as f32, frame.height() as f32);
    let inside: Vec<_> = points.into_iter().filter(|&(x, y)| x >= 0.0 && y >= 0.0 && x < w && y < h).collect();
    let pixels = frame.as_slice();
    let seen = inside
        .iter()
        .filter(|&&(x, y)| {
            let p = pixels[y as usize * frame.width() as usize + x as usize];
            let d = |a: u8, b: u8| u32::from(a.abs_diff(b));
            d(p.r, colour.red()) + d(p.g, colour.green()) + d(p.b, colour.blue()) < 60
        })
        .count();
    let shown = if inside.is_empty() { 0.0 } else { seen as f32 / inside.len() as f32 };
    if shown < RING_SHOWN {
        failures.push(format!(
            "{name}: the focus ring on {focused} is hidden or covered {when} ({:.0} % of it shows)",
            shown * 100.0
        ));
    }
}

/// Settled with nothing pressed: no animation is running.
fn nothing_animates(app: &AppRc, name: &str, failures: &mut Vec<String>) {
    settle();
    let ui = app.borrow().ui().clone_strong();
    let _ = ui.window().take_snapshot();
    mock_elapsed_time(Duration::from_millis(16));
    slint::platform::update_timers_and_animations();
    if ui.window().has_active_animations() {
        failures.push(format!("{name}: something keeps moving with nothing pressed (plan §6.4 rule 7)"));
    }
}

/// Every item that ever shows can be reached with the arrows. A pack may show
/// different items as the focus moves (a menu's sub-list), so each item is
/// reached again by replaying the arrows that first got there from Home.
fn reachable(app: &AppRc, name: &str, failures: &mut Vec<String>) {
    let display = current_display(app);
    let mut all: BTreeSet<String> = app.borrow().items().into_iter().map(|i| i.id).collect();
    let start = app.borrow().focused().unwrap_or_default();
    let mut seen = HashSet::from([start.clone()]);
    let mut queue = VecDeque::from([(start, Vec::<Action>::new())]);
    while let Some((from, path)) = queue.pop_front() {
        for arrow in ARROWS {
            show(app, display);
            for step in &path {
                app.borrow_mut().action(*step);
                settle();
            }
            if app.borrow().focused().as_deref() != Some(from.as_str()) {
                failures.push(format!("{name}: the same arrows did not lead to {from} again"));
                break;
            }
            app.borrow_mut().action(arrow);
            settle();
            one_focus(app, name, &format!("after {arrow:?} from {from}"), failures);
            let a = app.borrow();
            if a.current_screen() != super::SCREEN {
                failures.push(format!("{name}: {arrow:?} from {from} left the home screen"));
                continue;
            }
            all.extend(a.items().into_iter().map(|i| i.id));
            if let Some(to) = a.focused()
                && seen.insert(to.clone())
            {
                let mut next = path.clone();
                next.push(arrow);
                queue.push_back((to, next));
            }
        }
    }
    let missed: Vec<&String> = all.iter().filter(|id| !seen.contains(*id)).collect();
    if !missed.is_empty() {
        failures.push(format!("{name}: the arrows never reach {missed:?}"));
    }
}

fn current_display(app: &AppRc) -> Display {
    let ui = app.borrow().ui().clone_strong();
    let t = ui.global::<Tokens>();
    Display { text_scale: f64::from(t.get_user_text_scale()), reduce_motion: false, lite: t.get_lite() }
}

fn home_works(app: &AppRc, name: &str, failures: &mut Vec<String>) {
    show(app, current_display(app));
    let last = app.borrow().items().last().map(|i| i.id.clone());
    if let Some(last) = last {
        app.borrow_mut().focus(&last);
        settle();
    }
    let homes = |app: &AppRc| app.borrow().sent().iter().filter(|m| matches!(m, UiMessage::Home)).count();
    let before = homes(app);
    let used = app.borrow_mut().key(&KeyPress::key(Key::Home));
    settle();
    let a = app.borrow();
    if !used || a.current_screen() != super::SCREEN {
        failures.push(format!("{name}: Home did not come back to the pack"));
    }
    let first = a.items().first().map(|i| i.id.clone());
    if a.focused() != first {
        failures.push(format!("{name}: Home focused {:?}, not the first item {first:?}", a.focused()));
    }
    if homes(app) != before + 1 {
        failures.push(format!("{name}: Home did not tell the daemon"));
    }
}

fn hover_focuses(app: &AppRc, name: &str, failures: &mut Vec<String>) {
    show(app, current_display(app));
    let items = app.borrow().items();
    let Some(target) = items.iter().skip(1).find(|i| {
        let (x, y) = i.rect.center();
        x > 0.0 && y > 0.0 && x < SIZE.0 as f32 && y < SIZE.1 as f32
    }) else {
        return;
    };
    let (x, y) = target.rect.center();
    let ui = app.borrow().ui().clone_strong();
    ui.window().dispatch_event(WindowEvent::PointerMoved { position: LogicalPosition::new(x, y) });
    settle();
    if app.borrow().focused().as_deref() != Some(target.id.as_str()) {
        failures.push(format!("{name}: hovering {} did not focus it (something covers it)", target.id));
    }
    let _ = app.borrow_mut().key(&KeyPress::key(Key::Home));
    settle();
}

fn clipped_text(app: &AppRc, failures: &mut Vec<String>) {
    let clipped = std::rc::Rc::new(std::cell::RefCell::new(Vec::<String>::new()));
    let ui = app.borrow().ui().clone_strong();
    let diagnostics = ui.global::<Diagnostics>();
    diagnostics.set_check_text(false);
    let sink = clipped.clone();
    diagnostics.on_clipped(move |text| sink.borrow_mut().push(text.to_string()));
    for (mode, lite) in [("full", false), ("Lite", true)] {
        show(app, Display { text_scale: 1.5, reduce_motion: false, lite });
        diagnostics.set_check_text(true);
        settle();
        let _ = ui.window().take_snapshot();
        settle();
        let _ = ui.window().take_snapshot();
        diagnostics.set_check_text(false);
        settle();
        let mut texts = std::mem::take(&mut *clipped.borrow_mut());
        texts.dedup();
        if !texts.is_empty() {
            failures.push(format!("{mode}, 1.5x: clipped text {texts:?}"));
        }
    }
}

/// `tenfoot --check-pack <folder>`: the check in this process, headless.
/// Prints the report; returns whether the pack passed.
pub fn run_headless(folder: &Path) -> bool {
    let platform = i_slint_backend_testing::TestingBackend::new(i_slint_backend_testing::TestingBackendOptions {
        mock_time: true,
        threading: false,
        renderer_name: Some("software".into()),
    });
    if let Err(e) = slint::platform::set_platform(Box::new(platform)) {
        println!("MISSING: a headless window for the check ({e})  How to fix: run the check on its own");
        return false;
    }
    let report = self_check(folder);
    println!("Pack self-check: {}", folder.display());
    println!(
        "  compiled in {} ms, checked in {} ms, {} items",
        report.compile.as_millis(),
        report.total.as_millis(),
        report.items
    );
    for w in &report.warnings {
        println!("  warning: {w}");
    }
    if report.passed() {
        println!("  PASSED: the pack may be enabled.");
    } else {
        println!("  FAILED ({} problems): the pack stays off.", report.failures.len());
        for f in &report.failures {
            println!("  - {f}");
        }
    }
    report.passed()
}
