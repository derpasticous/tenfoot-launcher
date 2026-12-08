//! The menu shells: Reactor, Meadow and Marquee (plan amendments, "Shells
//! that feel different, not recolours"). Each has its own layout, movement
//! and pictures in `ui/screens/<id>/`; they share one idea, a menu of the rows
//! (and Settings) with the focused row's apps beside it, so they share this
//! module and one state global (`MenuShellState`, ui/screens/menu-shell).
//!
//! Built in rather than shell packs: packs are an optional build feature
//! (`shell-packs`, not in the default tenfoot.exe) and their draft API has no
//! sub-menu state or widget slots, which all three need.
//!
//! Focus ids: "<shell>-row-<r>" (a menu entry; OK moves to its first app),
//! "tile-<r>-<c>" (an app), "<shell>-settings" and "<shell>-network".

use slint::{ComponentHandle, Model};

use super::living_room::{credit, is_add_app_tile, is_empty_home, shown_rows};
use super::{Ctx, Screen};
use crate::core::widgets::{Layout, ShellSlots, Size, Slot};
use crate::data::{Row, rows_model};
use crate::{Focus, MenuShellState};

/// One menu shell: its id (the registry's, and its focus ids' prefix) and slots.
pub struct Spec {
    pub id: &'static str,
    pub slots: &'static ShellSlots,
}

const DEFAULTS: &[(&str, &str)] = &[("clock", "main"), ("date", "under"), ("network", "chips"), ("weather", "side")];

pub static REACTOR_SLOTS: ShellSlots = ShellSlots {
    slots: &[
        Slot { id: "main", name: "Top right, big", size: Size::Large },
        Slot { id: "under", name: "Below it, small", size: Size::Small },
        Slot { id: "chips", name: "Top left, small", size: Size::Small },
        Slot { id: "side", name: "Bottom right, big", size: Size::Large },
    ],
    defaults: DEFAULTS,
};

pub static MEADOW_SLOTS: ShellSlots = ShellSlots {
    slots: &[
        Slot { id: "main", name: "Top of the panel, big", size: Size::Large },
        Slot { id: "under", name: "Below it, small", size: Size::Small },
        Slot { id: "chips", name: "Taskbar, small", size: Size::Small },
        Slot { id: "side", name: "Taskbar, right, small", size: Size::Small },
    ],
    defaults: DEFAULTS,
};

pub static MARQUEE_SLOTS: ShellSlots = ShellSlots {
    slots: &[
        Slot { id: "main", name: "Bottom right, big", size: Size::Large },
        Slot { id: "under", name: "Below the clock, small", size: Size::Small },
        Slot { id: "chips", name: "Top left, small", size: Size::Small },
        Slot { id: "side", name: "Bottom, beside the clock, big", size: Size::Large },
    ],
    defaults: DEFAULTS,
};

pub static REACTOR: Spec = Spec { id: "reactor", slots: &REACTOR_SLOTS };
pub static MEADOW: Spec = Spec { id: "meadow", slots: &MEADOW_SLOTS };
pub static MARQUEE: Spec = Spec { id: "marquee", slots: &MARQUEE_SLOTS };

pub fn reactor() -> Box<dyn Screen> {
    Box::new(MenuShell::new(&REACTOR))
}

pub fn meadow() -> Box<dyn Screen> {
    Box::new(MenuShell::new(&MEADOW))
}

pub fn marquee() -> Box<dyn Screen> {
    Box::new(MenuShell::new(&MARQUEE))
}

/// What a focus id names on a menu shell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Target {
    Row(usize),
    Tile(usize, usize),
    Settings,
    Network,
    Other,
}

fn target(shell: &str, item: &str) -> Target {
    if let Some(rest) = item.strip_prefix("tile-") {
        let tile = rest.split_once('-').and_then(|(r, c)| Some((r.parse().ok()?, c.parse().ok()?)));
        return tile.map_or(Target::Other, |(r, c)| Target::Tile(r, c));
    }
    let Some(rest) = item.strip_prefix(shell).and_then(|r| r.strip_prefix('-')) else { return Target::Other };
    match rest {
        "settings" => Target::Settings,
        "network" => Target::Network,
        _ => rest.strip_prefix("row-").and_then(|r| r.parse().ok()).map_or(Target::Other, Target::Row),
    }
}

struct MenuShell {
    spec: &'static Spec,
    /// The rows as shown (no Settings tile, never empty).
    rows: Vec<Row>,
}

impl MenuShell {
    fn new(spec: &'static Spec) -> MenuShell {
        MenuShell { spec, rows: Vec::new() }
    }

    /// The three menu shells share one state: only the home shell writes it.
    fn is_home(&self, ctx: &Ctx) -> bool {
        ctx.shared.home == self.spec.id
    }

    fn show(&mut self, ctx: &mut Ctx) {
        self.rows = shown_rows(&ctx.shared.rows);
        let state = ctx.ui.global::<MenuShellState>();
        state.set_rows(rows_model(ctx.ui, &self.rows));
        state.set_empty(is_empty_home(&self.rows));
        let apps = self.rows.iter().flat_map(|r| &r.tiles).filter(|t| !is_add_app_tile(t)).count();
        state.set_app_count(i32::try_from(apps).unwrap_or(i32::MAX));
        if let Some(w) = &ctx.shared.weather {
            state.set_credit(credit(w).into());
            state.set_weather_label(format!("Weather in {}", w.place).into());
        }
        let layout = Layout::resolve(self.spec.slots, ctx.shared.home_widgets.get(self.spec.id).map(Vec::as_slice));
        state.set_slot_main(layout.in_slot("main").into());
        state.set_slot_under(layout.in_slot("under").into());
        state.set_slot_chips(layout.in_slot("chips").into());
        state.set_slot_side(layout.in_slot("side").into());
        // Each shell's own settings (shell.json `options`, chosen in Themes).
        let shared = &ctx.shared;
        state.set_reactor_glow(shared.shell_option("reactor", "glow") != "off");
        state.set_meadow_hills(shared.shell_option("meadow", "hills") != "off");
        state.set_marquee_app_light(shared.shell_option("marquee", "light") != "accent");
        // The rows may have changed. Settings is the entry after the last row,
        // so its place moves with their number; a row on show may be gone.
        let last = self.rows.len().saturating_sub(1) as i32;
        let focused = ctx.ui.global::<Focus>().get_focused();
        if target(self.spec.id, &focused) == Target::Settings {
            self.point_at(ctx, Target::Settings);
        } else if state.get_active_row() > last {
            self.point_at(ctx, Target::Row(last as usize));
        } else {
            self.feature(ctx);
        }
    }

    /// The backdrop's app: the focused one, else the row's first.
    fn feature(&self, ctx: &Ctx) {
        let state = ctx.ui.global::<MenuShellState>();
        let row = usize::try_from(state.get_active_row()).unwrap_or(0);
        let col = usize::try_from(state.get_active_col()).unwrap_or(0);
        let tile = state.get_rows().row_data(row).and_then(|r| r.tiles.row_data(col).or_else(|| r.tiles.row_data(0)));
        state.set_feature(tile.unwrap_or_default());
    }

    /// Updates the state for the item that has (or is about to get) the focus.
    fn point_at(&self, ctx: &Ctx, at: Target) {
        let state = ctx.ui.global::<MenuShellState>();
        let rows = self.rows.len() as i32;
        match at {
            Target::Row(r) => {
                state.set_active_row(r as i32);
                state.set_active_col(-1);
                state.set_menu_index(r as i32);
                state.set_on_menu(true);
            }
            Target::Tile(r, c) => {
                state.set_active_row(r as i32);
                state.set_active_col(c as i32);
                state.set_menu_index(r as i32);
                state.set_on_menu(false);
            }
            Target::Settings => {
                state.set_active_col(-1);
                state.set_menu_index(rows);
                state.set_on_menu(true);
            }
            Target::Network | Target::Other => {
                state.set_active_col(-1);
                state.set_on_menu(false);
            }
        }
        self.feature(ctx);
    }
}

impl Screen for MenuShell {
    fn enter(&mut self, ctx: &mut Ctx, _view: &str) {
        self.show(ctx);
        self.point_at(ctx, Target::Row(0));
    }

    fn data_changed(&mut self, ctx: &mut Ctx) {
        if self.is_home(ctx) {
            self.show(ctx);
        }
    }

    fn skin_changed(&mut self, ctx: &mut Ctx, _look: &crate::skin::Look) {
        // Rows carry tile colours that depend on the skin (plain tiles).
        if self.is_home(ctx) {
            self.show(ctx);
        }
    }

    fn focus_changed(&mut self, ctx: &mut Ctx, item: &str) {
        self.point_at(ctx, target(self.spec.id, item));
    }

    fn select(&mut self, ctx: &mut Ctx, item: &str) {
        match target(self.spec.id, item) {
            Target::Row(r) => {
                if self.rows.get(r).is_some_and(|row| !row.tiles.is_empty()) {
                    ctx.focus_item(&format!("tile-{r}-0"));
                }
            }
            Target::Tile(r, c) => {
                if let Some(tile) = self.rows.get(r).and_then(|row| row.tiles.get(c)).cloned() {
                    ctx.open_tile(&tile);
                }
            }
            Target::Settings => ctx.open("settings", ""),
            Target::Network => ctx.open("network", ""),
            Target::Other => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn focus_ids_name_rows_tiles_and_the_shell_buttons() {
        assert_eq!(target("reactor", "reactor-row-2"), Target::Row(2));
        assert_eq!(target("reactor", "tile-1-4"), Target::Tile(1, 4));
        assert_eq!(target("meadow", "meadow-settings"), Target::Settings);
        assert_eq!(target("marquee", "marquee-network"), Target::Network);
    }

    #[test]
    fn another_shells_ids_and_broken_ids_name_nothing() {
        assert_eq!(target("reactor", "meadow-row-0"), Target::Other);
        assert_eq!(target("reactor", "reactor-row-x"), Target::Other);
        assert_eq!(target("reactor", "tile-1"), Target::Other);
        assert_eq!(target("reactor", "reactorsettings"), Target::Other);
    }

    /// Every opaque app colour a tile can carry, read from `ui/tokens.slint`
    /// so the list never goes stale: the colours people can pick in Icons
    /// (`tile-swatches`) and the sample apps' faces (`sample-tile-1..3`).
    fn app_colours() -> Vec<launcher_core::skin::HexColor> {
        use launcher_core::skin::HexColor;
        let tokens = include_str!("../../../ui/tokens.slint");
        let swatches = tokens.split("tile-swatches:").nth(1).and_then(|s| s.split(']').next()).expect("tile-swatches");
        let mut out: Vec<HexColor> =
            swatches.split(',').filter_map(|c| HexColor::parse(c.trim().trim_start_matches('[').trim())).collect();
        for name in ["sample-tile-1:", "sample-tile-2:", "sample-tile-3:"] {
            let value = tokens.split(name).nth(1).and_then(|s| s.split(';').next()).expect(name);
            out.push(HexColor::parse(value.trim()).expect("a sample colour"));
        }
        assert!(out.len() >= 15, "the tile colours were not all read from tokens.slint");
        out
    }

    /// A monogram plate: the app's colour at `MenuShellTokens.monogram-tint`
    /// over the skin's strong surface.
    fn plate(
        face: &launcher_core::skin::HexColor,
        strong: &launcher_core::skin::HexColor,
    ) -> launcher_core::skin::HexColor {
        const TINT: f64 = 0.18; // MenuShellTokens.monogram-tint
        let ((fr, fg, fb), (br, bg, bb)) = (face.rgb(), strong.rgb());
        let mix = |f: u8, b: u8| (f64::from(f) * TINT + f64::from(b) * (1.0 - TINT)).round() as u8;
        launcher_core::skin::HexColor::parse(&format!("#{:02x}{:02x}{:02x}", mix(fr, br), mix(fg, bg), mix(fb, bb)))
            .expect("a colour")
    }

    /// Monogram placeholders (ui/screens/menu-shell/placeholder.slint): the
    /// app's colour at `MenuShellTokens.monogram-tint` over the skin's strong
    /// surface, the letters in the skin's text colour. They must read at 7:1
    /// in every built-in skin, whatever the app's colour (the tile colours
    /// people can pick, and the sample's white and purple).
    #[test]
    fn monogram_letters_read_on_every_app_colour() {
        use launcher_core::theme::shells::{safe_skin, shells};
        let mut failed = Vec::new();
        for shell in shells() {
            let c = safe_skin(&shell.id).colors;
            for face in app_colours() {
                let ratio = c.text.contrast(&plate(&face, &c.surface_strong));
                println!("{} {}: {ratio:.2}:1", shell.id, face.as_str());
                if ratio < 7.0 {
                    failed.push(format!("{}: text on {} is {ratio:.2}:1", shell.id, face.as_str()));
                }
            }
        }
        assert!(failed.is_empty(), "{}", failed.join("\n"));
    }

    /// The focus ring on every tile colour (redesign §6; CLAUDE.md rule 8),
    /// in every built-in skin and on the system screens with each skin's
    /// accent. The ring sits a gap away from the item, so the gap shows what
    /// the tile stands on (the background or a surface). The ring stands out
    /// from a tile when it differs from the tile's colour by 3:1, or when the
    /// gap does (the ring is 3:1 on every surface: `palette_table` in
    /// launcher-core). Tile colours: every app colour, its monogram plate and,
    /// in Big & Clear, the accent fill of its focused tile.
    /// `cargo test -p tenfoot-ui ring_shows -- --nocapture` prints the table.
    #[test]
    fn ring_shows_on_every_tile_colour() {
        use launcher_core::theme::shells::{safe_skin, shells};
        use launcher_core::theme::system::{RING_CONTRAST, accent_ring, ring_neighbours, system_palette};
        let mut looks = Vec::new();
        for shell in shells() {
            let skin = safe_skin(&shell.id);
            let ring = accent_ring(&skin.colors.accent, &skin.colors);
            looks.push((skin.name.clone(), skin.colors.clone(), ring, shell.id == "big-clear"));
            let system = system_palette(&skin.colors.accent);
            let ring = system.accent.clone();
            looks.push((format!("Neutral + {}", skin.name), system, ring, false));
        }
        let mut failed = Vec::new();
        let mut lowest = f64::MAX;
        for (look, c, ring, fill_swap) in looks {
            let mut tiles: Vec<(String, launcher_core::skin::HexColor)> = Vec::new();
            for face in app_colours() {
                tiles.push((format!("monogram on {}", face.as_str()), plate(&face, &c.surface_strong)));
                tiles.push((face.as_str().to_string(), face));
            }
            if fill_swap {
                tiles.push(("the focused accent fill".into(), c.accent.clone()));
            }
            // A light skin (Meadow) never puts a focusable item on its sky,
            // only on its surfaces (tests/menu_shells.rs `meadow_ring_sits_on_surfaces`).
            let light = c.text.luminance() < c.background.luminance();
            let gaps: Vec<_> = ring_neighbours(&c).into_iter().skip(usize::from(light)).collect();
            for (what, tile) in &tiles {
                for gap in &gaps {
                    let best = ring.contrast(tile).max(gap.contrast(tile));
                    lowest = lowest.min(best);
                    if best < RING_CONTRAST {
                        failed.push(format!(
                            "{look}: the ring {} on {what} over {}: ring {:.2}:1, gap {:.2}:1",
                            ring.as_str(),
                            gap.as_str(),
                            ring.contrast(tile),
                            gap.contrast(tile)
                        ));
                    }
                }
            }
        }
        println!("ring on tiles: the weakest separation is {lowest:.2}:1");
        assert!(failed.is_empty(), "{}", failed.join("\n"));
    }

    #[test]
    fn every_shell_offers_every_widget_a_place() {
        for spec in [&REACTOR, &MEADOW, &MARQUEE] {
            for (widget, slot) in spec.slots.defaults {
                assert!(spec.slots.slots.iter().any(|s| s.id == *slot), "{}: {widget} in {slot}", spec.id);
            }
        }
    }
}
