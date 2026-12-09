//! The app registry: one file per tile (plan §3.8, §4.4) and the rows file.
//!
//! Frozen contract: `docs/contracts.md` §1. Change it only through the lead.
//! Files are JSON with camelCase keys. Unknown keys are ignored when reading, so
//! an older launcher can read a newer file; `schema` says which version wrote it.

use serde::{Deserialize, Serialize};

use crate::skin::HexColor;

/// Version of the app and rows files written by this code.
pub const APP_SCHEMA_VERSION: u32 = 1;

/// Longest tile name, so a name always fits under a tile in large text.
pub const MAX_NAME_CHARS: usize = 40;

/// One tile's settings: `apps/<id>.json` in the config folder.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppEntry {
    pub schema: u32,
    /// Lower-case letters, digits and `-`, 1 to 40 characters. Also the file
    /// name and the browser profile folder name.
    pub id: String,
    pub name: String,
    pub launch: Launch,
    #[serde(default)]
    pub icon: IconSettings,
    #[serde(default)]
    pub tile: TileStyle,
    /// Feature C: how the daemon makes the app fill the screen.
    #[serde(default)]
    pub fullscreen: FullscreenMode,
    /// App lifecycle (Wave 2b): Home hides the app instead of closing it, and
    /// choosing the tile brings it back. Long-press Home or `closeApp` closes it.
    #[serde(default, skip_serializing_if = "is_false")]
    pub keep_open: bool,
    /// Started hidden at sign-in, so opening it is instant (implies `keepOpen`).
    #[serde(default, skip_serializing_if = "is_false")]
    pub start_hidden: bool,
}

fn is_false(b: &bool) -> bool {
    !*b
}

/// How the app is started (plan §4.3–4.5, "App types" in plan-amendments).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Launch {
    /// A website (or an installed web app) in a real browser with its own profile.
    #[serde(rename_all = "camelCase")]
    Website {
        url: String,
        #[serde(default)]
        browser: BrowserChoice,
        #[serde(default)]
        window_mode: WindowMode,
        #[serde(default)]
        user_agent: UserAgent,
        #[serde(default)]
        profile: ProfileMode,
        /// Set for a progressive web app installed in the profile (`--app-id`).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        installed_app_id: Option<String>,
    },
    /// An ordinary program (.exe).
    #[serde(rename_all = "camelCase")]
    Program {
        command: String,
        #[serde(default)]
        args: Vec<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        working_dir: Option<String>,
    },
    /// A `.lnk` or `.url` file; the daemon resolves the target when it starts it.
    Shortcut { path: String },
    /// A Store app, started through its application user model ID.
    #[serde(rename_all = "camelCase")]
    StoreApp { app_user_model_id: String },
}

/// Which browser runs a website. `Auto` follows `config.json`'s default, which
/// the owner sets from the spike 0.2/0.3 results (handoff §1: browser choice
/// sits behind an interface until the trials settle it).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum BrowserChoice {
    #[default]
    Auto,
    Edge,
    Chrome,
    Brave,
    Firefox,
}

/// Plan §4.3 window modes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum WindowMode {
    App,
    #[default]
    Fullscreen,
    Kiosk,
}

/// Plan §4.4 user agent switch.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum UserAgent {
    #[default]
    Default,
    Television,
    Custom(String),
}

/// Plan §4.4 profile switch.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ProfileMode {
    #[default]
    Separate,
    /// Shares the named profile folder with other apps (one browser instance).
    Shared(String),
    /// The person's own browser profile, by its folder name in the browser's
    /// data folder (`Default`, `Profile 1`): where an installed web app (PWA)
    /// lives. Only "Add an app" sets it, from the web app's own shortcut; the
    /// person chose that browser and profile when they installed the app.
    UserProfile(String),
}

/// Feature C, per app.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FullscreenMode {
    /// Browsers: `--app` plus `--start-fullscreen`. Programs: the daemon finds
    /// the main window and makes it borderless fullscreen on the TV's monitor.
    #[default]
    Auto,
    SendF11,
    MaximiseOnly,
    /// For games that manage exclusive fullscreen themselves.
    Off,
}

/// Feature A: where a tile's icon comes from.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IconSettings {
    /// The owner's own choice. Wins over everything; `None` means automatic.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom: Option<IconRef>,
    /// The icon found automatically, cached in the config folder.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resolved: Option<ResolvedIcon>,
}

/// An icon the owner picked in "Change icon".
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "from", rename_all = "camelCase")]
pub enum IconRef {
    /// A name from the bundled icon set.
    Bundled { name: String },
    /// A picture imported from a folder, a USB stick or a program's .exe,
    /// already cropped and copied into the icon cache (relative path, `/`).
    Cached { file: String },
}

/// The result of automatic icon discovery.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResolvedIcon {
    pub source: IconSource,
    /// Path inside the icon cache folder, with `/`. Empty for a monogram.
    pub file: String,
    /// The icon's dominant colour, used for `TileBackground::Auto`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dominant_color: Option<HexColor>,
}

/// Every place an icon can come from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum IconSource {
    Custom,
    /// An icon pack in the active theme pack.
    ThemePack,
    Manifest,
    AppleTouch,
    Favicon,
    /// Extracted from the program's .exe or the Store app's package.
    Executable,
    Bundled,
    Monogram,
}

/// The order in which icon sources are tried for a tile (handoff, feature A).
///
/// The owner's choice always wins. A theme pack's icon pack replaces the
/// automatic icons but never the owner's choice. Websites try the manifest,
/// `apple-touch-icon` and favicon; programs, shortcuts and Store apps try their
/// executable instead. The bundled set and a monogram are the last resorts.
pub fn icon_source_order(launch: &Launch) -> &'static [IconSource] {
    use IconSource::*;
    match launch {
        Launch::Website { .. } => &[Custom, ThemePack, Manifest, AppleTouch, Favicon, Bundled, Monogram],
        Launch::Program { .. } | Launch::Shortcut { .. } | Launch::StoreApp { .. } => {
            &[Custom, ThemePack, Executable, Bundled, Monogram]
        }
    }
}

/// How the tile looks apart from its icon.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TileStyle {
    #[serde(default)]
    pub background: TileBackground,
    #[serde(default)]
    pub size: TileSize,
}

/// Feature A: the tile's background colour.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "camelCase")]
pub enum TileBackground {
    /// The icon's dominant colour, adjusted until the label passes the contrast check.
    #[default]
    Auto,
    /// The owner's colour. The UI still warns when the label contrast is too low.
    Color { color: HexColor },
}

/// Plan §4.1: one unit or two by two units.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TileSize {
    #[default]
    Normal,
    Large,
}

/// `rows.json`: the home screen's rows, in order (Living Room: one row by default).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RowsFile {
    pub schema: u32,
    pub rows: Vec<Row>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Row {
    pub id: String,
    pub title: String,
    /// App IDs in display order. An ID with no app file is skipped when shown.
    pub apps: Vec<String>,
}

/// True for an ID that is safe as a file and folder name on every platform.
pub fn is_valid_id(id: &str) -> bool {
    (1..=40).contains(&id.len())
        && id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        && !id.starts_with('-')
        && !id.ends_with('-')
}

impl AppEntry {
    /// Checks what serde cannot. Returns every problem, in plain words.
    pub fn validate(&self) -> Result<(), Vec<String>> {
        let mut problems = Vec::new();
        if self.schema > APP_SCHEMA_VERSION {
            problems.push(format!("this app file was written by a newer launcher (schema {})", self.schema));
        }
        if !is_valid_id(&self.id) {
            problems.push(format!("app ID \"{}\" may use only a-z, 0-9 and -, up to 40 characters", self.id));
        }
        let name_chars = self.name.trim().chars().count();
        if name_chars == 0 || name_chars > MAX_NAME_CHARS {
            problems.push(format!("the name must have 1 to {MAX_NAME_CHARS} characters"));
        }
        match &self.launch {
            Launch::Website { url, profile, installed_app_id, .. } => {
                // An installed web app starts from its ID; it needs no address.
                let address_needed = !(url.is_empty() && installed_app_id.is_some());
                if address_needed && !(url.starts_with("https://") || url.starts_with("http://")) {
                    problems.push("a website address must start with https:// or http://".into());
                }
                match profile {
                    ProfileMode::Shared(name) if !is_valid_id(name) => {
                        problems.push(format!("shared profile name \"{name}\" is not valid"));
                    }
                    ProfileMode::UserProfile(name) if !crate::shortcut::is_profile_directory(name) => {
                        problems.push(format!("browser profile name \"{name}\" is not valid"));
                    }
                    _ => {}
                }
                if let Some(id) = installed_app_id
                    && !crate::shortcut::is_app_id(id)
                {
                    problems.push(format!("installed web app ID \"{id}\" is not valid"));
                }
            }
            Launch::Program { command, .. } => {
                if command.trim().is_empty() {
                    problems.push("a program needs a command".into());
                }
            }
            Launch::Shortcut { path } => {
                let lower = path.to_ascii_lowercase();
                if !(lower.ends_with(".lnk") || lower.ends_with(".url")) {
                    problems.push("a shortcut must be a .lnk or .url file".into());
                }
            }
            Launch::StoreApp { app_user_model_id } => {
                if !app_user_model_id.contains('!') {
                    problems.push("a Store app ID looks like Publisher.App_hash!App".into());
                }
            }
        }
        if problems.is_empty() { Ok(()) } else { Err(problems) }
    }
}

impl RowsFile {
    /// One row called "Watch" holding the given apps: the Living Room default.
    pub fn single_row(apps: Vec<String>) -> RowsFile {
        RowsFile { schema: APP_SCHEMA_VERSION, rows: vec![Row { id: "watch".into(), title: "Watch".into(), apps }] }
    }

    /// Checks row IDs and titles. Returns every problem, in plain words.
    pub fn validate(&self) -> Result<(), Vec<String>> {
        let mut problems = Vec::new();
        let mut seen = std::collections::BTreeSet::new();
        for row in &self.rows {
            if !is_valid_id(&row.id) {
                problems.push(format!("row ID \"{}\" is not valid", row.id));
            }
            if !seen.insert(row.id.as_str()) {
                problems.push(format!("row ID \"{}\" is used twice", row.id));
            }
            let chars = row.title.trim().chars().count();
            if chars == 0 || chars > MAX_NAME_CHARS {
                problems.push(format!("row \"{}\" needs a title of 1 to {MAX_NAME_CHARS} characters", row.id));
            }
        }
        if problems.is_empty() { Ok(()) } else { Err(problems) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn website() -> AppEntry {
        AppEntry {
            schema: 1,
            keep_open: false,
            start_hidden: false,
            id: "youtube".into(),
            name: "YouTube".into(),
            launch: Launch::Website {
                url: "https://www.youtube.com/tv".into(),
                browser: BrowserChoice::Auto,
                window_mode: WindowMode::Fullscreen,
                user_agent: UserAgent::Television,
                profile: ProfileMode::Separate,
                installed_app_id: None,
            },
            icon: IconSettings::default(),
            tile: TileStyle::default(),
            fullscreen: FullscreenMode::Auto,
        }
    }

    #[test]
    fn minimal_file_reads_with_defaults() {
        let json = r#"{"schema":1,"id":"stremio","name":"Stremio",
            "launch":{"kind":"website","url":"https://web.stremio.com"}}"#;
        let app: AppEntry = serde_json::from_str(json).unwrap();
        assert_eq!(app.fullscreen, FullscreenMode::Auto);
        assert_eq!(app.tile.background, TileBackground::Auto);
        assert!(app.icon.custom.is_none());
        match app.launch {
            Launch::Website { browser, window_mode, .. } => {
                assert_eq!(browser, BrowserChoice::Auto);
                assert_eq!(window_mode, WindowMode::Fullscreen);
            }
            other => panic!("expected a website, got {other:?}"),
        }
        app_is_valid(&website());
    }

    fn app_is_valid(app: &AppEntry) {
        assert_eq!(app.validate(), Ok(()));
    }

    #[test]
    fn round_trips_every_field() {
        let mut app = website();
        app.icon.custom = Some(IconRef::Cached { file: "custom/youtube.png".into() });
        app.icon.resolved = Some(ResolvedIcon {
            source: IconSource::Manifest,
            file: "auto/youtube.png".into(),
            dominant_color: Some(HexColor::parse("#ff0033").unwrap()),
        });
        app.tile.background = TileBackground::Color { color: HexColor::parse("#202020").unwrap() };
        app.fullscreen = FullscreenMode::SendF11;
        let text = serde_json::to_string(&app).unwrap();
        assert!(text.contains(r#""fullscreen":"sendF11""#), "{text}");
        assert!(text.contains(r#""from":"cached""#), "{text}");
        let back: AppEntry = serde_json::from_str(&text).unwrap();
        assert_eq!(back, app);
    }

    #[test]
    fn newer_fields_are_ignored() {
        let json = r#"{"schema":1,"id":"a","name":"A","someday":true,
            "launch":{"kind":"program","command":"C:\\a.exe","future":1}}"#;
        let app: AppEntry = serde_json::from_str(json).unwrap();
        app_is_valid(&app);
    }

    #[test]
    fn validation_names_each_problem() {
        let mut app = website();
        app.id = "You Tube".into();
        app.name = String::new();
        app.launch = Launch::Website {
            url: "file:///c:/x".into(),
            browser: BrowserChoice::Brave,
            window_mode: WindowMode::App,
            user_agent: UserAgent::Default,
            profile: ProfileMode::Shared("../x".into()),
            installed_app_id: None,
        };
        let problems = app.validate().unwrap_err();
        assert_eq!(problems.len(), 4, "{problems:?}");
    }

    fn installed_pwa(profile: &str, app_id: Option<&str>, url: &str) -> AppEntry {
        AppEntry {
            launch: Launch::Website {
                url: url.into(),
                browser: BrowserChoice::Chrome,
                window_mode: WindowMode::App,
                user_agent: UserAgent::Default,
                profile: ProfileMode::UserProfile(profile.into()),
                installed_app_id: app_id.map(str::to_string),
            },
            ..website()
        }
    }

    #[test]
    fn an_installed_web_app_in_the_users_profile_round_trips_and_needs_no_address() {
        let app = installed_pwa("Profile 1", Some("abcdefghijklmnopabcdefghijklmnop"), "");
        let text = serde_json::to_string(&app).unwrap();
        assert!(text.contains(r#""profile":{"userProfile":"Profile 1"}"#), "{text}");
        assert!(text.contains(r#""installedAppId":"abcdefghijklmnopabcdefghijklmnop""#), "{text}");
        assert_eq!(serde_json::from_str::<AppEntry>(&text).unwrap(), app);
        app_is_valid(&app);
    }

    #[test]
    fn an_installed_web_app_is_checked() {
        let id = "abcdefghijklmnopabcdefghijklmnop";
        assert_eq!(installed_pwa("Default", None, "").validate().unwrap_err().len(), 1, "no address and no app ID");
        assert_eq!(installed_pwa("..", Some(id), "").validate().unwrap_err().len(), 1, "a profile name that is a path");
        assert_eq!(installed_pwa(r"a\b", Some(id), "").validate().unwrap_err().len(), 1);
        assert_eq!(installed_pwa("", Some(id), "").validate().unwrap_err().len(), 1);
        assert_eq!(installed_pwa("Default", Some("../x"), "").validate().unwrap_err().len(), 1, "not an app ID");
        app_is_valid(&installed_pwa("Default", None, "https://music.example/"));
    }

    #[test]
    fn ids() {
        assert!(is_valid_id("roku-channel"));
        assert!(is_valid_id("a1"));
        assert!(!is_valid_id(""));
        assert!(!is_valid_id("-a"));
        assert!(!is_valid_id("A"));
        assert!(!is_valid_id("a/b"));
        assert!(!is_valid_id(&"a".repeat(41)));
    }

    #[test]
    fn icon_order_puts_owner_first_and_monogram_last() {
        for launch in [website().launch, Launch::Program { command: "x.exe".into(), args: vec![], working_dir: None }] {
            let order = icon_source_order(&launch);
            assert_eq!(order.first(), Some(&IconSource::Custom));
            assert_eq!(order.last(), Some(&IconSource::Monogram));
        }
        let web = icon_source_order(&website().launch);
        let pos = |s| web.iter().position(|x| *x == s).unwrap();
        assert!(pos(IconSource::Manifest) < pos(IconSource::AppleTouch));
        assert!(pos(IconSource::AppleTouch) < pos(IconSource::Favicon));
        assert!(pos(IconSource::Favicon) < pos(IconSource::Bundled));
    }

    #[test]
    fn rows_validate() {
        let mut rows = RowsFile::single_row(vec!["youtube".into()]);
        assert_eq!(rows.validate(), Ok(()));
        rows.rows.push(rows.rows[0].clone());
        assert_eq!(rows.validate().unwrap_err().len(), 1);
    }

    /// Mutation testing (docs/testing/mutants.md): the limits are exact.
    #[test]
    fn name_and_title_limits_are_exact_and_newer_schemas_are_refused() {
        let mut app = website();
        app.name = "n".repeat(MAX_NAME_CHARS);
        app_is_valid(&app);
        app.name = "n".repeat(MAX_NAME_CHARS + 1);
        assert_eq!(app.validate().unwrap_err().len(), 1);
        app.name = "  ".into();
        assert_eq!(app.validate().unwrap_err().len(), 1);
        let mut app = website();
        app.schema = APP_SCHEMA_VERSION + 1;
        assert!(app.validate().unwrap_err()[0].contains("newer launcher"));

        let row = |title: &str| Row { id: "watch".into(), title: title.into(), apps: vec![] };
        let rows = |title: &str| RowsFile { schema: 1, rows: vec![row(title)] };
        assert_eq!(rows(&"t".repeat(MAX_NAME_CHARS)).validate(), Ok(()));
        assert_eq!(rows(&"t".repeat(MAX_NAME_CHARS + 1)).validate().unwrap_err().len(), 1);
        assert_eq!(rows(" ").validate().unwrap_err().len(), 1);
    }

    /// `keepOpen` and `startHidden` are written only when on.
    #[test]
    fn keep_open_and_start_hidden_are_written_only_when_on() {
        let mut app = website();
        let off = serde_json::to_string(&app).unwrap();
        assert!(!off.contains("keepOpen") && !off.contains("startHidden"), "{off}");
        app.keep_open = true;
        app.start_hidden = true;
        let on = serde_json::to_string(&app).unwrap();
        assert!(on.contains(r#""keepOpen":true"#) && on.contains(r#""startHidden":true"#), "{on}");
        assert_eq!(serde_json::from_str::<AppEntry>(&on).unwrap(), app);
    }
}
