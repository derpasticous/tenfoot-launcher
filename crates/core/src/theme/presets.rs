//! Ready-made colour sets for each built-in home screen (plan, "More themes":
//! cheap fill-ins, contrast-checked). Each set is data: the 13 colour roles,
//! laid over the home screen's own skin (its fonts, sizes, wallpaper and shell
//! tokens stay). Themes applies one with a single press through the same
//! `theme save` as the colour editor, so the daemon stays the only writer.
//!
//! Living Room and One row share a palette, so they share their sets.

use crate::skin::{AccentMode, ColorRoles, HexColor, SkinV1};
use crate::theme::default_skin;

/// One ready-made set.
pub struct Preset {
    /// Stable id ("themes-preset-<id>" in Themes).
    pub id: &'static str,
    /// What the person reads ("Midnight").
    pub name: &'static str,
    /// The home screens it is made for.
    pub shells: &'static [&'static str],
    /// background, surface, surfaceStrong, text, textMuted, accent, onAccent,
    /// focus, focusInner, scrim, warning, selected, onSelected
    /// (`ColorRoles::ROLES` order).
    colors: [&'static str; 13],
}

const LIVING: &[&str] = &["living-room", "one-row"];
const LAVENDER: &[&str] = &["lavender"];

const PRESETS: &[Preset] = &[
    // ----- Living Room and One row (navy and warm gold) -----
    Preset {
        id: "midnight",
        name: "Midnight",
        shells: LIVING,
        colors: [
            "#05070f",
            "#0b1020cc",
            "#0e1428",
            "#ffffff",
            "#b4bdd6",
            "#9fb8ff",
            "#0a0e1c",
            "#ffd23f",
            "#05070f",
            "#000000cc",
            "#ffb4a8",
            "#d9dde3",
            "#14171c",
        ],
    },
    Preset {
        id: "ember",
        name: "Ember",
        shells: LIVING,
        colors: [
            "#1a100b",
            "#24150ecc",
            "#2c1a11",
            "#fff8f0",
            "#e3c9b4",
            "#f2a65a",
            "#1a0f05",
            "#ffd23f",
            "#1a100b",
            "#000000b3",
            "#ffb4a8",
            "#f3e3d3",
            "#1a100b",
        ],
    },
    Preset {
        id: "high-contrast",
        name: "High contrast",
        shells: LIVING,
        colors: [
            "#000000",
            "#000000e6",
            "#0a0a0a",
            "#ffffff",
            "#e6e6e6",
            "#ffe14d",
            "#000000",
            "#ffff00",
            "#000000",
            "#000000e6",
            "#ffb4a8",
            "#ffffff",
            "#000000",
        ],
    },
    // ----- Lavender (deep purple and lilac) -----
    Preset {
        id: "deep-violet",
        name: "Deep violet",
        shells: LAVENDER,
        colors: [
            "#0a0816",
            "#120f25",
            "#1a1534",
            "#ffffff",
            "#c3b6ef",
            "#cbbefb",
            "#0a0816",
            "#dcd2fe",
            "#0a0816",
            "#00000099",
            "#ffb4a8",
            "#cbbefb",
            "#0a0816",
        ],
    },
    Preset {
        id: "rose-dusk",
        name: "Rose dusk",
        shells: LAVENDER,
        colors: [
            "#1c0f1a",
            "#261526",
            "#301b30",
            "#fff5fa",
            "#f0c3dc",
            "#ffc4dd",
            "#1c0f1a",
            "#ffc4dd",
            "#1c0f1a",
            "#00000080",
            "#ffb4a8",
            "#f6d3e5",
            "#1c0f1a",
        ],
    },
    Preset {
        id: "high-contrast",
        name: "High contrast",
        shells: LAVENDER,
        colors: [
            "#000000",
            "#0d0b1a",
            "#15122a",
            "#ffffff",
            "#e8e2ff",
            "#ffffff",
            "#000000",
            "#f2ecff",
            "#000000",
            "#000000cc",
            "#ffb4a8",
            "#ffffff",
            "#000000",
        ],
    },
];

/// The ready-made sets for a home screen, in the order Themes shows them.
pub fn presets(shell: &str) -> Vec<&'static Preset> {
    PRESETS.iter().filter(|p| p.shells.contains(&shell)).collect()
}

impl Preset {
    fn roles(&self) -> ColorRoles {
        let c = |i: usize| HexColor::parse(self.colors[i]).expect("a ready-made colour");
        ColorRoles {
            background: c(0),
            surface: c(1),
            surface_strong: c(2),
            text: c(3),
            text_muted: c(4),
            accent: c(5),
            on_accent: c(6),
            focus: c(7),
            focus_inner: c(8),
            scrim: c(9),
            warning: c(10),
            selected: c(11),
            on_selected: c(12),
        }
    }

    /// The skin name it is saved under ("Living Room: Midnight").
    pub fn skin_name(&self, shell_name: &str) -> String {
        format!("{shell_name}: {}", self.name)
    }
}

/// The home screen's own skin with this set's colours. The accent is the
/// set's own (not picked from the wallpaper), so it is kept as made.
pub fn preset_skin(shell: &str, id: &str) -> Option<SkinV1> {
    let preset = presets(shell).into_iter().find(|p| p.id == id)?;
    let mut skin = default_skin(shell)?;
    skin.name = preset.skin_name(&skin.name);
    skin.colors = preset.roles();
    skin.wallpaper.accent = AccentMode::Manual;
    Some(skin)
}

/// Which set a skin is, if it is one (same shell, name and colours).
pub fn preset_of(skin: &SkinV1) -> Option<&'static str> {
    presets(&skin.shell)
        .into_iter()
        .find(|p| preset_skin(&skin.shell, p.id).is_some_and(|s| s.name == skin.name && s.colors == skin.colors))
        .map(|p| p.id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::contrast::meets_floor;
    use crate::theme::{shells, validate_skin};

    /// CLAUDE.md rule 8 on every set: the skin floor (text 7:1, labels 4.5:1,
    /// text on the accent and the chosen colour, the ring against its inner
    /// ring 3:1), the ring also 3:1 against the background and the surfaces it
    /// sits on, and a valid skin for its home screen.
    #[test]
    fn every_ready_made_set_passes_the_contrast_rules() {
        for shell in shells() {
            for p in presets(&shell.id) {
                let skin = preset_skin(&shell.id, p.id).unwrap_or_else(|| panic!("{} {}", shell.id, p.id));
                let c = &skin.colors;
                let what = format!("{} / {}", shell.id, p.name);
                assert!(meets_floor(c), "{what}: {:?}", skin.contrast_warnings());
                assert!(skin.contrast_warnings().is_empty(), "{what}: {:?}", skin.contrast_warnings());
                // The panel surface is see-through: measured as it shows, over
                // the background.
                let surface = crate::theme::system::over(&c.surface, &c.background);
                for (bg, name) in
                    [(&c.background, "background"), (&surface, "surface"), (&c.surface_strong, "strong surface")]
                {
                    assert!(c.focus.contrast(bg) >= 3.0, "{what}: the focus ring on the {name}");
                    assert!(c.text.contrast(bg) >= 7.0, "{what}: text on the {name}");
                    // Labels and hints (muted), and problems (warning), are labels: 4.5:1.
                    assert!(c.text_muted.contrast(bg) >= 4.5, "{what}: muted text on the {name}");
                    assert!(c.warning.contrast(bg) >= 4.5, "{what}: a warning on the {name}");
                }
                assert!(validate_skin(&skin).is_ok(), "{what}: {:?}", validate_skin(&skin));
                assert_eq!(preset_of(&skin), Some(p.id), "{what} is recognised");
            }
        }
    }

    #[test]
    fn each_built_in_home_screen_has_three_sets() {
        for shell in ["living-room", "one-row", "lavender"] {
            let ids: Vec<&str> = presets(shell).iter().map(|p| p.id).collect();
            assert_eq!(ids.len(), 3, "{shell}: {ids:?}");
            let mut unique = ids.clone();
            unique.dedup();
            assert_eq!(unique.len(), 3, "{shell}: ids are unique");
        }
        assert!(presets("no-such-screen").is_empty());
        assert!(preset_skin("lavender", "midnight").is_none(), "a set belongs to its own screens");
    }

    #[test]
    fn a_set_keeps_the_screens_own_fonts_and_picture() {
        let own = default_skin("living-room").unwrap();
        let ember = preset_skin("living-room", "ember").unwrap();
        assert_eq!(ember.name, "Living Room: Ember");
        assert_eq!((&ember.fonts, &ember.wallpaper.reference), (&own.fonts, &own.wallpaper.reference));
        assert_eq!(ember.wallpaper.accent, AccentMode::Manual, "the set's accent is kept");
        assert_eq!(preset_of(&own), None, "the screen's own colours are no set");
    }
}
