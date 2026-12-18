//! The system screens' fixed look (visual redesign, decision D1): Settings,
//! Buttons, Network, Icons, Add an app, Themes, Setup, the start-up code
//! screen and the voice overlay draw in one Neutral palette whatever the
//! skin, so a wild skin can never make Settings unreadable, and safe theme
//! mode always has a readable system look. They borrow one value from the
//! skin: its accent, for the focus ring, where it keeps 3:1 on the Neutral
//! surfaces (otherwise the Neutral text colour).
//!
//! Since 16 December 2026 each home screen can give these screens its own look
//! (`launcher/slint/src/look.rs`); this palette is what they use without one.
//!
//! The home shells keep their skins. [`accent_ring`] is the ring rule for both.

use crate::skin::{ColorRoles, HexColor, Radii};

/// The focus ring needs this contrast with what lies around it (WCAG 2.2
/// Focus Appearance).
pub const RING_CONTRAST: f64 = 3.0;

fn hex(s: &str) -> HexColor {
    HexColor::parse(s).expect("a literal color")
}

/// The Neutral palette (redesign prompt §3.4). `accent` is the default the
/// skin's accent replaces; `ui/tokens.slint` keeps the same values.
pub fn system_colors() -> ColorRoles {
    ColorRoles {
        background: hex("#101318"),
        surface: hex("#171b22"),
        surface_strong: hex("#1d222b"),
        text: hex("#f2f4f8"),
        text_muted: hex("#aab3c0"),
        accent: hex("#f5c064"),
        on_accent: hex("#241a05"),
        focus: hex("#ffd23f"),
        focus_inner: hex("#101318"),
        scrim: hex("#000000b3"),
        warning: hex("#ffb4a8"),
        // A quiet raised grey with light text: a chosen chip is never
        // brighter than the focused item (redesign step 2), but stands
        // clearly off the unchosen chips (about 2:1 to both surfaces; the
        // design audit of 12 December found #3a4352 too close to them).
        // Light text on it 7.4:1, the ring 5.7:1.
        selected: hex("#44505f"),
        on_selected: hex("#f2f4f8"),
    }
}

/// The Neutral radii in rem: controls (the skin's `tile`), cards, panels (`dock`).
pub const SYSTEM_RADII: Radii = Radii { tile: 0.6, card: 0.8, dock: 1.0 };

/// A colour with alpha laid over an opaque one.
pub fn over(top: &HexColor, under: &HexColor) -> HexColor {
    let s = top.as_str();
    let a = if s.len() == 9 { f64::from(u8::from_str_radix(&s[7..9], 16).unwrap_or(255)) / 255.0 } else { 1.0 };
    let ((r1, g1, b1), (r2, g2, b2)) = (top.rgb(), under.rgb());
    let mix = |x: u8, y: u8| (f64::from(x) * a + f64::from(y) * (1.0 - a)).round() as u8;
    HexColor::parse(&format!("#{:02x}{:02x}{:02x}", mix(r1, r2), mix(g1, g2), mix(b1, b2)))
        .unwrap_or_else(|| under.clone())
}

/// What lies around a focused item in a palette: the background, and both
/// surfaces as they look over it.
pub fn ring_neighbours(c: &ColorRoles) -> [HexColor; 3] {
    [c.background.clone(), over(&c.surface, &c.background), over(&c.surface_strong, &c.background)]
}

/// The accent focus style's colour: `accent` where it keeps 3:1 against
/// everything around a focused item in `palette`, otherwise the palette's
/// text colour (at least 7:1 by the skin rules).
pub fn accent_ring(accent: &HexColor, palette: &ColorRoles) -> HexColor {
    if ring_neighbours(palette).iter().all(|n| accent.contrast(n) >= RING_CONTRAST) {
        accent.clone()
    } else {
        palette.text.clone()
    }
}

/// The system screens' palette for a skin: Neutral, with the skin's accent
/// borrowed for the ring (or the Neutral text where the accent misses 3:1).
pub fn system_palette(skin_accent: &HexColor) -> ColorRoles {
    let mut c = system_colors();
    c.accent = accent_ring(skin_accent, &c);
    c
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::shells::{safe_skin, shells};

    const TEXT: f64 = 7.0;
    const LABEL: f64 = 4.5;

    /// One pair of the redesign's contrast table (prompt §3.4, §6).
    struct Pair {
        look: String,
        what: &'static str,
        ratio: f64,
        floor: f64,
    }

    fn pairs_of(look: &str, c: &ColorRoles, ring: &HexColor, light: bool) -> Vec<Pair> {
        let [bg, surface, strong] = ring_neighbours(c);
        let mut out = Vec::new();
        let mut add = |what: &'static str, fg: &HexColor, on: &HexColor, floor: f64| {
            out.push(Pair { look: look.to_string(), what, ratio: fg.contrast(on), floor });
        };
        // A light skin never sets text on its wallpaper: measured on
        // its surfaces only. The background is still checked below at the
        // skin rules' own floor.
        if !light {
            add("text / background", &c.text, &bg, TEXT);
            add("muted / background", &c.text_muted, &bg, LABEL);
            add("warning / background", &c.warning, &bg, TEXT);
        }
        add("text / surface", &c.text, &surface, TEXT);
        add("text / surface-strong", &c.text, &strong, TEXT);
        add("muted / surface", &c.text_muted, &surface, LABEL);
        add("muted / surface-strong", &c.text_muted, &strong, LABEL);
        add("warning / surface", &c.warning, &surface, TEXT);
        add("warning / surface-strong", &c.warning, &strong, TEXT);
        add("on-accent / accent", &c.on_accent, &c.accent, TEXT);
        add("on-selected / selected", &c.on_selected, &c.selected, TEXT);
        add("ring / background", ring, &bg, RING_CONTRAST);
        add("ring / surface", ring, &surface, RING_CONTRAST);
        add("ring / surface-strong", ring, &strong, RING_CONTRAST);
        out
    }

    /// Every pair of the redesign's palette table, recomputed from the shipped
    /// values (the shells' `skin.json` and the Neutral palette above): text
    /// at least 7:1 on what it sits on, labels 4.5:1, the ring 3:1 against
    /// the background and both surfaces, on-accent and on-selected 7:1.
    /// `cargo test -p launcher-core palette_table -- --nocapture` prints it.
    #[test]
    fn palette_table_meets_the_floors() {
        let mut all = Vec::new();
        let neutral = system_colors();
        all.extend(pairs_of("Neutral (system)", &neutral, &accent_ring(&neutral.accent, &neutral), false));
        for shell in shells() {
            let skin = safe_skin(&shell.id);
            let c = &skin.colors;
            let light = c.text.luminance() < c.background.luminance();
            all.extend(pairs_of(&skin.name, c, &accent_ring(&c.accent, c), light));
            // The skin's accent as the system screens' ring.
            let system = system_palette(&c.accent);
            let ring = &system.accent;
            for (what, on) in ["background", "surface", "surface-strong"].into_iter().zip(ring_neighbours(&system)) {
                let what = match what {
                    "background" => "its ring on Neutral background",
                    "surface" => "its ring on Neutral surface",
                    _ => "its ring on Neutral surface-strong",
                };
                all.push(Pair { look: skin.name.clone(), what, ratio: ring.contrast(&on), floor: RING_CONTRAST });
            }
        }
        let mut failed = Vec::new();
        println!("{:<20} {:<36} {:>7} {:>6}", "look", "pair", "ratio", "floor");
        for p in &all {
            let mark = if p.ratio >= p.floor { "" } else { "  FAILS" };
            println!("{:<20} {:<36} {:>6.2}:1 {:>5.1}{mark}", p.look, p.what, p.ratio, p.floor);
            if p.ratio < p.floor {
                failed.push(format!("{}: {} is {:.2}:1, under {}:1", p.look, p.what, p.ratio, p.floor));
            }
        }
        assert!(failed.is_empty(), "{}", failed.join("\n"));
    }

    /// Elevation goes up (prompt §3.2): every dark look's surfaces are lighter
    /// than its background, and surface-strong lighter than surface.
    #[test]
    fn surfaces_are_lighter_than_the_background() {
        let mut looks = vec![("Neutral".to_string(), system_colors())];
        looks.extend(shells().into_iter().map(|s| {
            let skin = safe_skin(&s.id);
            (skin.name, skin.colors)
        }));
        for (name, c) in looks {
            if c.text.luminance() < c.background.luminance() {
                continue; // A light skin: its surfaces are the light ones by design.
            }
            if name == "Estuary" {
                continue; // Kodi's design: a dark menu panel over a brighter page.
            }
            let [bg, surface, strong] = ring_neighbours(&c);
            assert!(surface.luminance() > bg.luminance(), "{name}: the surface is not lighter than the background");
            assert!(strong.luminance() > surface.luminance(), "{name}: surface-strong is not lighter than surface");
        }
    }

    #[test]
    fn a_ring_that_misses_3_to_1_falls_back_to_the_text() {
        let neutral = system_colors();
        let dark = hex("#20264a");
        assert_eq!(system_palette(&dark).accent, neutral.text);
        assert_eq!(system_palette(&hex("#e9b872")).accent, hex("#e9b872"));
        // Everything else stays Neutral whatever the skin.
        let mut a = system_palette(&dark);
        a.accent = neutral.accent.clone();
        assert_eq!(a, neutral);
    }
}
