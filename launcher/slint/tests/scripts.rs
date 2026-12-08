//! Names in every script draw real letters, not boxes or gaps (docs/testing.md,
//! "Some Chinese characters draw as nothing"). The skin's fonts (Atkinson
//! Hyperlegible Next, Lexend) are Latin only; every other letter comes from a
//! system font through the fallback chain (`tenfoot_ui::fonts`). A letter that
//! no font in the chain has is drawn with the first font's "missing glyph":
//! nothing or a box.
//!
//! This draws each letter of a name in each script alone (with the marks
//! written on it: a Thai vowel sign or a Devanagari matra has no script of its
//! own when alone), with the software
//! renderer, in both skin fonts at a small and a large size, and compares the
//! picture with the picture of a code point no font has (U+0378, unassigned):
//! the same picture, or no ink at all, is a missing glyph.
//!
//!   cargo test -p tenfoot-ui --test scripts
//!
//! `fallback_cost` (ignored) measures what the fallback setup costs: the time
//! it takes and the heap after drawing every script, written to a file:
//!
//!   cargo test -p tenfoot-ui --test scripts -- --ignored --nocapture
//!   TENFOOT_FONT_COST_RESULTS=<file>   (default: tenfoot-font-cost.txt in the temp folder)

mod common;

use slint::ComponentHandle;

slint::slint! {
    #[edition = "1.19"]
    export component Probe inherits Window {
        in property <string> glyph;
        in property <length> size: 48px;
        in property <string> family;
        width: 160px;
        height: 120px;
        background: #ffffff;
        Text {
            x: 16px;
            y: 8px;
            text: root.glyph;
            font-size: root.size;
            font-family: root.family;
            color: #000000;
        }
    }
}

/// (script, a name in it). Names as the family would type them; the Chinese
/// one is the worst-case data's (tests/random), whose simplified characters
/// drew as gaps.
const NAMES: [(&str, &str); 14] = [
    ("Chinese (simplified)", "爱奇艺国际版高清电视剧电影综艺动漫纪录片少儿频道全集合"),
    ("Chinese (traditional)", "愛奇藝國際版電視劇體育臺灣"),
    ("Japanese", "ネットフリックスドラマとアニメとバラエティ番組の全部"),
    ("Korean", "넷플릭스드라마와예능전체보기"),
    ("Thai", "ดูหนังออนไลน์ฟรีความคมชัดสูงทุกเรื่อง"),
    ("Arabic", "يوتيوبللتلفزيونقناةالجزيرة"),
    ("Hebrew", "סרטיםוסדרותלכלהמשפחה"),
    ("Devanagari", "हिन्दीफ़िल्मेंऔरधारावाहिक"),
    ("Bengali", "বাংলাসিনেমা"),
    ("Tamil", "தமிழ்திரைப்படங்கள்"),
    ("Cyrillic", "МузыкаФильмыЁлкаЇжак"),
    ("Greek", "ΤαινίεςκαιΣειρές"),
    ("Vietnamese", "Truyềnhìnhviệtnamđặcsắc"),
    ("Armenian", "Ֆիլմեր"),
];

/// The skin's two families (ui/tokens.slint: font-body, font-display).
const FAMILIES: [&str; 2] = ["Atkinson Hyperlegible Next", "Lexend"];
/// A small label and a large title (at 2x text).
const SIZES: [f32; 2] = [18.0, 64.0];
/// Unassigned: no font maps it, so it draws the missing glyph.
const NO_GLYPH: char = '\u{0378}';

/// Registers the skin's fonts as the app does (ui/app.slint imports them).
fn register_skin_fonts() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("ui/fonts");
    let mut collection = slint::fontique_012::shared_collection();
    for file in ["atkinson-450.ttf", "lexend-450.ttf"] {
        let bytes = std::fs::read(dir.join(file)).expect("a skin font");
        let fonts = collection.register_fonts(bytes.into(), None);
        assert!(!fonts.is_empty(), "{file} holds a font");
    }
}

fn picture(probe: &Probe, glyph: &str) -> Vec<u8> {
    probe.set_glyph(glyph.into());
    let shot = probe.window().take_snapshot().expect("a snapshot");
    shot.as_slice().iter().map(|p| p.r).collect()
}

/// Marks drawn on the letter before them, in the scripts of `NAMES`.
fn is_mark(c: char) -> bool {
    matches!(c as u32,
        0x0300..=0x036F | 0x0591..=0x05C7 | 0x064B..=0x065F | 0x0670
        | 0x0900..=0x0903 | 0x093A..=0x093C | 0x093E..=0x094F | 0x0951..=0x0957 | 0x0962..=0x0963
        | 0x0981..=0x0983 | 0x09BC | 0x09BE..=0x09CD | 0x09D7
        | 0x0B82 | 0x0BBE..=0x0BCD | 0x0BD7
        | 0x0E31 | 0x0E34..=0x0E3A | 0x0E47..=0x0E4E)
}

/// A name cut into letters, each with its marks.
fn letters(name: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for c in name.chars() {
        match out.last_mut() {
            Some(last) if is_mark(c) => last.push(c),
            _ => out.push(c.to_string()),
        }
    }
    out
}

fn has_ink(px: &[u8]) -> bool {
    px.iter().any(|v| *v < 128)
}

/// Every letter that draws as the missing glyph: "script, family, size: 'x' U+XXXX".
fn missing_letters(probe: &Probe) -> Vec<String> {
    let mut missing = Vec::new();
    for family in FAMILIES {
        probe.set_family(family.into());
        for size in SIZES {
            probe.set_size(size);
            let none = picture(probe, &NO_GLYPH.to_string());
            for (script, name) in NAMES {
                for letter in letters(name) {
                    let px = picture(probe, &letter);
                    if px == none || !has_ink(&px) {
                        let codes: Vec<String> = letter.chars().map(|c| format!("U+{:04X}", c as u32)).collect();
                        missing.push(format!("{script}, {family}, {size} px: {letter:?} {}", codes.join(" ")));
                    }
                }
            }
        }
    }
    missing
}

fn probe() -> Probe {
    common::init();
    let probe = Probe::new().expect("the probe window");
    register_skin_fonts();
    probe
}

#[test]
fn every_script_draws_real_letters() {
    let probe = probe();
    // As the app does when it starts (app.rs, main.rs).
    tenfoot_ui::fonts::prefer_monochrome_symbols();
    let missing = tenfoot_ui::fonts::add_script_fallbacks();
    // A font the system lacks is reported, not a failure of this check on
    // a system without it: the letters must still draw from another font.
    for m in &missing {
        println!("not on this system: {m}");
    }
    // A font the system lacks (Tiny10 may drop some) is named for the
    // MISSING: line and changes nothing else.
    let absent = [tenfoot_ui::platform::ScriptFonts {
        script: *b"Thai",
        name: "a test language",
        families: &["No Such Font Tenfoot"],
    }];
    assert_eq!(tenfoot_ui::fonts::add_fallbacks(&absent), vec!["a test language"]);
    let without = missing_letters(&probe);
    assert!(without.is_empty(), "{} letter(s) draw as the missing glyph:\n{}", without.len(), without.join("\n"));
}

/// "heap in use / working set / private" in MB.
fn memory() -> String {
    let mb = |b: usize| b as f64 / 1e6;
    let (used, _) = tenfoot_ui::platform::heap().unwrap_or((0, 0));
    let (set, private) = tenfoot_ui::platform::memory().unwrap_or((0, 0));
    format!("{:.1}/{:.1}/{:.1}", mb(used), mb(set), mb(private))
}

#[test]
#[ignore = "a measurement: run on its own, results to a file"]
fn fallback_cost() {
    use std::io::Write;
    let probe = probe();
    let path = std::env::var_os("TENFOOT_FONT_COST_RESULTS")
        .map_or_else(|| std::env::temp_dir().join("tenfoot-font-cost.txt"), std::path::PathBuf::from);
    let mut file = std::fs::OpenOptions::new().create(true).append(true).open(&path).expect("the results file");
    let mut line = |text: String| {
        println!("{text}");
        writeln!(file, "{text}").expect("the results file");
    };
    // TENFOOT_FONT_COST_BASELINE=1: without the script fallbacks (the cost before them).
    let baseline = std::env::var_os("TENFOOT_FONT_COST_BASELINE").is_some();
    let at_start = memory();
    let started = std::time::Instant::now();
    tenfoot_ui::fonts::prefer_monochrome_symbols();
    let missing = if baseline { Vec::new() } else { tenfoot_ui::fonts::add_script_fallbacks() };
    let setup = started.elapsed();
    let after_setup = memory();
    {
        use slint::fontique_012::fontique::{FallbackKey, Script};
        let mut collection = slint::fontique_012::shared_collection();
        for entry in tenfoot_ui::platform::script_fonts() {
            let key = FallbackKey::new(Script::from_bytes(entry.script), None);
            let ids: Vec<_> = collection.fallback_families(key).collect();
            let names: Vec<String> =
                ids.into_iter().filter_map(|id| collection.family_name(id).map(str::to_string)).collect();
            line(format!("  {}: {}", String::from_utf8_lossy(&entry.script), names.join(", ")));
        }
    }
    // Latin only (what most homes show): no fallback font is read.
    probe.set_family(FAMILIES[0].into());
    for c in "Stremio Netflix YouTube".chars() {
        picture(&probe, &c.to_string());
    }
    let after_latin = memory();
    let started = std::time::Instant::now();
    let without = missing_letters(&probe);
    let drawing = started.elapsed();
    let after_all = memory();
    line(format!(
        "{} {}  font setup {:.2} ms; memory MB (heap in use/working set/private): {at_start} at start, \
         {after_setup} after setup, {after_latin} after Latin text, {after_all} after every script \
         ({:.0} ms to draw {} letters x 4); missing fonts {missing:?}; letters without a glyph {}",
        chrono::Local::now().format("%Y-%m-%d %H:%M"),
        if baseline { "BEFORE (no script fallbacks)" } else { "AFTER (script fallbacks)" },
        setup.as_secs_f64() * 1000.0,
        drawing.as_secs_f64() * 1000.0,
        NAMES.iter().map(|(_, n)| letters(n).len()).sum::<usize>(),
        without.len(),
    ));
}
