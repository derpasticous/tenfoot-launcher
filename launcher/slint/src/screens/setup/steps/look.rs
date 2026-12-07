//! Step 7: the look (shell and its theme), the text size
//! (setup/steps/Look.tsx) and the on-screen keyboard (`uiSettings`, stored
//! by the daemon at once like the text size). Each shell is shown as a small still preview in
//! its own skin colours. `setLook` makes the daemon switch the shell and the
//! text size at once (it answers with `skin` and `display`), so the wizard
//! itself becomes the live preview.

use launcher_core::protocol::{SetupRequest, UiMessage};
use launcher_core::theme::safe_skin;

use super::{Show, Step};
use crate::core::keyboard;
use crate::screens::setup::progress::LookChoice;
use crate::screens::setup::wiz::{Wiz, model, strings};
use crate::skin::color;
use crate::{SetupChoice, SetupPreview};

/// The shells, in the order of the React registry, with their descriptions.
const SHELLS: [(&str, &str); 2] = [
    ("living-room", "Your apps in a floating row over a calm picture, with the time and the weather."),
    ("big-clear", "Very large tiles and text, strong contrast, and nothing moves."),
];

const SIZES: [(f64, &str); 3] = [(1.0, "Normal"), (1.25, "Large"), (1.5, "Largest")];

fn same(a: f64, b: f64) -> bool {
    (a - b).abs() < 0.01
}

fn shell_name(id: &str) -> String {
    launcher_core::theme::find_shell(id).map_or_else(|| id.to_string(), |s| s.name)
}

/// `keyboard`: the choice just made, shown before the daemon confirms it.
#[derive(Default)]
pub struct Look {
    keyboard: Option<launcher_core::config::OnScreenKeyboard>,
}

impl Look {
    fn current(w_progress: &crate::screens::setup::progress::Progress, text_scale: f64) -> LookChoice {
        w_progress.look.clone().unwrap_or(LookChoice { shell: SHELLS[0].0.into(), text_scale })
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
            if SHELLS.iter().any(|(id, _)| *id == shell) {
                Look::save(w, LookChoice { shell: shell.into(), ..look });
            }
        } else if let Some(size) = item.strip_prefix("size-")
            && let Some((scale, _)) = SIZES.iter().find(|(s, _)| s.to_string() == size)
        {
            Look::save(w, LookChoice { text_scale: *scale, ..look });
        } else if let Some(choice) = item.strip_prefix("keyboard-").and_then(keyboard::from_value) {
            w.send(UiMessage::UiSettings { on_screen_keyboard: Some(choice), home_widgets: None });
            self.keyboard = Some(choice);
        }
    }

    fn show(&self, s: &Show) {
        s.state
            .set_intro(strings(&["Choose how the home screen looks, how big the words are, and how you type.".into()]));
        let look = Look::current(s.progress, s.shared.display.text_scale);
        let previews = SHELLS
            .iter()
            .map(|(id, _)| {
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
            .map(|(i, (id, about))| {
                let chosen = look.shell == *id;
                SetupChoice {
                    id: format!("look-{id}").into(),
                    name: shell_name(id).into(),
                    detail: (*about).into(),
                    mark: if chosen { "Chosen" } else { "Not chosen" }.into(),
                    pressed: chosen,
                    preview: i as i32,
                    ..SetupChoice::default()
                }
            })
            .collect();
        s.state.set_choices(model(looks));
        let sizes = SIZES
            .iter()
            .map(|(scale, name)| {
                let chosen = same(look.text_scale, *scale);
                SetupChoice {
                    id: format!("size-{scale}").into(),
                    name: (*name).into(),
                    mark: if chosen { "Chosen" } else { "Not chosen" }.into(),
                    pressed: chosen,
                    preview: -1,
                    ..SetupChoice::default()
                }
            })
            .collect();
        s.state.set_choices_2(model(sizes));
        s.state.set_keyboard(keyboard::value_of(self.keyboard.unwrap_or(s.shared.keyboard)).into());
    }
}
