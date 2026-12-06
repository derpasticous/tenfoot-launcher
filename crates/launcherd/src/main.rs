//! `launcherd` entry point. The run loop (snapshot every 500 ms, state machine,
//! watchdog, feature C, IPC) is in `supervisor.rs`; `launcherd --check` prints
//! what is missing on this computer and exits.

fn main() {
    std::process::exit(launcherd::supervisor::run_daemon(std::env::args().skip(1).collect()));
}
