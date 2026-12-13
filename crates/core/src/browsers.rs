//! Command lines for each browser engine (plan §4.3, §4.4).
//!
//! Frozen contract: `docs/contracts.md` §5. The browser choice and the YouTube
//! H.264 method wait for the spike 0.2–0.4 results (handoff §1), so both sit
//! behind [`BrowserBackend`] and [`H264Method`]; each option has its own
//! implementation and the owner's results pick the default in `config.json`.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::apps::{FullscreenMode, ProfileMode, UserAgent, WindowMode};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum BrowserKind {
    Edge,
    Chrome,
    Brave,
    Firefox,
    /// Helium (imput): Chromium with ads and trackers blocked by default.
    Helium,
    /// LibreWolf: Firefox with privacy hardening; recognised, never preferred.
    #[serde(rename = "librewolf")]
    LibreWolf,
    /// Waterfox: Firefox-based, self-updating; recognised, never preferred.
    Waterfox,
}

/// How YouTube is kept on H.264 on the Wyse (spike 0.4 candidates).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum H264Method {
    /// Nothing forced (baseline).
    #[default]
    None,
    /// Firefox with VP9/AV1/WebM off in the profile's `user.js`.
    FirefoxPrefs,
    /// Brave with an MV3 h264ify port preinstalled in the profile.
    BraveExtension,
    /// YouTube's TV interface with a TV user agent.
    TvUserAgent,
}

/// User agent sent when an app asks for "Television" (plan §4.4).
pub const TV_USER_AGENT: &str =
    "Mozilla/5.0 (SMART-TV; Linux; Tizen 6.0) AppleWebKit/537.36 (KHTML, like Gecko) Version/6.0 TV Safari/537.36";

/// Everything needed to build one website's command line.
#[derive(Clone, Debug, PartialEq)]
pub struct WebLaunch<'a> {
    pub app_id: &'a str,
    pub url: &'a str,
    pub window_mode: WindowMode,
    pub fullscreen: FullscreenMode,
    pub user_agent: &'a UserAgent,
    pub profile: &'a ProfileMode,
    pub installed_app_id: Option<&'a str>,
    /// `%LOCALAPPDATA%\tv-launcher\profiles` (plan §3.8).
    pub profiles_root: &'a Path,
    pub screen: (u32, u32),
}

/// One browser engine's command line rules.
pub trait BrowserBackend {
    fn kind(&self) -> BrowserKind;
    /// The profile folder for this app; one per app unless shared (plan §4.3).
    /// `None` for the person's own profile (`ProfileMode::UserProfile`),
    /// which lives in the browser's own data folder.
    fn profile_dir(&self, launch: &WebLaunch<'_>) -> Option<PathBuf> {
        let name = match launch.profile {
            ProfileMode::Separate => launch.app_id,
            ProfileMode::Shared(name) => name.as_str(),
            ProfileMode::UserProfile(_) => return None,
        };
        Some(launch.profiles_root.join(format!("{name}-{}", kind_name(self.kind()))))
    }
    /// The arguments after the browser's executable.
    fn args(&self, launch: &WebLaunch<'_>) -> Vec<String>;
}

pub fn kind_name(kind: BrowserKind) -> &'static str {
    match kind {
        BrowserKind::Edge => "edge",
        BrowserKind::Chrome => "chrome",
        BrowserKind::Brave => "brave",
        BrowserKind::Firefox => "firefox",
        BrowserKind::Helium => "helium",
        BrowserKind::LibreWolf => "librewolf",
        BrowserKind::Waterfox => "waterfox",
    }
}

/// Edge, Chrome, Brave and Helium share Chromium's switches (plan §4.3).
pub struct Chromium(pub BrowserKind);

impl BrowserBackend for Chromium {
    fn kind(&self) -> BrowserKind {
        self.0
    }

    fn args(&self, l: &WebLaunch<'_>) -> Vec<String> {
        let fullscreen = l.window_mode == WindowMode::Fullscreen
            || (l.window_mode == WindowMode::App && l.fullscreen == FullscreenMode::Auto);
        // The person's own profile, where an installed web app lives: only
        // what opens the app. A user agent or window size would change the
        // person's whole browser when it is not running yet.
        if let ProfileMode::UserProfile(dir) = l.profile {
            let mut a = vec![format!("--profile-directory={dir}")];
            match l.installed_app_id {
                Some(app) => a.push(format!("--app-id={app}")),
                None => a.push(format!("--app={}", l.url)),
            }
            if fullscreen {
                a.push("--start-fullscreen".into());
            }
            return a;
        }
        let mut a = Vec::new();
        match (l.window_mode, l.installed_app_id) {
            (WindowMode::Kiosk, _) => a.push("--kiosk".into()),
            (_, Some(app)) => a.push(format!("--app-id={app}")),
            _ => a.push(format!("--app={}", l.url)),
        }
        if l.window_mode == WindowMode::Kiosk {
            a.push(l.url.to_string());
        }
        if let Some(dir) = self.profile_dir(l) {
            a.push(format!("--user-data-dir={}", dir.display()));
        }
        a.push("--no-first-run".into());
        a.push("--no-default-browser-check".into());
        a.push(format!("--window-size={},{}", l.screen.0, l.screen.1));
        a.push("--window-position=0,0".into());
        // Feature C, Auto: browsers start fullscreen themselves.
        if fullscreen {
            a.push("--start-fullscreen".into());
        }
        match l.user_agent {
            UserAgent::Default => {}
            UserAgent::Television => a.push(format!("--user-agent={TV_USER_AGENT}")),
            UserAgent::Custom(text) => a.push(format!("--user-agent={text}")),
        }
        a
    }
}

/// Firefox keeps instances apart by profile folder, not by a switch (plan §4.3).
/// LibreWolf and Waterfox are Firefox underneath and take the same switches.
pub struct Firefox(pub BrowserKind);

impl BrowserBackend for Firefox {
    fn kind(&self) -> BrowserKind {
        self.0
    }

    fn args(&self, l: &WebLaunch<'_>) -> Vec<String> {
        let mut a = Vec::new();
        if let Some(dir) = self.profile_dir(l) {
            a.push("-profile".to_string());
            a.push(dir.display().to_string());
        }
        if l.window_mode == WindowMode::Kiosk
            || l.window_mode == WindowMode::Fullscreen
            || l.fullscreen == FullscreenMode::Auto
        {
            a.push("--kiosk".into());
        }
        a.push(l.url.to_string());
        a
    }
}

pub fn backend(kind: BrowserKind) -> Box<dyn BrowserBackend> {
    match kind {
        BrowserKind::Firefox | BrowserKind::LibreWolf | BrowserKind::Waterfox => Box::new(Firefox(kind)),
        other => Box::new(Chromium(other)),
    }
}

/// The oldest Chromium that runs today's streaming sites: WebAssembly
/// reference types arrived in Chromium 96 (late 2021). An older one shows
/// "invalid value type 'externref'" or a white page (brother's report,
/// 12 December 2026: a Windows Edge that never updates).
pub const OLDEST_CHROMIUM: u32 = 96;
/// The same for Firefox.
pub const OLDEST_FIREFOX: u32 = 100;

/// A browser's major version, read from its install folder: Chromium
/// browsers keep their files in a folder named after the version next to the
/// program (the newest counts when an update waits); Firefox writes
/// `Version=` in `application.ini` (LibreWolf too). `None` when it cannot be
/// read, and for Helium and Waterfox, which number their own versions (0.23,
/// 6.7), not Chromium's or Firefox's.
pub fn installed_major_version(kind: BrowserKind, exe: &Path) -> Option<u32> {
    let dir = exe.parent()?;
    match kind {
        BrowserKind::Helium | BrowserKind::Waterfox => None,
        BrowserKind::Firefox | BrowserKind::LibreWolf => {
            let ini = std::fs::read_to_string(dir.join("application.ini")).ok()?;
            ini.lines().find_map(|l| l.strip_prefix("Version=")).and_then(major)
        }
        BrowserKind::Edge | BrowserKind::Chrome | BrowserKind::Brave => std::fs::read_dir(dir)
            .ok()?
            .filter_map(Result::ok)
            .filter(|e| e.path().is_dir())
            .filter_map(|e| {
                let name = e.file_name().to_string_lossy().into_owned();
                // "109.0.1518.78": four numbers.
                let numbers = name.split('.').filter(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()));
                (numbers.count() == 4).then(|| major(&name)).flatten()
            })
            .max(),
    }
}

fn major(version: &str) -> Option<u32> {
    version.trim().split('.').next()?.parse().ok()
}

/// Whether a browser of this major version is too old for streaming sites.
pub fn is_too_old(kind: BrowserKind, major: u32) -> bool {
    match kind {
        BrowserKind::Firefox | BrowserKind::LibreWolf => major < OLDEST_FIREFOX,
        BrowserKind::Helium | BrowserKind::Waterfox => false,
        BrowserKind::Edge | BrowserKind::Chrome | BrowserKind::Brave => major < OLDEST_CHROMIUM,
    }
}

/// Brave's Shields for one site, in a profile's `Preferences` text:
/// `off` writes "Shields down for this site" (Brave's own per-site
/// setting, `braveShields` = block), otherwise removes Tenfoot's entry.
/// Only for profiles Tenfoot owns, before Brave starts with them. Returns
/// the new text, or `None` when nothing changes.
pub fn brave_shields(prefs: &str, host: &str, off: bool) -> Result<Option<String>, String> {
    let mut root: serde_json::Value = if prefs.trim().is_empty() {
        serde_json::json!({})
    } else {
        serde_json::from_str(prefs).map_err(|e| format!("Brave's settings do not read: {e}"))?
    };
    let key = format!("[*.]{host},*");
    let obj = root.as_object_mut().ok_or("Brave's settings are not an object")?;
    let exceptions = obj
        .entry("profile")
        .or_insert_with(|| serde_json::json!({}))
        .as_object_mut()
        .ok_or("Brave's profile settings are not an object")?
        .entry("content_settings")
        .or_insert_with(|| serde_json::json!({}))
        .as_object_mut()
        .ok_or("Brave's content settings are not an object")?
        .entry("exceptions")
        .or_insert_with(|| serde_json::json!({}))
        .as_object_mut()
        .ok_or("Brave's site exceptions are not an object")?
        .entry("braveShields")
        .or_insert_with(|| serde_json::json!({}))
        .as_object_mut()
        .ok_or("Brave's Shields list is not an object")?;
    // 2 is Chromium's CONTENT_SETTING_BLOCK: for braveShields, Shields down.
    let wanted = serde_json::json!({ "setting": 2 });
    let changed = if !off {
        exceptions.remove(&key).is_some()
    } else if exceptions.get(&key) == Some(&wanted) {
        false
    } else {
        exceptions.insert(key, wanted);
        true
    };
    Ok(changed.then(|| root.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(tag: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!("tenfoot-browser-version-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).expect("a temp folder");
        root
    }

    #[test]
    fn brave_shields_go_down_for_one_site_and_back_up() {
        let prefs = r#"{"profile":{"name":"Pluto","content_settings":{"exceptions":{"braveShields":{"[*.]other.com,*":{"setting":1}}}}},"x":1}"#;
        let off = brave_shields(prefs, "pluto.tv", true).unwrap().expect("a change");
        let v: serde_json::Value = serde_json::from_str(&off).unwrap();
        let shields = &v["profile"]["content_settings"]["exceptions"]["braveShields"];
        assert_eq!(shields["[*.]pluto.tv,*"]["setting"], 2);
        assert_eq!(shields["[*.]other.com,*"]["setting"], 1, "other sites are kept");
        assert_eq!(v["profile"]["name"], "Pluto");
        assert_eq!(v["x"], 1);
        assert_eq!(brave_shields(&off, "pluto.tv", true).unwrap(), None, "already down");
        let on = brave_shields(&off, "pluto.tv", false).unwrap().expect("a change");
        assert!(!on.contains("pluto.tv"));
        assert_eq!(brave_shields(&on, "pluto.tv", false).unwrap(), None);
        // A profile Brave has not started yet has no file.
        let fresh = brave_shields("", "pluto.tv", true).unwrap().unwrap();
        assert!(fresh.contains("[*.]pluto.tv,*"));
        assert!(brave_shields("not json", "pluto.tv", true).is_err());
    }

    #[test]
    fn a_browser_version_comes_from_its_install_folder() {
        // An old Windows Edge, with an update waiting: the newest folder counts.
        let edge = temp("edge");
        for d in ["92.0.902.67", "95.0.1020.53", "SetupMetrics", "Locales"] {
            std::fs::create_dir_all(edge.join(d)).unwrap();
        }
        std::fs::write(edge.join("msedge.exe"), "").unwrap();
        let v = installed_major_version(BrowserKind::Edge, &edge.join("msedge.exe"));
        assert_eq!(v, Some(95));
        assert!(is_too_old(BrowserKind::Edge, 95));
        std::fs::create_dir_all(edge.join("159.0.4402.55")).unwrap();
        assert_eq!(installed_major_version(BrowserKind::Edge, &edge.join("msedge.exe")), Some(159));
        assert!(!is_too_old(BrowserKind::Edge, 159));
        assert!(!is_too_old(BrowserKind::Brave, OLDEST_CHROMIUM));

        let firefox = temp("firefox");
        std::fs::write(firefox.join("application.ini"), "[App]\r\nVendor=Mozilla\r\nVersion=91.13.0\r\n").unwrap();
        assert_eq!(installed_major_version(BrowserKind::Firefox, &firefox.join("firefox.exe")), Some(91));
        assert!(is_too_old(BrowserKind::Firefox, 91));
        assert!(!is_too_old(BrowserKind::Firefox, 154));
        // LibreWolf follows Firefox's numbers.
        let librewolf = temp("librewolf");
        std::fs::write(librewolf.join("application.ini"), "[App]\r\nVendor=LibreWolf\r\nVersion=146.0.1\r\n").unwrap();
        assert_eq!(installed_major_version(BrowserKind::LibreWolf, &librewolf.join("librewolf.exe")), Some(146));
        assert!(!is_too_old(BrowserKind::LibreWolf, 146));
        assert!(is_too_old(BrowserKind::LibreWolf, 91));
        // Waterfox counts its own versions (6.x), not Firefox's.
        let waterfox = temp("waterfox");
        std::fs::write(waterfox.join("application.ini"), "[App]\r\nVendor=Waterfox\r\nVersion=6.7.10\r\n").unwrap();
        assert_eq!(installed_major_version(BrowserKind::Waterfox, &waterfox.join("waterfox.exe")), None);

        // Helium's folder is its own version; nothing to read, never too old.
        let helium = temp("helium");
        std::fs::create_dir_all(helium.join("0.23.1.1")).unwrap();
        assert_eq!(installed_major_version(BrowserKind::Helium, &helium.join("chrome.exe")), None);
        // A folder that cannot be read says nothing.
        assert_eq!(installed_major_version(BrowserKind::Chrome, &temp("empty").join("chrome.exe")), None);
    }

    fn launch<'a>(ua: &'a UserAgent, profile: &'a ProfileMode, root: &'a Path) -> WebLaunch<'a> {
        WebLaunch {
            app_id: "youtube",
            url: "https://www.youtube.com/tv",
            window_mode: WindowMode::Fullscreen,
            fullscreen: FullscreenMode::Auto,
            user_agent: ua,
            profile,
            installed_app_id: None,
            profiles_root: root,
            screen: (1920, 1080),
        }
    }

    #[test]
    fn chromium_fullscreen_app() {
        let root = Path::new("P");
        let ua = UserAgent::Television;
        let profile = ProfileMode::Separate;
        let args = Chromium(BrowserKind::Edge).args(&launch(&ua, &profile, root));
        assert_eq!(args[0], "--app=https://www.youtube.com/tv");
        assert!(args.contains(&"--start-fullscreen".to_string()));
        assert!(args.contains(&"--no-first-run".to_string()));
        assert!(args.iter().any(|a| a.starts_with("--user-agent=") && a.contains("TV")));
        let dir = args.iter().find(|a| a.starts_with("--user-data-dir=")).unwrap();
        assert!(dir.ends_with("youtube-edge"), "{dir}");
    }

    #[test]
    fn app_mode_respects_fullscreen_off() {
        let root = Path::new("P");
        let ua = UserAgent::Default;
        let profile = ProfileMode::Shared("family".into());
        let mut l = launch(&ua, &profile, root);
        l.window_mode = WindowMode::App;
        l.fullscreen = FullscreenMode::Off;
        let args = Chromium(BrowserKind::Brave).args(&l);
        assert!(!args.contains(&"--start-fullscreen".to_string()));
        let dir = args.iter().find(|a| a.starts_with("--user-data-dir=")).unwrap();
        assert!(dir.ends_with("family-brave"), "{dir}");
    }

    #[test]
    fn kiosk_and_firefox() {
        let root = Path::new("P");
        let ua = UserAgent::Default;
        let profile = ProfileMode::Separate;
        let mut l = launch(&ua, &profile, root);
        l.window_mode = WindowMode::Kiosk;
        let args = Chromium(BrowserKind::Chrome).args(&l);
        assert_eq!(&args[..2], ["--kiosk", "https://www.youtube.com/tv"]);
        let ff = backend(BrowserKind::Firefox).args(&l);
        assert_eq!(ff[0], "-profile");
        assert!(ff.contains(&"--kiosk".to_string()));
        // LibreWolf and Waterfox take Firefox's switches, each with its own profile folder.
        for (kind, end) in [(BrowserKind::LibreWolf, "youtube-librewolf"), (BrowserKind::Waterfox, "youtube-waterfox")]
        {
            let args = backend(kind).args(&l);
            assert_eq!(args[0], "-profile");
            assert!(args[1].ends_with(end), "{args:?}");
            assert!(args.contains(&"--kiosk".to_string()));
        }
    }

    /// An installed web app runs in the person's own profile, where it is
    /// installed: no Tenfoot profile folder, nothing that changes the whole
    /// browser (user agent, window size).
    #[test]
    fn an_installed_web_app_opens_in_the_users_own_profile() {
        let root = Path::new("P");
        let ua = UserAgent::Television;
        let profile = ProfileMode::UserProfile("Profile 1".into());
        let mut l = launch(&ua, &profile, root);
        l.window_mode = WindowMode::App;
        l.url = "";
        l.installed_app_id = Some("abcdefghijklmnopabcdefghijklmnop");
        let chrome = Chromium(BrowserKind::Chrome);
        let args = chrome.args(&l);
        assert_eq!(
            args,
            ["--profile-directory=Profile 1", "--app-id=abcdefghijklmnopabcdefghijklmnop", "--start-fullscreen"]
        );
        assert_eq!(chrome.profile_dir(&l), None, "no folder of Tenfoot's");
        l.fullscreen = FullscreenMode::Off;
        assert!(!chrome.args(&l).contains(&"--start-fullscreen".to_string()));
    }
}
