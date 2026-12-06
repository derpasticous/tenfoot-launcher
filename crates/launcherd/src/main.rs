//! `launcherd`: the background program that owns input, app processes and the
//! watchdog, and also the entry point of `launcherctl` (plan §3.2, §4.9).
//!
//! Phase 0 placeholder. The modules match plan §9.1 and get their code in Phase 1.

mod cli;
mod input;
mod ipc;
mod platform;
mod state;
mod supervisor;
mod usb;
mod watchdog;

fn main() {
    println!("launcherd is not built yet: Phase 1 starts after the Phase 0 results are in.");
    println!("Run a Phase 0 spike with ./spikes/run.sh <spike>, for example ./spikes/run.sh 0.5");
}
