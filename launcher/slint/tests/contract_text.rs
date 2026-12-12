//! Part of the shell contract (see contract_parts/mod.rs for what it checks).
//! One test program per part, so `scripts/rust-tests.mjs` runs them side by side.
//!
//!   cargo test -p tenfoot-ui --test contract_text

mod common;
mod contract_parts;

use common::checks::*;
use contract_parts::*;

#[test]
fn contract_text() {
    common::init();
    let app = common::app();
    let mut failures = Vec::new();
    for (screen, view) in common::views() {
        for scale in CLIP_SCALES {
            no_clipped_text(&app, screen, view, scale, &mut failures);
        }
    }
    text_never_under_the_floor(&app, &mut failures);
    assert!(failures.is_empty(), "{} contract failures:\n  {}", failures.len(), failures.join("\n  "));
}
