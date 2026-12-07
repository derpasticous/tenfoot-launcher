//! The Living Room home (launcher/ui/src/shells/living-room/Home.tsx), ported
//! from spike 0.13. Owns ui/screens/living-room/ and this folder.
//!
//! Focus ids: "living-room-settings" and "tile-<row>-<col>" (rows as shown:
//! without the Settings tile, empty rows left out).

use slint::{Color, ComponentHandle};

use super::{Ctx, Screen};
use crate::data::{Row, TileAction, rows_model};
use crate::skin::{Look, token_color, token_rem};
use crate::{LivingRoomState, LivingRoomTokens};

pub const SETTINGS: &str = "living-room-settings";

pub fn make() -> Box<dyn Screen> {
    Box::new(LivingRoom::default())
}

#[derive(Default)]
struct LivingRoom {
    /// The rows as shown.
    rows: Vec<Row>,
    /// The shell's own colours (tokens.slint), kept before a skin overrides them.
    own_colors: Option<[Color; 4]>,
}

fn is_settings_tile(t: &crate::data::Tile) -> bool {
    t.action == TileAction::Screen("settings".into())
}

/// "tile-1-2" -> (1, 2).
fn tile_position(item: &str) -> Option<(usize, usize)> {
    let (r, c) = item.strip_prefix("tile-")?.split_once('-')?;
    Some((r.parse().ok()?, c.parse().ok()?))
}

impl LivingRoom {
    fn show_rows(&mut self, ctx: &mut Ctx) {
        // The header has its own Settings button, so the Settings tile the rows carry is left out.
        self.rows = ctx
            .shared
            .rows
            .iter()
            .map(|r| Row { tiles: r.tiles.iter().filter(|t| !is_settings_tile(t)).cloned().collect(), ..r.clone() })
            .filter(|r| !r.tiles.is_empty())
            .collect();
        ctx.ui.global::<LivingRoomState>().set_rows(rows_model(ctx.ui, &self.rows));
    }
}

impl Screen for LivingRoom {
    fn enter(&mut self, ctx: &mut Ctx, _view: &str) {
        self.show_rows(ctx);
        let state = ctx.ui.global::<LivingRoomState>();
        state.set_active_row(0);
        state.set_active_col(0);
    }

    fn data_changed(&mut self, ctx: &mut Ctx) {
        self.show_rows(ctx);
    }

    fn focus_changed(&mut self, ctx: &mut Ctx, item: &str) {
        let state = ctx.ui.global::<LivingRoomState>();
        if item == SETTINGS {
            state.set_active_row(-1);
        } else if let Some((r, c)) = tile_position(item) {
            state.set_active_row(r as i32);
            state.set_active_col(c as i32);
        }
    }

    fn select(&mut self, ctx: &mut Ctx, item: &str) {
        if item == SETTINGS {
            ctx.open("settings", "");
            return;
        }
        let tile = tile_position(item).and_then(|(r, c)| self.rows.get(r)?.tiles.get(c)).cloned();
        if let Some(tile) = tile {
            ctx.open_tile(&tile);
        }
    }

    fn skin_changed(&mut self, ctx: &mut Ctx, look: &Look) {
        let t = ctx.ui.global::<LivingRoomTokens>();
        let skin = &look.skin;
        let rem = |name: &str, default: f32| token_rem(skin, name).unwrap_or(default);
        t.set_dock_top_rem(rem("dockTop", 28.0));
        t.set_dock_inset_rem(rem("dockInset", 3.6));
        t.set_row_gap_rem(rem("rowGap", 2.4));
        t.set_tile_gap_rem(rem("tileGap", 1.6));
        t.set_tile_height_rem(rem("tileHeight", 11.0));
        t.set_icon_size_rem(rem("iconSize", 5.6));
        t.set_weather_width_rem(rem("weatherWidth", 30.0));
        t.set_tile_width_rem(rem("tileWidth", 0.0));
        let own =
            *self.own_colors.get_or_insert_with(|| [t.get_hairline(), t.get_sun(), t.get_rain(), t.get_running()]);
        t.set_hairline(token_color(skin, "hairline").unwrap_or(own[0]));
        t.set_sun(token_color(skin, "sun").unwrap_or(own[1]));
        t.set_rain(token_color(skin, "rain").unwrap_or(own[2]));
        t.set_running(token_color(skin, "running").unwrap_or(own[3]));
        // Rows carry tile colours that depend on the skin (plain tiles).
        self.show_rows(ctx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tile_ids_carry_row_and_column() {
        assert_eq!(tile_position("tile-1-2"), Some((1, 2)));
        assert_eq!(tile_position(SETTINGS), None);
        assert_eq!(tile_position("tile-x-2"), None);
    }
}
