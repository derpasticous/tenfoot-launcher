//! Part of the shell contract (see contract_parts/mod.rs for what it checks).
//! One test program per part, so `scripts/rust-tests.mjs` runs them side by side.
//!
//!   cargo test -p tenfoot-ui --test contract_keys

mod common;
mod contract_parts;

use common::checks::*;
use contract_parts::*;

#[test]
fn contract_keys() {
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
    assert!(failures.is_empty(), "{} contract failures:\n  {}", failures.len(), failures.join("\n  "));
}
