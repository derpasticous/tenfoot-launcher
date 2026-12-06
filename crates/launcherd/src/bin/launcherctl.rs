//! `launcherctl`: scriptable administration over SSH (plan §4.9).

fn main() {
    std::process::exit(launcherd::cli::main(std::env::args().skip(1).collect()));
}
