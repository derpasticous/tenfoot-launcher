//! The sample rows and weather of launcher/ui/src/core/data/sample.ts, hard-coded.

use std::path::Path;
use std::rc::Rc;

use chrono::{Duration, Local};
use slint::{Color, Image, ModelRc, SharedString, VecModel};

use crate::icons::{self, Weather, WeatherInk};
use crate::{DayData, RowData, TileData};

pub struct SampleTile {
    pub id: &'static str,
    pub name: &'static str,
    /// Monogram letters, or "" for a symbol.
    pub letters: &'static str,
    pub symbol: Option<fn() -> String>,
    /// The tile colour (sample-tile-* tokens), drawn over the skin's surfaceStrong.
    pub face: u32,
    pub fg: u32,
}

pub struct SampleRow {
    pub title: &'static str,
    pub tiles: Vec<SampleTile>,
}

const TEXT: u32 = 0xffffffff;
const ACTION: u32 = 0x29ffffff; // #ffffff29 as AARRGGBB

fn app(id: &'static str, name: &'static str, letters: &'static str, face: u32, fg: u32) -> SampleTile {
    SampleTile { id, name, letters, symbol: None, face, fg }
}

fn action(id: &'static str, name: &'static str, symbol: fn() -> String) -> SampleTile {
    SampleTile { id, name, letters: "", symbol: Some(symbol), face: ACTION, fg: TEXT }
}

pub fn sample_rows() -> Vec<SampleRow> {
    vec![
        SampleRow {
            title: "Watch",
            tiles: vec![
                app("stremio", "Stremio", "St", 0xff1d1838, TEXT),
                app("roku", "The Roku Channel", "R", 0xff6a2bb5, TEXT),
                app("youtube", "YouTube", "Yt", 0xffffffff, 0xff111111),
                action("settings", "Settings", icons::gear),
            ],
        },
        SampleRow {
            title: "Make it yours",
            tiles: vec![
                action("add-app", "Add an app", icons::add),
                action("add-row", "Add a row", icons::add),
                action("wallpaper", "Wallpaper", icons::picture),
                action("themes", "Themes", icons::themes),
            ],
        },
    ]
}

/// A theme pack's icon for this tile (`icons/<tile id>.svg|png` in the pack),
/// with `currentColor` drawn in the tile's text colour.
fn pack_icon(pack: Option<&Path>, id: &str, fg: Color) -> Option<Image> {
    let dir = pack?.join("icons");
    let svg = dir.join(format!("{id}.svg"));
    if let Ok(text) = std::fs::read_to_string(&svg) {
        let hex = format!("#{:02x}{:02x}{:02x}", fg.red(), fg.green(), fg.blue());
        return Image::load_from_svg_data(text.replace("currentColor", &hex).as_bytes()).ok();
    }
    let png = dir.join(format!("{id}.png"));
    png.is_file().then(|| Image::load_from_path(&png).ok()).flatten()
}

fn tile(t: &SampleTile, pack: Option<&Path>, group_start: bool) -> TileData {
    let fg = Color::from_argb_encoded(t.fg);
    let (kind, icon) = match (pack_icon(pack, t.id, fg), t.symbol) {
        (Some(img), _) => (2, img),
        (None, Some(sym)) => (1, icons::image(&sym())),
        (None, None) => (0, Image::default()),
    };
    TileData {
        id: t.id.into(),
        name: t.name.into(),
        kind,
        letters: t.letters.into(),
        icon,
        face: Color::from_argb_encoded(t.face),
        fg,
        group_start,
    }
}

/// Living Room rows: the header has its own Settings button, so the Settings tile is left out.
pub fn living_room_rows(pack: Option<&Path>) -> ModelRc<RowData> {
    let rows: Vec<RowData> = sample_rows()
        .iter()
        .map(|r| {
            let tiles: Vec<TileData> =
                r.tiles.iter().filter(|t| t.id != "settings").map(|t| tile(t, pack, false)).collect();
            RowData { title: r.title.into(), tiles: ModelRc::from(Rc::new(VecModel::from(tiles))) }
        })
        .collect();
    ModelRc::from(Rc::new(VecModel::from(rows)))
}

/// Big & Clear: every tile on one line, each row a group.
pub fn big_clear_line(pack: Option<&Path>) -> ModelRc<TileData> {
    let line: Vec<TileData> = sample_rows()
        .iter()
        .flat_map(|r| r.tiles.iter().enumerate().map(|(i, t)| tile(t, pack, i == 0)).collect::<Vec<_>>())
        .collect();
    ModelRc::from(Rc::new(VecModel::from(line)))
}

pub struct Forecast {
    pub now_icon: Image,
    pub temperature: SharedString,
    pub summary: SharedString,
    pub days: ModelRc<DayData>,
    pub credit: SharedString,
    pub now_line: SharedString,
    pub day_line: SharedString,
}

/// sampleWeather: 34 °F partly cloudy; five days.
pub fn forecast(ink: &WeatherInk) -> Forecast {
    let days = [
        (Weather::PartlyCloudy, 38, 27),
        (Weather::Clear, 41, 30),
        (Weather::Rain, 36, 29),
        (Weather::Snow, 33, 24),
        (Weather::Clear, 39, 28),
    ];
    let today = Local::now().date_naive();
    let model: Vec<DayData> = days
        .iter()
        .enumerate()
        .map(|(i, (kind, high, low))| {
            let date = today + Duration::days(i as i64);
            let name = if i == 0 { "Today".to_string() } else { date.format("%a").to_string() };
            DayData {
                name: name.into(),
                icon: icons::image(&icons::weather(*kind, ink)),
                high: format!("{high}°").into(),
                low: format!("{low}°").into(),
            }
        })
        .collect();
    Forecast {
        now_icon: icons::image(&icons::weather(Weather::PartlyCloudy, ink)),
        temperature: "34°F".into(),
        summary: "Partly cloudy. High 38°, low 27°".into(),
        days: ModelRc::from(Rc::new(VecModel::from(model))),
        credit: "Weather data by Open-Meteo.com".into(),
        now_line: "34° Partly cloudy".into(),
        day_line: "High 38°, low 27°".into(),
    }
}

/// "7:24", "PM", "Sunday, December 6".
pub fn clock() -> (String, String, String) {
    let now = Local::now();
    (now.format("%-I:%M").to_string(), now.format("%p").to_string(), now.format("%A, %B %-d").to_string())
}
