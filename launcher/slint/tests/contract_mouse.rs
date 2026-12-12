//! Part of the shell contract (see contract_parts/mod.rs for what it checks).
//! One test program per part, so `scripts/rust-tests.mjs` runs them side by side.
//!
//!   cargo test -p tenfoot-ui --test contract_mouse

mod common;
mod contract_parts;

use contract_parts::*;

#[test]
fn contract_mouse() {
    common::init();
    let app = common::app();
    let mut failures = Vec::new();
    mouse_rules(&app, &mut failures);
    heartbeat_follows_the_session(&app, &mut failures);
    assert!(failures.is_empty(), "{} contract failures:\n  {}", failures.len(), failures.join("\n  "));
}
