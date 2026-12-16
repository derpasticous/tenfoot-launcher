//! The file picker: one file or one folder, asked for by any screen with
//! `Ctx::pick` (as it asks for text with `Ctx::request_text`). It is the
//! shared file browser ([`super::browser`]) in a window of its own, so every
//! screen asks in the same way and draws nothing. `app/picker.rs` opens it and
//! gives the answer back; ui/core/picker draws it.
//!
//! The glass look's list draws only the rows in view: this keeps the window
//! over them and says where an arrow goes. The other looks list every row and
//! use the core's own focus walk.

use launcher_core::icons::requests::{BrowseWant, EntryKind, FolderEntry};
use launcher_core::protocol::{Action, IconsReply, IconsRequest};

use super::browser::{Answer, Chosen, FileBrowser, First, folder_name, icon};
use crate::BrowserEntry;

pub const PICK_PREFIX: &str = "pick-";
pub const UP: &str = "pick-up";
pub const ENTRY: &str = "pick-entry-";
pub const OK: &str = "pick-ok";
pub const CANCEL: &str = "pick-cancel";

/// What a screen asks for (`Ctx::pick`). The answer is `Screen::picked` with
/// the same `key`.
#[derive(Clone, Debug, PartialEq)]
pub struct PickRequest {
    pub key: String,
    /// "Choose a picture".
    pub title: String,
    pub want: BrowseWant,
}

/// What OK or Back did.
#[derive(Clone, Debug, PartialEq)]
pub enum Step {
    /// Another folder: ask the daemon for it.
    Ask(IconsRequest),
    /// This path is the answer.
    Picked(String),
    /// Closed without an answer.
    Close,
    /// It stays as it is (a message may say why).
    Stay,
}

#[derive(Default)]
pub struct Picker {
    request: Option<PickRequest>,
    browser: FileBrowser,
    /// The row of the list the focus is on, or was on last (Up one folder is
    /// row 0 where there is one).
    row: usize,
    /// The first row in view, and how many fit.
    top: usize,
    lines: usize,
    message: String,
}

impl Picker {
    pub fn is_open(&self) -> bool {
        self.request.is_some()
    }

    pub fn request(&self) -> Option<&PickRequest> {
        self.request.as_ref()
    }

    pub fn browser(&self) -> &FileBrowser {
        &self.browser
    }

    pub fn message(&self) -> &str {
        &self.message
    }

    /// Opens at the places; `lines` rows fit in the list.
    pub fn open(&mut self, request: PickRequest) -> IconsRequest {
        let ask = self.browser.start(request.want);
        self.request = Some(request);
        (self.row, self.top) = (0, 0);
        self.message.clear();
        ask
    }

    pub fn close(&mut self) -> Option<PickRequest> {
        self.browser.close();
        self.request.take()
    }

    /// How many rows fit in the list.
    pub fn set_lines(&mut self, lines: usize) {
        self.lines = lines.max(1);
        self.keep_row_in_view();
    }

    /// The daemon's answer; the item to focus when it was for the picker.
    pub fn reply(&mut self, reply: &IconsReply) -> Option<String> {
        self.message = match self.browser.reply(reply)? {
            Answer::Shown => String::new(),
            Answer::Failed(why) => why,
        };
        (self.row, self.top) = (0, 0);
        match self.browser.first_focus() {
            First::Up => Some(UP.into()),
            First::Entry(i) => {
                self.row = i + self.up_rows();
                self.keep_row_in_view();
                Some(format!("{ENTRY}{i}"))
            }
            First::Nothing => Some(CANCEL.into()),
        }
    }

    // ----- The rows -----

    fn up_rows(&self) -> usize {
        let shown = self.browser.folder().is_some_and(|f| f.path.is_some());
        usize::from(shown)
    }

    pub fn row_count(&self) -> usize {
        self.up_rows() + self.browser.folder().map_or(0, |f| f.entries.len())
    }

    fn row_id(&self, row: usize) -> String {
        match row.checked_sub(self.up_rows()) {
            Some(i) => format!("{ENTRY}{i}"),
            None => UP.into(),
        }
    }

    fn row_of(&self, id: &str) -> Option<usize> {
        match id.strip_prefix(ENTRY) {
            Some(i) => Some(i.parse::<usize>().ok()? + self.up_rows()).filter(|r| *r < self.row_count()),
            None => (id == UP && self.up_rows() == 1).then_some(0),
        }
    }

    fn keep_row_in_view(&mut self) {
        let last_top = self.row_count().saturating_sub(self.lines);
        self.top = self.top.min(last_top).min(self.row).max((self.row + 1).saturating_sub(self.lines));
    }

    /// The rows in view, with their focus ids.
    pub fn rows_in_view(&self) -> Vec<(String, BrowserEntry)> {
        let until = (self.top + self.lines).min(self.row_count());
        let up = || BrowserEntry {
            icon: "up".into(),
            name: "Up one folder".into(),
            label: "Up one folder".into(),
            ..BrowserEntry::default()
        };
        (self.top..until)
            .map(|row| {
                let entry =
                    row.checked_sub(self.up_rows()).map_or_else(up, |i| self.browser.row(i).unwrap_or_default());
                (self.row_id(row), entry)
            })
            .collect()
    }

    /// Where the scroll bar is and how long, as shares of the list.
    pub fn bar(&self) -> (f32, f32) {
        let all = self.row_count().max(1) as f32;
        (self.top as f32 / all, (self.lines as f32 / all).min(1.0))
    }

    /// "2/5".
    pub fn page(&self) -> String {
        let lines = self.lines.max(1);
        format!("{}/{}", self.row / lines + 1, self.row_count().div_ceil(lines).max(1))
    }

    /// The focus is on `id`: the list keeps it in view.
    pub fn focused(&mut self, id: &str) {
        let Some(row) = self.row_of(id) else { return };
        self.row = row;
        self.keep_row_in_view();
        if let Some(i) = row.checked_sub(self.up_rows()) {
            self.browser.grow(i);
        }
    }

    /// Where an arrow goes in the glass look: the list on the left, OK and
    /// Cancel on its right, and back to the row the list was left on.
    pub fn neighbour(&self, from: &str, action: Action) -> Option<String> {
        match (action, self.row_of(from)) {
            (Action::Up, Some(row)) => row.checked_sub(1).map(|r| self.row_id(r)),
            (Action::Down, Some(row)) => (row + 1 < self.row_count()).then(|| self.row_id(row + 1)),
            (Action::Left | Action::Right, Some(_)) => Some(OK.into()),
            (Action::Left | Action::Right, None) => (self.row_count() > 0).then(|| self.row_id(self.row)),
            (Action::Up, None) => Some(OK.into()),
            (Action::Down, None) => Some(CANCEL.into()),
            _ => None,
        }
    }

    // ----- What the row is -----

    fn entry(&self) -> Option<&FolderEntry> {
        self.browser.entry_at(self.row.checked_sub(self.up_rows())?)
    }

    fn wants_folder(&self) -> bool {
        self.browser.want() == BrowseWant::Folder
    }

    /// What OK would give back: the folder one is in (at the places, the one
    /// the list is on), or the file the list is on.
    fn answer(&self) -> Option<String> {
        let entry = self.entry();
        if !self.wants_folder() {
            let file = entry.filter(|e| matches!(e.kind, EntryKind::Picture | EntryKind::Program));
            return file.map(|e| e.path.clone());
        }
        match self.browser.here() {
            Some(folder) => Some(folder.to_owned()).filter(|_| self.message.is_empty()),
            None => entry.map(|e| e.path.clone()),
        }
    }

    /// The path written with the list: in the glass look the one OK would
    /// use or the row's, else the folder one is in.
    pub fn path(&self, glass: bool) -> String {
        let here = self.browser.here().unwrap_or_default().to_owned();
        match (glass, self.wants_folder()) {
            (false, _) => here,
            (true, true) => self.answer().unwrap_or_default(),
            (true, false) => self.entry().map_or(here, |e| e.path.clone()),
        }
    }

    pub fn ok_label(&self) -> String {
        match (self.answer(), self.wants_folder()) {
            (Some(path), true) => format!("OK. Use this folder: {path}"),
            (Some(path), false) => format!("OK. Use {}", folder_name(&path)),
            (None, _) => "OK. Choose one in the list first.".into(),
        }
    }

    /// The drawing of the row, and its path when it is a picture.
    pub fn art(&self) -> (&'static str, Option<&str>) {
        match self.entry() {
            Some(e) => (icon(e), Some(e.path.as_str()).filter(|_| e.kind == EntryKind::Picture)),
            None => (if self.up_rows() == 1 { "up" } else { "folder" }, None),
        }
    }

    // ----- OK and Back -----

    pub fn press(&mut self, id: &str, glass: bool) -> Step {
        match id {
            CANCEL => Step::Close,
            UP => self.back(),
            // OK pressed twice on a folder: not an answer before it is seen.
            OK if self.browser.waiting() => Step::Stay,
            // A page's button uses the folder one is in, never one in the list.
            OK => match self.answer().filter(|_| glass || self.browser.here().is_some()) {
                Some(path) => Step::Picked(path),
                None => {
                    let why =
                        if self.wants_folder() { "Open a folder first." } else { "Choose a file in the list first." };
                    if self.message.is_empty() {
                        self.message = why.into();
                    }
                    Step::Stay
                }
            },
            _ => {
                let chosen = id.strip_prefix(ENTRY).and_then(|i| i.parse().ok()).and_then(|i| self.browser.choose(i));
                self.message.clear();
                match chosen {
                    Some(Chosen::File(e)) => Step::Picked(e.path),
                    Some(Chosen::Open(path)) => Step::Ask(self.browser.ask(path)),
                    None => Step::Stay,
                }
            }
        }
    }

    /// Back: the folder above, and at the places out.
    pub fn back(&mut self) -> Step {
        self.message.clear();
        self.browser.up().map_or(Step::Close, Step::Ask)
    }
}

#[cfg(test)]
mod tests {
    use super::super::browser::sample_folder;
    use super::*;

    fn answer(p: &mut Picker, step: Step) -> String {
        let Step::Ask(IconsRequest::Browse { path, want }) = step else { panic!("{step:?}") };
        let f = sample_folder(want, path.as_deref());
        let reply = IconsReply::Folder { path: f.path, parent: f.parent, entries: f.entries, more: false };
        let id = p.reply(&reply).expect("an item to focus");
        p.focused(&id);
        id
    }

    fn opened(want: BrowseWant, lines: usize) -> Picker {
        let mut p = Picker::default();
        p.set_lines(lines);
        let ask = p.open(PickRequest { key: "k".into(), title: "Choose".into(), want });
        assert_eq!(answer(&mut p, Step::Ask(ask)), "pick-entry-0");
        p
    }

    /// OK on an item, and the answer to what that asks for.
    fn press(p: &mut Picker, id: &str) -> String {
        p.focused(id);
        let step = p.press(id, true);
        answer(p, step)
    }

    #[test]
    fn ok_twice_on_a_folder_does_not_use_it_unseen() {
        let mut p = opened(BrowseWant::Folder, 15);
        assert!(matches!(p.press("pick-entry-7", true), Step::Ask(_)));
        assert_eq!(p.press(OK, true), Step::Stay);
    }

    #[test]
    fn a_folder_is_opened_then_used_and_back_goes_up_then_out() {
        let mut p = opened(BrowseWant::Folder, 15);
        assert_eq!(press(&mut p, "pick-entry-7"), UP, "the stick is open");
        assert_eq!(p.path(true), r"E:\");
        p.focused("pick-entry-2");
        assert_eq!(p.press(OK, true), Step::Picked(r"E:\".into()), "the folder one is in, not the row");
        press(&mut p, "pick-entry-2");
        assert_eq!(p.press(OK, true), Step::Picked(r"E:\Holiday".into()));
        let back = p.back();
        assert_eq!(answer(&mut p, back), "pick-entry-2", "on the folder one came from");
        let back = p.back();
        assert_eq!(answer(&mut p, back), "pick-entry-7");
        assert_eq!(p.back(), Step::Close);
    }

    #[test]
    fn at_the_places_ok_takes_the_place_only_beside_the_list() {
        let mut p = opened(BrowseWant::Folder, 15);
        p.focused("pick-entry-2");
        assert_eq!(p.press(OK, true), Step::Picked(r"C:\Sample\Music".into()));
        assert_eq!(p.press(OK, false), Step::Stay, "a page's button says: open a folder first");
        assert!(!p.message().is_empty());
    }

    #[test]
    fn a_file_is_picked_in_the_list_or_with_ok_and_a_folder_never_is() {
        let mut p = opened(BrowseWant::Picture, 15);
        press(&mut p, "pick-entry-1");
        p.focused("pick-entry-0");
        assert_eq!(p.press(OK, true), Step::Stay, "a folder is no picture");
        p.focused("pick-entry-1");
        assert_eq!(p.art(), ("picture", Some(r"E:\beach.jpg")));
        assert_eq!(p.press(OK, true), Step::Picked(r"E:\beach.jpg".into()));
        assert_eq!(p.press("pick-entry-1", true), Step::Picked(r"E:\beach.jpg".into()));
        assert_eq!(p.press(CANCEL, true), Step::Close);
    }

    #[test]
    fn the_window_follows_the_focus_and_the_buttons_come_back_to_the_row() {
        let mut p = opened(BrowseWant::Picture, 5);
        let entries =
            (0..12).map(|i| FolderEntry::new(format!("{i}"), format!(r"E:\{i}"), EntryKind::Folder)).collect();
        assert!(matches!(p.press("pick-entry-1", true), Step::Ask(_)));
        p.reply(&IconsReply::Folder { path: Some(r"E:\".into()), parent: None, entries, more: false });
        let mut at = UP.to_string();
        for _ in 0..7 {
            at = p.neighbour(&at, Action::Down).expect("another row");
            p.focused(&at);
        }
        assert_eq!(at, "pick-entry-6");
        let view: Vec<String> = p.rows_in_view().into_iter().map(|(id, _)| id).collect();
        assert_eq!((view.len(), view[4].as_str()), (5, "pick-entry-6"));
        assert_eq!(p.page(), "2/3");
        assert_eq!(p.neighbour(&at, Action::Right).as_deref(), Some(OK));
        assert_eq!(p.neighbour(OK, Action::Down).as_deref(), Some(CANCEL));
        assert_eq!(p.neighbour(CANCEL, Action::Left).as_deref(), Some("pick-entry-6"));
        for _ in 0..9 {
            at = p.neighbour(&at, Action::Down).unwrap_or(at);
            p.focused(&at);
        }
        assert_eq!(at, "pick-entry-11", "the end holds");
        assert_eq!(p.bar(), (8.0 / 13.0, 5.0 / 13.0));
    }

    #[test]
    fn a_folder_that_cannot_be_shown_says_why_and_is_not_an_answer() {
        let mut p = opened(BrowseWant::Folder, 15);
        assert!(matches!(p.press("pick-entry-7", true), Step::Ask(_)));
        let failed = IconsReply::Failed { message: "The drive was taken out.".into(), app_id: None };
        assert_eq!(p.reply(&failed).as_deref(), Some(UP));
        assert_eq!(p.press(OK, true), Step::Stay);
        assert_eq!(p.message(), "The drive was taken out.");
        let back = p.back();
        assert_eq!(answer(&mut p, back), "pick-entry-7");
    }
}
