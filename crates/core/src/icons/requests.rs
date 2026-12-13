//! The settings screen's icon messages and the daemon's answers.
//!
//! **Proposed protocol addition** (`docs/contracts.md` §4 is frozen; the lead
//! adds these): UI -> daemon `icons {action, ...}` (`IconsRequest`), daemon ->
//! UI `icons {reply: {kind, ...}}` (`IconsReply`). The daemon only routes:
//! `handle` does the work, and when `apps_changed` is set the daemon sends
//! `configChanged {what: apps}`. Mirror: `launcher/ui/src/settings/icons/link.ts`.

use std::path::{Path, PathBuf};

use image::RgbaImage;
use serde::{Deserialize, Serialize};

use super::picture::{self, Crop};
use super::resolve::{self, IconSources};
use super::store::IconStore;
use crate::apps::{AppEntry, BrowserChoice, IconSource, Launch, ProfileMode, TileBackground};
use crate::config::{ConfigPaths, read_json};
use crate::skin::HexColor;

/// Preview pictures are this many pixels square (small enough for one message line).
pub const PREVIEW_SIZE: u32 = 256;
/// The folder browser lists at most this many entries.
pub const MAX_ENTRIES: usize = 400;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "camelCase")]
pub enum IconsRequest {
    /// The tile's icon source and background, for the "Change icon" screen.
    #[serde(rename_all = "camelCase")]
    Describe { app_id: String },
    /// A folder's pictures or programs; no `path` lists the drives and the Pictures folder.
    #[serde(rename_all = "camelCase")]
    Browse {
        #[serde(default)]
        path: Option<String>,
        want: BrowseWant,
    },
    /// The crop-and-fit preview shown on the TV before saving.
    #[serde(rename_all = "camelCase")]
    Preview {
        app_id: String,
        pick: IconPick,
        #[serde(default)]
        crop: Crop,
    },
    #[serde(rename_all = "camelCase")]
    Set {
        app_id: String,
        pick: IconPick,
        #[serde(default)]
        crop: Crop,
    },
    /// "Reset to automatic".
    #[serde(rename_all = "camelCase")]
    Reset { app_id: String },
    /// Re-runs automatic discovery (all tiles without an ID). Downloads: run it off the UI thread.
    #[serde(rename_all = "camelCase")]
    Refresh {
        #[serde(default)]
        app_id: Option<String>,
    },
    #[serde(rename_all = "camelCase")]
    Background { app_id: String, background: TileBackground },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum BrowseWant {
    Picture,
    Program,
}

/// Where a new icon comes from.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "from", rename_all = "camelCase")]
pub enum IconPick {
    Bundled {
        name: String,
    },
    /// A picture file (PNG, JPG, SVG, ICO) from a folder or USB stick.
    File {
        path: String,
    },
    /// A program (.exe) or shortcut whose icon is used.
    Program {
        path: String,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Colors {
    pub background: HexColor,
    pub foreground: HexColor,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum EntryKind {
    Drive,
    Usb,
    Folder,
    Picture,
    Program,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FolderEntry {
    /// What the screen shows: "USB stick (E:)", "Holiday", "garden.jpg".
    pub name: String,
    pub path: String,
    pub kind: EntryKind,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum IconsReply {
    #[serde(rename_all = "camelCase")]
    Tile {
        app_id: String,
        source: IconSource,
        background: TileBackground,
        auto_colors: Colors,
        /// A website's browser choice (the tile menu's "Browser"); `None`
        /// for programs and for a web app in the person's own profile.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        browser: Option<BrowserChoice>,
        /// What "Browser" offers: `auto`, then the browsers on this PC new
        /// enough for streaming sites (the daemon fills it in).
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        browsers: Vec<BrowserChoice>,
        /// A website's "Block adverts", as it applies (off by itself for a
        /// site Tenfoot's list says refuses ad blockers); `None` as `browser`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        block_ads: Option<bool>,
    },
    /// `parent`: `None` at the list of places; `Some("")` means "back to the list of places".
    #[serde(rename_all = "camelCase")]
    Folder { path: Option<String>, parent: Option<String>, entries: Vec<FolderEntry>, more: bool },
    /// `image` is a `data:image/png;base64,...` address.
    #[serde(rename_all = "camelCase")]
    Preview { app_id: String, image: String, colors: Colors },
    #[serde(rename_all = "camelCase")]
    Done { app_id: Option<String>, message: String },
    #[serde(rename_all = "camelCase")]
    Failed { app_id: Option<String>, message: String },
}

/// The answer, and whether app files changed (the daemon then sends `configChanged {what: apps}`).
#[derive(Clone, Debug, PartialEq)]
pub struct Handled {
    pub reply: IconsReply,
    pub apps_changed: bool,
}

/// What `handle` works on.
pub struct Context<'a> {
    pub paths: &'a ConfigPaths,
    pub sources: IconSources<'a>,
}

pub fn handle(request: &IconsRequest, ctx: &Context) -> Handled {
    let app_id = match request {
        IconsRequest::Describe { app_id }
        | IconsRequest::Preview { app_id, .. }
        | IconsRequest::Set { app_id, .. }
        | IconsRequest::Reset { app_id }
        | IconsRequest::Background { app_id, .. } => Some(app_id.clone()),
        IconsRequest::Refresh { app_id } => app_id.clone(),
        IconsRequest::Browse { .. } => None,
    };
    match run(request, ctx) {
        Ok(handled) => handled,
        Err(message) => {
            Handled { reply: IconsReply::Failed { app_id, message: sentence(&message) }, apps_changed: false }
        }
    }
}

/// "there is no bundled icon" -> "There is no bundled icon." for the screen.
fn sentence(message: &str) -> String {
    let mut chars = message.trim().chars();
    let mut out: String = chars.next().map(|c| c.to_uppercase().collect::<String>()).unwrap_or_default();
    out.push_str(chars.as_str());
    if !out.ends_with(['.', '?', '!']) {
        out.push('.');
    }
    out
}

fn run(request: &IconsRequest, ctx: &Context) -> Result<Handled, String> {
    let store = IconStore::new(ctx.paths);
    let done = |app_id: &str, message: &str| Handled {
        reply: IconsReply::Done { app_id: Some(app_id.into()), message: message.into() },
        apps_changed: true,
    };
    match request {
        IconsRequest::Describe { app_id } => {
            let app = load_app(ctx.paths, app_id)?;
            let mut auto_app = app.clone();
            auto_app.tile.background = TileBackground::Auto;
            let look = resolve::tile_look(&auto_app, &store, ctx.sources.bundled);
            Ok(Handled {
                reply: IconsReply::Tile {
                    app_id: app.id.clone(),
                    source: look.source,
                    background: app.tile.background.clone(),
                    auto_colors: Colors { background: look.colors.background, foreground: look.colors.foreground },
                    browser: match &app.launch {
                        Launch::Website { browser, profile, .. } if !matches!(profile, ProfileMode::UserProfile(_)) => {
                            Some(*browser)
                        }
                        _ => None,
                    },
                    browsers: Vec::new(),
                    block_ads: match &app.launch {
                        Launch::Website { url, profile, block_ads, .. }
                            if !matches!(profile, ProfileMode::UserProfile(_)) =>
                        {
                            Some(block_ads.unwrap_or_else(|| !crate::catalog::refuses_ad_blockers(url)))
                        }
                        _ => None,
                    },
                },
                apps_changed: false,
            })
        }
        IconsRequest::Browse { path, want } => {
            Ok(Handled { reply: browse(path.as_deref(), *want)?, apps_changed: false })
        }
        IconsRequest::Preview { app_id, pick, crop } => {
            let picture = picture_for(pick, ctx)?;
            let (png, colors) = resolve::preview_decoded(&picture, crop, PREVIEW_SIZE)?;
            Ok(Handled {
                reply: IconsReply::Preview {
                    app_id: app_id.clone(),
                    image: format!("data:image/png;base64,{}", base64(&png)),
                    colors: Colors { background: colors.background, foreground: colors.foreground },
                },
                apps_changed: false,
            })
        }
        IconsRequest::Set { app_id, pick, crop } => {
            let mut app = load_app(ctx.paths, app_id)?;
            match pick {
                IconPick::Bundled { name } => resolve::set_bundled(&mut app, name, &store)?,
                other => resolve::set_decoded(&mut app, &picture_for(other, ctx)?, crop, &store)?,
            }
            ctx.paths.save_app(&app)?;
            Ok(done(app_id, "The new picture is saved."))
        }
        IconsRequest::Reset { app_id } => {
            let mut app = load_app(ctx.paths, app_id)?;
            resolve::reset(&mut app, &store);
            ctx.paths.save_app(&app)?;
            Ok(done(app_id, "The tile uses its automatic picture again."))
        }
        IconsRequest::Refresh { app_id } => {
            let apps = match app_id {
                Some(id) => vec![load_app(ctx.paths, id)?],
                None => ctx.paths.load_apps().map_err(|e| e.to_string())?.0,
            };
            for mut app in apps {
                app.icon.resolved = Some(resolve::resolve_auto(&app, &ctx.sources, &store).icon);
                ctx.paths.save_app(&app)?;
            }
            Ok(Handled {
                reply: IconsReply::Done {
                    app_id: app_id.clone(),
                    message: "The automatic pictures are up to date.".into(),
                },
                apps_changed: true,
            })
        }
        IconsRequest::Background { app_id, background } => {
            let mut app = load_app(ctx.paths, app_id)?;
            app.tile.background = background.clone();
            ctx.paths.save_app(&app)?;
            Ok(done(app_id, "The tile color is saved."))
        }
    }
}

fn load_app(paths: &ConfigPaths, id: &str) -> Result<AppEntry, String> {
    if !crate::apps::is_valid_id(id) {
        return Err("That tile could not be found.".into());
    }
    read_json::<AppEntry>(&paths.app_file(id))
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "That tile could not be found.".to_string())
}

fn picture_for(pick: &IconPick, ctx: &Context) -> Result<RgbaImage, String> {
    match pick {
        IconPick::Bundled { name } => {
            ctx.sources.bundled.ok_or("The bundled pictures are missing. Reinstall the launcher.")?.render(name)
        }
        IconPick::File { path } => picture::decode(&resolve::read_picture(Path::new(path))?)
            .map_err(|_| "This file is not a picture the launcher can use. Choose a PNG, JPG, SVG or ICO file.".into()),
        IconPick::Program { path } => ctx
            .sources
            .exe
            .extract(Path::new(path))
            .map_err(|_| "This program has no picture the launcher can use.".into()),
    }
}

const PICTURE_TYPES: [&str; 6] = ["png", "jpg", "jpeg", "svg", "ico", "bmp"];
const PROGRAM_TYPES: [&str; 2] = ["exe", "lnk"];

/// Lists a folder for the picture or program browser. No `path`: the places
/// (drives and the Pictures folder).
pub fn browse(path: Option<&str>, want: BrowseWant) -> Result<IconsReply, String> {
    let Some(path) = path.filter(|p| !p.is_empty()) else {
        return Ok(IconsReply::Folder { path: None, parent: None, entries: places(want), more: false });
    };
    let dir = PathBuf::from(path);
    if !dir.is_absolute() {
        return Err("That folder could not be opened.".into());
    }
    let read =
        std::fs::read_dir(&dir).map_err(|_| "That folder could not be opened. Is the USB stick still plugged in?")?;
    let wanted: &[&str] = match want {
        BrowseWant::Picture => &PICTURE_TYPES,
        BrowseWant::Program => &PROGRAM_TYPES,
    };
    let mut folders = Vec::new();
    let mut files = Vec::new();
    for entry in read.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') || name.starts_with('$') {
            continue;
        }
        let Ok(kind) = entry.file_type() else { continue };
        let full = entry.path().to_string_lossy().into_owned();
        if kind.is_dir() {
            folders.push(FolderEntry { name, path: full, kind: EntryKind::Folder });
        } else {
            let ext = Path::new(&name).extension().and_then(|e| e.to_str()).unwrap_or_default().to_ascii_lowercase();
            if wanted.contains(&ext.as_str()) {
                let kind = if want == BrowseWant::Picture { EntryKind::Picture } else { EntryKind::Program };
                files.push(FolderEntry { name, path: full, kind });
            }
        }
    }
    let by_name = |a: &FolderEntry, b: &FolderEntry| a.name.to_lowercase().cmp(&b.name.to_lowercase());
    folders.sort_by(by_name);
    files.sort_by(by_name);
    let mut entries = folders;
    entries.extend(files);
    let more = entries.len() > MAX_ENTRIES;
    entries.truncate(MAX_ENTRIES);
    let parent = Some(dir.parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default());
    Ok(IconsReply::Folder { path: Some(dir.to_string_lossy().into_owned()), parent, entries, more })
}

/// Where programs and shortcuts usually are (Add an app's Browse, Saturday
/// item 4): the Start menu's shortcuts first, then the desktops, the program
/// folders and Downloads. Only the folders that exist; `var` reads the
/// environment (a test passes its own).
pub fn program_places(var: impl Fn(&str) -> Option<std::ffi::OsString>) -> Vec<FolderEntry> {
    let under =
        |name: &str, rest: &[&str]| var(name).map(|base| rest.iter().fold(PathBuf::from(base), |p, part| p.join(part)));
    let start = ["Microsoft", "Windows", "Start Menu", "Programs"];
    let candidates = [
        ("Start menu", under("APPDATA", &start)),
        ("Start menu (everyone)", under("ProgramData", &start)),
        ("Desktop", under("USERPROFILE", &["Desktop"])),
        ("Desktop (everyone)", under("PUBLIC", &["Desktop"])),
        ("Program Files", under("ProgramFiles", &[])),
        ("Program Files (x86)", under("ProgramFiles(x86)", &[])),
        ("Downloads", under("USERPROFILE", &["Downloads"])),
    ];
    let mut seen = std::collections::BTreeSet::new();
    candidates
        .into_iter()
        .filter_map(|(name, path)| Some((name, path?)))
        .filter(|(_, path)| path.is_dir() && seen.insert(path.clone()))
        .map(|(name, path)| FolderEntry {
            name: name.into(),
            path: path.to_string_lossy().into_owned(),
            kind: EntryKind::Folder,
        })
        .collect()
}

/// The places a browse starts from: for programs, `program_places` first;
/// then the drives (USB sticks named as such); for pictures, the Pictures folder.
fn places(want: BrowseWant) -> Vec<FolderEntry> {
    let mut out = match want {
        BrowseWant::Program => program_places(|name| std::env::var_os(name)),
        BrowseWant::Picture => Vec::new(),
    };
    out.extend(drives_and_pictures(want));
    out
}

/// Drives (USB sticks named as such) and, for pictures, the Pictures folder.
fn drives_and_pictures(want: BrowseWant) -> Vec<FolderEntry> {
    let mut out = Vec::new();
    #[cfg(windows)]
    {
        use super::windows::{DriveKind, drive_kind};
        // A: and B: are skipped: probing an empty floppy drive is slow.
        for letter in 'C'..='Z' {
            let root = format!("{letter}:\\");
            let kind = drive_kind(Path::new(&root));
            if matches!(kind, DriveKind::Other) || !Path::new(&root).exists() {
                continue;
            }
            let (name, kind) = match kind {
                DriveKind::Removable => (format!("USB stick ({letter}:)"), EntryKind::Usb),
                DriveKind::Disc => (format!("Disc ({letter}:)"), EntryKind::Drive),
                _ => (format!("This computer ({letter}:)"), EntryKind::Drive),
            };
            out.push(FolderEntry { name, path: root, kind });
        }
    }
    #[cfg(not(windows))]
    out.push(FolderEntry { name: "This computer".into(), path: "/".into(), kind: EntryKind::Drive });
    let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" });
    let pictures = home.map(|h| Path::new(&h).join("Pictures")).filter(|p| want == BrowseWant::Picture && p.is_dir());
    if let Some(pictures) = pictures {
        out.push(FolderEntry {
            name: "Pictures".into(),
            path: pictures.to_string_lossy().into_owned(),
            kind: EntryKind::Folder,
        });
    }
    out
}

/// Standard base64 with padding (RFC 4648), for preview data addresses.
pub fn base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b = [chunk[0], *chunk.get(1).unwrap_or(&0), *chunk.get(2).unwrap_or(&0)];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(ALPHABET[((n >> (18 - 6 * i)) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::apps::IconRef;
    use crate::icons::BundledSet;
    use crate::icons::fetch::tests::FakeFetcher;
    use crate::icons::picture::tests::{png_of, two_colour};
    use crate::icons::resolve::NoExeIcons;
    use crate::icons::store::tests::temp_paths;

    fn setup(name: &str) -> ConfigPaths {
        let paths = temp_paths(&format!("req-{name}"));
        let app: AppEntry = serde_json::from_str(
            r#"{"schema":1,"id":"photos","name":"Family Photos","launch":{"kind":"website","url":"https://example.invalid/"}}"#,
        )
        .unwrap();
        paths.save_app(&app).unwrap();
        paths
    }

    fn with_ctx<T>(paths: &ConfigPaths, f: impl FnOnce(&Context) -> T) -> T {
        let fetcher = FakeFetcher::default();
        let set = BundledSet::new(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../resources/icons"));
        let ctx = Context {
            paths,
            sources: IconSources { fetcher: &fetcher, exe: &NoExeIcons, bundled: Some(&set), pack_dir: None },
        };
        f(&ctx)
    }

    fn request(json: &str) -> IconsRequest {
        serde_json::from_str(json).unwrap()
    }

    fn app(paths: &ConfigPaths) -> AppEntry {
        load_app(paths, "photos").unwrap()
    }

    #[test]
    fn wire_format() {
        let r = request(
            r#"{"action":"set","appId":"photos","pick":{"from":"file","path":"E:\\a.jpg"},"crop":{"mode":"fill","zoom":1.5}}"#,
        );
        let IconsRequest::Set { crop, pick, .. } = &r else { panic!("{r:?}") };
        assert_eq!(crop.center_x, 0.5, "missing crop fields take their defaults");
        assert_eq!(pick, &IconPick::File { path: "E:\\a.jpg".into() });
        let r = request(r#"{"action":"browse","want":"program"}"#);
        assert_eq!(r, IconsRequest::Browse { path: None, want: BrowseWant::Program });
        let reply = IconsReply::Done { app_id: None, message: "x".into() };
        assert_eq!(serde_json::to_string(&reply).unwrap(), r#"{"kind":"done","appId":null,"message":"x"}"#);
        let r =
            request(r##"{"action":"background","appId":"photos","background":{"mode":"color","color":"#1d1838"}}"##);
        assert!(matches!(r, IconsRequest::Background { background: TileBackground::Color { .. }, .. }));
    }

    #[test]
    fn set_preview_reset_and_background() {
        let paths = setup("flow");
        let picture = paths.root.join("garden.png");
        std::fs::write(&picture, png_of(&two_colour(300, 200))).unwrap();
        let path = picture.to_string_lossy().replace('\\', "\\\\");
        with_ctx(&paths, |ctx| {
            let preview = handle(
                &request(&format!(
                    r#"{{"action":"preview","appId":"photos","pick":{{"from":"file","path":"{path}"}}}}"#
                )),
                ctx,
            );
            let IconsReply::Preview { image, .. } = &preview.reply else { panic!("{preview:?}") };
            assert!(image.starts_with("data:image/png;base64,iVBOR"), "{}", &image[..40]);
            assert!(!preview.apps_changed);

            let set = handle(
                &request(&format!(
                    r#"{{"action":"set","appId":"photos","pick":{{"from":"file","path":"{path}"}},"crop":{{"mode":"fill"}}}}"#
                )),
                ctx,
            );
            assert!(set.apps_changed, "{set:?}");
            assert!(matches!(app(&paths).icon.custom, Some(IconRef::Cached { .. })));

            let tile = handle(&request(r#"{"action":"describe","appId":"photos"}"#), ctx);
            let IconsReply::Tile { source, background, .. } = tile.reply else { panic!() };
            assert_eq!((source, background), (IconSource::Custom, TileBackground::Auto));

            handle(&request(r#"{"action":"set","appId":"photos","pick":{"from":"bundled","name":"photos"}}"#), ctx);
            assert_eq!(app(&paths).icon.custom, Some(IconRef::Bundled { name: "photos".into() }));

            handle(
                &request(
                    r##"{"action":"background","appId":"photos","background":{"mode":"color","color":"#1d1838"}}"##,
                ),
                ctx,
            );
            assert!(matches!(app(&paths).tile.background, TileBackground::Color { .. }));

            handle(&request(r#"{"action":"reset","appId":"photos"}"#), ctx);
            assert_eq!(app(&paths).icon.custom, None);

            let refreshed = handle(&request(r#"{"action":"refresh"}"#), ctx);
            assert!(refreshed.apps_changed);
            assert_eq!(
                app(&paths).icon.resolved.unwrap().source,
                IconSource::Bundled,
                "\"Photos\" matches the bundled set"
            );
        });
        let _ = std::fs::remove_dir_all(&paths.root);
    }

    #[test]
    fn failures_are_plain_and_change_nothing() {
        let paths = setup("fail");
        std::fs::write(paths.root.join("notes.png"), "not a picture").unwrap();
        let notes = paths.root.join("notes.png").to_string_lossy().replace('\\', "\\\\");
        with_ctx(&paths, |ctx| {
            for json in [
                format!(r#"{{"action":"set","appId":"photos","pick":{{"from":"file","path":"{notes}"}}}}"#),
                r#"{"action":"set","appId":"ghost","pick":{"from":"bundled","name":"tv"}}"#.into(),
                r#"{"action":"set","appId":"photos","pick":{"from":"bundled","name":"brand"}}"#.into(),
                r#"{"action":"preview","appId":"photos","pick":{"from":"program","path":"C:\\x.exe"}}"#.into(),
                r#"{"action":"browse","path":"relative\\folder","want":"picture"}"#.into(),
            ] {
                let out = handle(&request(&json), ctx);
                let IconsReply::Failed { message, .. } = &out.reply else { panic!("{json}: {out:?}") };
                assert!(!out.apps_changed);
                assert!(message.ends_with('.'), "plain sentence: {message}");
            }
        });
        assert_eq!(app(&paths).icon.custom, None);
        let _ = std::fs::remove_dir_all(&paths.root);
    }

    #[test]
    fn programs_start_in_the_start_menu_then_the_desktop() {
        let root = std::env::temp_dir().join(format!("tenfoot-places-{}", std::process::id()));
        let start = root.join("roaming").join("Microsoft").join("Windows").join("Start Menu").join("Programs");
        std::fs::create_dir_all(&start).unwrap();
        std::fs::create_dir_all(root.join("me").join("Desktop")).unwrap();
        let var = |name: &str| match name {
            "APPDATA" => Some(root.join("roaming").into_os_string()),
            "USERPROFILE" => Some(root.join("me").into_os_string()),
            // Set but missing on disk: left out.
            "ProgramFiles" => Some(root.join("nowhere").into_os_string()),
            _ => None,
        };
        let names: Vec<String> = program_places(var).into_iter().map(|e| e.name).collect();
        assert_eq!(names, ["Start menu", "Desktop"]);
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn browse_lists_folders_then_matching_files() {
        let paths = setup("browse");
        let dir = paths.root.join("stick");
        std::fs::create_dir_all(dir.join("Holiday")).unwrap();
        std::fs::create_dir_all(dir.join(".hidden")).unwrap();
        for f in ["b.JPG", "a.png", "notes.txt", "game.exe", "c.svg"] {
            std::fs::write(dir.join(f), "x").unwrap();
        }
        let IconsReply::Folder { entries, parent, more, .. } =
            browse(Some(&dir.to_string_lossy()), BrowseWant::Picture).unwrap()
        else {
            panic!()
        };
        let names: Vec<_> = entries.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, ["Holiday", "a.png", "b.JPG", "c.svg"]);
        assert_eq!(parent.as_deref(), Some(paths.root.to_string_lossy().as_ref()));
        assert!(!more);
        let IconsReply::Folder { entries, .. } = browse(Some(&dir.to_string_lossy()), BrowseWant::Program).unwrap()
        else {
            panic!()
        };
        assert_eq!(entries.iter().map(|e| e.name.as_str()).collect::<Vec<_>>(), ["Holiday", "game.exe"]);
        let IconsReply::Folder { path, parent, entries, .. } = browse(None, BrowseWant::Picture).unwrap() else {
            panic!()
        };
        assert_eq!((path, parent), (None, None));
        assert!(!entries.is_empty(), "at least the system drive");
        let _ = std::fs::remove_dir_all(&paths.root);
    }

    #[test]
    fn base64_matches_the_standard() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
        assert_eq!(base64(&[0xff, 0xfe]), "//4=");
    }
}
