//! Emoji in names and titles are drawn in the text's colour.
//!
//! Why: the software renderer draws a colour emoji (a `COLR` or bitmap glyph,
//! Segoe UI Emoji on Windows) in the glyph's own colours whatever the text's
//! colour is, so a row titled "🎵" read 1.35:1 on a Living Room dock. Every
//! Slint text asks for its own family, then the system UI family, then
//! sans-serif; an emoji adds the emoji family at the end. Adding a monochrome
//! symbol font to the end of the system UI family puts it before the colour
//! emoji font, so an emoji it has is drawn from it, in the text's colour.
//! Letters still come from the skin's fonts and the system UI font first.
//! An emoji the symbol font lacks (newer ones) still draws in colour.

use slint::fontique_012::fontique::GenericFamily;

/// Puts the platform's symbol font after the system UI font. Call it once the
/// platform is set (after the first window is made); calling again changes
/// nothing. False when the system has none of the symbol fonts.
pub fn prefer_monochrome_symbols() -> bool {
    let names = crate::platform::symbol_fonts();
    if names.is_empty() {
        return true;
    }
    let mut collection = slint::fontique_012::shared_collection();
    let symbols: Vec<_> = names.iter().filter_map(|n| collection.family_id(n)).collect();
    if symbols.is_empty() {
        return false;
    }
    let mut chain: Vec<_> = collection.generic_families(GenericFamily::SystemUi).collect();
    if symbols.iter().all(|s| chain.contains(s)) {
        return true;
    }
    chain.extend(symbols.into_iter().filter(|s| !chain.contains(s)).collect::<Vec<_>>());
    collection.set_generic_families(GenericFamily::SystemUi, chain.into_iter());
    true
}
