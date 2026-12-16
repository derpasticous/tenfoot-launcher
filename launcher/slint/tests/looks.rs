//! Settings and the other system screens in each home screen's own look
//! (skin.rs `system_look`, ui/core/look). Blue Bar's is tests/glass.rs.
//!
//!   cargo test -p tenfoot-ui --test looks
//!
//! `looks_pictures` (ignored) draws them with DEMO data, to shots/slint/looks/
//! or `TENFOOT_SHOTS_DIR`; `ONLY` picks the pictures whose name contains it.
//!
//!   cargo test -p tenfoot-ui --test looks -- --ignored

mod common;
mod random;

use std::path::{Path, PathBuf};

use slint::ComponentHandle;
use tenfoot_ui::HomeData;
use tenfoot_ui::app::{AppRc, Options};

const ROWS: &[(&str, &[&str])] =
    &[("Movies", &["YouTube", "Jellyfin", "Netflix"]), ("Music", &["Spotify"]), ("Games", &["Steam", "Moonlight"])];

/// Every home screen with this kind of look.
fn homes() -> Vec<&'static str> {
    tenfoot_ui::screens::REGISTRY
        .iter()
        .filter(|d| d.home && d.id != "blue-bar" && d.id != "pack")
        .map(|d| d.id)
        .collect()
}

fn save(app: &AppRc, out: &Path, name: &str) {
    {
        let a = app.borrow();
        let home = a.ui().global::<HomeData>();
        home.set_time("10:09".into());
        home.set_period("PM".into());
    }
    common::settle();
    let buf = app.borrow().ui().window().take_snapshot().expect("a snapshot");
    let file = std::fs::File::create(out.join(format!("{name}.png"))).expect("the picture file");
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), buf.width(), buf.height());
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header().and_then(|mut w| w.write_image_data(buf.as_bytes())).expect("the picture is saved");
}

/// (picture, screen, view, the item to focus or "", text size)
const PICTURES: &[(&str, &str, &str, &str, f64)] = &[
    ("settings", "settings", "list", "", 1.0),
    ("general", "settings", "general", "general-lite", 1.0),
    ("general-top", "settings", "general", "", 1.0),
    ("general-2x", "settings", "general", "general-lite", 2.0),
    ("code", "settings", "code", "", 1.0),
    ("network", "network", "", "", 1.0),
    ("buttons", "buttons", "", "", 1.0),
    ("tiles", "icons", "", "", 1.0),
    ("themes", "themes", "", "", 1.0),
    ("add-app", "add-app", "", "", 1.0),
    ("updates", "settings", "updates", "", 1.0),
    ("widgets", "settings", "widgets", "", 1.0),
    ("voice", "settings", "voice", "", 1.0),
    ("setup", "setup", "welcome", "", 1.0),
];

#[test]
#[ignore = "writes pictures; run with --ignored"]
fn looks_pictures() {
    common::init();
    let out = std::env::var_os("TENFOOT_SHOTS_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../../shots/slint/looks"));
    std::fs::create_dir_all(&out).expect("the folder");
    let only = std::env::var("ONLY").unwrap_or_default();
    let rig = random::Rig::named(ROWS, Options::default());
    let app = &rig.app;
    for home in homes() {
        common::set_under(home);
        if format!("{home}-home").contains(&only) {
            common::show(app, home, "", common::display(false, 1.0));
            save(app, &out, &format!("{home}-home"));
        }
        for (name, screen, view, id, text) in PICTURES {
            let name = format!("{home}-{name}");
            if !name.contains(&only) {
                continue;
            }
            common::show(app, screen, view, common::display(false, *text));
            if !id.is_empty() {
                assert!(common::focus(app, id), "{name}: {id} is there");
            }
            save(app, &out, &name);
        }
    }
}
