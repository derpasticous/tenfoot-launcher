//! Step 9: the look (shell and its theme; setup/steps/Look.tsx) and the
//! on-screen keyboard (`uiSettings`, stored by the daemon at once). Each
//! shell is shown as a small still preview in its own skin colours.
//! `setLook` makes the daemon switch the shell (it answers with `skin` and
//! `display`), so the wizard itself becomes the live preview. The text size
//! has its own step ("textSize"); `setLook` keeps the size in use.

use launcher_core::protocol::{SetupRequest, UiMessage};
use launcher_core::theme::safe_skin;

use super::{Show, Step};
use crate::core::keyboard;
use crate::screens::setup::progress::LookChoice;
use crate::screens::setup::wiz::{Wiz, model, strings};
use crate::skin::color;
use crate::{SetupChoice, SetupPreview};

/// The shells, in the order of the shell list (launcher_core::theme::shells).
const SHELLS: [&str; 5] = ["living-room", "big-clear", "reactor", "meadow", "marquee"];

fn shell_name(id: &str) -> String {
    launcher_core::theme::find_shell(id).map_or_else(|| id.to_string(), |s| s.name)
}

/// `keyboard`: the choice just made, shown before the daemon confirms it.
#[derive(Default)]
pub struct Look {
    keyboard: Option<launcher_core::config::OnScreenKeyboard>,
}

impl Look {
    /// The saved choice with the text size in use (the "textSize" step may
    /// have changed it since).
    fn current(w_progress: &crate::screens::setup::progress::Progress, text_scale: f64) -> LookChoice {
        let shell = w_progress.look.as_ref().map_or_else(|| SHELLS[0].to_string(), |l| l.shell.clone());
        LookChoice { shell, text_scale }
    }

    fn save(w: &mut Wiz, next: LookChoice) {
        w.request(SetupRequest::SetLook { shell: next.shell.clone(), text_scale: next.text_scale });
        w.update(|p| p.look = Some(next));
    }
}

impl Step for Look {
    fn select(&mut self, w: &mut Wiz, item: &str) {
        let look = Look::current(w.progress, w.ctx.shared.display.text_scale);
        if let Some(shell) = item.strip_prefix("look-") {
            if SHELLS.contains(&shell) {
                Look::save(w, LookChoice { shell: shell.into(), ..look });
            }
        } else if let Some(choice) = item.strip_prefix("keyboard-").and_then(keyboard::from_value) {
            w.send(UiMessage::UiSettings { on_screen_keyboard: Some(choice), home_widgets: None, code_asks: None });
            self.keyboard = Some(choice);
        }
    }

    fn show(&self, s: &Show) {
        s.state.set_intro(strings(&["Choose how the home screen looks and how you type.".into()]));
        let look = Look::current(s.progress, s.shared.display.text_scale);
        let previews = SHELLS
            .iter()
            .map(|id| {
                let skin = safe_skin(id);
                SetupPreview {
                    background: color(&skin.colors.background),
                    tile: color(&skin.colors.surface_strong),
                    text: color(&skin.colors.text),
                    accent: color(&skin.colors.accent),
                    radius: skin.radii.tile as f32,
                }
            })
            .collect();
        s.state.set_previews(model(previews));
        let looks = SHELLS
            .iter()
            .enumerate()
            .map(|(i, id)| {
                let chosen = look.shell == *id;
                SetupChoice {
                    id: format!("look-{id}").into(),
                    name: shell_name(id).into(),
                    detail: crate::screens::themes::description(id).into(),
                    mark: if chosen { "Chosen" } else { "Not chosen" }.into(),
                    pressed: chosen,
                    preview: i as i32,
                    ..SetupChoice::default()
                }
            })
            .collect();
        s.state.set_choices(model(looks));
        s.state.set_keyboard(keyboard::value_of(self.keyboard.unwrap_or(s.shared.keyboard)).into());
    }
}
