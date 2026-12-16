//! Cinematic Dusk: the owner's Cinematic Dusk design (the picture they
//! approved, `stitch-later/06-cinematic-dusk-TARGET.png`). Owns
//! ui/screens/cinematic-dusk/ and this folder.
//!
//! The four painted cards are the person's rows (the paintings start again
//! after the fourth). OK opens a row: its apps come as the same cards in the
//! same place, under the row's name; Back goes back to the rows. The line
//! under the heading says what plays, or how many apps the row has.
//!
//! Keys: Left and Right go along the cards and stay at the ends; Up goes to
//! Settings (Left from there to the network status, when it is placed in a
//! slot), Down comes back to the card; Menu on a row or an app opens its
//! menu. Home goes to the first row's card.
//!
//! Focus ids: [`row_id`] for a row, "tile-<row>-<col>" for the open row's
//! apps (rows as shown: the Recently used row when it is on, then the
//! person's rows, without the Settings tile; the first of the person's rows
//! ends in "Add an app"), [`SETTINGS`] and [`NETWORK`]. Without any apps the
//! only card is "Add an app" itself.

use launcher_core::protocol::Action;
use slint::{ComponentHandle, Model, ModelRc, VecModel};

use super::living_room::{is_empty_home, shown_rows};
use super::{Ctx, Screen, now_playing};
use crate::core::widgets::{Layout, ShellSlots, Size, Slot};
use crate::data::{Row, TileAction, rows_model};
use crate::{CinematicDuskState, DuskCard};

pub const ID: &str = "cinematic-dusk";
pub const SETTINGS: &str = "cinematic-dusk-settings";
pub const NETWORK: &str = "cinematic-dusk-network";
const ROW: &str = "cinematic-dusk-row-";
/// Back from an open row goes to the rows.
const BACK_KEY: &str = "cinematic-dusk";
/// The heading over the rows, from the design.
const HEADING: &str = "TONIGHT";

/// The clock at the top left and the weather beside it (the owner's
/// design); the date and the network status are off.
pub static SLOTS: ShellSlots = ShellSlots {
    slots: &[
        Slot { id: "clock", name: "Top left, big", size: Size::Large },
        Slot { id: "line", name: "Top left, beside the clock", size: Size::Small },
    ],
    defaults: &[("clock", "clock"), ("weather", "line")],
};

pub fn make() -> Box<dyn Screen> {
    Box::new(CinematicDusk::default())
}

/// The card of row `r`.
pub fn row_id(r: usize) -> String {
    format!("{ROW}{r}")
}

fn tile_id(r: usize, c: usize) -> String {
    format!("tile-{r}-{c}")
}

/// What a focus id names on Cinematic Dusk.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Target {
    Row(usize),
    App(usize, usize),
    Settings,
    Network,
    #[default]
    Other,
}

fn target(item: &str) -> Target {
    match item {
        SETTINGS => Target::Settings,
        NETWORK => Target::Network,
        _ => {
            if let Some(r) = item.strip_prefix(ROW).and_then(|r| r.parse().ok()) {
                return Target::Row(r);
            }
            item.strip_prefix("tile-")
                .and_then(|rest| rest.split_once('-'))
                .and_then(|(r, c)| Some(Target::App(r.parse().ok()?, c.parse().ok()?)))
                .unwrap_or(Target::Other)
        }
    }
}

/// "1 app", "5 apps": the apps only, "Add an app" is not one.
fn count(row: &Row) -> String {
    match row.tiles.iter().filter(|t| t.action == TileAction::App).count() {
        0 => "No apps yet".to_string(),
        1 => "1 app".to_string(),
        n => format!("{n} apps"),
    }
}

#[derive(Default)]
struct CinematicDusk {
    /// The rows as shown.
    rows: Vec<Row>,
    /// The open row, by its place and its id (rows may move while it is open).
    open: Option<(usize, String)>,
    /// The card the focus was last on, among the rows and in the open row.
    last_row: usize,
    last_app: usize,
    /// Where the focus is.
    at: Target,
    /// Another screen or an app is on top: the item to come back to. While
    /// it is set, the focus the core moves meanwhile is not remembered.
    away: Option<String>,
    /// Back is taken while a row is open.
    back_taken: bool,
}

impl CinematicDusk {
    fn layout(ctx: &Ctx) -> Layout {
        Layout::resolve(&SLOTS, ctx.shared.home_widgets.get(ID).map(Vec::as_slice))
    }

    fn is_home(ctx: &Ctx) -> bool {
        ctx.shared.home == ID
    }

    /// The row whose apps the cards show: the open one, or the only one
    /// there is before any app was added ("Add an app").
    fn apps_of(&self) -> Option<usize> {
        self.open.as_ref().map(|(r, _)| *r).or_else(|| is_empty_home(&self.rows).then_some(0))
    }

    /// How many cards there are.
    fn len(&self) -> usize {
        self.apps_of().map_or(self.rows.len(), |r| self.rows[r].tiles.len())
    }

    /// The id of card `i`.
    fn card(&self, i: usize) -> String {
        let i = i.min(self.len().saturating_sub(1));
        self.apps_of().map_or_else(|| row_id(i), |r| tile_id(r, i))
    }

    /// The card the focus was last on.
    fn last_card(&self) -> String {
        self.card(if self.apps_of().is_some() { self.last_app } else { self.last_row })
    }

    fn show(&mut self, ctx: &mut Ctx) {
        self.rows = shown_rows(&ctx.shared.home_rows());
        // The open row may have moved, or be gone.
        if let Some((_, id)) = self.open.take() {
            match self.rows.iter().position(|r| r.id == id) {
                Some(r) => {
                    self.last_row = r;
                    self.open = Some((r, id));
                }
                None => self.release_back(ctx),
            }
        }
        self.last_row = self.last_row.min(self.rows.len().saturating_sub(1));
        let state = ctx.ui.global::<CinematicDuskState>();
        if let Some(w) = &ctx.shared.weather {
            state.set_weather_label(format!("Weather in {}", w.place).into());
            state.set_weather_words(w.now.description.as_str().into());
        }
        let layout = Self::layout(ctx);
        state.set_slot_clock(layout.in_slot("clock").into());
        state.set_slot_line(layout.in_slot("line").into());
        self.show_cards(ctx);
    }

    /// The rows as cards, or the open row's apps.
    fn show_cards(&self, ctx: &Ctx) {
        let cards: Vec<DuskCard> = match self.apps_of() {
            None => self
                .rows
                .iter()
                .enumerate()
                .map(|(r, row)| DuskCard {
                    fid: row_id(r).into(),
                    name: row.title.as_str().into(),
                    label: format!("{}, {}", row.title, count(row)).into(),
                    art: r as i32,
                    app: false,
                    data: Default::default(),
                })
                .collect(),
            Some(r) => {
                let row = &self.rows[r];
                let model = rows_model(ctx.ui, std::slice::from_ref(row));
                let data = model.row_data(0).map(|d| d.tiles).unwrap_or_default();
                row.tiles
                    .iter()
                    .enumerate()
                    .map(|(c, t)| DuskCard {
                        fid: tile_id(r, c).into(),
                        name: t.name.as_str().into(),
                        label: if t.running { format!("{}, still open", t.name) } else { t.name.clone() }.into(),
                        // The row's own painting first, then the next ones.
                        art: (r + c) as i32,
                        app: true,
                        data: data.row_data(c).unwrap_or_default(),
                    })
                    .collect()
            }
        };
        let state = ctx.ui.global::<CinematicDuskState>();
        let heading = self.open.as_ref().map(|(r, _)| self.rows[*r].title.to_uppercase());
        state.set_heading(heading.as_deref().unwrap_or(HEADING).into());
        state.set_opened(self.open.is_some());
        state.set_cards(ModelRc::new(VecModel::from(cards)));
        self.point_at(ctx);
    }

    /// The focused card and the line under the heading.
    fn point_at(&self, ctx: &Ctx) {
        let state = ctx.ui.global::<CinematicDuskState>();
        state.set_active(match self.at {
            Target::Row(i) | Target::App(_, i) => i as i32,
            _ => -1,
        });
        let row = self.apps_of().unwrap_or(self.last_row);
        state.set_line(self.rows.get(row).map(count).unwrap_or_default().into());
    }

    /// The rows again, after a row was open.
    fn close_row(&mut self, ctx: &mut Ctx) {
        self.release_back(ctx);
        if self.open.take().is_some() {
            self.at = Target::Row(self.last_row);
            self.show_cards(ctx);
        }
    }

    fn release_back(&mut self, ctx: &mut Ctx) {
        if self.back_taken {
            self.back_taken = false;
            ctx.pop_back(BACK_KEY);
        }
    }
}

impl Screen for CinematicDusk {
    fn enter(&mut self, ctx: &mut Ctx, view: &str) {
        now_playing::enter(ctx, view);
        self.open = None;
        self.last_row = 0;
        self.last_app = 0;
        self.at = Target::Row(0);
        self.away = None;
        self.show(ctx);
    }

    fn leave(&mut self, ctx: &mut Ctx) {
        self.release_back(ctx);
    }

    fn data_changed(&mut self, ctx: &mut Ctx) {
        if Self::is_home(ctx) {
            self.show(ctx);
        }
    }

    fn skin_changed(&mut self, ctx: &mut Ctx, _look: &crate::skin::Look) {
        // The apps' pictures carry colours that depend on the skin.
        if Self::is_home(ctx) {
            self.show(ctx);
        }
    }

    /// Home: the rows, from the first card.
    fn home(&mut self, ctx: &mut Ctx) -> bool {
        self.away = None;
        self.last_row = 0;
        self.last_app = 0;
        self.close_row(ctx);
        self.at = Target::Row(0);
        self.point_at(ctx);
        false
    }

    fn focus_changed(&mut self, ctx: &mut Ctx, item: &str) {
        // Moved by the core while something else is on top.
        if self.away.is_some() {
            return;
        }
        self.at = target(item);
        match self.at {
            Target::Row(r) => self.last_row = r,
            Target::App(_, c) => self.last_app = c,
            _ => {}
        }
        self.point_at(ctx);
    }

    fn back(&mut self, ctx: &mut Ctx, key: &str) {
        if key == BACK_KEY {
            self.close_row(ctx);
            ctx.focus_item(&self.last_card());
        }
    }

    fn arrow(&mut self, ctx: &mut Ctx, from: &str, action: Action) -> Option<String> {
        // A key: the viewer is back on this page.
        self.away = None;
        let network = Self::layout(ctx).get("network").is_some_and(|p| p.on);
        Some(match (target(from), action) {
            (Target::Row(i) | Target::App(_, i), Action::Left) => self.card(i.saturating_sub(1)),
            (Target::Row(i) | Target::App(_, i), Action::Right) => self.card(i + 1),
            (Target::Row(_) | Target::App(..), Action::Up) => SETTINGS.to_string(),
            (Target::Settings, Action::Left) if network => NETWORK.to_string(),
            (Target::Network, Action::Right) => SETTINGS.to_string(),
            (Target::Settings | Target::Network, Action::Down) => self.last_card(),
            (Target::Other, _) => return None,
            _ => from.to_string(),
        })
    }

    fn return_focus(&mut self, _ctx: &mut Ctx) -> Option<String> {
        self.away.take()
    }

    fn menu(&mut self, ctx: &mut Ctx, focused: &str) {
        match target(focused) {
            // One of the person's own rows, not the automatic one.
            Target::Row(r) => {
                let Some(id) = self.rows.get(r).map(|row| row.id.clone()) else { return };
                if !ctx.shared.rows.iter().any(|row| row.id == id) {
                    return;
                }
                ctx.open_row_menu(&id);
            }
            Target::App(r, c)
                if self.rows.get(r).and_then(|row| row.tiles.get(c)).is_some_and(|t| t.action == TileAction::App) =>
            {
                super::tile_menu(ctx, &self.rows, (r, c));
            }
            _ => return,
        }
        self.away = Some(focused.to_string());
    }

    fn select(&mut self, ctx: &mut Ctx, item: &str) {
        self.away = None;
        match target(item) {
            Target::Row(r) => {
                let Some(id) = self.rows.get(r).map(|row| row.id.clone()) else { return };
                self.last_row = r;
                self.last_app = 0;
                self.open = Some((r, id));
                self.at = Target::App(r, 0);
                if !self.back_taken {
                    self.back_taken = true;
                    ctx.push_back(BACK_KEY);
                }
                self.show_cards(ctx);
                ctx.focus_item(&tile_id(r, 0));
                return;
            }
            Target::App(r, c) => {
                let Some(tile) = self.rows.get(r).and_then(|row| row.tiles.get(c)).cloned() else { return };
                ctx.open_tile(&tile);
            }
            Target::Settings => ctx.open("settings", ""),
            Target::Network => ctx.open("network", ""),
            Target::Other => return,
        }
        self.away = Some(item.to_string());
    }
}

#[cfg(test)]
mod tests {
    use super::super::living_room::is_add_app_tile;
    use super::*;
    use crate::data::sample_rows;

    #[test]
    fn focus_ids_name_rows_apps_and_the_buttons() {
        assert_eq!(target(&row_id(3)), Target::Row(3));
        assert_eq!(target("tile-2-5"), Target::App(2, 5));
        assert_eq!(target(SETTINGS), Target::Settings);
        assert_eq!(target(NETWORK), Target::Network);
        assert_eq!(target("tile-x-1"), Target::Other);
        assert_eq!(target("cinematic-dusk-row-x"), Target::Other);
    }

    #[test]
    fn a_row_says_how_many_apps_it_has() {
        let rows = shown_rows(&sample_rows());
        let add = rows.iter().flat_map(|r| &r.tiles).find(|t| is_add_app_tile(t)).expect("a row offers it").clone();
        let mut row = rows[0].clone();
        let apps = row.tiles.len();
        row.tiles.push(add);
        assert_eq!(count(&row), format!("{apps} apps"), "Add an app is not one");
        row.tiles.truncate(1);
        assert_eq!(count(&row), "1 app");
        row.tiles.clear();
        assert_eq!(count(&row), "No apps yet");
    }

    #[test]
    fn the_top_is_the_owners() {
        let layout = Layout::resolve(&SLOTS, None);
        assert_eq!(["clock", "line"].map(|s| layout.in_slot(s)), ["clock", "weather"]);
    }
}
