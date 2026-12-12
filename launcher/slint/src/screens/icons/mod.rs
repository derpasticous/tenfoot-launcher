//! Icons (launcher/ui/src/settings/icons/): feature A in settings, "Change
//! icon" for a tile and the tile's colour. Nothing here reads a disk or the
//! network: it asks the daemon (`icons {request}`) and shows its replies
//! (`icons {reply}`), CLAUDE.md rule 1. In offline mode (`--sample`, tests,
//! screenshots) a mock answers like the daemon, as React's link.ts did.
//!
//! Views: "" (every app tile), "menu", "bundled", "browse", "crop", "colour",
//! "remove". The views after "" open on the first app tile (tests and
//! screenshots). "tile=<app id>/<row id>" opens one tile's menu straight
//! away: the Menu button on a home screen (Saturday items 5 and 7: rename the
//! tile or its row, remove it from home); Back then goes back home.
//!
//! Rows your way (Projectivy): the menu also moves the tile along its row or
//! to another row ("move", where "A new row" starts one with the tile), and
//! moves or removes the tile's row ("remove-row", asked once; its tiles are
//! kept). "add-row" (the home screen's Add a row tile) asks for a row's name
//! over all tiles. The daemon writes rows.json (`addRow`, `removeRow`,
//! `moveRow`, `moveApp`).

mod mock;
#[cfg(test)]
mod shots;

use std::rc::Rc;

use launcher_core::apps::{IconSource, RowOrder, TileBackground};
use launcher_core::icons::requests::{BrowseWant, IconPick};
use launcher_core::icons::{Crop, FitMode};
use launcher_core::protocol::{ConfigFile, DaemonMessage, IconsReply, IconsRequest, UiMessage};
use launcher_core::skin::HexColor;
use slint::{Color, ComponentHandle, Image, ModelRc, Rgba8Pixel, SharedPixelBuffer, VecModel};

use super::{Ctx, Screen, TextMode, TextRequest};
use crate::core::browser::{Chosen, FileBrowser, First};
use crate::data::TileAction;
use crate::{IconsState, PictureData, PictureRow, SwatchData, SwatchRow, TileData, TileRow, Tokens};

pub const VIEWS: &[&str] = &["", "menu", "bundled", "browse", "crop", "colour", "remove", "move", "remove-row", "row"];

/// `tile=<app id>/<row id>`: one tile's menu, from a home screen.
pub const TILE_VIEW: &str = "tile=";
const RENAME_TILE: &str = "icons-rename";
const RENAME_ROW: &str = "icons-rename-row";
/// The home screen's Add a row tile: a name for a new, empty row.
pub const ADD_ROW_VIEW: &str = "add-row";
const NEW_ROW: &str = "icons-to-new-row";
const MOVE: &str = "icons-move";
/// Settings > Tiles: the Recently used row's switch, a row of the list, Add a row.
const RECENT: &str = "icons-recent";
const ROWS_ITEM: &str = "icons-rows-";
const ADD_ROW: &str = "icons-add-row";

/// A view of this screen opened from a home screen (the tile menu, Add a
/// row): Back from it goes home, not to Settings.
pub fn opened_from_home(view: &str) -> bool {
    view.starts_with(TILE_VIEW) || view == ADD_ROW_VIEW
}

/// Back goes up one view while a view below the tiles is open.
const SUB_VIEW: &str = "icons";
const ZOOM_STEP: f64 = 1.25;
const MAX_ZOOM: f64 = 4.0;
const MOVE_STEP: f64 = 0.1;
/// The smallest label contrast on a tile (CLAUDE.md rule 8).
const LABEL_CONTRAST: f64 = 4.5;
/// Text on its background (CLAUDE.md rule 8): "Easy to read" from here.
const TEXT_CONTRAST: f64 = 7.0;

/// The bundled set (resources/icons), built in so the picker needs no disk.
/// Names and labels mirror launcher_core::icons::bundled::ICONS.
const BUNDLED: &[(&str, &str, &str)] = &[
    ("tv", "TV", include_str!("../../../../../resources/icons/tv.svg")),
    ("film", "Films", include_str!("../../../../../resources/icons/film.svg")),
    ("music", "Music", include_str!("../../../../../resources/icons/music.svg")),
    ("radio", "Radio", include_str!("../../../../../resources/icons/radio.svg")),
    ("game", "Games", include_str!("../../../../../resources/icons/game.svg")),
    ("web", "Web", include_str!("../../../../../resources/icons/web.svg")),
    ("news", "News", include_str!("../../../../../resources/icons/news.svg")),
    ("photos", "Photos", include_str!("../../../../../resources/icons/photos.svg")),
    ("weather", "Weather", include_str!("../../../../../resources/icons/weather.svg")),
    ("book", "Reading", include_str!("../../../../../resources/icons/book.svg")),
    ("chat", "Calls", include_str!("../../../../../resources/icons/chat.svg")),
    ("sport", "Sport", include_str!("../../../../../resources/icons/sport.svg")),
    ("folder", "Files", include_str!("../../../../../resources/icons/folder.svg")),
    ("settings", "Settings", include_str!("../../../../../resources/icons/settings.svg")),
];

pub fn make() -> Box<dyn Screen> {
    Box::new(Icons::default())
}

#[derive(Clone, Debug, PartialEq)]
enum View {
    Tiles,
    Menu,
    Bundled,
    Browse(BrowseWant),
    Crop(IconPick, BrowseWant),
    Colour,
    Remove,
    /// Move the tile to another row (or a new one).
    Move,
    /// Remove the tile's row: asked once.
    RemoveRow,
    /// One row chosen in Settings > Tiles' list of rows (also an empty one).
    Row,
}

impl View {
    fn name(&self) -> &'static str {
        match self {
            View::Tiles => "tiles",
            View::Menu => "menu",
            View::Bundled => "bundled",
            View::Browse(_) => "browse",
            View::Crop(..) => "crop",
            View::Colour => "colour",
            View::Remove => "remove",
            View::Move => "move",
            View::RemoveRow => "remove-row",
            View::Row => "row",
        }
    }

    /// Where Back and the view's own Back button go.
    fn parent(&self) -> Option<View> {
        match self {
            View::Tiles => None,
            View::Menu | View::Row => Some(View::Tiles),
            View::Remove => Some(View::Menu),
            View::Crop(_, want) => Some(View::Browse(*want)),
            _ => Some(View::Menu),
        }
    }
}

/// One colour choice and its contrast check.
#[derive(Clone, Debug)]
struct Swatch {
    token: String,
    background: HexColor,
    foreground: HexColor,
    ratio: f64,
}

impl Swatch {
    fn readable(&self) -> bool {
        self.ratio >= LABEL_CONTRAST
    }

    /// In words: "Easy to read" only at the text floor (7:1), "Readable" at
    /// the label floor (4.5:1), otherwise "Hard to read" (CLAUDE.md rule 8).
    fn verdict(&self) -> &'static str {
        verdict(self.ratio)
    }
}

fn verdict(ratio: f64) -> &'static str {
    if ratio >= TEXT_CONTRAST {
        "Easy to read"
    } else if ratio >= LABEL_CONTRAST {
        "Readable"
    } else {
        "Hard to read"
    }
}

struct Described {
    background: TileBackground,
    auto_background: HexColor,
}

struct Icons {
    view: View,
    tile_id: Option<String>,
    /// The row the tile was chosen in (Rename the row).
    row_id: Option<String>,
    /// Opened from a home screen's Menu button: Back from the menu goes home.
    from_home: bool,
    /// The rows listed in the Move view (every row but the tile's own).
    other_rows: Vec<String>,
    /// The Recently used row just switched (shown until the rows reload).
    chosen_recent: Option<bool>,
    /// Row and tile changes sent and not yet answered, oldest first: each
    /// is said when its `configChanged` arrives, or the daemon's refusal is
    /// shown (code-quality review #1: nothing is said before the answer).
    pending: std::collections::VecDeque<Pending>,
    described: Option<Described>,
    /// Choosing a picture or program file (the shared file browser).
    browser: FileBrowser,
    crop: Crop,
    /// The colour the focus is on (the check line describes it).
    looking: Option<String>,
    mock: mock::Mock,
    bundled_images: Vec<Image>,
}

/// A row or tile change waiting for the daemon's answer.
struct Pending {
    /// What the status line says once it is done.
    said: String,
    /// The file whose `configChanged` says it is saved (`apps` for a tile's
    /// name, `rows` for everything else).
    answer: ConfigFile,
    /// Order by use: the row and the order chosen, shown once it is saved.
    order: Option<(String, bool)>,
    /// The Recently used switch as sent: put back if the daemon refuses.
    recent: Option<bool>,
}

impl Pending {
    /// A change to rows.json, said once saved.
    fn rows(said: impl Into<String>) -> Pending {
        Pending { said: said.into(), answer: ConfigFile::Rows, order: None, recent: None }
    }
}

impl Default for Icons {
    fn default() -> Icons {
        Icons {
            view: View::Tiles,
            tile_id: None,
            row_id: None,
            from_home: false,
            other_rows: Vec::new(),
            pending: Default::default(),
            chosen_recent: None,
            described: None,
            browser: FileBrowser::default(),
            crop: Crop::default(),
            looking: None,
            mock: mock::Mock::default(),
            bundled_images: Vec::new(),
        }
    }
}

fn state<'a>(ctx: &'a Ctx) -> IconsState<'a> {
    ctx.ui.global::<IconsState>()
}

fn model<T: Clone + 'static>(items: Vec<T>) -> ModelRc<T> {
    ModelRc::from(Rc::new(VecModel::from(items)))
}

/// Items in rows of `per_row`, for the wrapping grids.
fn rows_of<T: Clone>(items: Vec<T>, per_row: usize) -> Vec<Vec<T>> {
    items.chunks(per_row.max(1)).map(<[T]>::to_vec).collect()
}

/// How many grid choices fit on a line at this text size.
fn per_row(text_scale: f32, normal: usize) -> usize {
    if text_scale >= 1.5 {
        normal.saturating_sub(2).max(2)
    } else if text_scale >= 1.25 {
        normal.saturating_sub(1).max(2)
    } else {
        normal
    }
}

fn hex(c: Color) -> HexColor {
    HexColor::parse(&format!("#{:02x}{:02x}{:02x}", c.red(), c.green(), c.blue()))
        .unwrap_or_else(|| HexColor::parse("#000000").expect("a colour"))
}

fn color(h: &HexColor) -> Color {
    crate::skin::color(h)
}

/// "7.2 to 1", rounded down so a value never looks better than it is.
fn ratio_text(ratio: f64) -> String {
    format!("{:.1} to 1", (ratio * 10.0).floor() / 10.0)
}

/// Standard base64 (RFC 4648) to bytes; `None` on anything else.
fn base64_decode(text: &str) -> Option<Vec<u8>> {
    fn value(c: u8) -> Option<u32> {
        Some(match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        } as u32)
    }
    let bytes: Vec<u8> = text.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
    let body = bytes.strip_suffix(b"==").or_else(|| bytes.strip_suffix(b"=")).unwrap_or(&bytes);
    let mut out = Vec::with_capacity(body.len() * 3 / 4);
    for chunk in body.chunks(4) {
        let mut n = 0u32;
        for (i, c) in chunk.iter().enumerate() {
            n |= value(*c)? << (18 - 6 * i);
        }
        let take = match chunk.len() {
            4 => 3,
            3 => 2,
            2 => 1,
            _ => return None,
        };
        out.extend_from_slice(&n.to_be_bytes()[1..1 + take]);
    }
    Some(out)
}

/// A `data:image/png;base64,...` preview as a picture.
fn data_image(address: &str) -> Option<Image> {
    let (_, data) = address.split_once(";base64,")?;
    let bytes = base64_decode(data)?;
    let picture = launcher_core::icons::picture::decode(&bytes).ok()?;
    let (w, h) = (picture.width(), picture.height());
    let buffer = SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(picture.as_raw(), w, h);
    Some(Image::from_rgba8(buffer))
}

impl Icons {
    /// The app tiles, once each (React: only `app` tiles, no duplicates).
    fn tiles(ctx: &Ctx) -> Vec<TileData> {
        let mut seen = std::collections::HashSet::new();
        let ids: Vec<&str> = ctx
            .shared
            .rows
            .iter()
            .flat_map(|r| r.tiles.iter())
            .filter(|t| t.action == TileAction::App && seen.insert(t.id.clone()))
            .map(|t| t.id.as_str())
            .collect();
        // The home data already holds every tile drawn (icons resolved).
        let home = ctx.ui.global::<crate::HomeData>().get_rows();
        let mut out = Vec::new();
        for id in ids {
            let found = slint::Model::iter(&home)
                .flat_map(|r| slint::Model::iter(&r.tiles).collect::<Vec<_>>())
                .find(|t| t.id == id);
            if let Some(t) = found {
                out.push(t);
            }
        }
        out
    }

    fn text_scale(ctx: &Ctx) -> f32 {
        ctx.ui.global::<Tokens>().get_text_scale()
    }

    fn ask(&mut self, ctx: &mut Ctx, request: IconsRequest) {
        ctx.send(UiMessage::Icons { request: request.clone() });
        if ctx.shared.offline {
            let tokens = ctx.ui.global::<Tokens>();
            let auto = mock::AutoColors {
                background: hex(tokens.get_sample_tile_2()),
                foreground: hex(tokens.get_color_text()),
            };
            let reply = self.mock.answer(&request, &auto);
            self.reply(ctx, reply);
        }
    }

    fn set_status(&self, ctx: &Ctx, text: &str, problem: bool) {
        let s = state(ctx);
        s.set_status(text.into());
        s.set_problem(problem);
    }

    fn show_tiles(&self, ctx: &Ctx) {
        let tiles = Self::tiles(ctx);
        let s = state(ctx);
        if let Some(t) = self.tile_id.as_ref().and_then(|id| tiles.iter().find(|t| t.id == id.as_str())) {
            s.set_tile(t.clone());
        }
        let rows = rows_of(tiles, per_row(Self::text_scale(ctx), 5));
        s.set_tiles(model(rows.into_iter().map(|items| TileRow { items: model(items) }).collect()));
        // Every row, an empty one too: choose it to rename, move or remove it.
        let labels: Vec<slint::SharedString> = ctx
            .shared
            .rows
            .iter()
            .map(|r| match r.tiles.iter().filter(|t| t.action == TileAction::App).count() {
                0 => format!("{}: no tiles yet", r.title).into(),
                1 => format!("{}: 1 tile", r.title).into(),
                n => format!("{}: {n} tiles", r.title).into(),
            })
            .collect();
        s.set_rows(model(labels));
        s.set_recent_on(self.chosen_recent.unwrap_or(ctx.shared.recent_on));
    }

    /// A row of Settings > Tiles' list: its own view, with the row actions.
    fn open_row(&mut self, ctx: &mut Ctx, at: usize) {
        let Some(id) = ctx.shared.rows.get(at).map(|r| r.id.clone()) else { return };
        self.tile_id = None;
        self.row_id = Some(id);
        self.show_row(ctx);
        self.go(ctx, View::Row);
    }

    /// Where Back goes: removing a row asks from the view it was chosen in.
    fn parent_view(&self) -> Option<View> {
        match (&self.view, &self.tile_id) {
            (View::RemoveRow, None) => Some(View::Row),
            (view, _) => view.parent(),
        }
    }

    /// Back to the list of tiles and rows, the focus on the row just used.
    fn back_to_rows(&mut self, ctx: &mut Ctx) {
        let at = self.row_id.as_deref().and_then(|id| ctx.shared.rows.iter().position(|r| r.id == id));
        self.go(ctx, View::Tiles);
        ctx.focus_item(&at.map_or_else(|| ADD_ROW.to_string(), |i| format!("{ROWS_ITEM}{i}")));
    }

    /// The items about a row (from a tile's menu or the list of rows) and
    /// the list's own: they need no tile. True when `item` was one of them.
    fn select_row_item(&mut self, ctx: &mut Ctx, item: &str) -> bool {
        match item {
            RECENT => {
                // The switch flips at once; the words wait for the answer.
                let on = !self.chosen_recent.unwrap_or(ctx.shared.recent_on);
                self.chosen_recent = Some(on);
                state(ctx).set_recent_on(on);
                let said = if on {
                    "Recently used shows the last apps you opened, from the next time home opens."
                } else {
                    "The Recently used row is off."
                };
                let pending = Pending { recent: Some(on), ..Pending::rows(said) };
                self.send_pending(ctx, UiMessage::RecentRow { on }, pending);
            }
            ADD_ROW => self.new_row_name(ctx),
            "icons-back" if self.view == View::Row => self.back_to_rows(ctx),
            RENAME_ROW => {
                let initial = self.row(ctx).map(|r| r.title.clone()).unwrap_or_default();
                ctx.request_text(TextRequest {
                    key: RENAME_ROW.into(),
                    mode: TextMode::Text,
                    title: "Name of the row".into(),
                    initial,
                });
            }
            "icons-row-order-own" => self.set_order(ctx, RowOrder::Own),
            "icons-row-order-used" => self.set_order(ctx, RowOrder::MostUsed),
            "icons-row-up" => self.move_row(ctx, -1),
            "icons-row-down" => self.move_row(ctx, 1),
            "icons-remove-row" => self.go(ctx, View::RemoveRow),
            "icons-remove-row-no" => {
                if let Some(parent) = self.parent_view() {
                    self.go(ctx, parent);
                }
            }
            "icons-remove-row-yes" => {
                let Some(row_id) = self.row_id.clone() else { return true };
                let title = self.row(ctx).map(|r| r.title.clone()).unwrap_or_default();
                let first = ctx.shared.rows.iter().find(|r| r.id != row_id).map(|r| (r.id.clone(), r.title.clone()));
                let Some((first_id, first_title)) = first else { return true };
                let words = format!("The row “{title}” is removed. Its tiles are in “{first_title}” now.");
                if self.tile_id.is_some() {
                    self.row_id = Some(first_id);
                    self.show_row(ctx);
                    self.go(ctx, View::Menu);
                } else {
                    self.row_id = None;
                    self.go(ctx, View::Tiles);
                    ctx.focus_item(ADD_ROW);
                }
                self.send_pending(ctx, UiMessage::RemoveRow { row_id }, Pending::rows(words));
            }
            _ => {
                let Some(at) = item.strip_prefix(ROWS_ITEM).and_then(|i| i.parse::<usize>().ok()) else {
                    return false;
                };
                self.open_row(ctx, at);
            }
        }
        true
    }

    fn go(&mut self, ctx: &mut Ctx, next: View) {
        let was_tiles = self.view == View::Tiles;
        self.set_status(ctx, "", false);
        self.view = next.clone();
        state(ctx).set_view(next.name().into());
        match (&next, was_tiles) {
            (View::Tiles, false) => ctx.pop_back(SUB_VIEW),
            (View::Tiles, true) => {}
            (_, true) => ctx.push_back(SUB_VIEW),
            _ => {}
        }
        match next {
            View::Tiles => {
                if let Some(id) = &self.tile_id {
                    ctx.focus_item(&format!("icons-tile-{id}"));
                }
            }
            View::Menu => ctx.focus_item(RENAME_TILE),
            View::Remove => ctx.focus_item("icons-remove-no"),
            View::Move => {
                let first = if self.other_rows.is_empty() { NEW_ROW.to_string() } else { "icons-to-row-0".into() };
                ctx.focus_item(&first);
            }
            View::RemoveRow => ctx.focus_item("icons-remove-row-no"),
            View::Row => ctx.focus_item(RENAME_ROW),
            View::Bundled => {
                self.show_bundled(ctx);
                if let Some((name, ..)) = BUNDLED.first() {
                    ctx.focus_item(&format!("icons-bundled-{name}"));
                }
            }
            View::Browse(_) => {}
            View::Crop(..) => ctx.focus_item("icons-use"),
            View::Colour => {
                self.looking = Some("auto".into());
                self.show_colours(ctx);
                ctx.focus_item("icons-colour-auto");
            }
        }
    }

    fn open_tile(&mut self, ctx: &mut Ctx, id: &str) {
        self.tile_id = Some(id.to_string());
        self.show_row(ctx);
        self.described = None;
        self.show_tiles(ctx);
        state(ctx).set_custom(false);
        self.go(ctx, View::Menu);
        self.ask(ctx, IconsRequest::Describe { app_id: id.to_string() });
    }

    /// The tile's row (its title for the row actions; empty: the tile is in
    /// no row) and the other rows it can move to. The row it was chosen in
    /// wins; after a move, the row that holds it now.
    fn show_row(&mut self, ctx: &Ctx) {
        if let Some(id) = self.tile_id.as_deref() {
            let holds = |r: &crate::data::Row| r.tiles.iter().any(|t| t.id == id && t.action == TileAction::App);
            if !self.row(ctx).is_some_and(holds) {
                let found = ctx.shared.rows.iter().find(|r| holds(r)).map(|r| r.id.clone());
                self.row_id = found.or(self.row_id.take());
            }
        }
        let title = self.row(ctx).map(|r| r.title.clone()).unwrap_or_default();
        let others: Vec<&crate::data::Row> =
            ctx.shared.rows.iter().filter(|r| Some(r.id.as_str()) != self.row_id.as_deref()).collect();
        self.other_rows = others.iter().map(|r| r.id.clone()).collect();
        let s = state(ctx);
        s.set_row_title(title.into());
        s.set_other_rows(model(others.iter().map(|r| r.title.as_str().into()).collect()));
        s.set_can_remove_row(ctx.shared.rows.len() > 1);
        s.set_row_most_used(self.most_used(ctx));
    }

    /// Whether the tile's row is sorted by use, as rows.json says (the rows
    /// reload, with the order, before a change is said).
    fn most_used(&self, ctx: &Ctx) -> bool {
        self.row(ctx).is_some_and(|r| r.most_used)
    }

    /// Sends a row or tile change; its words show once the daemon has saved it.
    fn send_pending(&mut self, ctx: &mut Ctx, message: UiMessage, pending: Pending) {
        self.pending.push_back(pending);
        self.set_status(ctx, "", false);
        ctx.send(message);
    }

    /// Where the tile is in its row: (place among the row's app tiles, how many).
    fn place(&self, ctx: &Ctx) -> Option<(usize, usize)> {
        let id = self.tile_id.as_deref()?;
        let apps: Vec<&str> =
            self.row(ctx)?.tiles.iter().filter(|t| t.action == TileAction::App).map(|t| t.id.as_str()).collect();
        Some((apps.iter().position(|a| *a == id)?, apps.len()))
    }

    /// Move left (`by` -1) or right (1) along the row. The item keeps the
    /// focus, so OK again moves it on; at the end of the row it says so.
    /// The move is relative: the daemon resolves it against rows.json (past
    /// tiles that do not load), so quick presses each move it once more.
    fn move_along(&mut self, ctx: &mut Ctx, app_id: String, by: i32) {
        let (Some(row_id), Some((at, count))) = (self.row_id.clone(), self.place(ctx)) else { return };
        if self.most_used(ctx) {
            self.set_status(ctx, "This row is sorted by use; choose In my own order to move tiles.", false);
            return;
        }
        let name = self.tile_name(ctx);
        let to = at as i64 + i64::from(by);
        if to < 0 || to >= count as i64 {
            let end = if by < 0 { "first" } else { "last" };
            self.set_status(ctx, &format!("{name} is already {end} in its row."), false);
            return;
        }
        let way = if by < 0 { "left" } else { "right" };
        let message = UiMessage::MoveApp { app_id, row_id, index: None, by: Some(by) };
        self.send_pending(ctx, message, Pending::rows(format!("{name} moved {way}.")));
    }

    /// Move the tile's row up (`by` -1) or down (1). From a tile's menu the
    /// row moves past the next row home shows (home hides rows with no
    /// tile); the Rows list shows every row, so there it moves one place.
    fn move_row(&mut self, ctx: &mut Ctx, by: i32) {
        let Some(row_id) = self.row_id.clone() else { return };
        let past_hidden = self.tile_id.is_some();
        let rows = &ctx.shared.rows;
        let Some(at) = rows.iter().position(|r| r.id == row_id) else { return };
        let counts = |r: &crate::data::Row| {
            !past_hidden || r.tiles.iter().any(|t| t.action != TileAction::Screen("settings".into()))
        };
        let neighbour = if by < 0 { rows[..at].iter().any(counts) } else { rows[at + 1..].iter().any(counts) };
        if !neighbour {
            let end = if by < 0 { "at the top" } else { "at the bottom" };
            self.set_status(ctx, &format!("This row is already {end}."), false);
            return;
        }
        let way = if by < 0 { "up" } else { "down" };
        let said = Pending::rows(format!("The row moved {way}."));
        self.send_pending(ctx, UiMessage::MoveRow { row_id, by, past_hidden }, said);
    }

    /// Order by use: the row in the person's own order or most used first.
    /// Shown chosen once the daemon has saved it; the home screen re-sorts
    /// when it next starts from its first item.
    fn set_order(&mut self, ctx: &mut Ctx, order: RowOrder) {
        let Some(row_id) = self.row_id.clone() else { return };
        let most_used = order == RowOrder::MostUsed;
        let said = if most_used {
            "The most used tiles come first from the next time home opens."
        } else {
            "The row keeps your own order."
        };
        let pending = Pending { order: Some((row_id.clone(), most_used)), ..Pending::rows(said) };
        self.send_pending(ctx, UiMessage::SetRowOrder { row_id, order }, pending);
    }

    /// Asks for a new row's name ("A new row", the home screen's Add a row).
    fn new_row_name(&self, ctx: &mut Ctx) {
        ctx.request_text(TextRequest {
            key: NEW_ROW.into(),
            mode: TextMode::Text,
            title: "Name of the new row".into(),
            initial: String::new(),
        });
    }

    fn row<'a>(&self, ctx: &'a Ctx) -> Option<&'a crate::data::Row> {
        let id = self.row_id.as_deref()?;
        ctx.shared.rows.iter().find(|r| r.id == id)
    }

    fn tile_name(&self, ctx: &Ctx) -> String {
        self.tile_id.as_deref().and_then(|id| ctx.shared.find_tile(id)).map(|t| t.name.clone()).unwrap_or_default()
    }

    /// A name typed for the tile or the row: 1 to 40 characters.
    fn checked_name(&self, ctx: &Ctx, text: &str) -> Option<String> {
        let name = text.trim();
        let problem = if name.is_empty() {
            "A name needs at least one letter."
        } else if name.chars().count() > launcher_core::apps::MAX_NAME_CHARS {
            "That name is too long. Use 40 characters or fewer."
        } else {
            return Some(name.to_string());
        };
        self.set_status(ctx, problem, true);
        None
    }

    /// Back from the tile menu: home when it was opened there, else all tiles.
    fn leave_menu(&mut self, ctx: &mut Ctx) {
        if self.from_home {
            ctx.close();
        } else {
            self.go(ctx, View::Tiles);
        }
    }

    /// The file browser asks for a folder (the mock answers offline).
    fn browse(&mut self, ctx: &mut Ctx, request: IconsRequest) {
        self.show_folder(ctx);
        self.go(ctx, View::Browse(self.browser.want()));
        self.ask(ctx, request);
    }

    fn preview(&mut self, ctx: &mut Ctx, pick: IconPick, want: BrowseWant, crop: Crop, fresh: bool) {
        let Some(app_id) = self.tile_id.clone() else { return };
        self.crop = crop;
        // A new picture starts blank; a crop change keeps the old preview until the new one arrives.
        if fresh {
            state(ctx).set_has_preview(false);
        }
        self.show_crop(ctx);
        if !matches!(self.view, View::Crop(..)) || fresh {
            self.go(ctx, View::Crop(pick.clone(), want));
        }
        self.ask(ctx, IconsRequest::Preview { app_id, pick, crop });
    }

    fn change_crop(&mut self, ctx: &mut Ctx, crop: Crop) {
        if let View::Crop(pick, want) = self.view.clone() {
            self.preview(ctx, pick, want, crop, false);
        }
    }

    fn show_crop(&self, ctx: &Ctx) {
        let s = state(ctx);
        s.set_fill(self.crop.mode == FitMode::Fill);
        s.set_can_move(self.crop.mode == FitMode::Fill || self.crop.zoom > 1.0);
    }

    fn show_bundled(&mut self, ctx: &Ctx) {
        if self.bundled_images.is_empty() {
            self.bundled_images = BUNDLED.iter().map(|(_, _, svg)| crate::icons::image(svg)).collect();
        }
        let items: Vec<PictureData> = BUNDLED
            .iter()
            .zip(&self.bundled_images)
            .map(|((name, label, _), image)| PictureData {
                name: (*name).into(),
                label: (*label).into(),
                image: image.clone(),
            })
            .collect();
        let rows = rows_of(items, per_row(Self::text_scale(ctx), 6));
        state(ctx).set_bundled(model(rows.into_iter().map(|items| PictureRow { items: model(items) }).collect()));
    }

    fn show_folder(&self, ctx: &Ctx) {
        state(ctx).set_browser(self.browser.data());
    }

    /// The label colour with the better contrast, as the daemon picks it.
    fn check_colour(ctx: &Ctx, background: HexColor, token: &str) -> Swatch {
        let tokens = ctx.ui.global::<Tokens>();
        let light = hex(tokens.get_tile_label_light());
        let dark = hex(tokens.get_tile_label_dark());
        let (on_light, on_dark) = (background.contrast(&light), background.contrast(&dark));
        let (foreground, ratio) = if on_light >= on_dark { (light, on_light) } else { (dark, on_dark) };
        Swatch { token: token.into(), background, foreground, ratio }
    }

    fn swatches(ctx: &Ctx) -> Vec<Swatch> {
        let list = ctx.ui.global::<Tokens>().get_tile_swatches();
        let mut seen = std::collections::HashSet::new();
        slint::Model::iter(&list)
            .enumerate()
            .filter_map(|(i, c)| {
                let h = hex(c);
                seen.insert(h.as_str().to_string())
                    .then(|| Self::check_colour(ctx, h, &format!("tile-swatch-{}", i + 1)))
            })
            .collect()
    }

    fn show_colours(&self, ctx: &Ctx) {
        let auto = self.described.as_ref().map(|d| Self::check_colour(ctx, d.auto_background.clone(), "auto"));
        let chosen = self.described.as_ref().map(|d| &d.background);
        let chosen_color = match chosen {
            Some(TileBackground::Color { color }) => Some(color.as_str().to_ascii_lowercase()),
            _ => None,
        };
        let options = Self::swatches(ctx);
        let mut items = vec![SwatchData {
            token: "auto".into(),
            face: auto.as_ref().map(|s| color(&s.background)).unwrap_or_default(),
            fg: auto.as_ref().map(|s| color(&s.foreground)).unwrap_or_default(),
            known: auto.is_some(),
            label: "Automatic".into(),
            note: "From the picture".into(),
            chosen: matches!(chosen, Some(TileBackground::Auto)),
        }];
        for s in &options {
            let is_chosen = chosen_color.as_deref() == Some(&s.background.as_str().to_ascii_lowercase());
            items.push(SwatchData {
                token: s.token.as_str().into(),
                face: color(&s.background),
                fg: color(&s.foreground),
                known: true,
                label: s.verdict().into(),
                note: ratio_text(s.ratio).into(),
                chosen: is_chosen,
            });
        }
        let shown = match self.looking.as_deref() {
            Some("auto") | None => auto.clone(),
            Some(token) => options.iter().find(|s| s.token == token).cloned(),
        };
        let st = state(ctx);
        match &shown {
            Some(s) => {
                let words = if s.readable() { s.verdict() } else { "Hard to read: choose another colour" };
                st.set_check(format!("{words} (contrast {})", ratio_text(s.ratio)).into());
                st.set_check_problem(!s.readable());
            }
            None => {
                st.set_check("".into());
                st.set_check_problem(false);
            }
        }
        let rows = rows_of(items, per_row(Self::text_scale(ctx), 5));
        st.set_swatches(model(rows.into_iter().map(|items| SwatchRow { items: model(items) }).collect()));
    }

    fn reply(&mut self, ctx: &mut Ctx, reply: IconsReply) {
        match reply {
            IconsReply::Tile { app_id, source, background, auto_colors } => {
                if self.tile_id.as_deref() != Some(app_id.as_str()) {
                    return;
                }
                state(ctx).set_custom(source == IconSource::Custom);
                self.described = Some(Described { background, auto_background: auto_colors.background });
                if self.view == View::Colour {
                    self.show_colours(ctx);
                }
            }
            folder @ IconsReply::Folder { .. } => {
                if !matches!(self.view, View::Browse(_)) || self.browser.reply(&folder).is_none() {
                    return;
                }
                self.show_folder(ctx);
                ctx.focus_item(match self.browser.first_focus() {
                    First::Up => "icons-up",
                    First::Entry => "icons-entry-0",
                    First::Nothing => "icons-back",
                });
            }
            IconsReply::Preview { app_id, image, colors } => {
                if self.tile_id.as_deref() != Some(app_id.as_str()) || !matches!(self.view, View::Crop(..)) {
                    return;
                }
                let s = state(ctx);
                match data_image(&image) {
                    Some(picture) => {
                        s.set_preview(picture);
                        s.set_preview_face(color(&colors.background));
                        s.set_preview_fg(color(&colors.foreground));
                        s.set_has_preview(true);
                    }
                    None => self.set_status(ctx, "The picture could not be shown.", true),
                }
            }
            IconsReply::Done { app_id, message } => {
                self.set_status(ctx, &message, false);
                if self.view != View::Tiles {
                    self.go(ctx, View::Menu);
                    self.set_status(ctx, &message, false);
                }
                if let Some(app_id) = app_id {
                    self.ask(ctx, IconsRequest::Describe { app_id });
                }
            }
            IconsReply::Failed { message, app_id } => {
                if matches!(self.view, View::Browse(_)) {
                    // Shown as an empty folder, so Up and Back still work.
                    self.browser.reply(&IconsReply::Failed { message: message.clone(), app_id });
                    self.show_folder(ctx);
                }
                self.set_status(ctx, &message, true);
                state(ctx).set_has_preview(false);
            }
        }
    }

    /// Opens a view straight away on the first app tile (tests, screenshots).
    fn enter_view(&mut self, ctx: &mut Ctx, view: &str) {
        let Some(first) = Self::tiles(ctx).first().map(|t| t.id.to_string()) else { return };
        self.open_tile(ctx, &first);
        match view {
            "bundled" => self.go(ctx, View::Bundled),
            "browse" => {
                let request = self.browser.start(BrowseWant::Picture);
                self.browse(ctx, request);
            }
            "crop" => {
                let request = self.browser.start(BrowseWant::Picture);
                self.browse(ctx, request);
                let pick = IconPick::File { path: mock::SAMPLE_PICTURE.into() };
                self.preview(ctx, pick, BrowseWant::Picture, Crop::default(), true);
            }
            "colour" => self.go(ctx, View::Colour),
            "remove" => self.go(ctx, View::Remove),
            "move" => self.go(ctx, View::Move),
            "remove-row" => self.go(ctx, View::RemoveRow),
            "row" => self.open_row(ctx, 0),
            _ => {}
        }
    }
}

impl Screen for Icons {
    fn enter(&mut self, ctx: &mut Ctx, view: &str) {
        self.view = View::Tiles;
        self.tile_id = None;
        self.row_id = None;
        self.from_home = false;
        self.other_rows.clear();
        self.chosen_recent = None;
        self.described = None;
        self.browser.close();
        self.crop = Crop::default();
        let s = state(ctx);
        s.set_view("tiles".into());
        self.set_status(ctx, "", false);
        self.show_tiles(ctx);
        if let Some(rest) = view.strip_prefix(TILE_VIEW) {
            let (app, row) = rest.split_once('/').unwrap_or((rest, ""));
            self.from_home = true;
            self.row_id = Some(row.to_string()).filter(|r| !r.is_empty());
            self.open_tile(ctx, app);
        } else if view == ADD_ROW_VIEW {
            self.from_home = true;
            self.new_row_name(ctx);
        } else if !view.is_empty() {
            self.enter_view(ctx, view);
        }
    }

    fn select(&mut self, ctx: &mut Ctx, item: &str) {
        if item == "settings-back" {
            ctx.close();
            return;
        }
        if let Some(id) = item.strip_prefix("icons-tile-") {
            let id = id.to_string();
            self.open_tile(ctx, &id);
            return;
        }
        if self.select_row_item(ctx, item) {
            return;
        }
        let Some(app_id) = self.tile_id.clone() else { return };
        let clamp = |v: f64| v.clamp(0.0, 1.0);
        let crop = self.crop;
        match item {
            "icons-back" if self.view == View::Menu => self.leave_menu(ctx),
            "icons-back" => {
                if let Some(parent) = self.parent_view() {
                    self.go(ctx, parent);
                }
            }
            RENAME_TILE => ctx.request_text(TextRequest {
                key: RENAME_TILE.into(),
                mode: TextMode::Text,
                title: "Name of the tile".into(),
                initial: self.tile_name(ctx),
            }),
            "icons-move-left" => self.move_along(ctx, app_id, -1),
            "icons-move-right" => self.move_along(ctx, app_id, 1),
            MOVE => self.go(ctx, View::Move),
            NEW_ROW => self.new_row_name(ctx),
            "icons-remove" => self.go(ctx, View::Remove),
            "icons-remove-no" => self.go(ctx, View::Menu),
            "icons-remove-yes" => {
                let name = self.tile_name(ctx);
                ctx.send(UiMessage::DeleteApp { app_id });
                self.tile_id = None;
                if self.from_home {
                    ctx.close();
                } else {
                    self.go(ctx, View::Tiles);
                    self.set_status(ctx, &format!("{name} is off the home screen."), false);
                }
            }
            "icons-bundled" => self.go(ctx, View::Bundled),
            "icons-file" => {
                let request = self.browser.start(BrowseWant::Picture);
                self.browse(ctx, request);
            }
            "icons-program" => {
                let request = self.browser.start(BrowseWant::Program);
                self.browse(ctx, request);
            }
            "icons-colour" => self.go(ctx, View::Colour),
            "icons-reset" => self.ask(ctx, IconsRequest::Reset { app_id }),
            "icons-up" => {
                if matches!(self.view, View::Browse(_))
                    && let Some(request) = self.browser.up()
                {
                    self.browse(ctx, request);
                }
            }
            "icons-fit" => self.change_crop(ctx, Crop { mode: FitMode::Fit, ..crop }),
            "icons-fill" => self.change_crop(ctx, Crop { mode: FitMode::Fill, ..crop }),
            "icons-bigger" => self.change_crop(ctx, Crop { zoom: (crop.zoom * ZOOM_STEP).min(MAX_ZOOM), ..crop }),
            "icons-smaller" => self.change_crop(ctx, Crop { zoom: (crop.zoom / ZOOM_STEP).max(1.0), ..crop }),
            "icons-left" => self.change_crop(ctx, Crop { center_x: clamp(crop.center_x - MOVE_STEP), ..crop }),
            "icons-right" => self.change_crop(ctx, Crop { center_x: clamp(crop.center_x + MOVE_STEP), ..crop }),
            "icons-up-part" => self.change_crop(ctx, Crop { center_y: clamp(crop.center_y - MOVE_STEP), ..crop }),
            "icons-down-part" => self.change_crop(ctx, Crop { center_y: clamp(crop.center_y + MOVE_STEP), ..crop }),
            "icons-use" => {
                if let View::Crop(pick, _) = &self.view {
                    let pick = pick.clone();
                    self.ask(ctx, IconsRequest::Set { app_id, pick, crop });
                }
            }
            "icons-colour-auto" => self.ask(ctx, IconsRequest::Background { app_id, background: TileBackground::Auto }),
            _ => {
                if let Some(name) = item.strip_prefix("icons-bundled-") {
                    let pick = IconPick::Bundled { name: name.into() };
                    self.ask(ctx, IconsRequest::Set { app_id, pick, crop: Crop::default() });
                } else if let Some(token) = item.strip_prefix("icons-colour-") {
                    if let Some(s) = Self::swatches(ctx).into_iter().find(|s| s.token == token) {
                        let background = TileBackground::Color { color: s.background };
                        self.ask(ctx, IconsRequest::Background { app_id, background });
                    }
                } else if let Some(i) = item.strip_prefix("icons-to-row-").and_then(|i| i.parse::<usize>().ok()) {
                    let Some(row_id) = self.other_rows.get(i).cloned() else { return };
                    let title = ctx.shared.rows.iter().find(|r| r.id == row_id).map(|r| r.title.clone());
                    let name = self.tile_name(ctx);
                    let message = UiMessage::MoveApp { app_id, row_id: row_id.clone(), index: None, by: None };
                    self.row_id = Some(row_id);
                    self.show_row(ctx);
                    self.go(ctx, View::Menu);
                    ctx.focus_item(MOVE);
                    let said = format!("{name} is at the end of “{}” now.", title.unwrap_or_default());
                    self.send_pending(ctx, message, Pending::rows(said));
                } else if let Some(i) = item.strip_prefix("icons-entry-").and_then(|i| i.parse::<usize>().ok()) {
                    let View::Browse(want) = self.view else { return };
                    match self.browser.choose(i) {
                        Some(Chosen::File(e)) => {
                            let pick = match want {
                                BrowseWant::Picture => IconPick::File { path: e.path },
                                BrowseWant::Program => IconPick::Program { path: e.path },
                            };
                            self.preview(ctx, pick, want, Crop::default(), true);
                        }
                        Some(Chosen::Open(path)) => {
                            let request = self.browser.ask(path);
                            self.browse(ctx, request);
                        }
                        None => {}
                    }
                }
            }
        }
    }

    fn focus_changed(&mut self, ctx: &mut Ctx, item: &str) {
        if self.view == View::Colour
            && let Some(token) = item.strip_prefix("icons-colour-")
        {
            self.looking = Some(token.to_string());
            self.show_colours(ctx);
        }
    }

    fn back(&mut self, ctx: &mut Ctx, key: &str) {
        if key != SUB_VIEW {
            return;
        }
        if self.view == View::Menu {
            self.leave_menu(ctx);
        } else if self.view == View::Row {
            self.back_to_rows(ctx);
        } else if let Some(parent) = self.parent_view() {
            self.go(ctx, parent);
        }
    }

    fn text_entered(&mut self, ctx: &mut Ctx, key: &str, text: &str, done: bool) {
        if !done {
            return;
        }
        let Some(name) = self.checked_name(ctx, text) else { return };
        match key {
            RENAME_TILE => {
                let Some(app_id) = self.tile_id.clone() else { return };
                let said = format!("The tile is called {name} now.");
                let pending = Pending { answer: ConfigFile::Apps, ..Pending::rows(said) };
                self.send_pending(ctx, UiMessage::RenameApp { app_id, name }, pending);
            }
            RENAME_ROW => {
                let Some(row_id) = self.row_id.clone() else { return };
                let said = Pending::rows(format!("The row is called {name} now."));
                self.send_pending(ctx, UiMessage::RenameRow { row_id, title: name }, said);
            }
            // "A new row" in the Move view: the tile starts it.
            NEW_ROW if self.view == View::Move => {
                let Some(app_id) = self.tile_id.clone() else { return };
                let tile = self.tile_name(ctx);
                let said = Pending::rows(format!("{tile} is in the new row “{name}” now."));
                self.go(ctx, View::Menu);
                ctx.focus_item(MOVE);
                self.send_pending(ctx, UiMessage::AddRow { title: name, app_id: Some(app_id) }, said);
            }
            // The home screen's Add a row: an empty row at the bottom.
            NEW_ROW => {
                let words = format!(
                    "The row “{name}” is added at the bottom. To fill it, choose a tile, then Move to another row."
                );
                self.send_pending(ctx, UiMessage::AddRow { title: name, app_id: None }, Pending::rows(words));
            }
            _ => {}
        }
    }

    fn message(&mut self, ctx: &mut Ctx, message: &DaemonMessage) {
        match message {
            DaemonMessage::Icons { reply } => self.reply(ctx, reply.clone()),
            // A change is said once it is saved (its file has reloaded).
            DaemonMessage::ConfigChanged { what } if self.pending.front().is_some_and(|p| p.answer == *what) => {
                let Some(done) = self.pending.pop_front() else { return };
                if let Some((row, used)) = done.order
                    && Some(&row) == self.row_id.as_ref()
                {
                    state(ctx).set_row_most_used(used);
                }
                self.set_status(ctx, &done.said, false);
            }
            // The daemon refused it: nothing changed, and the menu says why.
            DaemonMessage::Notice { message } => {
                let Some(refused) = self.pending.pop_front() else { return };
                if refused.recent.is_some() {
                    self.chosen_recent = None;
                    state(ctx).set_recent_on(ctx.shared.recent_on);
                }
                self.set_status(ctx, message, true);
            }
            _ => {}
        }
    }

    fn data_changed(&mut self, ctx: &mut Ctx) {
        self.show_tiles(ctx);
        self.show_row(ctx);
        match self.view {
            View::Bundled => self.show_bundled(ctx),
            View::Colour => self.show_colours(ctx),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_round_trips() {
        for text in ["", "f", "fo", "foo", "foob", "fooba", "foobar"] {
            let encoded = launcher_core::icons::requests::base64(text.as_bytes());
            assert_eq!(base64_decode(&encoded).as_deref(), Some(text.as_bytes()), "{encoded}");
        }
        assert_eq!(base64_decode("a$=="), None);
    }

    #[test]
    fn easy_to_read_means_the_text_floor() {
        assert_eq!(verdict(7.0), "Easy to read");
        assert_eq!(verdict(6.99), "Readable");
        assert_eq!(verdict(4.5), "Readable");
        assert_eq!(verdict(4.49), "Hard to read");
    }

    #[test]
    fn ratios_round_down() {
        assert_eq!(ratio_text(7.29), "7.2 to 1");
        assert_eq!(ratio_text(21.0), "21.0 to 1");
    }

    #[test]
    fn grids_wrap() {
        assert_eq!(rows_of(vec![1, 2, 3, 4, 5], 2), vec![vec![1, 2], vec![3, 4], vec![5]]);
        assert_eq!(per_row(1.0, 6), 6);
        assert_eq!(per_row(1.5, 6), 4);
    }

    #[test]
    fn views_have_a_way_back() {
        let crop = View::Crop(IconPick::Bundled { name: "tv".into() }, BrowseWant::Picture);
        assert_eq!(crop.parent(), Some(View::Browse(BrowseWant::Picture)));
        assert_eq!(View::Menu.parent(), Some(View::Tiles));
        assert_eq!(View::Tiles.parent(), None);
    }
}
