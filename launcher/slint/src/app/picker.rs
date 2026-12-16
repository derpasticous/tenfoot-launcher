//! The app side of the file picker (`core::picker`): opened by a screen's
//! `Ctx::pick`, over everything like the on-screen keyboard; the answer goes
//! back through `Screen::picked`.

use launcher_core::icons::requests::BrowseWant;
use launcher_core::protocol::{FilesReply, FilesRequest, IconsRequest};
use slint::{ModelRc, VecModel};

use super::*;
use crate::core::picker::{CANCEL, OK, PickRequest, Picker, Step};
use crate::core::pictures;
use crate::{FilePickerRow, PickerState, PickerTokens};

/// The open picker, and what is under it.
#[derive(Default)]
pub(super) struct PickerRun {
    pub picker: Picker,
    /// The screen that asked.
    owner: Option<&'static str>,
    /// The item that had the focus, and how far its page was scrolled.
    back_to: Option<String>,
    scroll: f32,
    /// The picture asked for, or shown.
    preview: Option<String>,
}

impl App {
    pub(super) fn open_picker(&mut self, from: &'static str, request: PickRequest) {
        self.end_typing(false);
        self.close_keyboard(None);
        if self.picking() {
            self.close_picker(None);
        }
        let focus = self.ui.global::<Focus>();
        let (back_to, scroll) = (self.core.focused().map(str::to_owned), focus.get_scroll_y());
        self.pick = PickerRun { owner: Some(from), back_to, scroll, ..PickerRun::default() };
        focus.set_scroll_y(0.0);
        let ask = self.pick.picker.open(request);
        self.publish_picker();
        self.refresh_focus(false);
        self.focus_picker(CANCEL);
        self.ask_folder(ask);
    }

    pub(super) fn picking(&self) -> bool {
        self.pick.picker.is_open()
    }

    fn ask_folder(&mut self, request: IconsRequest) {
        self.link.send(&UiMessage::Icons { request });
        self.publish_picker();
        // The rows are gone until the answer: a second OK does nothing there.
        self.focus_picker(OK);
    }

    fn focus_picker(&mut self, id: &str) {
        self.pick.picker.focused(id);
        self.publish_picker();
        if !self.put_focus(id) {
            self.refresh_focus(false);
        }
    }

    /// Shows the picker's state in Slint.
    fn publish_picker(&mut self) {
        let window = self.ui.window();
        let height = window.size().to_logical(window.scale_factor()).height;
        let lines = self.ui.global::<PickerTokens>().invoke_lines(height);
        let glass = self.glass();
        let state = self.ui.global::<PickerState>();
        let picker = &mut self.pick.picker;
        picker.set_lines(usize::try_from(lines).unwrap_or(1));
        let Some(request) = picker.request() else { return state.set_open(false) };
        state.set_title(request.title.as_str().into());
        state.set_folder(request.want == BrowseWant::Folder);
        state.set_message(picker.message().into());
        state.set_path(picker.path(glass).into());
        state.set_browser(picker.browser().data());
        if glass {
            let rows: Vec<FilePickerRow> =
                picker.rows_in_view().into_iter().map(|(id, entry)| FilePickerRow { id: id.into(), entry }).collect();
            state.set_rows(ModelRc::new(VecModel::from(rows)));
            state.set_count(picker.row_count().to_string().into());
            state.set_page(picker.page().into());
            state.set_ok_label(picker.ok_label().into());
            let (at, share) = picker.bar();
            state.set_bar_at(at);
            state.set_bar_share(share);
            let (art, picture) = picker.art();
            state.set_art(art.into());
            if picture != self.pick.preview.as_deref() {
                state.set_has_preview(false);
            }
        }
        state.set_open(true);
    }

    /// The picture of the row the list is on, small, beside the list.
    fn ask_preview(&mut self) {
        let picture = self.pick.picker.art().1.map(str::to_owned);
        if !self.glass() || picture == self.pick.preview {
            return;
        }
        self.pick.preview = picture.clone();
        let Some(path) = picture else { return };
        let tokens = self.ui.global::<PickerTokens>();
        let side = (tokens.get_button_w() - 2.0 * tokens.get_preview_inset()) * self.ui.window().scale_factor();
        let side = side.ceil() as u32;
        self.link.send(&UiMessage::Files(FilesRequest::Picture { path, width: side, height: side }));
    }

    /// An action while the picker is open (Home is handled before).
    pub(super) fn picker_action(&mut self, action: Action) {
        self.refresh_focus(false);
        if self.glass() && matches!(action, Action::Up | Action::Down | Action::Left | Action::Right) {
            let from = self.core.focused().unwrap_or_default().to_string();
            if let Some(to) = self.pick.picker.neighbour(&from, action) {
                self.focus_picker(&to);
            }
            return;
        }
        match self.core.handle(action) {
            Outcome::Moved => self.focus_moved(),
            Outcome::Select(id) => self.picker_press(&id),
            Outcome::Back(_) => {
                let step = self.pick.picker.back();
                self.picker_step(step);
            }
            _ => {}
        }
        self.refresh_focus(false);
    }

    pub(super) fn picker_press(&mut self, id: &str) {
        let glass = self.glass();
        let step = self.pick.picker.press(id, glass);
        self.picker_step(step);
    }

    fn picker_step(&mut self, step: Step) {
        match step {
            Step::Ask(request) => self.ask_folder(request),
            Step::Picked(path) => self.close_picker(Some(path)),
            Step::Close => self.close_picker(None),
            Step::Stay => self.publish_picker(),
        }
    }

    /// The focus moved inside the picker.
    pub(super) fn picker_focused(&mut self, id: &str) {
        self.pick.picker.focused(id);
        self.ask_preview();
        self.publish_picker();
        if !self.glass() {
            self.keep_in_view();
        }
    }

    /// A folder or a preview for the picker. True when it was.
    pub(super) fn picker_message(&mut self, message: &DaemonMessage) -> bool {
        if !self.picking() {
            return false;
        }
        match message {
            DaemonMessage::Icons { reply } => {
                let Some(to) = self.pick.picker.reply(reply) else { return false };
                self.ui.global::<Focus>().set_scroll_y(0.0);
                self.focus_picker(&to);
                true
            }
            DaemonMessage::Files { reply: FilesReply::Picture { path, file } } => {
                if self.pick.preview.as_ref() == Some(path)
                    && let Some(image) = pictures::load(&self.shared, path, file)
                {
                    let state = self.ui.global::<PickerState>();
                    state.set_preview(image);
                    state.set_has_preview(true);
                }
                true
            }
            _ => false,
        }
    }

    /// Closes the picker: the screen hears what was picked, and the focus is
    /// back where it was unless the screen moves it.
    pub(super) fn close_picker(&mut self, picked: Option<String>) {
        let Some(request) = self.pick.picker.close() else { return };
        let run = std::mem::take(&mut self.pick);
        let state = self.ui.global::<PickerState>();
        state.set_open(false);
        state.set_has_preview(false);
        state.set_preview(slint::Image::default());
        self.ui.global::<Focus>().set_scroll_y(run.scroll);
        if !run.back_to.is_some_and(|id| self.put_focus(&id)) {
            self.refresh_focus(false);
        }
        if let (Some(owner), Some(path)) = (run.owner, picked) {
            self.run_screen(owner, |s, ctx| s.picked(ctx, &request.key, &path));
        }
        self.refresh_focus(false);
    }

    /// Whether the file picker is open (tests).
    pub fn picker_open(&self) -> bool {
        self.picking()
    }
}
