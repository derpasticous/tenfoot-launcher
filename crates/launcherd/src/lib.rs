//! `launcherd`: the background program that owns input, app processes and the
//! watchdog, and also `launcherctl` (plan §3.2, §4.9).
//!
//! Pure logic (`state`, `watchdog`, `fullscreen`, `session`) never touches the
//! system; `platform` does, behind the traits in `platform/mod.rs`, so every
//! rule can be tested with fake window lists. Contracts: `docs/contracts.md`.

pub mod cli;
pub mod fullscreen;
pub mod input;
pub mod ipc;
pub mod jellyfin;
pub mod library;
pub mod media;
pub mod network;
pub mod packages;
pub mod platform;
pub mod player;
pub mod radio;
pub mod registry;
pub mod session;
pub mod setup;
pub mod state;
pub mod supervisor;
pub mod update;
pub mod usb;
pub mod visualiser;
pub mod voice;
pub mod watchdog;
