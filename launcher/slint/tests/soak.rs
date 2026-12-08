//! Soak test with a memory log: one window, random steps of viewers and
//! daemon (tests/random: moves, OK, Back, Home, screens opened, apps starting
//! and ending, the pipe dropping, rows rewritten, shell and skin switches,
//! text sizes, Lite), the rules checked after each, a 1920x1080 frame drawn
//! by the software renderer every few hundred steps (its caches are part of
//! what could leak), and the process's working set and private bytes written
//! to a CSV file every few seconds. Memory that keeps growing instead of
//! levelling off is reported as a leak (docs/testing/soak.md). Ignored by
//! default:
//!
//!   cargo test -p tenfoot-ui --test soak -- --ignored --nocapture
//!       20 000 steps (about 4 minutes on the build laptop)
//!   TENFOOT_SOAK_MINUTES=50 cargo test -p tenfoot-ui --test soak -- --ignored --nocapture
//!       as many steps as fit in 50 minutes (the run in docs/testing/soak.md)
//!   TENFOOT_SOAK_MINUTES=600 ...   the overnight run (the Wyse, by the owner)
//!
//! Other settings: `TENFOOT_SOAK_STEPS=<n>` (step count when no minutes are
//! given), `TENFOOT_SOAK_CSV=<file>` (default: tenfoot-soak-memory.csv in the
//! temp folder), `TENFOOT_SOAK_SAMPLE_SECS=<n>` (default 15), `TENFOOT_SEED=<n>`.

mod common;
mod random;

use std::collections::VecDeque;
use std::io::Write;
use std::time::{Duration, Instant};

use proptest::strategy::{Strategy, ValueTree};
use random::{Op, Rig};
use slint::ComponentHandle;
use tenfoot_ui::app::Options;

/// A frame is drawn every this many steps.
const FRAME_EVERY: usize = 250;
/// The model daemon keeps every message the window sends (the races read
/// them); here they would grow with the run and count as the window's memory.
const FORGET_MESSAGES_EVERY: usize = 1_000;
/// Bytes in a megabyte, for the log.
const MB: f64 = 1024.0 * 1024.0;

struct Sample {
    secs: f64,
    step: usize,
    working_set: f64,
    private: f64,
}

fn env<T: std::str::FromStr>(name: &str) -> Option<T> {
    std::env::var(name).ok().and_then(|s| s.parse().ok())
}

/// The slope of `value` against time over `samples`, in MB per hour (least squares).
fn slope_per_hour(samples: &[Sample], value: impl Fn(&Sample) -> f64) -> f64 {
    let n = samples.len() as f64;
    if n < 2.0 {
        return 0.0;
    }
    let mean_t = samples.iter().map(|s| s.secs).sum::<f64>() / n;
    let mean_v = samples.iter().map(&value).sum::<f64>() / n;
    let num: f64 = samples.iter().map(|s| (s.secs - mean_t) * (value(s) - mean_v)).sum();
    let den: f64 = samples.iter().map(|s| (s.secs - mean_t).powi(2)).sum();
    if den == 0.0 { 0.0 } else { num / den * 3600.0 }
}

fn mean(samples: &[Sample], value: impl Fn(&Sample) -> f64) -> f64 {
    samples.iter().map(value).sum::<f64>() / samples.len().max(1) as f64
}

#[test]
#[ignore = "runs for minutes; cargo test -p tenfoot-ui --test soak -- --ignored --nocapture"]
fn soak() {
    common::init();
    let minutes: Option<f64> = env("TENFOOT_SOAK_MINUTES");
    let steps: usize = env("TENFOOT_SOAK_STEPS").unwrap_or(20_000);
    let sample_every = Duration::from_secs(env("TENFOOT_SOAK_SAMPLE_SECS").unwrap_or(15));
    let csv_path = std::env::var_os("TENFOOT_SOAK_CSV")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::env::temp_dir().join("tenfoot-soak-memory.csv"));
    let mut csv = std::fs::File::create(&csv_path).expect("the CSV file");
    writeln!(csv, "seconds,steps,working_set_mb,private_mb").expect("the CSV file");
    println!("SOAK: memory log in {}", csv_path.display());

    let deadline = minutes.map(|m| Instant::now() + Duration::from_secs_f64(m * 60.0));
    let mut runner = random::runner(1);
    let strategy = random::op();
    let rig = Rig::new(0, Options::default());
    let mut recent: VecDeque<Op> = VecDeque::new();
    let mut samples: Vec<Sample> = Vec::new();
    let mut kinds = std::collections::BTreeMap::<&'static str, usize>::new();
    let started = Instant::now();
    let mut next_sample = started;
    let mut step = 0usize;
    let mut messages = 0usize;
    loop {
        let done = match deadline {
            Some(end) => Instant::now() >= end,
            None => step >= steps,
        };
        if Instant::now() >= next_sample || done {
            if let Some((ws, private)) = tenfoot_ui::platform::memory() {
                let s = Sample {
                    secs: started.elapsed().as_secs_f64(),
                    step,
                    working_set: ws as f64 / MB,
                    private: private as f64 / MB,
                };
                writeln!(csv, "{:.0},{},{:.1},{:.1}", s.secs, s.step, s.working_set, s.private).expect("the CSV file");
                csv.flush().expect("the CSV file");
                if samples.len().is_multiple_of(20) || done {
                    println!(
                        "{:>6.0} s, step {:>7}: working set {:>6.1} MB, private {:>6.1} MB",
                        s.secs, s.step, s.working_set, s.private
                    );
                }
                samples.push(s);
            }
            next_sample += sample_every;
        }
        if done {
            break;
        }
        let op = strategy.new_tree(&mut runner).expect("a step").current();
        *kinds.entry(kind(&op)).or_default() += 1;
        if recent.len() == 12 {
            recent.pop_front();
        }
        recent.push_back(op.clone());
        let did = random::run(&rig, &op);
        if let Err(e) = random::check(&rig, &did) {
            panic!("step {step}: {e} {}\n  the last steps: {recent:?}", random::context(&rig));
        }
        if step.is_multiple_of(FORGET_MESSAGES_EVERY) {
            let mut model = rig.model.borrow_mut();
            messages += model.sent.len() + model.lost.len();
            model.sent.clear();
            model.lost.clear();
        }
        if step.is_multiple_of(FRAME_EVERY) && rig.app.borrow().visible() {
            let _ = rig.app.borrow().ui().window().take_snapshot();
        }
        step += 1;
    }
    let did = random::reconnect(&rig);
    random::check(&rig, &did).unwrap_or_else(|e| panic!("at the end: {e}"));
    let secs = started.elapsed().as_secs_f64();
    println!("SOAK: {step} steps in {secs:.0} s ({:.0} steps a second); steps by kind: {kinds:?}", step as f64 / secs);
    println!(
        "SOAK: the window sent {messages} messages to the model daemon (forgotten every {FORGET_MESSAGES_EVERY} steps)"
    );

    // Levelling off: skip the first tenth (fonts, images and caches filling),
    // then compare the second quarter with the last and fit a line to the
    // second half.
    if samples.len() >= 8 {
        let n = samples.len();
        let q = n / 4;
        let warm = &samples[n / 10..];
        let (second, last, half) = (&samples[q..2 * q], &samples[n - q..], &samples[n / 2..]);
        for (name, value) in [
            ("working set", (|s: &Sample| s.working_set) as fn(&Sample) -> f64),
            ("private bytes", |s: &Sample| s.private),
        ] {
            let peak = warm.iter().map(value).fold(f64::MIN, f64::max);
            println!(
                "SOAK {name}: {:.1} MB at the start, {:.1} MB mean in the second quarter, {:.1} MB in the last, peak {:.1} MB after warm-up; second half slope {:+.2} MB/hour",
                value(&samples[0]),
                mean(second, value),
                mean(last, value),
                peak,
                slope_per_hour(half, value)
            );
        }
        let growth = mean(last, |s| s.private) - mean(second, |s| s.private);
        let slope = slope_per_hour(half, |s| s.private);
        let hours = (samples[n - 1].secs - samples[n / 2].secs) / 3600.0;
        // A leak: the private bytes still rise through the second half by more
        // than noise (2 MB over the run, and 2 MB an hour).
        if growth > 2.0 && slope * hours > 2.0 && slope > 2.0 {
            println!("SOAK RESULT: LEAK? private bytes still grow ({growth:+.1} MB, {slope:+.2} MB/hour)");
        } else {
            println!("SOAK RESULT: PLATEAU (private bytes {growth:+.1} MB between the second and last quarter)");
        }
    }
}

/// A step's kind, for the count printed at the end.
fn kind(op: &Op) -> &'static str {
    match op {
        Op::Key(_) | Op::Input(_) | Op::Text(_) => "keys",
        Op::HoverItem(_) | Op::ClickItem(_) | Op::RightClick | Op::Wheel(_) | Op::PointerHome => "mouse",
        Op::Open(_) => "screens",
        Op::Skin { .. } | Op::ThemeReset => "shells and skins",
        Op::Display { .. } => "display",
        Op::Rows(_) => "rows",
        Op::AppAppears | Op::AppEnds | Op::LaunchTimesOut | Op::CtlLaunch | Op::Running(_) => "apps",
        Op::DaemonRestarts | Op::PipeDrops { .. } | Op::PipeDown | Op::PipeUp => "daemon",
        Op::Time(_) => "time",
        Op::Notice(_) | Op::AdminMenu | Op::SlowSetup(_) => "other",
    }
}
