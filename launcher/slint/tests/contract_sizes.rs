//! Part of the shell contract (see contract_parts/mod.rs for what it checks).
//! One test program per part, so `scripts/rust-tests.mjs` runs them side by side.
//!
//!   cargo test -p tenfoot-ui --test contract_sizes

mod common;
mod contract_parts;

use common::checks::*;
use contract_parts::*;

#[test]
fn contract_sizes() {
    common::init();
    let app = common::app();
    let mut failures = Vec::new();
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
    assert!(failures.is_empty(), "{} contract failures:\n  {}", failures.len(), failures.join("\n  "));
}
