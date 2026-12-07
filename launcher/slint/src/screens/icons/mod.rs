//! Icons (launcher/ui/src/settings/icons/): choose, preview and reset tile
//! icons. PLACEHOLDER from Wave 1; owns ui/screens/icons/ and this folder.
//!
//! Focus ids: "icons-<row id>-<tile id>", "icons-back".

use slint::ComponentHandle;

use super::{Ctx, Screen};
use crate::IconsState;

pub fn make() -> Box<dyn Screen> {
    Box::new(Icons)
}

struct Icons;

impl Screen for Icons {
    fn select(&mut self, ctx: &mut Ctx, item: &str) {
        if item == "icons-back" {
            ctx.close();
        } else {
            ctx.ui.global::<IconsState>().set_chosen(item.into());
            ctx.notice("Changing a tile's picture is not built yet.");
        }
    }
}
