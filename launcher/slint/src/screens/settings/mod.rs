//! Settings (launcher/ui/src/settings/Settings.tsx and general/), behind the
//! 4-digit code. PLACEHOLDER from Wave 1 (the code gate, the list, an empty
//! General); owns ui/screens/settings/ and this folder.
//!
//! Views: "code" (the start), "list", "general". "code-then-themes" opens the
//! colours screen once the code is right (the home screen's Themes tile).

use launcher_core::protocol::Action;
use slint::ComponentHandle;

use super::{Ctx, Screen};
use crate::SettingsState;
use crate::core::input::digit_of;

pub const VIEWS: &[&str] = &["code", "list", "general"];

const CODE_LENGTH: usize = 4;
const GENERAL: &str = "general";

pub fn make() -> Box<dyn Screen> {
    Box::new(Settings::default())
}

#[derive(Default)]
struct Settings {
    typed: String,
    /// Where to go once the code is right ("list" or "themes").
    then: String,
}

impl Settings {
    fn show(&self, ctx: &mut Ctx, view: &str) {
        let state = ctx.ui.global::<SettingsState>();
        state.set_view(view.into());
        state.set_typed(self.typed.len() as i32);
    }

    fn type_digit(&mut self, ctx: &mut Ctx, digit: char) {
        if self.typed.len() >= CODE_LENGTH {
            return;
        }
        self.typed.push(digit);
        ctx.ui.global::<SettingsState>().set_message("".into());
        if self.typed.len() < CODE_LENGTH {
            self.show(ctx, "code");
            return;
        }
        let ok = match &ctx.shared.admin_code_hash {
            // No code set yet (setup sets it): settings opens.
            None => true,
            Some(stored) => launcher_core::admin::code_matches(stored, &self.typed),
        };
        self.typed.clear();
        if !ok {
            ctx.ui.global::<SettingsState>().set_message("That code is not right. Please try again.".into());
            self.show(ctx, "code");
            return;
        }
        if self.then == "themes" {
            self.show(ctx, "list");
            ctx.open("themes", "");
        } else {
            self.show(ctx, "list");
        }
    }
}

impl Screen for Settings {
    fn enter(&mut self, ctx: &mut Ctx, view: &str) {
        self.typed.clear();
        ctx.ui.global::<SettingsState>().set_message("".into());
        self.then = if view == "code-then-themes" { "themes".into() } else { "list".into() };
        match view {
            "list" => self.show(ctx, "list"),
            GENERAL => {
                self.show(ctx, GENERAL);
                ctx.push_back(GENERAL);
            }
            _ => self.show(ctx, "code"),
        }
    }

    fn select(&mut self, ctx: &mut Ctx, item: &str) {
        if let Some(d) = item.strip_prefix("key-").and_then(|d| d.chars().next()).filter(char::is_ascii_digit) {
            self.type_digit(ctx, d);
            return;
        }
        match item {
            "key-erase" => {
                self.typed.pop();
                self.show(ctx, "code");
            }
            "key-leave" | "section-home" => ctx.home(),
            "section-general" => {
                self.show(ctx, GENERAL);
                ctx.push_back(GENERAL);
                ctx.focus_item("general-back");
            }
            "section-icons" => ctx.open("icons", ""),
            "section-themes" => ctx.open("themes", ""),
            "section-setup" => ctx.open("setup", ""),
            "general-back" => self.back(ctx, GENERAL),
            _ => {}
        }
    }

    fn back(&mut self, ctx: &mut Ctx, key: &str) {
        if key == GENERAL {
            ctx.pop_back(GENERAL);
            self.show(ctx, "list");
            ctx.focus_item("section-general");
        }
    }

    fn action(&mut self, ctx: &mut Ctx, action: Action) {
        let on_code = ctx.ui.global::<SettingsState>().get_view() == "code";
        if let Some(d) = digit_of(action).filter(|_| on_code) {
            self.type_digit(ctx, char::from(b'0' + d));
        }
    }
}
