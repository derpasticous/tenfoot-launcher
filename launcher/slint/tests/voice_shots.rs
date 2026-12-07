//! Pictures of voice to text: the listening overlay, a heard result, a
//! failure, and the Settings Voice view, at 1× and 2× text, in
//! `shots/slint/voice/` (gitignored).
//!
//!   cargo test -p tenfoot-ui --test voice_shots -- --ignored

mod common;

use std::path::{Path, PathBuf};

use launcher_core::protocol::{DaemonMessage, VoiceState};
use slint::ComponentHandle;
use tenfoot_ui::app::AppRc;

fn save_png(path: &Path, buf: &slint::SharedPixelBuffer<slint::Rgba8Pixel>) -> Result<(), String> {
    let file = std::fs::File::create(path).map_err(|e| e.to_string())?;
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), buf.width(), buf.height());
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    let mut w = enc.write_header().map_err(|e| e.to_string())?;
    w.write_image_data(buf.as_bytes()).map_err(|e| e.to_string())
}

fn voice(app: &AppRc, state: VoiceState) {
    app.borrow_mut().receive(DaemonMessage::Voice { state });
    common::settle();
}

#[test]
#[ignore = "writes pictures; run with --ignored"]
fn voice_pictures() {
    common::init();
    let out = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../shots/slint/voice");
    std::fs::create_dir_all(&out).expect("shots/slint/voice");
    let app = common::app();
    let shot = |name: &str| {
        let buf = app.borrow().ui().window().take_snapshot().expect("a snapshot");
        save_png(&out.join(format!("{name}.png")), &buf).expect("the picture is saved");
    };
    for (scale, text) in [("1x", 1.0), ("2x", 2.0)] {
        common::show(&app, tenfoot_ui::screens::DEFAULT_HOME, "", common::display(false, text));
        voice(&app, VoiceState::Listening { hold: false });
        shot(&format!("listening-tap-{scale}"));
        voice(&app, VoiceState::Listening { hold: true });
        shot(&format!("listening-hold-{scale}"));
        voice(&app, VoiceState::Recognizing);
        shot(&format!("working-{scale}"));
        voice(&app, VoiceState::Heard { text: "What is the weather like tomorrow?".into() });
        shot(&format!("heard-unknown-{scale}"));
        voice(&app, VoiceState::Failed { message: "Voice needs the speech model. Download it in Settings.".into() });
        shot(&format!("failed-{scale}"));
        voice(&app, VoiceState::Idle);
        common::show(&app, "settings", "voice", common::display(false, text));
        app.borrow_mut().pump();
        common::settle();
        shot(&format!("settings-voice-{scale}"));
        common::show(&app, "settings", "voice", common::display(true, text));
        voice(&app, VoiceState::Listening { hold: false });
        shot(&format!("settings-voice-listening-lite-{scale}"));
        voice(&app, VoiceState::Idle);
    }
    // A heard command over the home screen ("Opening ..." covers it, so
    // this one is taken on Settings).
    common::show(&app, "settings", "list", common::display(false, 1.0));
    voice(&app, VoiceState::Heard { text: "Open the dishwasher.".into() });
    shot("heard-no-such-app-1x");
    voice(&app, VoiceState::Idle);
    println!("pictures in {}", out.display());
}
