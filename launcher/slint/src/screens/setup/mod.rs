//! The setup wizard (launcher/ui/src/setup/): nine steps. PLACEHOLDER from
//! Wave 1 (a frame with Back / Next); owns ui/screens/setup/ and this folder.
//! Suggested split for Wave 2: one file per step under `steps/` here and in
//! ui/screens/setup/steps/.
//!
//! Views: the step ids below. Focus ids: "setup-next", "setup-back", "setup-steps".

use slint::ComponentHandle;

use super::{Ctx, Screen};
use crate::SetupState;

/// The steps in order, with their titles.
const STEPS: [(&str, &str); 9] = [
    ("welcome", "Welcome"),
    ("systemCheck", "System check"),
    ("inputTest", "Remote and controller"),
    ("weather", "Weather"),
    ("apps", "Apps"),
    ("signIn", "Sign in"),
    ("look", "Look"),
    ("startup", "Starting up"),
    ("finalCheck", "Final check"),
];

pub const VIEWS: &[&str] =
    &["welcome", "systemCheck", "inputTest", "weather", "apps", "signIn", "look", "startup", "finalCheck"];

pub fn make() -> Box<dyn Screen> {
    Box::new(Setup::default())
}

#[derive(Default)]
struct Setup {
    step: usize,
}

impl Setup {
    fn show(&self, ctx: &mut Ctx) {
        let state = ctx.ui.global::<SetupState>();
        let (id, title) = STEPS[self.step];
        state.set_step(id.into());
        state.set_step_title(title.into());
        state.set_progress(format!("Step {} of {}", self.step + 1, STEPS.len()).into());
        state.set_first(self.step == 0);
        state.set_last(self.step + 1 == STEPS.len());
    }
}

impl Screen for Setup {
    fn enter(&mut self, ctx: &mut Ctx, view: &str) {
        self.step = STEPS.iter().position(|(id, _)| *id == view).unwrap_or(0);
        self.show(ctx);
    }

    fn select(&mut self, ctx: &mut Ctx, item: &str) {
        match item {
            "setup-next" if self.step + 1 < STEPS.len() => {
                self.step += 1;
                self.show(ctx);
                ctx.focus_item("setup-next");
            }
            "setup-next" => ctx.home(),
            "setup-back" if self.step > 0 => {
                self.step -= 1;
                self.show(ctx);
                ctx.focus_item("setup-next");
            }
            "setup-steps" => ctx.notice("The list of steps is not built yet."),
            _ => {}
        }
    }
}
