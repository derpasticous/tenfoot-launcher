//! Colour arithmetic for the colour editor (launcher/ui/src/theme/colour.ts):
//! the roles in plain words, contrast warnings in plain words (the same pairs
//! and limits as `SkinV1::contrast_warnings`), and lighter/darker steps.

use launcher_core::skin::{ColorRoles, HexColor, SkinV1};

/// Every colour role, in the order of `ColorRoles::ROLES`, in plain words.
pub const ROLE_NAMES: [(&str, &str); 13] = [
    ("background", "Background"),
    ("surface", "Panels over the picture"),
    ("surfaceStrong", "Solid panels"),
    ("text", "Text"),
    ("textMuted", "Quiet text"),
    ("accent", "Highlight"),
    ("onAccent", "Text on the highlight"),
    ("focus", "Focus outline"),
    ("focusInner", "Focus inner ring"),
    ("scrim", "Shade over the picture"),
    ("warning", "Warnings"),
    ("selected", "Chosen"),
    ("onSelected", "Text on chosen"),
];

/// The role at `index` of `ROLE_NAMES`.
pub fn role(colors: &ColorRoles, index: usize) -> &HexColor {
    match index {
        0 => &colors.background,
        1 => &colors.surface,
        2 => &colors.surface_strong,
        3 => &colors.text,
        4 => &colors.text_muted,
        5 => &colors.accent,
        6 => &colors.on_accent,
        7 => &colors.focus,
        8 => &colors.focus_inner,
        9 => &colors.scrim,
        10 => &colors.warning,
        11 => &colors.selected,
        _ => &colors.on_selected,
    }
}

pub fn role_mut(colors: &mut ColorRoles, index: usize) -> &mut HexColor {
    match index {
        0 => &mut colors.background,
        1 => &mut colors.surface,
        2 => &mut colors.surface_strong,
        3 => &mut colors.text,
        4 => &mut colors.text_muted,
        5 => &mut colors.accent,
        6 => &mut colors.on_accent,
        7 => &mut colors.focus,
        8 => &mut colors.focus_inner,
        9 => &mut colors.scrim,
        10 => &mut colors.warning,
        11 => &mut colors.selected,
        _ => &mut colors.on_selected,
    }
}

/// The pairs `SkinV1::contrast_warnings` checks, with the same limits, in plain words.
fn pairs(c: &ColorRoles) -> [(&HexColor, &HexColor, f64, &'static str); 5] {
    [
        (&c.text, &c.background, 7.0, "Text on the background"),
        (&c.text_muted, &c.background, 4.5, "Quiet text on the background"),
        (&c.on_accent, &c.accent, 4.5, "Text on the highlight colour"),
        (&c.on_selected, &c.selected, 7.0, "Text on the chosen colour"),
        (&c.focus, &c.focus_inner, 3.0, "The focus outline against its inner ring"),
    ]
}

/// Warnings only: the editor shows them and never blocks saving.
pub fn contrast_warnings(skin: &SkinV1) -> Vec<String> {
    pairs(&skin.colors)
        .into_iter()
        .filter_map(|(fg, bg, needed, what)| {
            let ratio = fg.contrast(bg);
            (ratio < needed).then(|| {
                let shown = (ratio * 10.0).floor() / 10.0;
                format!("{what} is hard to read ({shown} to 1; it needs {needed} to 1).")
            })
        })
        .collect()
}

/// The `aa` part of `#rrggbbaa`, or "".
fn alpha_suffix(hex: &HexColor) -> &str {
    let s = hex.as_str();
    if s.len() == 9 { &s[7..] } else { "" }
}

fn to_hex(rgb: [f64; 3], alpha: &str) -> HexColor {
    let b = |c: f64| c.clamp(0.0, 255.0).round() as u8;
    let text = format!("#{:02x}{:02x}{:02x}{alpha}", b(rgb[0]), b(rgb[1]), b(rgb[2]));
    HexColor::parse(&text).unwrap_or_else(|| HexColor::parse("#000000").expect("a literal colour"))
}

/// Puts `picked` (opaque) in place of `current`, keeping current's transparency.
pub fn with_alpha_of(picked: (u8, u8, u8), current: &HexColor) -> HexColor {
    to_hex([f64::from(picked.0), f64::from(picked.1), f64::from(picked.2)], alpha_suffix(current))
}

/// One step lighter (`step` > 0) or darker (`step` < 0) in HSL lightness, keeping alpha.
pub fn adjust_lightness(hex: &HexColor, step: f64) -> HexColor {
    let (r, g, b) = hex.rgb();
    let (r, g, b) = (f64::from(r) / 255.0, f64::from(g) / 255.0, f64::from(b) / 255.0);
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let l = (max + min) / 2.0;
    let d = max - min;
    let s = if d == 0.0 { 0.0 } else { d / (1.0 - (2.0 * l - 1.0).abs()) };
    let mut h = 0.0;
    if d != 0.0 {
        h = if max == r {
            ((g - b) / d) % 6.0
        } else if max == g {
            (b - r) / d + 2.0
        } else {
            (r - g) / d + 4.0
        };
        h *= 60.0;
    }
    let l = (l + step).clamp(0.0, 1.0);
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let m = l - c / 2.0;
    let sector = ((h % 360.0 + 360.0) % 360.0 / 60.0).floor() as usize;
    let [r1, g1, b1] = match sector {
        0 => [c, x, 0.0],
        1 => [x, c, 0.0],
        2 => [0.0, c, x],
        3 => [0.0, x, c],
        4 => [x, 0.0, c],
        _ => [c, 0.0, x],
    };
    to_hex([(r1 + m) * 255.0, (g1 + m) * 255.0, (b1 + m) * 255.0], alpha_suffix(hex))
}

#[cfg(test)]
mod tests {
    use launcher_core::theme::safe_skin;

    use super::*;

    fn hex(s: &str) -> HexColor {
        HexColor::parse(s).expect("a colour")
    }

    #[test]
    fn roles_follow_the_core_order() {
        for (i, (key, _)) in ROLE_NAMES.iter().enumerate() {
            assert_eq!(ColorRoles::ROLES[i].0, *key);
        }
        let mut skin = safe_skin("living-room");
        *role_mut(&mut skin.colors, 3) = hex("#123456");
        assert_eq!(skin.colors.text, hex("#123456"));
        assert_eq!(role(&skin.colors, 3), &hex("#123456"));
    }

    #[test]
    fn warnings_match_the_core_rules() {
        let mut skin = safe_skin("living-room");
        assert!(contrast_warnings(&skin).is_empty());
        assert_eq!(skin.contrast_warnings().len(), 0);
        skin.colors.text = hex("#30365a");
        skin.colors.on_accent = hex("#e9b872");
        skin.colors.focus = skin.colors.focus_inner.clone();
        let ours = contrast_warnings(&skin);
        assert_eq!(ours.len(), skin.contrast_warnings().len());
        assert_eq!(ours.len(), 3);
        assert!(ours[0].starts_with("Text on the background is hard to read ("), "{}", ours[0]);
        assert!(ours[0].ends_with("it needs 7 to 1)."), "{}", ours[0]);
    }

    #[test]
    fn lighter_and_darker_keep_alpha() {
        assert_eq!(adjust_lightness(&hex("#808080"), 0.05).as_str(), "#8d8d8d");
        assert_eq!(adjust_lightness(&hex("#0a0f24cc"), -0.05).as_str().len(), 9);
        assert!(adjust_lightness(&hex("#0a0f24cc"), -0.05).as_str().ends_with("cc"));
        assert_eq!(adjust_lightness(&hex("#ffffff"), 0.05).as_str(), "#ffffff");
        assert_eq!(adjust_lightness(&hex("#000000"), -0.05).as_str(), "#000000");
        // A hue survives the step (pure red stays red).
        let (r, g, b) = adjust_lightness(&hex("#ff0000"), -0.05).rgb();
        assert!(r > 200 && g == 0 && b == 0);
    }

    #[test]
    fn swatches_keep_the_roles_transparency() {
        assert_eq!(with_alpha_of((255, 0, 0), &hex("#00000080")).as_str(), "#ff000080");
        assert_eq!(with_alpha_of((255, 0, 0), &hex("#000000")).as_str(), "#ff0000");
    }
}
