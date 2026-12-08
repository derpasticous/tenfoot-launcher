//! A harmless app for the real-window test (scripts/real-window.ps1): a small
//! plain window titled "Tenfoot test app" that does nothing, so the test
//! opens nothing of the owner's. It ends when its window is closed, or by
//! itself after `--exit-after <ms>` (an app that ends on its own).
//!
//!   cargo build --release -p tenfoot-ui --example test_app

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

slint::slint! {
    #[edition = "1.19"]
    // The style's own colours and sizes: a test helper, not part of the product.
    export component TestApp inherits Window {
        title: "Tenfoot test app";
        Text { text: "Tenfoot test app"; }
    }
}

fn main() -> Result<(), slint::PlatformError> {
    let mut exit_after = None;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--exit-after" {
            exit_after = args.next().and_then(|ms| ms.parse::<u64>().ok());
        }
    }
    let window = TestApp::new()?;
    let _timer = exit_after.map(|ms| {
        let timer = slint::Timer::default();
        timer.start(slint::TimerMode::SingleShot, std::time::Duration::from_millis(ms), || {
            let _ = slint::quit_event_loop();
        });
        timer
    });
    window.run()
}
