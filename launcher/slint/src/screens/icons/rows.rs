//! Settings > Tiles' list of rows and a row's own view.

use super::*;

impl Icons {
    /// A row of Settings > Tiles' list: its own view, with the row actions.
    pub(super) fn open_row(&mut self, ctx: &mut Ctx, at: usize) {
        let Some(id) = ctx.shared.rows.get(at).map(|r| r.id.clone()) else { return };
        self.tile_id = None;
        self.row_id = Some(id);
        self.show_row(ctx);
        self.go(ctx, View::Row);
    }

    /// Back to the list of tiles and rows, the focus on the row just used.
    pub(super) fn back_to_rows(&mut self, ctx: &mut Ctx) {
        let at = self.row_id.as_deref().and_then(|id| ctx.shared.rows.iter().position(|r| r.id == id));
        self.go(ctx, View::Tiles);
        ctx.focus_item(&at.map_or_else(|| ADD_ROW.to_string(), |i| format!("{ROWS_ITEM}{i}")));
    }

    /// The items about a row (from a tile's menu or the list of rows) and
    /// the list's own: they need no tile. True when `item` was one of them.
    pub(super) fn select_row_item(&mut self, ctx: &mut Ctx, item: &str) -> bool {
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
            RENAME_ROW => {
                let initial = self.row(ctx).map(|r| r.title.clone()).unwrap_or_default();
                ctx.request_text(TextRequest {
                    key: RENAME_ROW.into(),
                    mode: TextMode::Text,
                    title: "Name of the row".into(),
                    initial,
                    max_len: None,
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
                if self.tile_id.is_none() && self.from_home {
                    ctx.send(UiMessage::RemoveRow { row_id });
                    ctx.close();
                    return true;
                }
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

    /// Asks for a new row's name ("A new row", the home screen's Add a row).
    pub(super) fn new_row_name(&self, ctx: &mut Ctx) {
        ctx.request_text(TextRequest {
            key: NEW_ROW.into(),
            mode: TextMode::Text,
            title: "Name of the new row".into(),
            initial: String::new(),
            max_len: None,
        });
    }
}
