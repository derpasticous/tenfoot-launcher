//! Step 3: "Can you read this from your seat?" (owner, 7 December 2026).
//! Bigger and Smaller move the text size one step through
//! `config::TEXT_SCALES` (0.75 to 2); each step goes to the daemon at once
//! (`display`), so the whole wizard, sample and all, is the live preview.

use launcher_core::config::{snap_text_scale, step_text_scale};
use launcher_core::protocol::UiMessage;

use super::{Show, Step};
use crate::screens::settings::text_size_words;
use crate::screens::setup::wiz::{Wiz, strings};

pub struct TextSize;

impl Step for TextSize {
    fn start(&mut self, w: &mut Wiz) {
        w.focus("text-bigger");
    }

    fn select(&mut self, w: &mut Wiz, item: &str) {
        let bigger = match item {
            "text-bigger" => true,
            "text-smaller" => false,
            _ => return,
        };
        let now = w.ctx.shared.display.text_scale;
        let next = step_text_scale(now, bigger);
        if next != snap_text_scale(now) {
            w.send(UiMessage::Display { text_scale: Some(next), reduce_motion: None, lite: None });
        }
    }

    fn show(&self, s: &Show) {
        s.state.set_intro(strings(&[
            "Sit where you usually watch. Make the words bigger or smaller until they are easy to read.".into(),
        ]));
        s.state.set_text_size(text_size_words(s.shared.display.text_scale).into());
    }
}
