# Tests

- Rust: unit tests next to the code (`cargo test --workspace`). The state machine and the six watchdog
  rules (`crates/launcherd/src/state.rs`, `watchdog.rs`) are tested with made-up window lists; the fakes
  in `crates/launcherd/src/platform/fake/` record every call for tests of the supervisor, fullscreen and
  session rules.
- UI: `npm run shots` runs the shell contract test (`scripts/shell-contract.mjs`) on every shell.
- Device: the acceptance tests of plan §8.6 plus T17–T23 (`docs/plan-amendments.md`); Wave 4 turns them
  into the project's verification skill driven through `launcherctl`.
