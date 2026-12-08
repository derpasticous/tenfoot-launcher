//! Big & Clear home (launcher/ui/src/shells/big-clear/Home.tsx). Owns
//! ui/screens/big-clear/ and this folder.
//!
//! Focus ids: "big-clear-network" and "big-clear-settings" (top right, a
//! deliberate change from React, where Settings was the line's last tile) and
//! "tile-<index on the line>".

use launcher_core::weather::UiWeather;
use slint::{Color, ComponentHandle};

use super::living_room::{ADD_APP_TILE, add_app_tile};
use super::{Ctx, Screen};
use crate::core::widgets::{Layout, ShellSlots, Size, Slot};
use crate::data::{Row, Tile, TileAction, line_model};
use crate::skin::{Look, token_color, token_rem};
use crate::{BigClearState, BigClearTokens};

pub const SETTINGS: &str = "big-clear-settings";
pub const NETWORK: &str = "big-clear-network";

/// The home screen's widget slots (`core::widgets`): the clock's place top
/// left and the line under it, the chip row and the weather's place top right.
/// The defaults draw the home screen as it always was.
pub static SLOTS: ShellSlots = ShellSlots {
    slots: &[
        Slot { id: "main", name: "Top left, big", size: Size::Large },
        Slot { id: "under", name: "Below it, small", size: Size::Small },
        Slot { id: "chips", name: "Top right, small", size: Size::Small },
        Slot { id: "side", name: "Right side, big", size: Size::Large },
    ],
    defaults: &[("clock", "main"), ("date", "under"), ("network", "chips"), ("weather", "side")],
};
/// `BigClearState.active` while a chip at the top has the focus.
const ON_SETTINGS: i32 = -1;
const ON_NETWORK: i32 = -2;

pub fn make() -> Box<dyn Screen> {
    Box::new(BigClear::default())
}

#[derive(Default)]
struct BigClear {
    /// The tiles on the line, in order.
    line: Vec<Tile>,
    /// Whether each tile on the line starts a new group (a new row in the data).
    group_start: Vec<bool>,
    own_edge: Option<Color>,
}

/// Every row's apps on one line, each once, in groups (Home.tsx `oneLine`).
/// The other launcher tiles stay in settings, and Settings has its own button.
fn one_line(rows: &[Row]) -> Vec<Row> {
    let mut seen = std::collections::HashSet::new();
    rows.iter()
        .map(|r| Row {
            tiles: r
                .tiles
                .iter()
                .filter(|t| t.action == TileAction::App && seen.insert(t.id.clone()))
                .cloned()
                .collect(),
            ..r.clone()
        })
        .filter(|r| !r.tiles.is_empty())
        .collect()
}

fn index(item: &str) -> Option<usize> {
    item.strip_prefix("tile-")?.parse().ok()
}

/// "34° Partly cloudy" and "High 38°, low 27°" (Home.tsx `WeatherToday`).
fn weather_words(w: &UiWeather) -> (String, String) {
    let now = format!("{}° {}", w.now.temperature, w.now.description);
    let day = w.days.first().map(|d| format!("High {}°, low {}°", d.high, d.low)).unwrap_or_default();
    (now, day)
}

impl BigClear {
    fn show(&mut self, ctx: &mut Ctx) {
        let mut rows = one_line(&ctx.shared.rows);
        // The line ends in one "Add an app" tile (visual redesign §3.7); with
        // no apps at all it is the only tile, under one line of help.
        let empty = rows.is_empty();
        match rows.last_mut() {
            Some(last) => last.tiles.push(add_app_tile(ADD_APP_TILE)),
            None => rows.push(Row {
                id: "big-clear-empty".into(),
                title: String::new(),
                tiles: vec![add_app_tile(ADD_APP_TILE)],
            }),
        }
        self.line = rows.iter().flat_map(|r| r.tiles.iter().cloned()).collect();
        self.group_start =
            rows.iter().enumerate().flat_map(|(r, row)| (0..row.tiles.len()).map(move |i| i == 0 && r > 0)).collect();
        let state = ctx.ui.global::<BigClearState>();
        state.set_line(line_model(ctx.ui, &rows));
        state.set_empty(empty);
        state.set_groups(rows.len().saturating_sub(1) as i32);
        if let Some(w) = &ctx.shared.weather {
            let (now, day) = weather_words(w);
            state.set_weather_now(now.into());
            state.set_weather_day(day.into());
            state.set_weather_stale(w.stale);
        }
        let layout = Layout::resolve(&SLOTS, ctx.shared.home_widgets.get("big-clear").map(Vec::as_slice));
        state.set_slot_main(layout.in_slot("main").into());
        state.set_slot_under(layout.in_slot("under").into());
        state.set_slot_chips(layout.in_slot("chips").into());
        state.set_slot_side(layout.in_slot("side").into());
        self.focus(ctx, None);
    }

    /// Tells the screen which tile has the focus (`None`: keep the current one).
    fn focus(&self, ctx: &mut Ctx, item: Option<&str>) {
        let state = ctx.ui.global::<BigClearState>();
        let active = match item {
            Some(SETTINGS) => ON_SETTINGS,
            Some(NETWORK) => ON_NETWORK,
            Some(id) => index(id).map(|i| i as i32).unwrap_or(state.get_active()),
            None => state.get_active(),
        };
        let tile = usize::try_from(active).ok().and_then(|i| self.line.get(i));
        let groups = usize::try_from(active).map(|i| self.group_start.iter().take(i + 1).filter(|g| **g).count());
        state.set_active(active);
        state.set_active_groups(groups.unwrap_or(0) as i32);
        state.set_focused_name(match (active, tile) {
            (ON_SETTINGS, _) => "Settings".into(),
            (ON_NETWORK, _) => "Network".into(),
            (_, Some(t)) => t.name.as_str().into(),
            _ => "".into(),
        });
        state.set_focused_running(tile.is_some_and(|t| t.running));
    }
}

impl Screen for BigClear {
    fn enter(&mut self, ctx: &mut Ctx, _view: &str) {
        ctx.ui.global::<BigClearState>().set_active(0);
        self.show(ctx);
    }

    fn data_changed(&mut self, ctx: &mut Ctx) {
        self.show(ctx);
    }

    fn focus_changed(&mut self, ctx: &mut Ctx, item: &str) {
        self.focus(ctx, Some(item));
    }

    fn select(&mut self, ctx: &mut Ctx, item: &str) {
        match item {
            SETTINGS => return ctx.open("settings", ""),
            NETWORK => return ctx.open("network", ""),
            _ => {}
        }
        if let Some(tile) = index(item).and_then(|i| self.line.get(i)).cloned() {
            ctx.open_tile(&tile);
        }
    }

    fn skin_changed(&mut self, ctx: &mut Ctx, look: &Look) {
        let t = ctx.ui.global::<BigClearTokens>();
        let skin = &look.skin;
        // The defaults are tokens.slint's (smaller than React's, at the owner's request).
        t.set_tile_width_rem(token_rem(skin, "tileWidth").unwrap_or(16.0));
        t.set_plate_size_rem(token_rem(skin, "plateSize").unwrap_or(6.8));
        t.set_focus_ring_width_rem(token_rem(skin, "focusRingWidth").unwrap_or(0.45));
        let own = *self.own_edge.get_or_insert_with(|| t.get_edge());
        t.set_edge(token_color(skin, "edge").unwrap_or(own));
        self.show(ctx);
    }
}

#[cfg(test)]
mod states;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::sample_rows;

    #[test]
    fn the_line_holds_each_app_once_and_no_launcher_tiles() {
        let mut rows = sample_rows();
        let again = rows[0].tiles[0].clone();
        rows[1].tiles.push(again);
        let line = one_line(&rows);
        let ids: Vec<&str> = line.iter().flat_map(|r| r.tiles.iter().map(|t| t.id.as_str())).collect();
        assert_eq!(ids, ["stremio", "roku", "youtube"]);
    }

    #[test]
    fn weather_in_words() {
        let (now, day) = weather_words(&crate::data::sample_weather());
        assert_eq!(now, "34° Partly cloudy");
        assert_eq!(day, "High 38°, low 27°");
    }

    #[test]
    fn tile_ids_are_line_positions() {
        assert_eq!(index("tile-3"), Some(3));
        assert_eq!(index(SETTINGS), None);
    }
}
