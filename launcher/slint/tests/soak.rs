//! Soak test: one window, 20 000+ random steps of viewers and daemon
//! (tests/random), the rules checked after each, and the process's working
//! set every 1 000 steps. Memory that keeps growing instead of levelling off
//! is flagged. Ignored by default (several minutes):
//!
//!   cargo test -p tenfoot-ui --test soak -- --ignored --nocapture
//!   TENFOOT_SOAK_STEPS=50000 TENFOOT_SEED=3 cargo test -p tenfoot-ui --test soak -- --ignored --nocapture

mod common;
mod random;

use std::collections::VecDeque;
use std::time::Instant;

use proptest::strategy::{Strategy, ValueTree};
use random::{Op, Rig};
use tenfoot_ui::app::Options;

/// The working set in KiB, from `tasklist` (no unsafe code in tests).
fn working_set_kib() -> Option<u64> {
    let pid = std::process::id();
    let out = std::process::Command::new("tasklist")
        .args(["/FI", &format!("PID eq {pid}"), "/FO", "CSV", "/NH"])
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    let field = text.trim().rsplit("\",\"").next()?;
    field.chars().filter(char::is_ascii_digit).collect::<String>().parse().ok()
}

#[test]
#[ignore = "runs for minutes; cargo test -p tenfoot-ui --test soak -- --ignored"]
fn soak() {
    common::init();
    let steps: usize = std::env::var("TENFOOT_SOAK_STEPS").ok().and_then(|s| s.parse().ok()).unwrap_or(20_000);
    let mut runner = random::runner(1);
    let strategy = random::op();
    let rig = Rig::new(0, Options::default());
    let mut recent: VecDeque<Op> = VecDeque::new();
    let mut samples: Vec<(usize, u64)> = Vec::new();
    let started = Instant::now();
    for step in 0..=steps {
        if step % 1_000 == 0 {
            if let Some(kib) = working_set_kib() {
                println!(
                    "step {step:>6}: working set {:>7.1} MB ({:.0} s)",
                    kib as f64 / 1024.0,
                    started.elapsed().as_secs_f64()
                );
                samples.push((step, kib));
            }
            if step == steps {
                break;
            }
        }
        let op = strategy.new_tree(&mut runner).expect("a step").current();
        if recent.len() == 12 {
            recent.pop_front();
        }
        recent.push_back(op.clone());
        let did = random::run(&rig, &op);
        if let Err(e) = random::check(&rig, &did) {
            panic!("step {step}: {e} {}\n  the last steps: {recent:?}", random::context(&rig));
        }
    }
    let did = random::reconnect(&rig);
    random::check(&rig, &did).unwrap_or_else(|e| panic!("at the end: {e}"));

    // Levelling off: the second half should add much less than the first.
    if samples.len() >= 5 {
        let mb = |kib: u64| kib as f64 / 1024.0;
        let (first, mid, last) = (samples[1].1, samples[samples.len() / 2].1, samples[samples.len() - 1].1);
        let early = mb(mid) - mb(first);
        let late = mb(last) - mb(mid);
        println!(
            "SOAK: {steps} steps in {:.0} s; working set {:.1} MB after the first 1 000 steps, {:.1} MB half way, {:.1} MB at the end (first half {early:+.1} MB, second half {late:+.1} MB)",
            started.elapsed().as_secs_f64(),
            mb(first),
            mb(mid),
            mb(last)
        );
        if late > 5.0 && late > early * 0.5 {
            println!("SOAK WARNING: memory is still growing in the second half; look for a leak");
        } else {
            println!("SOAK: memory levels off");
        }
    }
}
