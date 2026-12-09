//! Pictures for the repository's README: every home shell with a fuller set
//! of demo rows than the offline sample (names only, monograms, no logos),
//! Living Room at 2x text, and the system screens shown in the
//! README's gallery. Pictures go to shots/slint/readme/ or
//! `TENFOOT_SHOTS_DIR`; `scripts/make_readme_images.py` turns them into the
//! compressed files in docs/images/. Driven from inside the program, on the
//! software renderer: nothing is sent to the desktop.
//!
//!   cargo test -p tenfoot-ui --test readme_shots -- --ignored

mod common;

use std::path::{Path, PathBuf};

use launcher_core::protocol::Action;
use slint::ComponentHandle;
use tenfoot_ui::app::AppRc;
use tenfoot_ui::data::{Row, SampleColor, Tile, TileAction, TileColors, monogram, sample_rows};

const SHELLS: [&str; 7] = ["living-room", "one-row", "lavender", "big-clear", "reactor", "meadow", "marquee"];

/// (screen, view, picture name) over the default home with the demo rows.
const SYSTEM: [(&str, &str, &str); 5] = [
    ("settings", "list", "settings"),
    ("themes", "colours", "themes-colours"),
    ("themes", "share", "themes-share"),
    ("add-app", "", "add-app"),
    ("setup", "look", "setup-look"),
];

const FACES: [SampleColor; 3] = [SampleColor::Tile1, SampleColor::Tile2, SampleColor::Tile3];

fn app_tile(row: &str, index: usize, name: &str) -> Tile {
    let face = FACES[index % FACES.len()];
    let fg = if face == SampleColor::Tile3 { SampleColor::Tile3Text } else { SampleColor::Text };
    Tile {
        id: format!("{row}-{index}"),
        name: name.into(),
        icon: monogram(name),
        colors: TileColors::Sample { face, fg },
        action: TileAction::App,
        running: false,
    }
}

fn row(id: &str, title: &str, names: &[&str]) -> Row {
    Row {
        id: id.into(),
        title: title.into(),
        tiles: names.iter().enumerate().map(|(i, n)| app_tile(id, i, n)).collect(),
    }
}

/// Three rows of common TV apps, then the sample's "Make it yours" row.
fn demo_rows() -> Vec<Row> {
    let mut rows = vec![
        row("watch", "Watch", &["YouTube", "Jellyfin", "Stremio", "Pluto TV", "The Roku Channel"]),
        row("listen", "Listen", &["Spotify", "Radio", "Podcasts"]),
        row("play", "Play", &["Steam Big Picture", "RetroArch", "Moonlight"]),
    ];
    rows.extend(sample_rows().into_iter().filter(|r| r.id == "make-it-yours"));
    rows
}

fn out_dir() -> PathBuf {
    let dir = std::env::var_os("TENFOOT_SHOTS_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../shots/slint/readme"));
    std::fs::create_dir_all(&dir).expect("the pictures folder");
    dir
}

fn save(app: &AppRc, out: &Path, name: &str) {
    let buf = app.borrow().ui().window().take_snapshot().expect("a snapshot");
    let file = std::fs::File::create(out.join(format!("{name}.png"))).expect("the picture file");
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), buf.width(), buf.height());
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header().and_then(|mut w| w.write_image_data(buf.as_bytes())).expect("the picture is written");
}

fn home(app: &AppRc, shell: &str, text: f64, lite: bool) {
    common::show(app, shell, "", common::display(lite, text));
    app.borrow_mut().action(Action::Home);
    common::settle();
    app.borrow_mut().refresh_focus(false);
}

#[test]
#[ignore = "writes pictures; run with --ignored"]
fn readme_pictures() {
    common::init();
    let out = out_dir();
    let app = common::app();
    app.borrow_mut().set_rows_for_test(demo_rows());

    for shell in SHELLS {
        home(&app, shell, 1.0, false);
        save(&app, &out, shell);
    }
    home(&app, "living-room", 2.0, false);
    save(&app, &out, "living-room-2x");

    for (screen, view, name) in SYSTEM {
        common::show(&app, screen, view, common::display(false, 1.0));
        save(&app, &out, name);
    }
}
