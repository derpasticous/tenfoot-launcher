//! Raising a skin's contrast to the floor (CLAUDE.md rule 8) when a theme code
//! brings colours that would make text hard to read. The colour editor only
//! warns (`SkinV1::contrast_warnings`); a code from someone else is corrected
//! before it is used, and the person is told.

use crate::skin::{ColorRoles, HexColor};

/// The pairs that must stay readable: (foreground, background, ratio).
/// The same floor as `SkinV1::contrast_warnings`.
const TEXT: f64 = 7.0;
const LABEL: f64 = 4.5;
const RING: f64 = 3.0;

/// Steps from a colour to black or white.
const STEPS: u32 = 64;

/// Changes as few colours as needed, as little as needed, so every pair meets
/// its ratio: first the foreground moves towards black or white (whichever
/// reads better on its background), then, if that is not enough, the
/// background moves the other way. Returns true if anything changed.
pub fn raise_contrast(colors: &mut ColorRoles) -> bool {
    let before = colors.clone();
    // A background moved for one pair can matter to another: go round until
    // nothing moves (two rounds are enough; four is a margin).
    for _ in 0..4 {
        let mut moved = false;
        moved |= fix(&mut colors.text, &mut colors.background, TEXT);
        moved |= fix(&mut colors.text_muted, &mut colors.background, LABEL);
        moved |= fix(&mut colors.on_accent, &mut colors.accent, LABEL);
        moved |= fix(&mut colors.on_selected, &mut colors.selected, TEXT);
        moved |= fix(&mut colors.focus, &mut colors.focus_inner, RING);
        if !moved {
            break;
        }
    }
    *colors != before
}

/// Whether every pair meets its ratio.
pub fn meets_floor(c: &ColorRoles) -> bool {
    c.text.contrast(&c.background) >= TEXT
        && c.text_muted.contrast(&c.background) >= LABEL
        && c.on_accent.contrast(&c.accent) >= LABEL
        && c.on_selected.contrast(&c.selected) >= TEXT
        && c.focus.contrast(&c.focus_inner) >= RING
}

fn fix(fg: &mut HexColor, bg: &mut HexColor, min: f64) -> bool {
    if fg.contrast(bg) >= min {
        return false;
    }
    let white = (255, 255, 255);
    let black = (0, 0, 0);
    let to_white = rgb_color(white).contrast(bg) >= rgb_color(black).contrast(bg);
    let (far, other) = if to_white { (white, black) } else { (black, white) };
    if let Some(c) = towards(fg, far, |c| c.contrast(bg) >= min) {
        *fg = c;
        return true;
    }
    *fg = with_rgb(fg, far);
    let fg_now = fg.clone();
    *bg = towards(bg, other, |c| fg_now.contrast(c) >= min).unwrap_or_else(|| with_rgb(bg, other));
    true
}

/// The first colour on the way from `from` to `to` that passes `ok`.
fn towards(from: &HexColor, to: (u8, u8, u8), ok: impl Fn(&HexColor) -> bool) -> Option<HexColor> {
    let (r, g, b) = from.rgb();
    (1..=STEPS).find_map(|i| {
        let t = f64::from(i) / f64::from(STEPS);
        let mix = |a: u8, z: u8| (f64::from(a) + (f64::from(z) - f64::from(a)) * t).round() as u8;
        let c = with_rgb(from, (mix(r, to.0), mix(g, to.1), mix(b, to.2)));
        ok(&c).then_some(c)
    })
}

fn rgb_color((r, g, b): (u8, u8, u8)) -> HexColor {
    HexColor::parse(&format!("#{r:02x}{g:02x}{b:02x}")).expect("six hex digits are a colour")
}

/// The colour with new red, green and blue, keeping its alpha.
fn with_rgb(c: &HexColor, (r, g, b): (u8, u8, u8)) -> HexColor {
    let alpha = c.as_str().get(7..9).unwrap_or("");
    HexColor::parse(&format!("#{r:02x}{g:02x}{b:02x}{alpha}")).expect("six or eight hex digits are a colour")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::shells::{safe_skin, shells};
    use proptest::prelude::*;

    fn hex() -> impl Strategy<Value = HexColor> {
        (any::<(u8, u8, u8)>(), proptest::option::of(any::<u8>())).prop_map(|((r, g, b), a)| {
            let alpha = a.map(|a| format!("{a:02x}")).unwrap_or_default();
            HexColor::parse(&format!("#{r:02x}{g:02x}{b:02x}{alpha}")).unwrap()
        })
    }

    #[test]
    fn built_in_colours_are_left_alone() {
        for shell in shells() {
            let mut colors = safe_skin(&shell.id).colors;
            assert!(!raise_contrast(&mut colors), "{}", shell.id);
        }
    }

    #[test]
    fn grey_on_grey_becomes_readable() {
        let mut colors = safe_skin("living-room").colors;
        colors.text = HexColor::parse("#777777").unwrap();
        colors.background = HexColor::parse("#666666").unwrap();
        assert!(raise_contrast(&mut colors));
        assert!(meets_floor(&colors), "{colors:?}");
    }

    proptest! {
        /// Whatever colours come in, every pair meets the floor afterwards,
        /// and alpha is kept.
        #[test]
        fn any_colours_meet_the_floor(
            text in hex(), muted in hex(), background in hex(),
            accent in hex(), on_accent in hex(), focus in hex(), inner in hex(),
            selected in hex(), on_selected in hex(),
        ) {
            let mut colors = safe_skin("living-room").colors;
            colors.text = text;
            colors.text_muted = muted;
            colors.background = background.clone();
            colors.accent = accent;
            colors.on_accent = on_accent;
            colors.focus = focus;
            colors.focus_inner = inner;
            colors.selected = selected;
            colors.on_selected = on_selected;
            raise_contrast(&mut colors);
            prop_assert!(meets_floor(&colors), "{:?}", colors);
            prop_assert_eq!(colors.background.as_str().len(), background.as_str().len());
        }

        /// Colours that already pass are never touched.
        #[test]
        fn passing_colours_stay(text in hex(), background in hex()) {
            let mut colors = safe_skin("living-room").colors;
            colors.text = text;
            colors.background = background;
            let before = colors.clone();
            if meets_floor(&before) {
                prop_assert!(!raise_contrast(&mut colors));
                prop_assert_eq!(colors, before);
            }
        }
    }
}
