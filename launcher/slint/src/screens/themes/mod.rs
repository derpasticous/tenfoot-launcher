//! Themes (launcher/ui/src/settings/themes/): shell picker, colour editor,
//! live preview, theme codes. PLACEHOLDER from Wave 1; owns
//! ui/screens/themes/ and this folder.
//!
//! Focus ids: "themes-shell-<shell id>", "themes-back".

use launcher_core::protocol::{ThemeRequest, UiMessage};
use slint::ComponentHandle;

use super::{Ctx, Screen};
use crate::ThemesState;

pub fn make() -> Box<dyn Screen> {
    Box::new(Themes)
}

struct Themes;

impl Screen for Themes {
    fn enter(&mut self, ctx: &mut Ctx, _view: &str) {
        ctx.ui.global::<ThemesState>().set_active_shell(ctx.shared.home.as_str().into());
    }

    fn select(&mut self, ctx: &mut Ctx, item: &str) {
        if item == "themes-back" {
            ctx.close();
        } else if let Some(shell) = item.strip_prefix("themes-shell-") {
            ctx.send(UiMessage::Theme(ThemeRequest::Shell { shell: shell.into() }));
            ctx.ui.global::<ThemesState>().set_active_shell(shell.into());
        }
    }
}
