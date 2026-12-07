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

use super::living_room::{credit, shown_rows};
use super::{Ctx, Screen};
use crate::MenuShellState;
use crate::core::widgets::{Layout, ShellSlots, Size, Slot};
use crate::data::{Row, rows_model};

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
        Slot { id: "chips", name: "Bottom bar, small", size: Size::Small },
        Slot { id: "side", name: "Side of the panel, big", size: Size::Large },
    ],
    defaults: DEFAULTS,
};

pub static MARQUEE_SLOTS: ShellSlots = ShellSlots {
    slots: &[
        Slot { id: "main", name: "Top right, big", size: Size::Large },
        Slot { id: "under", name: "Below it, small", size: Size::Small },
        Slot { id: "chips", name: "Top left, small", size: Size::Small },
        Slot { id: "side", name: "Bottom right, big", size: Size::Large },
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
        // The rows may have shrunk: keep the row on show among them.
        let last = self.rows.len().saturating_sub(1) as i32;
        if state.get_active_row() > last {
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

    #[test]
    fn every_shell_offers_every_widget_a_place() {
        for spec in [&REACTOR, &MEADOW, &MARQUEE] {
            for (widget, slot) in spec.slots.defaults {
                assert!(spec.slots.slots.iter().any(|s| s.id == *slot), "{}: {widget} in {slot}", spec.id);
            }
        }
    }
}
