//! `launcherd` entry point. The run loop (snapshot every 500 ms, state machine,
//! watchdog, IPC) is built in Wave 2 by the launch-and-fullscreen agent in
//! `supervisor.rs`.

fn main() {
    std::process::exit(launcherd::supervisor::run_daemon(std::env::args().skip(1).collect()));
}
