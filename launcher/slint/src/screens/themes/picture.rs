//! "Background picture" in Themes (Saturday item 10): the person's own
//! picture as the wallpaper, chosen with the remote from the folders and USB
//! sticks the daemon lists (`icons browse` with `want: picture`, the same
//! lister as the Tiles screen's pictures). Choosing one sends
//! `theme wallpaper {file}`; the daemon checks and copies it.

use launcher_core::icons::requests::{EntryKind, FolderEntry};

/// A folder the daemon listed; no `path`: the places (drives, USB, Pictures).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Folder {
    pub path: Option<String>,
    pub parent: Option<String>,
    pub entries: Vec<FolderEntry>,
}

/// What OK does on an entry: open it, or use it as the background.
pub fn label(e: &FolderEntry) -> String {
    match e.kind {
        EntryKind::Picture => format!("Use {}", e.name),
        _ => format!("Open {}", e.name),
    }
}

/// The offline link's folders (tests, screenshots): nothing on disk is read.
pub fn sample_folder(path: Option<&str>) -> Folder {
    let entry = |name: &str, path: &str, kind| FolderEntry { name: name.into(), path: path.into(), kind };
    let usb = r"E:\";
    match path {
        None => Folder {
            entries: vec![
                entry("Pictures", r"C:\Sample\Pictures", EntryKind::Folder),
                entry("USB stick (E:)", usb, EntryKind::Usb),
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
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pictures_are_used_and_folders_opened() {
        let places = sample_folder(None);
        assert_eq!(label(&places.entries[1]), "Open USB stick (E:)");
        let usb = sample_folder(Some(r"E:\"));
        assert_eq!(usb.parent.as_deref(), Some(""), "Up goes back to the places");
        assert_eq!(label(&usb.entries[1]), "Use beach.jpg");
    }
}
