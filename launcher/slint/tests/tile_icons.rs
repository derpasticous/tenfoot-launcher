//! Tile pictures at one optical size (design audit, 12 December 2026): a
//! logo saved with wide empty borders shows as large as one that fills its
//! picture, and a glyph on nothing sits on a plate.
//!
//!   cargo test -p tenfoot-ui --test tile_icons

mod common;

use std::path::{Path, PathBuf};

use slint::{ComponentHandle, Model};
use tenfoot_ui::data::{self, Row, Tile, TileAction, TileColors, TileIcon};
use tenfoot_ui::{HomeData, TileData};

/// A 512 square PNG, transparent but for an opaque `side` square at (at, at).
fn logo(dir: &Path, name: &str, at: u32, side: u32, filled: bool) -> PathBuf {
    let mut pixels = Vec::with_capacity(512 * 512 * 4);
    for y in 0..512 {
        for x in 0..512 {
            let inside = (at..at + side).contains(&x) && (at..at + side).contains(&y);
            pixels.extend_from_slice(if inside || filled { &[230, 30, 30, 255] } else { &[0, 0, 0, 0] });
        }
    }
    let path = dir.join(format!("{name}.png"));
    let mut encoder = png::Encoder::new(std::fs::File::create(&path).unwrap(), 512, 512);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.write_header().unwrap().write_image_data(&pixels).unwrap();
    path
}

fn tile(id: &str, picture: PathBuf) -> Tile {
    Tile {
        id: id.into(),
        name: id.into(),
        icon: TileIcon::Picture(picture),
        colors: TileColors::Plain,
        action: TileAction::App,
        running: false,
    }
}

fn shown(app: &tenfoot_ui::app::AppRc) -> Vec<TileData> {
    let rows = app.borrow().ui().global::<HomeData>().get_rows();
    rows.row_data(0).unwrap().tiles.iter().collect()
}

#[test]
fn logos_with_different_borders_show_at_one_size() {
    common::init();
    let dir = std::env::temp_dir().join(format!("tenfoot-tile-icons-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let app = common::app();
    // The same logo: 128 px in a wide empty border, and 480 px nearly filling.
    let small = logo(&dir, "small", 192, 128, false);
    let large = logo(&dir, "large", 16, 480, false);
    let own = logo(&dir, "own", 0, 0, true);
    let row = Row {
        id: "watch".into(),
        title: "Watch".into(),
        tiles: vec![tile("small", small), tile("large", large), tile("own", own)],
        most_used: false,
    };
    data::show_rows(app.borrow().ui(), &[row]);
    let tiles = shown(&app);
    // The share of the icon box the logo fills: its side over the square shown.
    let share = |t: &TileData, logo_side: i32| f64::from(logo_side) / f64::from(t.clip_side);
    assert_eq!(tiles[0].kind, 2);
    assert!(tiles[0].bare && tiles[1].bare, "glyphs on nothing get a plate");
    assert_eq!(share(&tiles[0], 128), share(&tiles[1], 480), "both logos fill the box alike");
    assert_eq!((tiles[0].clip_x, tiles[0].clip_y), (192, 192));
    // A picture with its own background stays whole, with no plate.
    assert!(!tiles[2].bare);
    assert_eq!((tiles[2].clip_x, tiles[2].clip_y, tiles[2].clip_side), (0, 0, 0), "drawn whole");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A glyph close to its tile's colour gets a plate it stands out on (README
/// pictures, 12 December 2026: Spotify's green on its green tile).
#[test]
fn a_glyph_like_its_tile_gets_a_plate_it_stands_out_on() {
    use slint::Color;
    let rgb = Color::from_rgb_u8;
    let plates = [
        Color::from_argb_u8(0x26, 255, 255, 255),
        Color::from_argb_u8(0xe6, 255, 255, 255),
        Color::from_argb_u8(0xb3, 0, 0, 0),
    ];
    // Plain states: nothing fades and nothing lifts.
    let plain = data::TileStates {
        backdrop: rgb(0, 0, 0),
        rest_opacity: 1.0,
        lift: Color::from_argb_u8(0, 0, 0, 0),
        brighten: Color::from_argb_u8(0, 0, 0, 0),
    };
    let spotify_green = rgb(30, 215, 96);
    let tile_green = rgb(29, 185, 84);
    let on = |plate: Color, face: Color, ink: Color| {
        let a = f32::from(plate.alpha()) / 255.0;
        let ch = |t: u8, b: u8| (f32::from(t) * a + f32::from(b) * (1.0 - a)).round() as u8;
        let behind = rgb(ch(plate.red(), face.red()), ch(plate.green(), face.green()), ch(plate.blue(), face.blue()));
        tenfoot_ui::style::contrast(ink, behind)
    };
    // Green on green: a plate the glyph reaches 3:1 on.
    let plate = data::icon_plate(tile_green, [spotify_green; 2], plates, &plain);
    assert!(on(plate, tile_green, spotify_green) >= data::GLYPH_CONTRAST, "{plate:?}");
    // White on red already stands out: the faint plate stays.
    assert_eq!(data::icon_plate(rgb(200, 20, 30), [rgb(255, 255, 255); 2], plates, &plain), plates[0]);
    // Red on red: a plate too.
    let red = rgb(229, 9, 20);
    let plate = data::icon_plate(rgb(178, 7, 16), [red; 2], plates, &plain);
    assert!(on(plate, rgb(178, 7, 16), red) >= data::GLYPH_CONTRAST, "{plate:?}");

    // Second review of 12 December, #7: a black and white logo on a black
    // tile. Its mean grey stands out on the faint plate; its black half does not.
    let black_and_white = [rgb(0, 0, 0), rgb(255, 255, 255)];
    assert_ne!(data::icon_plate(rgb(0, 0, 0), black_and_white, plates, &plain), plates[0]);

    // ... and the resting tile counts: faded far over the row, white on red
    // no longer stands out on the faint plate.
    let faded = data::TileStates { rest_opacity: 0.3, ..plain };
    assert_ne!(data::icon_plate(rgb(200, 20, 30), [rgb(255, 255, 255); 2], plates, &faded), plates[0]);
}

/// Settings, Tiles draws a glyph on nothing on the plate the home screen
/// gives it (owner, 13 December: Spotify's green logo, its stripes cut out,
/// vanished into its own green tile there).
#[test]
fn the_tiles_page_puts_a_glyph_on_its_plate() {
    use slint::Color;
    common::init();
    let dir = std::env::temp_dir().join(format!("tenfoot-tile-plate-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    // A green ring on nothing (its middle cut out), on a tile of that green.
    let (r, g, b) = (30u8, 215u8, 96u8);
    let mut pixels = Vec::with_capacity(512 * 512 * 4);
    for y in 0..512u32 {
        for x in 0..512u32 {
            let ring = (56..456).contains(&x)
                && (56..456).contains(&y)
                && !((156..356).contains(&x) && (156..356).contains(&y));
            pixels.extend_from_slice(&if ring { [r, g, b, 255] } else { [0, 0, 0, 0] });
        }
    }
    let path = dir.join("ring.png");
    let mut encoder = png::Encoder::new(std::fs::File::create(&path).unwrap(), 512, 512);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.write_header().unwrap().write_image_data(&pixels).unwrap();
    let mut ring = tile("ring", path);
    ring.colors = TileColors::Own { face: Color::from_rgb_u8(r, g, b) };
    let app = common::app();
    let row = Row { id: "listen".into(), title: "Listen".into(), tiles: vec![ring], most_used: false };
    app.borrow_mut().set_rows_for_test(vec![row]);
    common::settle();
    let shown = shown(&app);
    assert!(shown[0].bare, "a glyph on nothing");
    let (plate, face) = (shown[0].plate, shown[0].face);
    // The plate over the tile's face, as the screen shows it.
    let a = f32::from(plate.alpha()) / 255.0;
    let ch = |t: u8, f: u8| (f32::from(t) * a + f32::from(f) * (1.0 - a)).round() as i32;
    let behind = [ch(plate.red(), face.red()), ch(plate.green(), face.green()), ch(plate.blue(), face.blue())];
    app.borrow_mut().show_view("icons", "");
    common::settle();
    let ui = app.borrow().ui().clone_strong();
    let shot = ui.window().take_snapshot().expect("a snapshot");
    let on_plate = shot
        .as_slice()
        .iter()
        .copied()
        .filter(|p| {
            (i32::from(p.r) - behind[0]).abs() <= 3
                && (i32::from(p.g) - behind[1]).abs() <= 3
                && (i32::from(p.b) - behind[2]).abs() <= 3
        })
        .count();
    assert!(on_plate > 200, "the plate shows behind the glyph on Settings, Tiles ({on_plate} pixels of {behind:?})");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A `size` square PNG: a dark background with a red square in the middle.
fn badge(dir: &Path, name: &str, size: u32) -> PathBuf {
    let mut pixels = Vec::with_capacity((size * size * 4) as usize);
    let middle = size / 4..size - size / 4;
    for y in 0..size {
        for x in 0..size {
            let inside = middle.contains(&x) && middle.contains(&y);
            pixels.extend_from_slice(if inside { &[229, 9, 20, 255] } else { &[12, 12, 12, 255] });
        }
    }
    let path = dir.join(format!("{name}.png"));
    let mut encoder = png::Encoder::new(std::fs::File::create(&path).unwrap(), size, size);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.write_header().unwrap().write_image_data(&pixels).unwrap();
    path
}

/// A small picture is drawn at its own size, never stretched (BACKLOG, 13
/// December 2026: Netflix offers only a 64 px icon), in the middle of its
/// place, and the room around it takes the picture's own background.
#[test]
fn a_small_icon_is_drawn_at_its_own_size_on_its_background() {
    use i_slint_backend_testing::ElementHandle;
    use slint::Color;
    common::init();
    let dir = std::env::temp_dir().join(format!("tenfoot-tile-small-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let small = badge(&dir, "small", 64);
    let big = badge(&dir, "big", 512);
    let app = common::app();
    let row = Row {
        id: "watch".into(),
        title: "Watch".into(),
        tiles: vec![tile("small", small), tile("big", big)],
        most_used: false,
    };
    app.borrow_mut().set_rows_for_test(vec![row]);
    common::settle();
    let tiles = shown(&app);
    assert_eq!(tiles[0].fill, Color::from_rgb_u8(12, 12, 12), "its own background carries on around it");
    let ui = app.borrow().ui().clone_strong();
    let scale = ui.window().scale_factor();
    let mut pictures: Vec<_> = ElementHandle::find_by_element_id(&ui, "AppPicture::picture")
        .filter(|e| e.size().width > 0.0)
        .map(|e| (e.absolute_position().x, e.size().width))
        .collect();
    pictures.sort_by(|a, b| a.0.total_cmp(&b.0));
    assert!(pictures.len() >= 2, "both pictures are drawn: {pictures:?}");
    let (small_side, big_side) = (pictures[0].1, pictures[1].1);
    assert!(
        small_side <= 64.0 / scale + 0.5,
        "64 pixels are drawn at most 64 screen pixels wide ({small_side} at scale {scale})"
    );
    assert!(big_side > small_side, "a big picture still fills its place ({big_side} against {small_side})");
    let _ = std::fs::remove_dir_all(&dir);
}
