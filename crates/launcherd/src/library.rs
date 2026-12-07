//! "Add an app" in the daemon (the app library, slint-rebuild): the catalog
//! requests (`catalog {categories / search / add / install}`), the list of
//! apps already on this PC (`installedApps`) and adding a tile (`addApp`).
//!
//! Finding apps is read only (`platform::AppScan`); nothing is installed or
//! started here. A new tile never overwrites an app: it gets a free ID.

use launcher_core::apps::{AppEntry, RowsFile};
use launcher_core::catalog::{self, Catalog, Found};
use launcher_core::config::{ConfigPaths, read_json};
use launcher_core::protocol::{CatalogEntry, CatalogKind, CatalogReply, DaemonMessage, InstalledApp};

use crate::platform::AppScan;
use crate::supervisor::save_rows;

/// Shortcuts that are apps (no uninstallers or help pages), one per name
/// (the first wins: the Start menu before the desktop), sorted by name.
pub fn tidy(apps: Vec<InstalledApp>) -> Vec<InstalledApp> {
    let mut seen = std::collections::BTreeSet::new();
    let mut kept: Vec<InstalledApp> = apps
        .into_iter()
        .filter(|a| !catalog::is_helper_shortcut(&a.name) && !a.name.trim().is_empty())
        .filter(|a| seen.insert(a.name.to_lowercase()))
        .collect();
    kept.sort_by_key(|a| a.name.to_lowercase());
    kept
}

/// `installedApps`: may take a few seconds (run it as a job).
pub fn installed(scan: &dyn AppScan) -> DaemonMessage {
    let (apps, message) = scan.installed();
    DaemonMessage::InstalledApps { apps: tidy(apps), message }
}

/// Where an entry is on this PC; `None` when it is not here (yet).
pub fn find(entry: &CatalogEntry, scan: &dyn AppScan) -> Option<Found> {
    match entry.kind {
        CatalogKind::Website => Some(Found::Website),
        CatalogKind::WindowsApp => {
            if let Some(path) = scan.find_program(&entry.paths) {
                return Some(Found::Program(path));
            }
            let id = entry.store_app.as_deref()?;
            scan.known_store_app(id).unwrap_or(false).then_some(Found::Store)
        }
    }
}

/// `catalog search`: the matching entries and which Windows apps are here.
/// Lists the Store apps once when an entry needs them and nobody has yet.
pub fn search(catalog: &Catalog, scan: &dyn AppScan, query: &str, category: Option<&str>) -> DaemonMessage {
    let entries: Vec<CatalogEntry> = catalog.search(query, category).into_iter().cloned().collect();
    let needs_store =
        entries.iter().any(|e| e.store_app.as_deref().is_some_and(|id| scan.known_store_app(id).is_none()));
    if needs_store {
        let _ = scan.installed();
    }
    let installed = entries
        .iter()
        .filter(|e| e.kind == CatalogKind::WindowsApp && find(e, scan).is_some())
        .map(|e| e.id.clone())
        .collect();
    DaemonMessage::Catalog { reply: CatalogReply::Results { entries, installed } }
}

/// Writes a new app under a free ID (from `app.id`) and puts it at the end
/// of `row_id` (the first row when absent or unknown). Without a `rows.json`
/// every app shows already, so none is written. Returns the ID used.
pub fn add_app_files(paths: &ConfigPaths, app: &AppEntry, row_id: Option<&str>) -> Result<String, String> {
    let mut app = app.clone();
    app.id = catalog::unique_id(&app.id, |id| paths.app_file(id).exists());
    app.validate().map_err(|p| p.join("; "))?;
    let rows = match read_json::<RowsFile>(&paths.rows_file()) {
        Ok(rows) => rows,
        Err(e) => return Err(format!("rows.json could not be read: {e}")),
    };
    paths.save_app(&app)?;
    if let Some(mut rows) = rows {
        let at = row_id.and_then(|r| rows.rows.iter().position(|row| row.id == r)).unwrap_or(0);
        match rows.rows.get_mut(at) {
            Some(row) => row.apps.push(app.id.clone()),
            None => rows = RowsFile::single_row(vec![app.id.clone()]),
        }
        save_rows(paths, &rows)?;
    }
    Ok(app.id)
}

/// `addApp`: the answer, and whether the apps changed.
pub fn add_app(paths: &ConfigPaths, app: &AppEntry, row_id: Option<&str>) -> (DaemonMessage, bool) {
    match add_app_files(paths, app, row_id) {
        Ok(id) => (
            DaemonMessage::AppAdded {
                ok: true,
                app_id: Some(id),
                message: format!("{} is on the home screen now.", app.name),
            },
            true,
        ),
        Err(e) => (
            DaemonMessage::AppAdded { ok: false, app_id: None, message: format!("{} was not added: {e}", app.name) },
            false,
        ),
    }
}

/// `catalog add`: the answer, and whether the apps changed.
pub fn add_entry(
    catalog: &Catalog,
    scan: &dyn AppScan,
    paths: &ConfigPaths,
    entry_id: &str,
    row_id: &str,
) -> (DaemonMessage, bool) {
    let failed = |message: String| {
        let reply = CatalogReply::Failed { entry_id: Some(entry_id.to_string()), message };
        (DaemonMessage::Catalog { reply }, false)
    };
    let Some(entry) = catalog.find(entry_id) else {
        return failed("That app is not in Tenfoot's list.".into());
    };
    let Some(found) = find(entry, scan) else {
        return failed(format!("{} is not on this PC. Install it first, then add it here.", entry.name));
    };
    let Some(app) = catalog::entry_app(entry, &found) else {
        return failed(format!("{} could not be added.", entry.name));
    };
    match add_app_files(paths, &app, Some(row_id)) {
        Ok(id) => {
            let message = format!("{} is on the home screen now.", entry.name);
            let reply = CatalogReply::Done { entry_id: entry_id.to_string(), app_id: Some(id), message };
            (DaemonMessage::Catalog { reply }, true)
        }
        Err(e) => failed(format!("{} was not added: {e}", entry.name)),
    }
}

/// `catalog install`: Tenfoot installs nothing from the library yet.
pub fn install(catalog: &Catalog, entry_id: &str) -> DaemonMessage {
    let name = catalog.find(entry_id).map_or("This app", |e| e.name.as_str());
    let message = format!("Tenfoot does not install apps yet. Install {name} on this PC, then add it here.");
    DaemonMessage::Catalog { reply: CatalogReply::Failed { entry_id: Some(entry_id.to_string()), message } }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::fake::apps::FakeAppScan;
    use launcher_core::apps::Launch;
    use launcher_core::protocol::InstalledKind;

    fn shortcut(name: &str) -> InstalledApp {
        InstalledApp { name: name.into(), kind: InstalledKind::Shortcut, target: format!(r"C:\Start\{name}.lnk") }
    }

    fn temp_paths(tag: &str) -> ConfigPaths {
        let root = std::env::temp_dir().join(format!("tenfoot-library-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).expect("a temp folder");
        ConfigPaths::new(&root)
    }

    #[test]
    fn helpers_and_doubles_are_left_out() {
        let list =
            tidy(vec![shortcut("Zed"), shortcut("Uninstall Zed"), shortcut("alpha"), shortcut("ZED"), shortcut(" ")]);
        let names: Vec<&str> = list.iter().map(|a| a.name.as_str()).collect();
        assert_eq!(names, ["alpha", "Zed"]);
    }

    #[test]
    fn search_marks_what_is_here_and_lists_store_apps_once() {
        let catalog = Catalog::builtin();
        let store = InstalledApp {
            name: "Xbox".into(),
            kind: InstalledKind::StoreApp,
            target: "Microsoft.GamingApp_8wekyb3d8bbwe!Microsoft.Xbox.App".into(),
        };
        let scan = FakeAppScan::new(vec![store], vec![r"%ProgramFiles%\Kodi\kodi.exe".into()]);
        let DaemonMessage::Catalog { reply: CatalogReply::Results { entries, installed } } =
            search(&catalog, &scan, "", None)
        else {
            panic!("results")
        };
        assert_eq!(entries.len(), catalog.entries.len());
        assert!(installed.contains(&"kodi".to_string()));
        assert!(installed.contains(&"xbox-app".to_string()));
        assert!(!installed.contains(&"vlc".to_string()));
        assert!(!installed.iter().any(|id| catalog.find(id).is_some_and(|e| e.kind == CatalogKind::Website)));
        assert_eq!(scan.scans(), 1);
        let _ = search(&catalog, &scan, "games", None);
        assert_eq!(scan.scans(), 1, "the Store list is read once");
    }

    #[test]
    fn adding_never_overwrites_and_goes_in_the_row() {
        let paths = temp_paths("add");
        let rows = RowsFile {
            schema: 1,
            rows: vec![
                launcher_core::apps::Row { id: "watch".into(), title: "Watch".into(), apps: vec![] },
                launcher_core::apps::Row { id: "play".into(), title: "Play".into(), apps: vec![] },
            ],
        };
        save_rows(&paths, &rows).expect("rows");
        let app = catalog::website_app("News", "https://news.example", Default::default());
        let (first, changed) = add_app(&paths, &app, Some("play"));
        assert!(
            changed
                && matches!(first, DaemonMessage::AppAdded { ok: true, ref app_id, .. } if app_id.as_deref() == Some("news"))
        );
        let (second, _) = add_app(&paths, &app, Some("nowhere"));
        assert!(
            matches!(second, DaemonMessage::AppAdded { ok: true, ref app_id, .. } if app_id.as_deref() == Some("news-2"))
        );
        let rows: RowsFile = read_json(&paths.rows_file()).unwrap().unwrap();
        assert_eq!(rows.rows[0].apps, ["news-2"]);
        assert_eq!(rows.rows[1].apps, ["news"]);

        let catalog = Catalog::builtin();
        let scan = FakeAppScan::new(vec![], vec![r"%ProgramFiles(x86)%\Steam\steam.exe".into()]);
        let (done, changed) = add_entry(&catalog, &scan, &paths, "steam-big-picture", "play");
        assert!(changed, "{done:?}");
        let steam: AppEntry = read_json(&paths.app_file("steam-big-picture")).unwrap().unwrap();
        assert!(matches!(&steam.launch, Launch::Program { args, .. } if args == &["-bigpicture"]));
        let (missing, changed) = add_entry(&catalog, &scan, &paths, "vlc", "play");
        assert!(!changed);
        assert!(
            matches!(missing, DaemonMessage::Catalog { reply: CatalogReply::Failed { ref message, .. } } if message.contains("not on this PC"))
        );
        let bad = catalog::website_app("", "nope", Default::default());
        assert!(matches!(add_app(&paths, &bad, None).0, DaemonMessage::AppAdded { ok: false, .. }));
        let _ = std::fs::remove_dir_all(&paths.root);
    }
}
