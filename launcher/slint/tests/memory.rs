//! Memory comes back: every kind of step, repeated in a loop that ends where
//! it began, leaves the process heap's bytes in use where they were. A leak
//! of one block per theme switch, row rewrite or screen opened fails here in
//! seconds instead of after an hour of soak (docs/testing/soak.md, "Where
//! the growth was").
//!
//! The process heap holds every block of the window: Rust's allocator and
//! the Windows libraries both use it (`platform::heap`). Caches fill during
//! the first loops (glyphs, images, shaped text), so the loops are measured
//! only after those have run.

mod common;
mod random;

use random::{Op, Rig};
use slint::ComponentHandle;
use tenfoot_ui::app::Options;

/// Loops run before measuring (caches fill), then loops measured.
const WARM: usize = 5;
const MEASURED: usize = 8;
/// What a loop may leave behind on average, in bytes: the heap's own
/// bookkeeping moves by a few hundred bytes now and then; a leaked string,
/// model or image per step is more, every loop.
const PER_LOOP: usize = 512;

/// One loop per kind of step, ending in the state it began in.
fn loops() -> Vec<(&'static str, Vec<Op>)> {
    let home = Op::Key(6);
    let (up, down, left, right) = (Op::Key(0), Op::Key(1), Op::Key(2), Op::Key(3));
    vec![
        ("moves", vec![right.clone(), right, down, left.clone(), up, left, home.clone()]),
        ("screens", (0..64).map(Op::Open).chain([home.clone()]).collect()),
        (
            "home shells and skins",
            (0..random::HOME_SHELLS.len())
                .map(|shell| Op::Skin { shell, safe: false })
                .chain([Op::Skin { shell: 0, safe: true }, Op::ThemeReset, Op::Skin { shell: 0, safe: false }])
                .collect(),
        ),
        (
            "text sizes and Lite",
            (0..random::SCALES.len())
                .map(|scale| Op::Display { scale, lite: scale % 2 == 0, reduce: scale % 3 == 0 })
                .chain([Op::Display { scale: 2, lite: false, reduce: false }])
                .collect(),
        ),
        ("rows", (0..random::ROW_SETS).map(Op::Rows).chain([Op::Rows(0)]).collect()),
        (
            "apps",
            vec![
                Op::CtlLaunch,
                Op::AppAppears,
                Op::AppEnds,
                Op::CtlLaunch,
                Op::LaunchTimesOut,
                Op::Running(true),
                Op::Running(false),
            ],
        ),
        ("daemon", vec![Op::PipeDrops { app_ended: false }, Op::DaemonRestarts, Op::PipeDown, Op::PipeUp]),
        (
            "mouse",
            (0..8)
                .flat_map(|i| [Op::HoverItem(i), Op::Wheel(i % 2 == 0)])
                .chain([Op::PointerHome, home.clone()])
                .collect(),
        ),
        ("notices", (0..random::NOTICES.len()).map(Op::Notice).chain([home]).collect()),
    ]
}

fn in_use() -> usize {
    tenfoot_ui::platform::heap().expect("the process heap").0
}

/// A leak raises the readings loop after loop: the lowest of the last loops
/// stands above the lowest of the first by several loops' worth, and most
/// loops end higher than the one before. A cache still filling (a table
/// doubling, one more glyph run) steps up once or twice: the screens loop
/// draws every view and does that now and then.
fn grows(at: &[usize]) -> Option<String> {
    let half = at.len() / 2;
    let early = at[..half].iter().copied().min().unwrap_or_default();
    let late = at[at.len() - half..].iter().copied().min().unwrap_or_default();
    let growth = late.saturating_sub(early);
    let rises = at.windows(2).filter(|w| w[1] > w[0] + PER_LOOP / 2).count();
    (growth > PER_LOOP * (at.len() - half) && rises * 2 >= at.len() - 1)
        .then(|| format!("the lows grew {growth} bytes, {rises} loops rose"))
}

#[test]
fn memory_comes_back_after_every_kind_of_step() {
    if tenfoot_ui::platform::heap().is_none() {
        println!("SKIP: no process heap reading on this system");
        return;
    }
    common::init();
    let rig = Rig::new(0, Options::default());
    let mut leaks = Vec::new();
    for (kind, ops) in loops() {
        let mut at = Vec::new();
        let mut rounds = WARM + MEASURED + 1;
        let mut n = 0;
        while n < rounds {
            for op in &ops {
                let did = random::run(&rig, op);
                random::check(&rig, &did).unwrap_or_else(|e| panic!("{kind}: {e} {}", random::context(&rig)));
            }
            // Drawn as the real window draws: the renderer's caches take part.
            let _ = rig.app.borrow().ui().window().take_snapshot();
            // The model daemon's own log is the test's memory, not the window's.
            {
                let mut model = rig.model.borrow_mut();
                model.sent = Vec::new();
                model.lost = Vec::new();
            }
            if n >= WARM {
                at.push(in_use());
            }
            n += 1;
            // Steps of a filling cache can bunch up in the few loops measured
            // (seen on 15 December 2026; 40 loops then stood still for most of
            // them). Before it is called a leak, twice as many loops are
            // measured afresh: a leak goes on, a cache stands still.
            if n == rounds && rounds == WARM + MEASURED + 1 && grows(&at).is_some() {
                println!("{kind}: rose ({at:?}); measuring longer");
                rounds += 2 * MEASURED + 1;
                at.clear();
            }
        }
        println!("{kind}: heap in use after each loop {at:?}");
        if let Some(how) = grows(&at) {
            leaks.push(format!("{kind}: {how} ({at:?})"));
        }
    }
    assert!(leaks.is_empty(), "memory kept after loops that end where they began:\n{}", leaks.join("\n"));

    // Hidden behind an app the window gives the heap's spare room back
    // (platform::trim_memory): the call must be one Windows takes.
    let before = tenfoot_ui::platform::memory().expect("the process's memory").1;
    assert!(tenfoot_ui::platform::release_heap(), "Windows refused to release the heap's spare room");
    let after = tenfoot_ui::platform::memory().expect("the process's memory").1;
    println!("private bytes {before} -> {after} after giving the heap's spare room back");
    assert!(after <= before, "private bytes rose from {before} to {after} on release");
}
