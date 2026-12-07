//! Big & Clear home (launcher/ui/src/shells/big-clear/Home.tsx), from spike
//! 0.13's minimal version. Owns ui/screens/big-clear/ and this folder.
//!
//! Focus ids: "tile-<index on the line>".

use slint::{Color, ComponentHandle};

use super::{Ctx, Screen};
use crate::data::{Row, Tile, TileAction, TileColors, TileIcon, line_model};
use crate::skin::{Look, token_color, token_rem};
use crate::{BigClearState, BigClearTokens};

pub fn make() -> Box<dyn Screen> {
    Box::new(BigClear::default())
}

#[derive(Default)]
struct BigClear {
    /// The tiles on the line, in order.
    line: Vec<Tile>,
    own_edge: Option<Color>,
}

/// App tiles and Settings belong on the line; other launcher actions stay in settings.
fn belongs_in_line(t: &Tile) -> bool {
    match &t.action {
        TileAction::App => true,
        TileAction::Screen(s) => s == "settings",
    }
}

fn index(item: &str) -> Option<usize> {
    item.strip_prefix("tile-")?.parse().ok()
}

impl BigClear {
    fn show(&mut self, ctx: &mut Ctx) {
        let mut rows: Vec<Row> = ctx
            .shared
            .rows
            .iter()
            .map(|r| Row { tiles: r.tiles.iter().filter(|t| belongs_in_line(t)).cloned().collect(), ..r.clone() })
            .filter(|r| !r.tiles.is_empty())
            .collect();
        // Settings can always be reached, even when the rows carry no Settings tile.
        if !rows.iter().flat_map(|r| &r.tiles).any(|t| t.action == TileAction::Screen("settings".into())) {
            rows.push(Row {
                id: "big-clear-settings".into(),
                title: String::new(),
                tiles: vec![Tile {
                    id: "big-clear-settings".into(),
                    name: "Settings".into(),
                    icon: TileIcon::Symbol("settings".into()),
                    colors: TileColors::Plain,
                    action: TileAction::Screen("settings".into()),
                    running: false,
                }],
            });
        }
        self.line = rows.iter().flat_map(|r| r.tiles.iter().cloned()).collect();
        ctx.ui.global::<BigClearState>().set_line(line_model(ctx.ui, &rows));
    }
}

impl Screen for BigClear {
    fn enter(&mut self, ctx: &mut Ctx, _view: &str) {
        self.show(ctx);
        let state = ctx.ui.global::<BigClearState>();
        state.set_active(0);
        state.set_focused_name(self.line.first().map(|t| t.name.as_str()).unwrap_or("").into());
    }

    fn data_changed(&mut self, ctx: &mut Ctx) {
        self.show(ctx);
    }

    fn focus_changed(&mut self, ctx: &mut Ctx, item: &str) {
        if let Some(i) = index(item) {
            let state = ctx.ui.global::<BigClearState>();
            state.set_active(i as i32);
            state.set_focused_name(self.line.get(i).map(|t| t.name.as_str()).unwrap_or("").into());
        }
    }

    fn select(&mut self, ctx: &mut Ctx, item: &str) {
        if let Some(tile) = index(item).and_then(|i| self.line.get(i)).cloned() {
            ctx.open_tile(&tile);
        }
    }

    fn skin_changed(&mut self, ctx: &mut Ctx, look: &Look) {
        let t = ctx.ui.global::<BigClearTokens>();
        let skin = &look.skin;
        t.set_tile_width_rem(token_rem(skin, "tileWidth").unwrap_or(19.0));
        t.set_plate_size_rem(token_rem(skin, "plateSize").unwrap_or(8.0));
        t.set_focus_ring_width_rem(token_rem(skin, "focusRingWidth").unwrap_or(0.45));
        let own = *self.own_edge.get_or_insert_with(|| t.get_edge());
        t.set_edge(token_color(skin, "edge").unwrap_or(own));
        self.show(ctx);
    }
}
