//! App search and install from the TV (owner, 12 December 2026; plan
//! amendment "App search and install from the TV"): "Add an app" also looks
//! in the Windows app store, winget's own `winget` source and the Microsoft
//! Store's `msstore`, and the daemon installs the package the viewer chooses
//! with winget (silently, for this user, no administrator), then adds a tile
//! for the app that appeared.
//!
//! Rule 1: only the daemon runs winget, through two scripts in
//! `scripts/setup/` (`Find-Package.ps1`, `Install-Package.ps1`) and the
//! [`Scripts`] runner, so tests use `FakeScripts`. Every query and package ID
//! is checked here and again in the scripts: nothing typed reaches winget's
//! command line as an option.

use std::path::Path;

use launcher_core::catalog;
use launcher_core::config::ConfigPaths;
use launcher_core::protocol::{
    CatalogReply, DaemonMessage, InstallStage, InstalledApp, InstalledKind, Package, PackageSource,
};
use serde::Deserialize;

use crate::library::{add_app_files, tidy};
use crate::platform::AppScan;
use crate::setup::Scripts;

pub const FIND_SCRIPT: &str = "Find-Package.ps1";
pub const INSTALL_SCRIPT: &str = "Install-Package.ps1";

/// The longest search sent to winget.
const MAX_QUERY: usize = 60;
/// The longest winget package ID accepted.
const MAX_ID: usize = 128;

/// Letters, digits, spaces and `.-+_`, starting with a letter or digit (so
/// it can never be read as one of winget's options).
pub fn valid_query(query: &str) -> bool {
    let q = query.trim();
    q.chars().count() <= MAX_QUERY
        && q.chars().next().is_some_and(char::is_alphanumeric)
        && q.chars().all(|c| c.is_alphanumeric() || " .-+_".contains(c))
}

/// A winget ID (`VideoLAN.VLC`) or a Store ID (`XPDM1ZW6815MQM`).
pub fn valid_id(source: PackageSource, id: &str) -> bool {
    match source {
        PackageSource::Winget => {
            id.len() <= MAX_ID
                && id.chars().next().is_some_and(|c| c.is_ascii_alphanumeric())
                && id.chars().all(|c| c.is_ascii_alphanumeric() || ".-_+".contains(c))
        }
        // Store apps have 12 (`9NBLGGH4VVNH`), programs sold through the
        // Store 14 (`XPDM1ZW6815MQM`).
        PackageSource::Msstore => {
            matches!(id.len(), 12 | 14) && id.chars().all(|c| c.is_ascii_digit() || c.is_ascii_uppercase())
        }
    }
}

/// `winget:<id>` or `msstore:<id>` (the `entryId` of a package).
pub fn parse_entry_id(entry_id: &str) -> Option<(PackageSource, &str)> {
    let (source, id) = entry_id.split_once(':')?;
    let source = match source {
        "winget" => PackageSource::Winget,
        "msstore" => PackageSource::Msstore,
        _ => return None,
    };
    Some((source, id))
}

/// An install that goes to winget, not to Tenfoot's own list.
pub fn is_package_entry(entry_id: &str) -> bool {
    parse_entry_id(entry_id).is_some()
}

fn missing_dir() -> String {
    "The setup scripts are missing. Reinstall Tenfoot.".into()
}

#[derive(Deserialize)]
struct FindResult {
    ok: bool,
    #[serde(default)]
    message: String,
    #[serde(default)]
    packages: Vec<Package>,
}

#[derive(Deserialize)]
struct InstallResult {
    ok: bool,
    #[serde(default)]
    message: String,
    /// The package's full name, as winget said when it found it.
    #[serde(default)]
    name: Option<String>,
}

/// Runs a script and keeps its last `RESULT:` line; `stage` hears each
/// `STAGE:` line.
fn run_script<T: for<'de> Deserialize<'de>>(
    scripts: &dyn Scripts,
    script: &Path,
    args: &[String],
    stage: &mut dyn FnMut(InstallStage),
) -> Result<T, String> {
    let mut result = None;
    let mut missing = None;
    let ran = scripts.run(script, args, &mut |line| {
        if let Some(word) = line.strip_prefix("STAGE:") {
            if let Ok(s) = serde_json::from_value(serde_json::Value::String(word.trim().into())) {
                stage(s);
            }
        } else if let Some(json) = line.strip_prefix("RESULT:") {
            result = Some(serde_json::from_str::<T>(json.trim()).map_err(|e| e.to_string()));
        } else if let Some(m) = line.strip_prefix("MISSING:") {
            missing.get_or_insert_with(|| m.trim().to_string());
        }
    });
    match (ran, result) {
        (Ok(_), Some(Ok(r))) => Ok(r),
        (Ok(_), Some(Err(e))) => Err(format!("The answer could not be read ({e}).")),
        (Ok(code), None) => Err(match missing {
            Some(m) => format!("Missing: {m}"),
            None => format!("It stopped without an answer (code {code})."),
        }),
        (Err(e), _) => Err(format!("It could not start: {e}")),
    }
}

/// `catalog packages`: what the Windows app store has for `query`. Slow (a
/// few seconds, two sources): run it as a job.
pub fn search(scripts: &dyn Scripts, dir: Option<&Path>, query: &str) -> DaemonMessage {
    let answer = |packages: Vec<Package>, message: Option<String>| DaemonMessage::Catalog {
        reply: CatalogReply::Packages { query: query.to_string(), packages, message },
    };
    if !valid_query(query) {
        return answer(Vec::new(), Some("Search the Windows app store with letters and numbers only.".into()));
    }
    let Some(dir) = dir else { return answer(Vec::new(), Some(missing_dir())) };
    let args = vec!["-Query".to_string(), query.trim().to_string()];
    match run_script::<FindResult>(scripts, &dir.join(FIND_SCRIPT), &args, &mut |_| {}) {
        Ok(r) if r.ok => {
            let packages = r.packages.into_iter().filter(|p| valid_id(p.source, &p.id)).collect();
            answer(packages, None)
        }
        Ok(r) => answer(Vec::new(), Some(r.message).filter(|m| !m.is_empty())),
        Err(e) => answer(Vec::new(), Some(format!("The Windows app store could not be searched. {e}"))),
    }
}

/// The name winget lists, without the `…` of a name cut short.
fn tidy_package_name(name: &str) -> String {
    name.trim().trim_end_matches('…').trim().to_string()
}

/// The new app that is the package: one whose name holds the package's
/// name or is held by it (the closest in length first); a single new app
/// is used as it is. `None` when nothing fits.
pub fn pick_new(before: &[InstalledApp], after: Vec<InstalledApp>, name: &str) -> Option<InstalledApp> {
    let fresh: Vec<InstalledApp> =
        tidy(after).into_iter().filter(|a| !before.iter().any(|b| b.target.eq_ignore_ascii_case(&a.target))).collect();
    let wanted = tidy_package_name(name).to_lowercase();
    let mut matching: Vec<&InstalledApp> = fresh
        .iter()
        .filter(|a| {
            let have = a.name.to_lowercase();
            !wanted.is_empty() && (have.contains(&wanted) || wanted.contains(&have))
        })
        .collect();
    // A program's shortcut before a Store app's, then the closest name.
    matching.sort_by_key(|a| (a.kind != InstalledKind::Shortcut, a.name.len().abs_diff(wanted.len())));
    match (matching.first(), fresh.len()) {
        (Some(a), _) => Some((*a).clone()),
        (None, 1) => fresh.into_iter().next(),
        _ => None,
    }
}

pub(crate) fn stage_words(stage: InstallStage, name: &str) -> Option<String> {
    match stage {
        InstallStage::Downloading => Some(format!("Downloading {name}…")),
        InstallStage::Checking => Some(format!("Checking {name}…")),
        InstallStage::Installing => Some(format!("Installing {name}…")),
        InstallStage::Done | InstallStage::Failed => None,
    }
}

/// What one install needs from the daemon.
pub struct InstallJob<'a> {
    pub scripts: &'a dyn Scripts,
    pub dir: Option<&'a Path>,
    pub scan: &'a dyn AppScan,
    pub paths: &'a ConfigPaths,
}

/// `catalog install` of a package: installs it with winget (sending
/// `progress` on the way), then adds a tile for the app that appeared.
/// Returns the answer and whether the apps changed. Slow: run it as a job.
pub fn install(
    job: &InstallJob,
    entry_id: &str,
    name: Option<&str>,
    row_id: Option<&str>,
    progress: &mut dyn FnMut(DaemonMessage),
) -> (DaemonMessage, bool) {
    let failed = |message: String| {
        let reply = CatalogReply::Failed { entry_id: Some(entry_id.to_string()), message };
        (DaemonMessage::Catalog { reply }, false)
    };
    let Some((source, id)) = parse_entry_id(entry_id).filter(|(s, id)| valid_id(*s, id)) else {
        return failed("That is not an app Tenfoot can install.".into());
    };
    let Some(dir) = job.dir else { return failed(missing_dir()) };
    let listed = name.map(tidy_package_name).filter(|n| !n.is_empty()).unwrap_or_else(|| id.to_string());
    let mut say = |stage: InstallStage, name: &str| {
        if let Some(message) = stage_words(stage, name) {
            let reply = CatalogReply::Progress { entry_id: entry_id.to_string(), stage, message };
            progress(DaemonMessage::Catalog { reply });
        }
    };
    say(InstallStage::Checking, &listed);
    let (before, _) = job.scan.installed();
    let name = match run_install(job.scripts, dir, source, id, &mut |s| say(s, &listed)) {
        Ok(name) => name.map(|n| tidy_package_name(&n)).filter(|n| !n.is_empty()).unwrap_or(listed),
        Err(None) => return failed(format!("{listed} could not be installed.")),
        Err(Some(message)) => return failed(message),
    };
    let (after, _) = job.scan.installed();
    add_new_app(job, entry_id, &name, &before, after, row_id)
}

/// Runs `Install-Package.ps1` for one checked package ID. `Ok` holds the
/// package's name as winget gave it; `Err` the reason, when there is one.
pub(crate) fn run_install(
    scripts: &dyn Scripts,
    dir: &Path,
    source: PackageSource,
    id: &str,
    stage: &mut dyn FnMut(InstallStage),
) -> Result<Option<String>, Option<String>> {
    let args = ["-Id", id, "-Source", source.name()].map(str::to_string);
    match run_script::<InstallResult>(scripts, &dir.join(INSTALL_SCRIPT), &args, stage) {
        Ok(r) if r.ok => Ok(r.name),
        Ok(r) if !r.message.is_empty() => Err(Some(r.message)),
        Ok(_) => Err(None),
        Err(e) => Err(Some(format!("It could not be installed. {e}"))),
    }
}

/// After an install: a tile for the app that appeared (`pick_new`), or a
/// plain answer saying where to find it.
pub(crate) fn add_new_app(
    job: &InstallJob,
    entry_id: &str,
    name: &str,
    before: &[InstalledApp],
    after: Vec<InstalledApp>,
    row_id: Option<&str>,
) -> (DaemonMessage, bool) {
    let done = |app_id: Option<String>, message: String| DaemonMessage::Catalog {
        reply: CatalogReply::Done { entry_id: entry_id.to_string(), app_id, message },
    };
    let Some(found) = pick_new(before, after, name) else {
        return (done(None, format!("{name} is installed. Find it under Apps on this PC to add it.")), false);
    };
    // The tile takes the new shortcut's or Store app's own name.
    let app = catalog::installed_app(&found);
    match add_app_files(job.paths, &app, row_id) {
        Ok(app_id) => (done(Some(app_id), format!("{name} is installed and on your home screen.")), true),
        Err(e) => (done(None, format!("{name} is installed, but its tile was not added: {e}")), false),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(name: &str, kind: InstalledKind) -> InstalledApp {
        let target = match kind {
            InstalledKind::Shortcut => format!(r"C:\Start\{name}.lnk"),
            InstalledKind::StoreApp => format!("{name}_x!App"),
        };
        InstalledApp { name: name.into(), kind, target }
    }

    #[test]
    fn queries_are_letters_digits_and_a_few_marks() {
        for good in ["vlc", "VLC media player", "notepad++", "7-zip", "c_lang", "Kodi 21.1", "Café"] {
            assert!(valid_query(good), "{good}");
        }
        for bad in ["", " ", "-h", "--id x", "vlc;calc", "a&b", "\"vlc\"", "vlc'", "a|b", "$(x)", "%PATH%"] {
            assert!(!valid_query(bad), "{bad}");
        }
        assert!(!valid_query(&"a".repeat(61)));
    }

    #[test]
    fn ids_are_checked_per_source() {
        assert!(valid_id(PackageSource::Winget, "VideoLAN.VLC"));
        assert!(valid_id(PackageSource::Winget, "Notepad++.Notepad++"));
        assert!(valid_id(PackageSource::Winget, "7zip.7zip"));
        assert!(!valid_id(PackageSource::Winget, "-VideoLAN.VLC"));
        assert!(!valid_id(PackageSource::Winget, "Video LAN"));
        assert!(!valid_id(PackageSource::Winget, "a;b"));
        assert!(!valid_id(PackageSource::Winget, ""));
        assert!(valid_id(PackageSource::Msstore, "XPDM1ZW6815MQM"));
        assert!(valid_id(PackageSource::Msstore, "9NBLGGH4VVNH"));
        assert!(!valid_id(PackageSource::Msstore, "9nblggh4vvnh"));
        assert!(!valid_id(PackageSource::Msstore, "9NBLGGH4VVN"));
        assert_eq!(parse_entry_id("winget:VideoLAN.VLC"), Some((PackageSource::Winget, "VideoLAN.VLC")));
        assert_eq!(parse_entry_id("msstore:9NBLGGH4VVNH"), Some((PackageSource::Msstore, "9NBLGGH4VVNH")));
        assert_eq!(parse_entry_id("vlc"), None);
        assert_eq!(parse_entry_id("store:x"), None);
    }

    #[test]
    fn the_new_app_is_found_by_its_name() {
        let before = vec![app("Kodi", InstalledKind::Shortcut)];
        let after = vec![
            app("Kodi", InstalledKind::Shortcut),
            app("VLC media player", InstalledKind::Shortcut),
            app("Uninstall VLC media player", InstalledKind::Shortcut),
            app("Skins Editor", InstalledKind::Shortcut),
        ];
        assert_eq!(pick_new(&before, after.clone(), "VLC media player").unwrap().name, "VLC media player");
        // A name cut short in winget's table still matches.
        assert_eq!(pick_new(&before, after.clone(), "VLC media pl…").unwrap().name, "VLC media player");
        assert_eq!(pick_new(&before, after.clone(), "vlc").unwrap().name, "VLC media player");
        // Two new apps, neither named like the package: none is guessed.
        assert_eq!(pick_new(&before, after, "Something else"), None);
        // One new app (the uninstaller is left out): it is the package.
        let after = vec![app("Kodi", InstalledKind::Shortcut), app("VideoLAN VLC", InstalledKind::StoreApp)];
        assert_eq!(pick_new(&before, after, "VLC UWP").unwrap().name, "VideoLAN VLC");
        // Nothing new.
        assert_eq!(pick_new(&before, before.clone(), "Kodi"), None);
    }
}
