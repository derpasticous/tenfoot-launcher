//! The shells built into the launcher and their default skins, read from the
//! same `shell.json` and `skin.json` files the UI bundles, so the daemon and the
//! UI never disagree about a shell's default look or its token names.
//!
//! Safe theme mode (plan §4.8, test T8) is "the default skin of the active
//! shell": [`safe_skin`] returns it and cannot fail.

use std::collections::BTreeMap;

use serde::Deserialize;

use crate::skin::{AccentMode, ColorRoles, Fonts, HexColor, Motion, Radii, SkinV1, Sounds, Wallpaper};

/// The shell used when the configured one is unknown.
pub const DEFAULT_SHELL: &str = "living-room";

struct Builtin {
    shell_json: &'static str,
    skin_json: &'static str,
}

/// Adding a shell to `launcher/ui/src/shells/registry.ts` means adding it here too
/// (the test `every_ui_shell_is_known` fails otherwise).
const BUILTIN: &[Builtin] = &[
    Builtin {
        shell_json: include_str!("../../../../launcher/ui/src/shells/living-room/shell.json"),
        skin_json: include_str!("../../../../launcher/ui/src/shells/living-room/skin.json"),
    },
    Builtin {
        shell_json: include_str!("../../../../launcher/ui/src/shells/big-clear/shell.json"),
        skin_json: include_str!("../../../../launcher/ui/src/shells/big-clear/skin.json"),
    },
    // Shells built for the Slint UI only (no React version): their files
    // live with their screens in launcher/slint/ui/screens.
    Builtin {
        shell_json: include_str!("../../../../launcher/slint/ui/screens/reactor/shell.json"),
        skin_json: include_str!("../../../../launcher/slint/ui/screens/reactor/skin.json"),
    },
    Builtin {
        shell_json: include_str!("../../../../launcher/slint/ui/screens/meadow/shell.json"),
        skin_json: include_str!("../../../../launcher/slint/ui/screens/meadow/skin.json"),
    },
    Builtin {
        shell_json: include_str!("../../../../launcher/slint/ui/screens/marquee/shell.json"),
        skin_json: include_str!("../../../../launcher/slint/ui/screens/marquee/skin.json"),
    },
];

#[derive(Deserialize)]
struct ShellFile {
    id: String,
    name: String,
    #[serde(default)]
    tokens: Vec<String>,
}

/// A built-in shell, as `shell.json` describes it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShellInfo {
    pub id: String,
    pub name: String,
    pub tokens: Vec<String>,
}

fn parse(b: &Builtin) -> Option<ShellInfo> {
    let f: ShellFile = serde_json::from_str(b.shell_json).ok()?;
    Some(ShellInfo { id: f.id, name: f.name, tokens: f.tokens })
}

/// Every built-in shell, in the order of the UI registry.
pub fn shells() -> Vec<ShellInfo> {
    BUILTIN.iter().filter_map(parse).collect()
}

pub fn find_shell(id: &str) -> Option<ShellInfo> {
    shells().into_iter().find(|s| s.id == id)
}

pub fn is_shell(id: &str) -> bool {
    find_shell(id).is_some()
}

/// The shell's own default skin, if the shell exists and its `skin.json` is valid.
pub fn default_skin(shell: &str) -> Option<SkinV1> {
    BUILTIN.iter().find(|b| parse(b).is_some_and(|s| s.id == shell)).and_then(|b| {
        let skin: SkinV1 = serde_json::from_str(b.skin_json).ok()?;
        let info = parse(b)?;
        let tokens: Vec<&str> = info.tokens.iter().map(String::as_str).collect();
        (skin.shell == shell && skin.validate(&tokens).is_ok()).then_some(skin)
    })
}

/// Safe theme mode: the default skin of `shell`, or of the default shell when
/// `shell` is unknown, or a skin built into this code if even that is broken.
/// Never fails and never touches the disk.
pub fn safe_skin(shell: &str) -> SkinV1 {
    default_skin(shell).or_else(|| default_skin(DEFAULT_SHELL)).unwrap_or_else(emergency_skin)
}

/// Checks a skin against the rules and against the token list of its shell.
pub fn validate_skin(skin: &SkinV1) -> Result<(), Vec<String>> {
    let Some(shell) = find_shell(&skin.shell) else {
        let mut problems = vec![format!("this launcher has no look called \"{}\"", skin.shell)];
        if let Err(more) = skin.validate(&[]) {
            problems.extend(more.into_iter().filter(|p| !p.contains("has no token")));
        }
        return Err(problems);
    };
    let tokens: Vec<&str> = shell.tokens.iter().map(String::as_str).collect();
    skin.validate(&tokens)
}

/// The Living Room default skin as code: used only if the bundled JSON files
/// cannot be read, so safe theme mode works even in a broken build.
fn emergency_skin() -> SkinV1 {
    let c = |s: &str| HexColor::parse(s).unwrap_or_else(|| HexColor::parse("#000000").expect("literal colour"));
    SkinV1 {
        version: 1,
        name: "Living Room".into(),
        shell: DEFAULT_SHELL.into(),
        colors: ColorRoles {
            background: c("#171b38"),
            surface: c("#080c1c8c"),
            surface_strong: c("#0d1226"),
            text: c("#ffffff"),
            text_muted: c("#d6dcf0"),
            accent: c("#e9b872"),
            on_accent: c("#1a1206"),
            focus: c("#ffd23f"),
            focus_inner: c("#0d1226"),
            scrim: c("#00000080"),
            warning: c("#ffb4a8"),
        },
        fonts: Fonts { body: "Inter".into(), display: "Outfit".into() },
        text_scale: 1.0,
        radii: Radii { tile: 1.2, card: 1.4, dock: 1.8 },
        wallpaper: Wallpaper { reference: "bundled:dusk".into(), accent: AccentMode::Manual },
        sounds: Sounds::default(),
        motion: Motion { focus_ms: 150, screen_ms: 200, focus_scale: 1.06, shadows: true },
        shell_tokens: BTreeMap::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_builtin_shell_has_a_valid_default_skin() {
        let all = shells();
        assert_eq!(all.len(), BUILTIN.len(), "a shell.json does not parse");
        for shell in &all {
            let skin =
                default_skin(&shell.id).unwrap_or_else(|| panic!("{}: skin.json is missing or invalid", shell.id));
            assert_eq!(validate_skin(&skin), Ok(()));
            assert_eq!(safe_skin(&shell.id), skin);
        }
    }

    #[test]
    fn every_ui_shell_is_known() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        for dir in ["launcher/ui/src/shells", "launcher/slint/ui/screens"] {
            for entry in std::fs::read_dir(root.join(dir)).unwrap().flatten() {
                if entry.path().join("shell.json").is_file() {
                    let id = entry.file_name().to_string_lossy().into_owned();
                    assert!(is_shell(&id), "add shell {id} to BUILTIN in theme/shells.rs");
                }
            }
        }
    }

    #[test]
    fn every_builtin_skin_meets_the_contrast_floor() {
        for shell in shells() {
            let skin = default_skin(&shell.id).expect("a valid skin");
            assert_eq!(skin.contrast_warnings(), Vec::<String>::new(), "{}", shell.id);
        }
    }

    #[test]
    fn safe_skin_never_fails() {
        assert_eq!(safe_skin("no-such-shell").shell, DEFAULT_SHELL);
        assert_eq!(safe_skin("").shell, DEFAULT_SHELL);
        let emergency = emergency_skin();
        assert_eq!(validate_skin(&emergency), Ok(()));
        assert!(emergency.contrast_warnings().is_empty());
    }

    #[test]
    fn unknown_shell_is_refused() {
        let mut skin = safe_skin(DEFAULT_SHELL);
        skin.shell = "space-age".into();
        let problems = validate_skin(&skin).unwrap_err();
        assert!(problems[0].contains("space-age"), "{problems:?}");
    }
}
