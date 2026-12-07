//! Shell packs (spike 0.14): the two example packs pass the pack self-check
//! (the shell contract rules, run on a pack), and every pack in
//! spikes/0.14-shell-packs/bad-packs is refused for its own reason.
//!
//!   cargo test -p tenfoot-ui --features shell-packs --test packs

#![cfg(feature = "shell-packs")]

mod common;

use std::collections::BTreeMap;
use std::path::PathBuf;

use tenfoot_ui::packs::{self, check};

fn spike() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../spikes/0.14-shell-packs")
}

#[test]
fn packs_pass_or_are_refused() {
    common::init();
    let mut failures = Vec::new();

    for name in ["living-room", "tall-list"] {
        let report = check::self_check(&spike().join("packs").join(name));
        if !report.passed() {
            failures.push(format!("{name}: {:?}", report.failures));
        }
        match report.speed {
            Some(s) => println!(
                "speed {name}: {:.1} ms a frame, built-in {:.1} ms ({:.2}x)",
                s.pack.as_secs_f64() * 1000.0,
                s.builtin.as_secs_f64() * 1000.0,
                s.factor()
            ),
            None => failures.push(format!("{name}: its focus moves were not timed")),
        }
        packs::deactivate();
    }

    let bad = spike().join("bad-packs");
    let expected: BTreeMap<String, String> =
        serde_json::from_str(&std::fs::read_to_string(bad.join("expected.json")).expect("expected.json"))
            .expect("expected.json is valid");
    for (name, says) in &expected {
        let report = check::self_check(&bad.join(name));
        let text = report.failures.join(" | ");
        match (says.as_str(), report.passed()) {
            ("PASSED", true) => {}
            ("PASSED", false) => failures.push(format!("{name} should pass: {text}")),
            (_, true) => failures.push(format!("{name} passed the self-check (expected: {says})")),
            (_, false) if !text.contains(says.as_str()) => {
                failures.push(format!("{name} was refused, but not for {says:?}: {text}"));
            }
            _ => println!("refused as expected: {name}: {}", report.failures[0]),
        }
        packs::deactivate();
    }

    assert!(failures.is_empty(), "{} pack failures:\n  {}", failures.len(), failures.join("\n  "));
}
