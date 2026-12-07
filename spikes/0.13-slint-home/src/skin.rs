//! Loads a SkinV1 at run time (a skin.json file or a TVL1- theme code) and
//! writes every field into the Slint `Theme` global: the 11 colour roles,
//! fonts, textScale, radii, wallpaper ref, motion and shellTokens. A skin's
//! folder doubles as a theme pack folder: `wallpapers/`, `icons/` and
//! `pack.css` next to it are used when present.

use std::path::{Path, PathBuf};

use launcher_core::skin::{HexColor, SkinV1, WallpaperRef};
use launcher_core::theme::{code, validate_skin};
use slint::{Color, ComponentHandle, Image};

use crate::icons::WeatherInk;
use crate::{AppWindow, Theme, data, style};

pub struct Loaded {
    pub skin: SkinV1,
    /// The folder of the skin file: the pack's files live here.
    pub folder: PathBuf,
    pub from_code: bool,
}

pub fn load(path: &Path) -> Result<Loaded, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let from_code = text.trim_start().starts_with("TVL1-");
    let skin: SkinV1 = if from_code {
        code::decode(text.trim()).map_err(|e| e.message())?.skin
    } else {
        serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?
    };
    validate_skin(&skin).map_err(|p| format!("This theme cannot be used: {}.", p.join("; ")))?;
    let folder = path.parent().map(Path::to_path_buf).unwrap_or_default();
    Ok(Loaded { skin, folder, from_code })
}

pub fn color(hex: &HexColor) -> Color {
    let s = hex.as_str();
    let (r, g, b) = hex.rgb();
    let a = if s.len() == 9 { u8::from_str_radix(&s[7..9], 16).unwrap_or(255) } else { 255 };
    Color::from_argb_u8(a, r, g, b)
}

fn alpha(hex: &HexColor) -> f32 {
    f32::from(color(hex).alpha()) / 255.0
}

fn rem_value(v: &str) -> Option<f32> {
    v.strip_suffix("rem").unwrap_or(v).parse().ok()
}

/// Run-time settings that are not part of the skin.
pub struct Settings {
    pub repo: PathBuf,
    pub user_text_scale: f32,
    pub lite: bool,
    /// `--css <file>`: use this sheet instead of the skin folder's pack.css.
    pub css: Option<PathBuf>,
}

fn wallpaper(skin: &SkinV1, folder: &Path, repo: &Path) -> Result<Option<Image>, String> {
    let find = |dir: PathBuf, stem: &str| {
        ["jpg", "png", "webp"].iter().map(|e| dir.join(format!("{stem}.{e}"))).find(|p| p.is_file())
    };
    let path = match skin.wallpaper.parse_ref() {
        Some(WallpaperRef::None) => return Ok(None),
        Some(WallpaperRef::Bundled(id)) => find(repo.join("themes/default/wallpapers"), id),
        Some(WallpaperRef::Pack(file)) => {
            [folder.join("wallpapers").join(file), folder.join(file)].into_iter().find(|p| p.is_file())
        }
        Some(WallpaperRef::User(file)) => {
            return Err(format!("user:{file} is not in this prototype; showing the colour"));
        }
        None => return Err(format!("\"{}\" is not a wallpaper reference", skin.wallpaper.reference)),
    };
    let path =
        path.ok_or_else(|| format!("the wallpaper {} is missing; showing the colour", skin.wallpaper.reference))?;
    Image::load_from_path(&path).map(Some).map_err(|_| format!("{} cannot be read", path.display()))
}

/// Writes the skin into the UI. Returns notes for the console (contrast,
/// missing files, a refused style sheet).
pub fn apply(app: &AppWindow, loaded: &Loaded, settings: &Settings) -> Vec<String> {
    let skin = &loaded.skin;
    let t = app.global::<Theme>();
    let mut notes: Vec<String> = skin.contrast_warnings();
    let c = &skin.colors;
    t.set_background(color(&c.background));
    t.set_surface(color(&c.surface));
    t.set_surface_strong(color(&c.surface_strong));
    t.set_text(color(&c.text));
    t.set_text_muted(color(&c.text_muted));
    t.set_accent(color(&c.accent));
    t.set_on_accent(color(&c.on_accent));
    t.set_focus(color(&c.focus));
    t.set_focus_inner(color(&c.focus_inner));
    t.set_warning(color(&c.warning));
    // The shell's scrims take the skin's scrim colour; the default (#00000080)
    // gives exactly the shell's own black scrims.
    t.set_scrim_color(color(&c.scrim).with_alpha(1.0));
    t.set_scrim_strength(alpha(&c.scrim) / (128.0 / 255.0));
    t.set_font_body(skin.fonts.body.as_str().into());
    t.set_font_display(skin.fonts.display.as_str().into());
    t.set_text_scale(skin.text_scale as f32 * settings.user_text_scale);
    t.set_radius_tile(skin.radii.tile as f32);
    t.set_radius_card(skin.radii.card as f32);
    t.set_radius_dock(skin.radii.dock as f32);
    t.set_focus_ms(i64::from(skin.motion.focus_ms));
    t.set_screen_ms(i64::from(skin.motion.screen_ms));
    t.set_focus_scale(skin.motion.focus_scale as f32);
    t.set_shadows(skin.motion.shadows);
    t.set_lite(settings.lite);

    match wallpaper(skin, &loaded.folder, &settings.repo) {
        Ok(Some(img)) => {
            t.set_wallpaper(img);
            t.set_has_wallpaper(true);
        }
        Ok(None) => t.set_has_wallpaper(false),
        Err(e) => {
            notes.push(e);
            t.set_has_wallpaper(false);
        }
    }

    // Shell tokens: the shell's defaults, then the skin's overrides.
    let defaults: [(&str, f32); 8] = [
        ("dockTop", 28.0),
        ("dockInset", 3.6),
        ("rowGap", 2.4),
        ("tileGap", 1.6),
        ("tileHeight", 11.0),
        ("iconSize", 5.6),
        ("weatherWidth", 30.0),
        ("tileWidth", 0.0),
    ];
    let mut hairline = Color::from_argb_u8(0x2e, 0xff, 0xff, 0xff);
    let mut sun = "#ffd98a".to_string();
    let mut rain = "#a8d8ff".to_string();
    for (name, default) in defaults {
        let v = skin.shell_tokens.get(name).and_then(|v| rem_value(v)).unwrap_or(default);
        match name {
            "dockTop" => t.set_tok_dock_top(v),
            "dockInset" => t.set_tok_dock_inset(v),
            "rowGap" => t.set_tok_row_gap(v),
            "tileGap" => t.set_tok_tile_gap(v),
            "tileHeight" => t.set_tok_tile_height(v),
            "iconSize" => t.set_tok_icon_size(v),
            "weatherWidth" => t.set_tok_weather_width(v),
            _ => t.set_tok_tile_width(v),
        }
    }
    if let Some(h) = skin.shell_tokens.get("hairline").and_then(|v| HexColor::parse(v)) {
        hairline = color(&h);
    }
    if let Some(s) = skin.shell_tokens.get("sun").and_then(|v| HexColor::parse(v)) {
        sun = s.as_str()[..7].to_string();
    }
    if let Some(r) = skin.shell_tokens.get("rain").and_then(|v| HexColor::parse(v)) {
        rain = r.as_str()[..7].to_string();
    }
    t.set_hairline(hairline);

    // Weather icons are drawn in the skin's text colour and the sun/rain tokens.
    let text = c.text.as_str()[..7].to_string();
    let f = data::forecast(&WeatherInk { text: &text, sun: &sun, rain: &rain });
    app.set_now_icon(f.now_icon);
    app.set_temperature(f.temperature);
    app.set_summary(f.summary);
    app.set_days(f.days);
    app.set_credit(f.credit);
    app.set_weather_now(f.now_line);
    app.set_weather_day(f.day_line);

    // Pack icons replace a tile's icon by tile id.
    app.set_rows(data::living_room_rows(Some(&loaded.folder)));
    app.set_line(data::big_clear_line(Some(&loaded.folder)));

    notes.extend(apply_style(app, &loaded.folder, settings));
    notes
}

/// Reads `pack.css` (or `--css`) and applies it; a refused sheet clears every part.
pub fn apply_style(app: &AppWindow, folder: &Path, settings: &Settings) -> Vec<String> {
    let t = app.global::<Theme>();
    let path = settings.css.clone().unwrap_or_else(|| folder.join("pack.css"));
    let (sheet, mut notes) = match std::fs::read_to_string(&path) {
        Err(_) => (style::Sheet::default(), Vec::new()),
        Ok(css) => {
            let base = path.parent().unwrap_or(folder);
            match style::parse(&css, base) {
                Ok(sheet) => {
                    let n = vec![format!("style sheet {} applied", path.display())];
                    (sheet, n)
                }
                Err(problems) => {
                    let mut n = vec![format!("The style sheet {} is not allowed:", path.display())];
                    n.extend(problems.into_iter().map(|p| format!("  - {p}")));
                    (style::Sheet::default(), n)
                }
            }
        }
    };
    notes.extend(sheet.warnings.iter().cloned());
    t.set_css_tile(sheet.part("tile"));
    t.set_css_tile_focus(sheet.part("tile:focus"));
    t.set_css_dock(sheet.part("dock"));
    t.set_css_dock_title(sheet.part("dock-title"));
    t.set_css_header(sheet.part("header"));
    t.set_css_clock(sheet.part("clock"));
    t.set_css_weather(sheet.part("weather-card"));
    t.set_css_chip(sheet.part("chip"));
    notes
}
