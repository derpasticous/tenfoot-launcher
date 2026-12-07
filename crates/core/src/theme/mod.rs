//! Theme codes, theme packs, the automatic accent and safe theme mode
//! (plan §4.8, brief §4; docs/contracts.md §2).
//!
//! - [`code`]: `TVL1-…` theme codes ([`code::encode`], [`code::decode`]).
//! - [`pack`]: theme pack zip files, checked before anything is written.
//! - [`css`]: the safety rules for a pack's style sheet.
//! - [`accent`]: the accent colour picked from a wallpaper.
//! - [`shells`]: the built-in shells and [`safe_skin`].
//!
//! This file holds what the daemon and `launcherctl` share: which skin is
//! active, and changing it. Loading the active skin never fails: anything
//! wrong gives the shell's default skin and the reason.

pub mod accent;
pub mod code;
pub mod css;
pub mod pack;
pub mod shells;

use std::path::{Path, PathBuf};

use crate::config::{ConfigPaths, read_json, write_json};
use crate::skin::{SkinV1, WallpaperRef};

pub use shells::{DEFAULT_SHELL, default_skin, find_shell, is_shell, safe_skin, shells, validate_skin};

/// `config.json`'s `activeSkin` value that means "the shell's own skin".
pub const DEFAULT_SKIN: &str = "default";

/// Where the active skin came from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SkinSource {
    /// `activeSkin` is `default`.
    ShellDefault,
    /// `skins/<name>.json`.
    Saved(String),
    /// Safe theme mode, or a saved skin that could not be used.
    Safe { reason: String },
}

#[derive(Clone, Debug, PartialEq)]
pub struct ActiveSkin {
    pub skin: SkinV1,
    pub source: SkinSource,
}

impl ActiveSkin {
    fn safe(shell: &str, reason: impl Into<String>) -> ActiveSkin {
        ActiveSkin { skin: safe_skin(shell), source: SkinSource::Safe { reason: reason.into() } }
    }
}

/// The skin to show. With `safe_mode` (the daemon decides, plan §3.5: three UI
/// failures in a row) it is always the active shell's default skin. Never fails.
pub fn load_active_skin(paths: &ConfigPaths, safe_mode: bool) -> ActiveSkin {
    let config = match paths.load_config() {
        Ok(c) => c,
        Err(e) => return ActiveSkin::safe(DEFAULT_SHELL, format!("the settings file cannot be read ({e})")),
    };
    let shell = config.active_shell.as_str();
    if !is_shell(shell) {
        return ActiveSkin::safe(DEFAULT_SHELL, format!("there is no look called \"{shell}\""));
    }
    if safe_mode {
        return ActiveSkin::safe(shell, "safe theme mode");
    }
    if config.active_skin == DEFAULT_SKIN {
        return ActiveSkin { skin: safe_skin(shell), source: SkinSource::ShellDefault };
    }
    match load_saved_skin(paths, &config.active_skin) {
        Ok(skin) if skin.shell == shell => ActiveSkin { skin, source: SkinSource::Saved(config.active_skin) },
        Ok(skin) => {
            ActiveSkin::safe(shell, format!("the theme \"{}\" is for another look ({})", skin.name, skin.shell))
        }
        Err(reason) => ActiveSkin::safe(shell, reason),
    }
}

/// Reads and checks `skins/<name>.json`.
pub fn load_saved_skin(paths: &ConfigPaths, name: &str) -> Result<SkinV1, String> {
    if !crate::apps::is_valid_id(name) {
        return Err(format!("\"{name}\" is not a theme name"));
    }
    let path = skin_file(paths, name);
    let skin: SkinV1 = match read_json(&path) {
        Ok(Some(skin)) => skin,
        Ok(None) => return Err(format!("there is no saved theme called \"{name}\"")),
        Err(e) => return Err(format!("the theme \"{name}\" cannot be read ({e})")),
    };
    validate_skin(&skin).map_err(|p| format!("the theme \"{name}\" cannot be used: {}", p.join("; ")))?;
    Ok(skin)
}

pub fn skin_file(paths: &ConfigPaths, name: &str) -> PathBuf {
    paths.skins_dir().join(format!("{name}.json"))
}

/// Saves a checked skin under a file name made from its name, and returns
/// that file name. The same skin saved twice keeps one file; a different skin
/// with the same name gets `-2`, `-3` ...
pub fn save_skin(paths: &ConfigPaths, skin: &SkinV1) -> Result<String, String> {
    validate_skin(skin).map_err(|p| format!("This theme cannot be used: {}.", p.join("; ")))?;
    let base = slug(&skin.name);
    for n in 1..1_000 {
        let name = if n == 1 { base.clone() } else { format!("{}-{n}", truncate(&base, 36)) };
        if name == DEFAULT_SKIN {
            continue;
        }
        let path = skin_file(paths, &name);
        match read_json::<SkinV1>(&path) {
            Ok(Some(existing)) if existing != *skin => continue,
            Ok(Some(_)) => return Ok(name),
            _ => {}
        }
        write_json(&path, skin).map_err(|e| format!("The theme could not be saved ({e})."))?;
        return Ok(name);
    }
    Err("There are too many saved themes with this name.".into())
}

/// Makes a saved skin (or `default`) the active one; its shell becomes the
/// active shell. Returns a plain sentence for the person.
pub fn set_active_skin(paths: &ConfigPaths, name: &str) -> Result<String, String> {
    let mut config = paths.load_config().map_err(|e| format!("The settings file cannot be read ({e})."))?;
    if name == DEFAULT_SKIN {
        config.active_skin = DEFAULT_SKIN.into();
    } else {
        let skin = load_saved_skin(paths, name).map_err(|e| capitalise(&e))?;
        config.active_shell = skin.shell;
        config.active_skin = name.into();
    }
    paths.save_config(&config).map_err(|e| format!("The settings could not be saved ({e})."))?;
    Ok(format!("The theme is now \"{name}\"."))
}

/// Back to the active shell's own skin.
pub fn reset_skin(paths: &ConfigPaths) -> Result<String, String> {
    set_active_skin(paths, DEFAULT_SKIN)?;
    Ok("The theme is back to the look's own colours.".into())
}

/// Switches the shell; the skin goes back to that shell's own (skins belong to one shell).
pub fn set_shell(paths: &ConfigPaths, shell: &str) -> Result<String, String> {
    let Some(info) = find_shell(shell) else {
        let names: Vec<String> = shells().into_iter().map(|s| s.id).collect();
        return Err(format!("There is no look called \"{shell}\". Choose one of: {}.", names.join(", ")));
    };
    let mut config = paths.load_config().map_err(|e| format!("The settings file cannot be read ({e})."))?;
    config.active_shell = info.id;
    config.active_skin = DEFAULT_SKIN.into();
    paths.save_config(&config).map_err(|e| format!("The settings could not be saved ({e})."))?;
    Ok(format!("The look is now \"{}\".", info.name))
}

/// Imports a theme code: saves its skin and makes it active. Returns the
/// saved name and a sentence for the person.
pub fn import_code(paths: &ConfigPaths, text: &str) -> Result<(String, String), String> {
    let payload = code::decode(text).map_err(|e| e.message())?;
    let name = save_skin(paths, &payload.skin)?;
    set_active_skin(paths, &name)?;
    let mut message = format!("The theme \"{}\" is now in use.", payload.skin.name);
    if let Some(WallpaperRef::Pack(_)) = payload.skin.wallpaper.parse_ref() {
        let installed = payload
            .pack_hint
            .as_deref()
            .is_some_and(|hint| paths.themes_dir().join(pack::pack_folder_name(hint)).is_dir());
        if !installed {
            message.push_str(" Its picture comes with a theme pack");
            if let Some(hint) = &payload.pack_hint {
                message.push_str(&format!(" ({hint})"));
            }
            message.push_str(", so a built-in picture is shown until the pack is added.");
        }
    }
    Ok((name, message))
}

/// The active skin as a theme code.
pub fn export_code(paths: &ConfigPaths) -> Result<String, String> {
    let active = load_active_skin(paths, false);
    code::encode(&active.skin, None).map_err(|e| e.message())
}

/// The wallpaper file a skin names, if it is on this computer. `bundled_dir`
/// is the launcher's own `themes/default/wallpapers` folder; `pack_dir` the
/// installed pack the skin came from. `None` means "use the fallback".
pub fn wallpaper_file(
    paths: &ConfigPaths,
    skin: &SkinV1,
    bundled_dir: &Path,
    pack_dir: Option<&Path>,
) -> Option<PathBuf> {
    let existing = |p: PathBuf| p.is_file().then_some(p);
    match skin.wallpaper.parse_ref()? {
        WallpaperRef::None => None,
        WallpaperRef::Bundled(id) => {
            ["jpg", "png", "webp"].iter().find_map(|ext| existing(bundled_dir.join(format!("{id}.{ext}"))))
        }
        WallpaperRef::Pack(file) => existing(pack_dir?.join(file)),
        WallpaperRef::User(file) => existing(paths.wallpapers_dir().join(file)),
    }
}

/// A file or folder name from free text: lower case `a-z0-9-`, 1–40 characters.
pub fn slug(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars().flat_map(char::to_lowercase) {
        if c.is_ascii_alphanumeric() {
            out.push(c);
        } else if !out.ends_with('-') && !out.is_empty() {
            out.push('-');
        }
    }
    let out = truncate(out.trim_end_matches('-'), 40);
    if out.is_empty() { "theme".into() } else { out }
}

fn truncate(text: &str, max: usize) -> String {
    text.chars().take(max).collect::<String>().trim_end_matches('-').to_string()
}

fn capitalise(text: &str) -> String {
    let mut c = text.chars();
    match c.next() {
        Some(first) => format!("{}{}.", first.to_uppercase(), c.as_str()),
        None => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;
    use crate::skin::HexColor;
    use std::fs;

    fn temp(name: &str) -> ConfigPaths {
        let dir = std::env::temp_dir().join(format!("tvl-theme-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        ConfigPaths::new(dir)
    }

    fn blue() -> SkinV1 {
        let mut s = safe_skin("living-room");
        s.name = "Grandma's Blue!".into();
        s.colors.accent = HexColor::parse("#7fb2ff").unwrap();
        s
    }

    #[test]
    fn slugs() {
        assert_eq!(slug("Grandma's Blue!"), "grandma-s-blue");
        assert_eq!(slug("  "), "theme");
        assert_eq!(slug("Été 2026"), "t-2026");
        assert!(crate::apps::is_valid_id(&slug(&"x".repeat(90))));
        assert!(crate::apps::is_valid_id(&slug("--a--")));
    }

    #[test]
    fn empty_folder_gives_the_shell_default() {
        let paths = temp("empty");
        let active = load_active_skin(&paths, false);
        assert_eq!(active.source, SkinSource::ShellDefault);
        assert_eq!(active.skin, safe_skin(DEFAULT_SHELL));
    }

    #[test]
    fn broken_things_fall_back_to_safe_mode() {
        let paths = temp("broken");
        // A saved skin that breaks the rules.
        let mut bad = serde_json::to_value(blue()).unwrap();
        bad["motion"]["focusMs"] = 5000.into();
        write_json(&skin_file(&paths, "bad"), &bad).unwrap();
        fs::create_dir_all(paths.skins_dir()).unwrap();
        fs::write(skin_file(&paths, "garbage"), "{ not json").unwrap();
        for (shell, skin) in [
            ("living-room", "bad"),
            ("living-room", "garbage"),
            ("living-room", "missing"),
            ("x-shell", "default"),
            ("big-clear", "../../etc"),
        ] {
            let config = Config { active_shell: shell.into(), active_skin: skin.into(), ..Config::default() };
            paths.save_config(&config).unwrap();
            let active = load_active_skin(&paths, false);
            assert!(matches!(active.source, SkinSource::Safe { .. }), "{shell}/{skin}: {:?}", active.source);
            assert_eq!(validate_skin(&active.skin), Ok(()));
        }
        // An unreadable config file.
        fs::write(paths.config_file(), "{{{").unwrap();
        assert_eq!(load_active_skin(&paths, false).skin, safe_skin(DEFAULT_SHELL));
        fs::remove_dir_all(&paths.root).unwrap();
    }

    #[test]
    fn safe_mode_uses_the_active_shells_default() {
        let paths = temp("safe");
        let name = save_skin(&paths, &blue()).unwrap();
        set_active_skin(&paths, &name).unwrap();
        assert_eq!(load_active_skin(&paths, false).skin, blue());
        assert_eq!(load_active_skin(&paths, true).skin, safe_skin("living-room"));
        set_shell(&paths, "big-clear").unwrap();
        let active = load_active_skin(&paths, true);
        assert_eq!(active.skin, safe_skin("big-clear"));
        assert_eq!(active.source, SkinSource::Safe { reason: "safe theme mode".into() });
        fs::remove_dir_all(&paths.root).unwrap();
    }

    #[test]
    fn save_set_reset_and_shell() {
        let paths = temp("store");
        assert_eq!(save_skin(&paths, &blue()).unwrap(), "grandma-s-blue");
        // Same skin again: same file. Different skin, same name: a new file.
        assert_eq!(save_skin(&paths, &blue()).unwrap(), "grandma-s-blue");
        let mut other = blue();
        other.colors.text_muted = HexColor::parse("#eeeeee").unwrap();
        assert_eq!(save_skin(&paths, &other).unwrap(), "grandma-s-blue-2");

        set_active_skin(&paths, "grandma-s-blue").unwrap();
        let active = load_active_skin(&paths, false);
        assert_eq!(active.source, SkinSource::Saved("grandma-s-blue".into()));
        assert!(set_active_skin(&paths, "nothing-here").unwrap_err().starts_with("There is no saved theme"));

        reset_skin(&paths).unwrap();
        assert_eq!(load_active_skin(&paths, false).source, SkinSource::ShellDefault);

        set_shell(&paths, "big-clear").unwrap();
        assert_eq!(load_active_skin(&paths, false).skin, safe_skin("big-clear"));
        assert!(set_shell(&paths, "windows-xp").unwrap_err().contains("living-room"));
        fs::remove_dir_all(&paths.root).unwrap();
    }

    #[test]
    fn import_and_export() {
        let paths = temp("codes");
        let code = code::encode(&blue(), None).unwrap();
        let (name, message) = import_code(&paths, &code).unwrap();
        assert_eq!(name, "grandma-s-blue");
        assert!(message.contains("Grandma's Blue!"));
        assert_eq!(export_code(&paths).unwrap(), code);
        assert!(import_code(&paths, "TVL9-x").unwrap_err().contains("newer launcher"));
        assert!(import_code(&paths, "hello").unwrap_err().contains("not a theme code"));

        let mut packed = blue();
        packed.name = "Hills".into();
        packed.wallpaper.reference = "pack:wallpapers/hills.jpg".into();
        let code = code::encode(&packed, Some("hills.zip")).unwrap();
        let (_, message) = import_code(&paths, &code).unwrap();
        assert!(message.contains("hills.zip") && message.contains("built-in picture"), "{message}");
        fs::remove_dir_all(&paths.root).unwrap();
    }

    #[test]
    fn wallpaper_files() {
        let paths = temp("wall");
        let bundled = paths.root.join("bundled");
        fs::create_dir_all(&bundled).unwrap();
        fs::write(bundled.join("dusk.webp"), b"x").unwrap();
        let mut skin = safe_skin(DEFAULT_SHELL);
        skin.wallpaper.reference = "bundled:dusk".into();
        assert_eq!(wallpaper_file(&paths, &skin, &bundled, None), Some(bundled.join("dusk.webp")));
        skin.wallpaper.reference = "bundled:nope".into();
        assert_eq!(wallpaper_file(&paths, &skin, &bundled, None), None);
        skin.wallpaper.reference = "pack:wallpapers/a.png".into();
        assert_eq!(wallpaper_file(&paths, &skin, &bundled, None), None);
        skin.wallpaper.reference = "user:../x.png".into();
        assert_eq!(wallpaper_file(&paths, &skin, &bundled, None), None);
        fs::remove_dir_all(&paths.root).unwrap();
    }
}
