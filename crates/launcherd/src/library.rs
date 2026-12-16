//! "Add an app" in the daemon (the app library, slint-rebuild): the catalog
//! requests (`catalog {categories / search / add / install}`), the list of
//! apps already on this PC (`installedApps`) and adding a tile (`addApp`).
//!
//! Finding apps is read only (`platform::AppScan`). Installing an entry runs
//! Tenfoot's own setup script or winget through the `Scripts` runner, as a
//! job. A new tile never overwrites an app: it gets a free ID.

use launcher_core::apps::{AppEntry, Launch, RowsFile, WindowMode};
use launcher_core::catalog::{self, Catalog, Found};
use launcher_core::config::{ConfigPaths, read_json};
use launcher_core::protocol::{
    CatalogEntry, CatalogKind, CatalogReply, DaemonMessage, InstallChoice, InstallStage, InstalledApp, InstalledKind,
    PackageSource, SetupEvent,
};

use crate::packages::{self, InstallJob};
use crate::platform::AppScan;
use crate::registry::{check_rows, place_in_row, save_rows};
use launcher_core::sentences;

/// Shortcuts that are apps (no uninstallers or help pages), one per name
/// (the first wins: the Start menu before the desktop), sorted by name.
pub fn tidy(apps: Vec<InstalledApp>) -> Vec<InstalledApp> {
    let mut seen = std::collections::BTreeSet::new();
    let mut kept: Vec<InstalledApp> = apps
        .into_iter()
        // Help links and uninstallers are shortcuts; a Store app is always an app.
        .filter(|a| a.kind == InstalledKind::StoreApp || !catalog::is_helper_shortcut(&a.name))
        .filter(|a| !a.name.trim().is_empty())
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
        CatalogKind::BuiltIn => Some(Found::BuiltIn),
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
    let mut app = web_app_from_lnk_file(website_from_url_file(app.clone()));
    app.id = catalog::unique_id(&app.id, |id| paths.app_file(id).exists());
    app.validate().map_err(|p| p.join("; "))?;
    let rows = match read_json::<RowsFile>(&paths.rows_file()) {
        Ok(rows) => rows,
        Err(e) => return Err(format!("rows.json could not be read: {e}")),
    };
    // The new rows are checked before the app file is written: both, or neither.
    let rows = rows.map(|mut rows| {
        place_in_row(&mut rows, &app.id, row_id);
        rows
    });
    if let Some(rows) = &rows {
        check_rows(rows)?;
    }
    paths.save_app(&app)?;
    if let Some(rows) = rows {
        save_rows(paths, &rows)?;
    }
    Ok(app.id)
}

/// The `http(s)` address in a `.url` file's `[InternetShortcut]` section.
pub fn web_address(text: &str) -> Option<String> {
    let mut in_section = false;
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            in_section = line.eq_ignore_ascii_case("[InternetShortcut]");
            continue;
        }
        let Some((key, value)) = line.split_once('=') else { continue };
        if in_section && key.trim().eq_ignore_ascii_case("URL") {
            let url = value.trim();
            let lower = url.to_ascii_lowercase();
            return (lower.starts_with("https://") || lower.starts_with("http://")).then(|| url.to_string());
        }
    }
    None
}

/// A `.url` shortcut to a website becomes a full-screen website tile with its
/// own browser profile (rule 2), instead of a tab in whatever browser runs.
/// A `.lnk` that starts an installed web app (PWA) becomes a web-app tile
/// in the person's own browser profile, where the app is installed (their
/// choice, unlike website tiles, which keep separate profiles).
fn web_app_from_lnk_file(app: AppEntry) -> AppEntry {
    let Launch::Shortcut { path } = &app.launch else { return app };
    if !path.to_ascii_lowercase().ends_with(".lnk") {
        return app;
    }
    let found = std::fs::read(path)
        .ok()
        .and_then(|bytes| launcher_core::shortcut::parse_lnk(&bytes))
        .and_then(|link| launcher_core::shortcut::installed_web_app(&link));
    match found {
        Some(web) => AppEntry { launch: catalog::installed_web_app_tile(&app.name, &web).launch, ..app },
        None => app,
    }
}

fn website_from_url_file(app: AppEntry) -> AppEntry {
    let Launch::Shortcut { path } = &app.launch else { return app };
    if !path.to_ascii_lowercase().ends_with(".url") {
        return app;
    }
    match std::fs::read_to_string(path).ok().as_deref().and_then(web_address) {
        Some(url) => AppEntry { launch: catalog::website_app(&app.name, &url, WindowMode::Fullscreen).launch, ..app },
        None => app,
    }
}

/// `addApp`: the answer, and whether the apps changed.
pub fn add_app(paths: &ConfigPaths, app: &AppEntry, row_id: Option<&str>) -> (DaemonMessage, bool) {
    match add_app_files(paths, app, row_id) {
        Ok(id) => {
            (DaemonMessage::AppAdded { ok: true, app_id: Some(id), message: sentences::catalog_added(&app.name) }, true)
        }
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
    add_entry_to(catalog, scan, paths, entry_id, Some(row_id))
}

/// `add_entry` with the row optional (the first row when absent).
fn add_entry_to(
    catalog: &Catalog,
    scan: &dyn AppScan,
    paths: &ConfigPaths,
    entry_id: &str,
    row_id: Option<&str>,
) -> (DaemonMessage, bool) {
    let failed = |message: String| {
        let reply = CatalogReply::Failed { entry_id: Some(entry_id.to_string()), message };
        (DaemonMessage::Catalog { reply }, false)
    };
    let Some(entry) = catalog.find(entry_id) else {
        return failed("That app is not in Tenfoot's list.".into());
    };
    let Some(found) = find(entry, scan) else {
        return failed(sentences::catalog_not_on_this_pc(&entry.name));
    };
    let Some(app) = catalog::entry_app(entry, &found) else {
        return failed(format!("{} could not be added.", entry.name));
    };
    match add_app_files(paths, &app, row_id) {
        Ok(id) => {
            let message = sentences::catalog_added(&entry.name);
            let reply = CatalogReply::Done { entry_id: entry_id.to_string(), app_id: Some(id), message };
            (DaemonMessage::Catalog { reply }, true)
        }
        Err(e) => failed(format!("{} was not added: {e}", entry.name)),
    }
}

/// How Tenfoot installs a catalog entry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EntryInstaller {
    /// One of Tenfoot's own setup scripts (`scripts/setup/`).
    Setup(InstallChoice),
    /// A winget package from winget's own source.
    Winget(String),
}

/// The installer for an entry: Tenfoot's own script for the GitHub programs
/// it knows, otherwise the entry's winget ID; `None` when Tenfoot cannot
/// install it.
pub fn entry_installer(entry: &CatalogEntry) -> Option<EntryInstaller> {
    if let Some(choice) = catalog::setup_installer(entry) {
        return Some(EntryInstaller::Setup(choice));
    }
    let id = entry.winget.as_deref().filter(|id| packages::valid_id(PackageSource::Winget, id))?;
    Some(EntryInstaller::Winget(id.to_string()))
}

/// `catalog install` of an entry in Tenfoot's list: installs it (sending
/// `progress` on the way), then adds its tile like `catalog add`. An entry
/// already on this PC is only added. Returns the answer and whether the
/// apps changed. Slow: run it as a job.
pub fn install_entry(
    job: &InstallJob,
    catalog: &Catalog,
    entry_id: &str,
    row_id: Option<&str>,
    progress: &mut dyn FnMut(DaemonMessage),
) -> (DaemonMessage, bool) {
    let failed = |message: String| {
        let reply = CatalogReply::Failed { entry_id: Some(entry_id.to_string()), message };
        (DaemonMessage::Catalog { reply }, false)
    };
    let Some(entry) = catalog.find(entry_id) else {
        return failed("That app is not in Tenfoot's list.".into());
    };
    if find(entry, job.scan).is_some() {
        return add_entry_to(catalog, job.scan, job.paths, entry_id, row_id);
    }
    let Some(installer) = entry_installer(entry) else {
        return failed(sentences::catalog_no_installs(&entry.name));
    };
    let Some(dir) = job.dir else {
        return failed(format!("{} could not be installed: Tenfoot's setup scripts are missing.", entry.name));
    };
    let name = entry.name.as_str();
    let mut say = |stage: InstallStage| {
        if let Some(message) = packages::stage_words(stage, name) {
            let reply = CatalogReply::Progress { entry_id: entry_id.to_string(), stage, message };
            progress(DaemonMessage::Catalog { reply });
        }
    };
    say(InstallStage::Checking);
    let (before, _) = job.scan.installed();
    let outcome = match &installer {
        EntryInstaller::Setup(choice) => {
            let mut last = None;
            let r = crate::setup::install(job.scripts, Some(dir), *choice, &mut |e| {
                if let SetupEvent::InstallProgress { stage, .. } = e
                    && last != Some(stage)
                {
                    last = Some(stage);
                    say(stage);
                }
            });
            if r.ok { Ok(()) } else { Err(Some(r.message).filter(|m| !m.is_empty())) }
        }
        EntryInstaller::Winget(id) => {
            packages::run_install(job.scripts, dir, PackageSource::Winget, id, &mut say).map(|_| ())
        }
    };
    match outcome {
        Ok(()) => {}
        Err(Some(message)) => return failed(message),
        Err(None) => return failed(format!("{name} could not be installed.")),
    }
    // Where the list expects it, else whatever appeared under its name (a
    // per-user install may land somewhere else).
    if find(entry, job.scan).is_some() {
        let (reply, changed) = add_entry_to(catalog, job.scan, job.paths, entry_id, row_id);
        return (installed_reply(reply, name), changed);
    }
    let (after, _) = job.scan.installed();
    packages::add_new_app(job, entry_id, name, &before, after, row_id)
}

/// "Added" after an install says "installed" too.
fn installed_reply(reply: DaemonMessage, name: &str) -> DaemonMessage {
    match reply {
        DaemonMessage::Catalog { reply: CatalogReply::Done { entry_id, app_id, .. } } => DaemonMessage::Catalog {
            reply: CatalogReply::Done {
                entry_id,
                app_id,
                message: format!("{name} is installed and on your home screen."),
            },
        },
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::fake::apps::FakeAppScan;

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
    fn install_runs_the_right_installer_then_adds_the_tile() {
        use crate::setup::FakeScripts;
        let catalog = Catalog::builtin();
        let dir = std::path::Path::new("setup");
        let replies = |job: &InstallJob, id: &str| {
            let mut seen = Vec::new();
            let (last, changed) = install_entry(job, &catalog, id, None, &mut |m| seen.push(m));
            (seen, last, changed)
        };

        // VacuumTube: Tenfoot's own script, then the shortcut that appeared.
        let paths = temp_paths("install-vt");
        let scripts = FakeScripts::default().answer(
            "Install-VacuumTube.ps1",
            &[
                "STAGE: downloading",
                "  VacuumTube-Setup.exe v2.1.1 (241 MB)",
                "STAGE: installing",
                r#"RESULT: {"ok":true}"#,
            ],
            0,
        );
        let scan = FakeAppScan::new(vec![], vec![]).with_later(vec![shortcut("VacuumTube")]);
        let job = InstallJob { scripts: &scripts, dir: Some(dir), scan: &scan, paths: &paths };
        let (progress, last, changed) = replies(&job, "youtube-tv-app");
        assert_eq!(scripts.calls(), ["Install-VacuumTube.ps1"]);
        let stages: Vec<InstallStage> = progress
            .iter()
            .filter_map(|m| match m {
                DaemonMessage::Catalog { reply: CatalogReply::Progress { stage, .. } } => Some(*stage),
                _ => None,
            })
            .collect();
        assert_eq!(stages, [InstallStage::Checking, InstallStage::Downloading, InstallStage::Installing]);
        let DaemonMessage::Catalog { reply: CatalogReply::Done { app_id: Some(_), message, .. } } = last else {
            panic!("{last:?}")
        };
        assert_eq!(message, "YouTube for TV is installed and on your home screen.");
        assert!(changed);

        // VLC: winget, then the catalog's own path, so its own tile.
        let paths = temp_paths("install-vlc");
        let scripts = FakeScripts::default().answer("Install-Package.ps1", &[r#"RESULT: {"ok":true}"#], 0);
        // The program is only there after the scan taken before the install.
        struct AfterInstall(FakeAppScan);
        impl AppScan for AfterInstall {
            fn installed(&self) -> (Vec<InstalledApp>, Option<String>) {
                self.0.installed()
            }
            fn find_program(&self, paths: &[String]) -> Option<String> {
                (self.0.scans() >= 1).then(|| self.0.find_program(paths)).flatten()
            }
            fn known_store_app(&self, id: &str) -> Option<bool> {
                self.0.known_store_app(id)
            }
        }
        let vlc = r"%ProgramFiles%\VideoLAN\VLC\vlc.exe".to_string();
        let scan = AfterInstall(FakeAppScan::new(vec![], vec![vlc]));
        let job = InstallJob { scripts: &scripts, dir: Some(dir), scan: &scan, paths: &paths };
        let (_, last, changed) = replies(&job, "vlc");
        assert_eq!(scripts.calls(), ["Install-Package.ps1 -Id VideoLAN.VLC -Source winget"]);
        assert!(
            matches!(&last, DaemonMessage::Catalog { reply: CatalogReply::Done { app_id: Some(_), message, .. } }
                if message == "VLC media player is installed and on your home screen."),
            "{last:?}"
        );
        assert!(changed);

        // Already on this PC: only added, nothing runs.
        let paths = temp_paths("install-kodi");
        let scripts = FakeScripts::default();
        let scan = FakeAppScan::new(vec![], vec![r"%ProgramFiles%\Kodi\kodi.exe".into()]);
        let job = InstallJob { scripts: &scripts, dir: Some(dir), scan: &scan, paths: &paths };
        let (_, last, changed) = replies(&job, "kodi");
        assert!(scripts.calls().is_empty());
        assert!(matches!(last, DaemonMessage::Catalog { reply: CatalogReply::Done { app_id: Some(_), .. } }));
        assert!(changed);

        // No installer known, and an install that fails: plain answers.
        let scan = FakeAppScan::default();
        let job = InstallJob { scripts: &scripts, dir: Some(dir), scan: &scan, paths: &paths };
        let (_, last, _) = replies(&job, "xbox-app");
        assert!(
            matches!(&last, DaemonMessage::Catalog { reply: CatalogReply::Failed { message, .. } }
                if message == &sentences::catalog_no_installs("Xbox")),
            "{last:?}"
        );
        let scripts = FakeScripts::default().answer(
            "Install-Package.ps1",
            &[r#"RESULT: {"ok":false,"message":"Kodi can only be installed for everyone on this PC."}"#],
            1,
        );
        let job = InstallJob { scripts: &scripts, dir: Some(dir), scan: &scan, paths: &paths };
        let (_, last, changed) = replies(&job, "kodi");
        assert!(
            matches!(&last, DaemonMessage::Catalog { reply: CatalogReply::Failed { message, .. } }
                if message.starts_with("Kodi can only be installed")),
            "{last:?}"
        );
        assert!(!changed);
    }

    #[test]
    fn every_installable_entry_has_a_checked_installer() {
        let catalog = Catalog::builtin();
        let installable: Vec<&str> =
            catalog.entries.iter().filter(|e| entry_installer(e).is_some()).map(|e| e.id.as_str()).collect();
        for id in ["youtube-tv-app", "backwhen-tv", "vlc", "kodi", "steam-big-picture", "retroarch"] {
            assert!(installable.contains(&id), "{id}");
        }
        assert_eq!(
            entry_installer(catalog.find("youtube-tv-app").unwrap()),
            Some(EntryInstaller::Setup(InstallChoice::VacuumTube))
        );
        assert_eq!(entry_installer(catalog.find("vlc").unwrap()), Some(EntryInstaller::Winget("VideoLAN.VLC".into())));
        assert_eq!(entry_installer(catalog.find("netflix").unwrap()), None, "websites install nothing");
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
                launcher_core::apps::Row {
                    id: "watch".into(),
                    title: "Watch".into(),
                    apps: vec![],
                    order: Default::default(),
                },
                launcher_core::apps::Row {
                    id: "play".into(),
                    title: "Play".into(),
                    apps: vec![],
                    order: Default::default(),
                },
            ],
            recently_used: false,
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

    #[test]
    fn a_url_file_names_its_web_address() {
        let wiki = "[InternetShortcut]\r\nIDList=\r\nURL=https://wiki.example/Main_Page\r\nIconIndex=0\r\n";
        assert_eq!(web_address(wiki).as_deref(), Some("https://wiki.example/Main_Page"));
        assert_eq!(web_address("[internetshortcut]\nurl = http://a.example\n").as_deref(), Some("http://a.example"));
        assert_eq!(web_address("[InternetShortcut]\nURL=steam://rungameid/1\n"), None, "not a website");
        assert_eq!(web_address("[InternetShortcut]\nURL=file:///C:/x.txt\n"), None);
        assert_eq!(web_address("[Other]\nURL=https://a.example\n"), None, "only the shortcut section");
        assert_eq!(web_address(""), None);
    }

    #[test]
    fn a_web_url_shortcut_becomes_a_full_screen_website_tile() {
        let paths = temp_paths("url");
        let file = paths.root.join("Wiki.url");
        std::fs::write(&file, "[InternetShortcut]\r\nURL=https://wiki.example/\r\n").expect("a .url file");
        let game = paths.root.join("Game.url");
        std::fs::write(&game, "[InternetShortcut]\r\nURL=steam://rungameid/1\r\n").expect("a .url file");

        let wiki = catalog::program_app("Wiki", file.to_str().unwrap(), Vec::new());
        assert!(matches!(add_app(&paths, &wiki, None).0, DaemonMessage::AppAdded { ok: true, .. }));
        let saved: AppEntry = read_json(&paths.app_file("wiki")).unwrap().unwrap();
        assert!(
            matches!(&saved.launch, Launch::Website { url, window_mode: launcher_core::apps::WindowMode::Fullscreen, .. } if url == "https://wiki.example/"),
            "{:?}",
            saved.launch
        );

        let steam = catalog::program_app("Game", game.to_str().unwrap(), Vec::new());
        assert!(matches!(add_app(&paths, &steam, None).0, DaemonMessage::AppAdded { ok: true, .. }));
        let saved: AppEntry = read_json(&paths.app_file("game")).unwrap().unwrap();
        assert!(matches!(&saved.launch, Launch::Shortcut { .. }), "a non-web .url stays a shortcut");
        let _ = std::fs::remove_dir_all(&paths.root);
    }

    #[test]
    fn store_apps_are_never_taken_for_help_links() {
        let store = InstalledApp {
            name: "Get Help".into(),
            kind: InstalledKind::StoreApp,
            target: "Microsoft.GetHelp_8wekyb3d8bbwe!App".into(),
        };
        let list = tidy(vec![store, shortcut("Example Help")]);
        let names: Vec<&str> = list.iter().map(|a| a.name.as_str()).collect();
        assert_eq!(names, ["Get Help"], "a help shortcut goes, a Store app stays");
    }

    #[test]
    fn an_installed_pwa_shortcut_becomes_a_web_app_in_the_users_profile() {
        let paths = temp_paths("pwa");
        let fixtures = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../core/tests/data/shortcuts");
        let pwa = paths.root.join("Music.lnk");
        std::fs::copy(fixtures.join("chrome-pwa.lnk"), &pwa).expect("a fixture");
        let plain = paths.root.join("Chrome.lnk");
        std::fs::copy(fixtures.join("chrome-plain.lnk"), &plain).expect("a fixture");

        let music = catalog::program_app("Music", pwa.to_str().unwrap(), Vec::new());
        assert!(matches!(add_app(&paths, &music, None).0, DaemonMessage::AppAdded { ok: true, .. }));
        let saved: AppEntry = read_json(&paths.app_file("music")).unwrap().unwrap();
        assert_eq!(
            saved.launch,
            Launch::Website {
                url: String::new(),
                browser: launcher_core::apps::BrowserChoice::Chrome,
                window_mode: WindowMode::App,
                user_agent: launcher_core::apps::UserAgent::Default,
                profile: launcher_core::apps::ProfileMode::UserProfile("Default".into()),
                installed_app_id: Some("abcdefghijklmnopabcdefghijklmnop".into()),
                block_ads: None,
            }
        );

        let chrome = catalog::program_app("Chrome", plain.to_str().unwrap(), Vec::new());
        assert!(matches!(add_app(&paths, &chrome, None).0, DaemonMessage::AppAdded { ok: true, .. }));
        let saved: AppEntry = read_json(&paths.app_file("chrome")).unwrap().unwrap();
        assert!(matches!(&saved.launch, Launch::Shortcut { .. }), "a browser shortcut without an app stays a shortcut");
        let _ = std::fs::remove_dir_all(&paths.root);
    }
}
