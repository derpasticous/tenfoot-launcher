//! Screenshots of every screen in the registry: each view × {full, Lite} ×
//! {1×, 1.5× text} at 1920×1080, saved as PNG in `shots/slint/` (gitignored).
//! Compare with the React pictures in `shots-react-ref/`.
//!
//!   cargo test -p tenfoot-ui --test shots -- --ignored
//!
//! Ignored by default: it writes about 70 pictures (`cargo test` stays quick).

mod common;

use std::path::{Path, PathBuf};

use slint::ComponentHandle;

fn save_png(path: &Path, buf: &slint::SharedPixelBuffer<slint::Rgba8Pixel>) -> Result<(), String> {
    let file = std::fs::File::create(path).map_err(|e| e.to_string())?;
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), buf.width(), buf.height());
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    let mut w = enc.write_header().map_err(|e| e.to_string())?;
    w.write_image_data(buf.as_bytes()).map_err(|e| e.to_string())
}

#[test]
#[ignore = "writes pictures; run with --ignored"]
fn every_screen() {
    common::init();
    let out = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../shots/slint");
    std::fs::create_dir_all(&out).expect("shots/slint");
    let app = common::app();
    let only = std::env::var("TENFOOT_SHOTS_ONLY").ok();
    let mut written = 0;
    for (screen, view) in common::views() {
        let name = common::label(screen, view);
        if only.as_ref().is_some_and(|o| !name.contains(o.as_str())) {
            continue;
        }
        for (mode, lite) in common::MODES {
            for (scale, text) in common::SCALES {
                common::show(&app, screen, view, common::display(lite, text));
                let buf = app.borrow().ui().window().take_snapshot().expect("a snapshot");
                let path = out.join(format!("{name}-{mode}-{scale}.png"));
                save_png(&path, &buf).expect("the picture is saved");
                written += 1;
            }
        }
    }
    println!("{written} pictures in {}", out.display());
    assert!(written > 0);
}

/// Every view at the smallest and the largest text size (0.75× and 2×), in
/// `shots/slint/text-extremes/` (`TENFOOT_SHOTS_ONLY` filters as above).
#[test]
#[ignore = "writes pictures; run with --ignored"]
fn text_extremes() {
    common::init();
    let out = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../shots/slint/text-extremes");
    std::fs::create_dir_all(&out).expect("shots/slint/text-extremes");
    let app = common::app();
    let only = std::env::var("TENFOOT_SHOTS_ONLY").ok();
    let mut written = 0;
    for (screen, view) in common::views() {
        let name = common::label(screen, view);
        if only.as_ref().is_some_and(|o| !name.contains(o.as_str())) {
            continue;
        }
        for (scale, text) in [("0.75x", 0.75), ("2x", 2.0)] {
            common::show(&app, screen, view, common::display(false, text));
            let buf = app.borrow().ui().window().take_snapshot().expect("a snapshot");
            save_png(&out.join(format!("{name}-{scale}.png")), &buf).expect("the picture is saved");
            written += 1;
        }
    }
    println!("{written} pictures in {}", out.display());
    assert!(written > 0);
}
