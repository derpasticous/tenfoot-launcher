//! `launcherd` entry point. The run loop (snapshot every 500 ms, state machine,
//! watchdog, feature C, IPC) is in `supervisor.rs`; `launcherd --check` prints
//! what is missing on this computer and exits.

fn main() {
    let hooks = launcherd::supervisor::Hooks {
        #[cfg(windows)]
        start_input: Some(launcherd::input::daemon_hook()),
        #[cfg(windows)]
        session: Some(launcherd::session::daemon_handler()),
        ..Default::default()
    };
    std::process::exit(launcherd::supervisor::run_daemon_with(std::env::args().skip(1).collect(), hooks));
}
