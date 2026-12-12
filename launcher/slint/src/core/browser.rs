//! The file browser every screen shares (owner, 9 December 2026: "keep the
//! coding easy and flat"): Add an app's program file, the Tiles screen's
//! picture or program, and Themes' background picture. Folder by folder with
//! the remote: the places first (the Start menu for programs; Pictures, drives
//! and USB sticks for pictures), Up one folder, and the entries. The daemon
//! lists each folder (`icons {request: browse}`, answered by `icons {reply:
//! folder}`); in offline mode [`sample_folder`] stands in, reading nothing.
//!
//! A screen keeps only when to open it, which [`BrowseWant`] it asks for, and
//! what to do with the chosen file ([`Chosen::File`]). The look is one Slint
//! component, `FileBrowser` in ui/core/browser.slint, fed [`FileBrowser::data`].

use launcher_core::icons::requests::{BrowseWant, EntryKind, FolderEntry};
use launcher_core::protocol::{IconsReply, IconsRequest};
use slint::{ModelRc, VecModel};

use crate::{BrowserData, BrowserEntry};

/// A folder the daemon listed; no `path`: the places.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Folder {
    pub path: Option<String>,
    /// Where Up goes: `Some("")` is the places; `None`: no Up (the places).
    pub parent: Option<String>,
    pub entries: Vec<FolderEntry>,
    /// More entries than the daemon lists.
    pub more: bool,
}

/// What OK on an entry means.
#[derive(Clone, Debug, PartialEq)]
pub enum Chosen {
    /// A folder, drive or USB stick: ask for it ([`FileBrowser::ask`]).
    Open(Option<String>),
    /// A file of the kind asked for: the screen uses it.
    File(FolderEntry),
}

/// The answer to a `browse` request, once applied.
#[derive(Clone, Debug, PartialEq)]
pub enum Answer {
    /// A folder is shown; the focus goes to [`FileBrowser::first_focus`].
    Shown,
    /// The daemon could not list it: say this.
    Failed(String),
}

/// Where the focus goes when a folder arrives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum First {
    Up,
    Entry,
    /// Nothing to focus in the browser (an empty place): the screen decides.
    Nothing,
}

#[derive(Clone, Debug)]
pub struct FileBrowser {
    want: BrowseWant,
    open: bool,
    /// `None` while the daemon is asked (shown as "Looking…").
    folder: Option<Folder>,
}

impl Default for FileBrowser {
    fn default() -> FileBrowser {
        FileBrowser { want: BrowseWant::Picture, open: false, folder: None }
    }
}

impl FileBrowser {
    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn want(&self) -> BrowseWant {
        self.want
    }

    pub fn folder(&self) -> Option<&Folder> {
        self.folder.as_ref()
    }

    /// Opens the browser for this kind of file, at the places.
    pub fn start(&mut self, want: BrowseWant) -> IconsRequest {
        self.want = want;
        self.ask(None)
    }

    /// Asks for a folder (`None`: the places); "Looking…" until it arrives.
    pub fn ask(&mut self, path: Option<String>) -> IconsRequest {
        self.open = true;
        self.folder = None;
        IconsRequest::Browse { path, want: self.want }
    }

    /// The request for the folder above, if there is one.
    pub fn up(&mut self) -> Option<IconsRequest> {
        let parent = self.folder.as_ref()?.parent.clone()?;
        Some(self.ask(Some(parent).filter(|p| !p.is_empty())))
    }

    pub fn close(&mut self) {
        self.open = false;
        self.folder = None;
    }

    /// A folder to show (the daemon's, or [`sample_folder`]'s offline).
    pub fn show(&mut self, folder: Folder) {
        self.open = true;
        self.folder = Some(folder);
    }

    /// The daemon's answer. `None`: not for the browser (closed, or another
    /// reply).
    pub fn reply(&mut self, reply: &IconsReply) -> Option<Answer> {
        if !self.open {
            return None;
        }
        match reply {
            IconsReply::Folder { path, parent, entries, more } => {
                self.show(Folder { path: path.clone(), parent: parent.clone(), entries: entries.clone(), more: *more });
                Some(Answer::Shown)
            }
            IconsReply::Failed { message, .. } if self.folder.is_none() => {
                // Shown as an empty folder, so Up and Back still work.
                self.folder = Some(Folder::default());
                Some(Answer::Failed(message.clone()))
            }
            _ => None,
        }
    }

    /// OK on entry `index`.
    pub fn choose(&self, index: usize) -> Option<Chosen> {
        let e = self.folder.as_ref()?.entries.get(index)?;
        let wanted = match self.want {
            BrowseWant::Picture => e.kind == EntryKind::Picture,
            BrowseWant::Program => e.kind == EntryKind::Program,
        };
        Some(if wanted { Chosen::File(e.clone()) } else { Chosen::Open(Some(e.path.clone())) })
    }

    pub fn first_focus(&self) -> First {
        match &self.folder {
            Some(f) if f.parent.is_some() => First::Up,
            Some(f) if !f.entries.is_empty() => First::Entry,
            _ => First::Nothing,
        }
    }

    /// What the Slint `FileBrowser` shows.
    pub fn data(&self) -> BrowserData {
        let picture = self.want == BrowseWant::Picture;
        let Some(folder) = &self.folder else {
            return BrowserData { loaded: false, ..BrowserData::default() };
        };
        let place = match &folder.path {
            Some(p) => format!("Looking in: {p}"),
            None if picture => "Where is the picture?".into(),
            None => "Where is the program?".into(),
        };
        let note = if picture {
            "Only photos and pictures are shown. A folder opens when you press OK."
        } else {
            "Only programs (.exe) and shortcuts (.lnk) are shown. A folder opens when you press OK."
        };
        let empty = match (folder.entries.is_empty(), picture) {
            (false, _) => "",
            (true, true) => "No pictures in this folder.",
            (true, false) => "No programs in this folder.",
        };
        let entries: Vec<BrowserEntry> = folder.entries.iter().map(|e| self.entry(e)).collect();
        BrowserData {
            loaded: true,
            place: place.into(),
            note: note.into(),
            up: folder.parent.is_some(),
            entries: ModelRc::new(VecModel::from(entries)),
            empty: empty.into(),
            more: folder.more,
        }
    }

    fn entry(&self, e: &FolderEntry) -> BrowserEntry {
        let kind = match e.kind {
            EntryKind::Program if e.name.to_ascii_lowercase().ends_with(".lnk") => "Shortcut",
            EntryKind::Program => "Program",
            EntryKind::Picture => "Picture",
            EntryKind::Usb => "USB stick",
            EntryKind::Drive => "Drive",
            EntryKind::Folder => "Folder",
        };
        let action = match self.choose_kind(e.kind) {
            true if self.want == BrowseWant::Picture => "Use",
            true => "Choose",
            false => "Open",
        };
        BrowserEntry {
            kind: kind.into(),
            name: e.name.as_str().into(),
            action: action.into(),
            label: format!("{}, {}. Press OK to {}.", e.name, kind.to_lowercase(), action.to_lowercase()).into(),
        }
    }

    fn choose_kind(&self, kind: EntryKind) -> bool {
        matches!(
            (self.want, kind),
            (BrowseWant::Picture, EntryKind::Picture) | (BrowseWant::Program, EntryKind::Program)
        )
    }
}

/// The offline link's folders (tests, screenshots): nothing on disk is read.
pub fn sample_folder(want: BrowseWant, path: Option<&str>) -> Folder {
    let entry = |name: &str, path: &str, kind| FolderEntry { name: name.into(), path: path.into(), kind };
    match want {
        BrowseWant::Program => {
            let start = r"C:\Sample\Start Menu";
            match path {
                None => Folder {
                    entries: vec![
                        entry("Start menu", start, EntryKind::Folder),
                        entry("This computer (C:)", r"C:\", EntryKind::Drive),
                    ],
                    ..Folder::default()
                },
                Some(p) if p == start => Folder {
                    path: Some(start.into()),
                    parent: Some(String::new()),
                    entries: vec![
                        entry("Games", r"C:\Sample\Start Menu\Games", EntryKind::Folder),
                        entry("Notepad.lnk", r"C:\Sample\Start Menu\Notepad.lnk", EntryKind::Program),
                    ],
                    more: false,
                },
                Some(p) => Folder {
                    path: Some(p.into()),
                    parent: Some(start.into()),
                    entries: vec![entry("Solitaire.lnk", &format!(r"{p}\Solitaire.lnk"), EntryKind::Program)],
                    more: false,
                },
            }
        }
        BrowseWant::Picture => match path {
            None => Folder {
                entries: vec![
                    entry("Pictures", r"C:\Sample\Pictures", EntryKind::Folder),
                    entry("USB stick (E:)", r"E:\", EntryKind::Usb),
                ],
                ..Folder::default()
            },
            Some(p) => Folder {
                path: Some(p.into()),
                parent: Some(String::new()),
                entries: vec![
                    entry("Holiday", &format!(r"{p}\Holiday"), EntryKind::Folder),
                    entry("beach.jpg", &format!(r"{p}\beach.jpg"), EntryKind::Picture),
                ],
                more: false,
            },
        },
    }
}

#[cfg(test)]
mod tests {
    use slint::Model;

    use super::*;

    fn answered(b: &mut FileBrowser, folder: Folder) -> Option<Answer> {
        b.reply(&IconsReply::Folder { path: folder.path, parent: folder.parent, entries: folder.entries, more: false })
    }

    #[test]
    fn a_folder_opens_and_up_goes_back_to_the_places() {
        let mut b = FileBrowser::default();
        assert_eq!(b.start(BrowseWant::Picture), IconsRequest::Browse { path: None, want: BrowseWant::Picture });
        assert!(!b.data().loaded, "Looking… until the daemon answers");
        assert_eq!(answered(&mut b, sample_folder(BrowseWant::Picture, None)), Some(Answer::Shown));
        assert_eq!(b.first_focus(), First::Entry, "the places have no Up");
        assert!(b.up().is_none());
        let usb = Some(r"E:\".to_string());
        assert_eq!(b.choose(1), Some(Chosen::Open(usb.clone())));
        b.ask(usb.clone());
        answered(&mut b, sample_folder(BrowseWant::Picture, usb.as_deref()));
        assert_eq!(b.first_focus(), First::Up);
        assert_eq!(b.up(), Some(IconsRequest::Browse { path: None, want: BrowseWant::Picture }), "\"\" is the places");
    }

    #[test]
    fn the_wanted_kind_is_chosen_and_the_rest_open() {
        let mut b = FileBrowser::default();
        b.start(BrowseWant::Program);
        b.show(sample_folder(BrowseWant::Program, Some(r"C:\Sample\Start Menu")));
        assert!(matches!(b.choose(0), Some(Chosen::Open(Some(p))) if p.ends_with("Games")));
        assert!(matches!(b.choose(1), Some(Chosen::File(e)) if e.name == "Notepad.lnk"));
        assert_eq!(b.choose(9), None);
        let rows = b.data().entries;
        let notepad = rows.row_data(1).unwrap();
        assert_eq!((notepad.kind.as_str(), notepad.action.as_str()), ("Shortcut", "Choose"));
        assert_eq!(notepad.label, "Notepad.lnk, shortcut. Press OK to choose.");
        assert_eq!(rows.row_data(0).unwrap().action, "Open");
    }

    #[test]
    fn a_failed_listing_is_said_and_leaves_an_empty_folder() {
        let mut b = FileBrowser::default();
        assert_eq!(b.reply(&IconsReply::Failed { message: "x".into(), app_id: None }), None, "closed: not ours");
        b.start(BrowseWant::Picture);
        let failed = IconsReply::Failed { message: "The USB stick was taken out.".into(), app_id: None };
        assert_eq!(b.reply(&failed), Some(Answer::Failed("The USB stick was taken out.".into())));
        assert!(b.data().loaded);
        assert_eq!(b.data().empty, "No pictures in this folder.");
        assert_eq!(b.first_focus(), First::Nothing);
        b.close();
        assert!(!b.is_open());
    }
}
