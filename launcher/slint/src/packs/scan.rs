//! What a shell pack may contain, checked before anything is compiled
//! (spike 0.14). A pack is markup: no code runs, but Slint markup can still
//! reach files (imports, pictures, fonts) and could take input or the focus
//! from the core. These rules close that off; the self-check (check.rs)
//! then tests the pack running.
//!
//! - files: at most `MAX_FILES`, sizes capped, no links, only .slint,
//!   pictures, pack.json and text files;
//! - imports: only "@tenfoot" or a .slint file inside the pack (no `..`, no
//!   absolute path, no std-widgets, no font files: packs use the bundled fonts);
//! - pictures: `@image-url` only with a path inside the pack;
//! - no element that takes keys, clicks, the wheel or runs on a timer
//!   (FocusScope, TouchArea, Flickable, TextInput, Timer, PopupWindow ...);
//! - no `accessible-id` or accessible actions (only the core's Focusable
//!   makes an item focusable, with its ring);
//! - no writes to the core's globals (Tokens, HomeData, ShellApi);
//! - `animate` only x, y, opacity and scale; no endless animations.
//!
//! The scanner works on the text with comments and string contents blanked
//! out, so a word inside a comment or a label never counts.

use std::path::{Path, PathBuf};

pub const MAX_FILES: usize = 64;
const MAX_SLINT_BYTES: u64 = 256 * 1024;
const MAX_PICTURE_BYTES: u64 = 8 * 1024 * 1024;
const MAX_TOTAL_BYTES: u64 = 32 * 1024 * 1024;
const MAX_DEPTH: usize = 4;

const PICTURES: &[&str] = &["png", "jpg", "jpeg", "svg"];
const TEXT: &[&str] = &["json", "md", "txt"];

/// Elements a pack may not use: each would take input, the focus or time
/// from the core, or open a window of its own.
pub const DENIED: &[&str] = &[
    "FocusScope",
    "TouchArea",
    "Flickable",
    "ScrollView",
    "ListView",
    "TextInput",
    "TextEdit",
    "LineEdit",
    "Timer",
    "PopupWindow",
    "Window",
    "Dialog",
    "ContextMenuArea",
    "ContextMenu",
    "MenuBar",
    "SwipeGestureHandler",
    "ScaleRotateGestureHandler",
    "DragArea",
    "DropArea",
    "SystemTrayIcon",
    "ComponentContainer",
    "animation-tick",
    "iteration-count",
    "accessible-id",
    "accessible-action-default",
    "accessible-action-increment",
    "accessible-action-decrement",
    "accessible-action-set-value",
    "accessible-action-expand",
    "accessible-delegate-focus",
    "forward-focus",
];

/// The core's globals a pack reads but must never write.
const CORE_GLOBALS: &[&str] = &["Tokens", "HomeData", "ShellApi"];
/// What `animate` may move (plan §6.4 rule 1; the contract test's list).
pub const MAY_ANIMATE: &[&str] = &["x", "y", "opacity", "transform-scale-x", "transform-scale-y"];

/// The files of a pack, sorted, after the size and kind limits.
pub struct Files {
    pub slint: Vec<PathBuf>,
    pub pictures: Vec<PathBuf>,
}

pub fn list_files(folder: &Path) -> Result<Files, Vec<String>> {
    let mut files = Files { slint: Vec::new(), pictures: Vec::new() };
    let mut problems = Vec::new();
    let mut total = 0u64;
    let mut count = 0usize;
    walk(folder, folder, 0, &mut files, &mut problems, &mut total, &mut count);
    if count > MAX_FILES {
        problems.push(format!("the pack has {count} files (at most {MAX_FILES})"));
    }
    if total > MAX_TOTAL_BYTES {
        problems.push(format!("the pack is {} MB (at most {} MB)", total / 1_000_000, MAX_TOTAL_BYTES / 1_000_000));
    }
    files.slint.sort();
    files.pictures.sort();
    if problems.is_empty() { Ok(files) } else { Err(problems) }
}

fn walk(
    root: &Path,
    dir: &Path,
    depth: usize,
    files: &mut Files,
    problems: &mut Vec<String>,
    total: &mut u64,
    count: &mut usize,
) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        problems.push(format!("{} cannot be read", shown(root, dir)));
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = shown(root, &path);
        let Ok(meta) = std::fs::symlink_metadata(&path) else { continue };
        if meta.file_type().is_symlink() {
            problems.push(format!("{name} is a link (packs may not point outside their folder)"));
            continue;
        }
        if meta.is_dir() {
            if depth >= MAX_DEPTH {
                problems.push(format!("{name} is nested too deep"));
            } else {
                walk(root, &path, depth + 1, files, problems, total, count);
            }
            continue;
        }
        *count += 1;
        *total += meta.len();
        let ext = path.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase).unwrap_or_default();
        if ext == "slint" {
            if meta.len() > MAX_SLINT_BYTES {
                problems.push(format!("{name} is larger than {} KB", MAX_SLINT_BYTES / 1024));
            }
            files.slint.push(path);
        } else if PICTURES.contains(&ext.as_str()) {
            if meta.len() > MAX_PICTURE_BYTES {
                problems.push(format!("{name} is larger than {} MB", MAX_PICTURE_BYTES / 1_000_000));
            }
            files.pictures.push(path);
        } else if !TEXT.contains(&ext.as_str()) {
            problems.push(format!("{name}: packs hold only .slint files, pictures (png, jpg, svg) and text"));
        }
    }
}

fn shown(root: &Path, path: &Path) -> String {
    path.strip_prefix(root).unwrap_or(path).to_string_lossy().replace('\\', "/")
}

/// The text with comments and string contents replaced by spaces (same
/// length, so positions match), and the strings found, with their offsets.
struct Cleaned {
    text: Vec<u8>,
    strings: Vec<(usize, String)>,
}

fn clean(source: &str) -> Cleaned {
    let b = source.as_bytes();
    let mut text = b.to_vec();
    let mut strings = Vec::new();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'/' && b.get(i + 1) == Some(&b'/') {
            while i < b.len() && b[i] != b'\n' {
                text[i] = b' ';
                i += 1;
            }
        } else if b[i] == b'/' && b.get(i + 1) == Some(&b'*') {
            while i < b.len() && !(b[i] == b'*' && b.get(i + 1) == Some(&b'/')) {
                if b[i] != b'\n' {
                    text[i] = b' ';
                }
                i += 1;
            }
            for _ in 0..2 {
                if i < b.len() {
                    text[i] = b' ';
                    i += 1;
                }
            }
        } else if b[i] == b'"' {
            let start = i;
            let mut s = Vec::new();
            i += 1;
            while i < b.len() && b[i] != b'"' {
                if b[i] == b'\\' && i + 1 < b.len() {
                    s.push(b[i]);
                    text[i] = b' ';
                    i += 1;
                }
                s.push(b[i]);
                if b[i] != b'\n' {
                    text[i] = b' ';
                }
                i += 1;
            }
            i += 1;
            strings.push((start, String::from_utf8_lossy(&s).into_owned()));
        } else {
            i += 1;
        }
    }
    Cleaned { text, strings }
}

fn ident_byte(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c == b'_' || c == b'-'
}

/// Every identifier (Slint allows `-` inside them) with its offset.
fn identifiers(text: &[u8]) -> Vec<(usize, &str)> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < text.len() {
        if text[i].is_ascii_alphabetic() || text[i] == b'_' {
            let start = i;
            while i < text.len() && ident_byte(text[i]) {
                i += 1;
            }
            // A trailing '-' belongs to `-=` or a subtraction, not the name.
            let mut end = i;
            while end > start + 1 && text[end - 1] == b'-' {
                end -= 1;
            }
            let preceded_by_at = start > 0 && text[start - 1] == b'@';
            if !preceded_by_at && let Ok(s) = std::str::from_utf8(&text[start..end]) {
                out.push((start, s));
            }
        } else {
            i += 1;
        }
    }
    out
}

fn line_of(source: &str, offset: usize) -> usize {
    source[..offset.min(source.len())].bytes().filter(|&c| c == b'\n').count() + 1
}

fn next_string(c: &Cleaned, after: usize) -> Option<&(usize, String)> {
    c.strings.iter().find(|(at, _)| *at >= after)
}

/// A path inside the pack: relative, `/` only, no `..`, no drive or scheme.
fn inside_path(p: &str) -> bool {
    !p.is_empty()
        && !p.starts_with('/')
        && !p.contains('\\')
        && !p.contains(':')
        && !p.contains('%')
        && p.split('/').all(|seg| !seg.is_empty() && seg != ".." && seg != ".")
}

/// The rules over one .slint file of the pack. `folder` is the pack's root.
pub fn check_source(folder: &Path, file: &Path, source: &str) -> Vec<String> {
    let name = shown(folder, file);
    let here = file.parent().unwrap_or(folder);
    let c = clean(source);
    let text = &c.text;
    let mut problems = Vec::new();
    let mut say = |offset: usize, what: String| problems.push(format!("{name}:{}: {what}", line_of(source, offset)));

    let ids = identifiers(text);
    for (n, (at, id)) in ids.iter().enumerate() {
        match *id {
            "import" => {
                // `import "x";` loads a file (a font); `import { .. } from "x";` a .slint file.
                let rest = std::str::from_utf8(&text[at + 6..]).unwrap_or("").trim_start();
                let Some((_, target)) = next_string(&c, *at) else { continue };
                if rest.starts_with('"') {
                    say(*at, format!("imports the file {target:?}: packs use the fonts Tenfoot bundles"));
                } else if target == "@tenfoot" {
                } else if target.starts_with('@') {
                    say(*at, format!("imports {target:?}: packs may import only \"@tenfoot\" and their own files"));
                } else if target == "std-widgets.slint" {
                    say(*at, "imports std-widgets.slint: its widgets take keys from the core".into());
                } else if !inside_path(target) || !target.ends_with(".slint") {
                    say(*at, format!("imports {target:?}: only .slint files inside the pack"));
                } else if !here.join(target).is_file() {
                    say(*at, format!("imports {target:?}, which is not in the pack"));
                }
            }
            "animate" => {
                let end = text[*at..].iter().position(|&b| b == b'{').map_or(text.len(), |p| at + p);
                let targets = std::str::from_utf8(&text[at + 7..end]).unwrap_or("");
                for t in targets.split(',').map(str::trim).filter(|t| !t.is_empty()) {
                    if !MAY_ANIMATE.contains(&t) {
                        say(*at, format!("animates {t}: only x, y, opacity and scale may move (plan §6.4)"));
                    }
                }
            }
            g if CORE_GLOBALS.contains(&g) => {
                if let Some(problem) = writes_global(text, &ids, n) {
                    say(*at, problem);
                }
            }
            d if DENIED.contains(&d) => {
                say(*at, format!("uses {d}: the core owns keys, clicks, the focus and time"));
            }
            "font-family" | "default-font-family" => {
                // A family written out must be one Tenfoot bundles (a system
                // font would differ between devices, and might copy a brand).
                let mut i = at + id.len();
                while text.get(i).is_some_and(|b| b.is_ascii_whitespace() || *b == b':') {
                    i += 1;
                }
                if let Some((s, family)) = next_string(&c, *at)
                    && *s == i
                    && !crate::skin::FONTS.iter().any(|f| f.eq_ignore_ascii_case(family))
                {
                    say(*at, format!("uses the font {family:?}: packs use {}", crate::skin::FONTS.join(" or ")));
                }
            }
            _ => {}
        }
    }
    let mut from = 0;
    while let Some(p) = find(text, b"@image-url", from) {
        from = p + 1;
        match next_string(&c, p) {
            Some((_, target)) if inside_path(target) => {
                let ext = Path::new(target).extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
                if !PICTURES.contains(&ext.as_str()) {
                    say(p, format!("@image-url({target:?}): only png, jpg and svg pictures"));
                } else if !here.join(target).is_file() {
                    say(p, format!("@image-url({target:?}): the picture is not in the pack"));
                }
            }
            Some((_, target)) => say(p, format!("@image-url({target:?}): pictures must be inside the pack")),
            None => say(p, "@image-url without a path".into()),
        }
    }
    let mut from = 0;
    while let Some(p) = find(text, b"<=>", from) {
        from = p + 3;
        let line_start = text[..p].iter().rposition(|&b| b == b'\n').map_or(0, |i| i + 1);
        let line_end = text[p..].iter().position(|&b| b == b'\n').map_or(text.len(), |i| p + i);
        let line = String::from_utf8_lossy(&text[line_start..line_end]);
        if CORE_GLOBALS.iter().any(|g| line.contains(&format!("{g}."))) {
            say(p, "binds both ways to a core global (packs only read them)".into());
        }
    }
    problems
}

fn find(hay: &[u8], needle: &[u8], from: usize) -> Option<usize> {
    hay.get(from..)?.windows(needle.len()).position(|w| w == needle).map(|p| p + from)
}

/// `Tokens.x = ..`, `Tokens.x += ..` (and -=, *=, /=): a write to a core global.
fn writes_global(text: &[u8], ids: &[(usize, &str)], n: usize) -> Option<String> {
    let (at, global) = ids[n];
    let mut i = at + global.len();
    while text.get(i).is_some_and(u8::is_ascii_whitespace) {
        i += 1;
    }
    if text.get(i) != Some(&b'.') {
        return None;
    }
    let &(prop_at, prop) = ids.get(n + 1)?;
    let mut j = prop_at + prop.len();
    while text.get(j).is_some_and(u8::is_ascii_whitespace) {
        j += 1;
    }
    let rest = &text[j.min(text.len())..];
    let assigns = match rest {
        [b'=', b'=' | b'>', ..] => false,
        [b'=', ..] => true,
        [b'+' | b'-' | b'*' | b'/', b'=', ..] => true,
        _ => false,
    };
    assigns.then(|| format!("writes {global}.{prop}: packs only read the core's values"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn problems(source: &str) -> Vec<String> {
        let dir = std::env::temp_dir();
        check_source(&dir, &dir.join("shell.slint"), source)
    }

    #[test]
    fn the_api_import_and_reading_core_values_pass() {
        let ok = r#"import { Tokens, ShellApi } from "@tenfoot";
            // A TouchArea in a comment does not count, nor "Timer" in a label.
            export component Home { Text { text: "Timer"; color: Tokens.color-text; }
                property <bool> a: Tokens.lite == true; animate x, opacity { duration: 1ms; } }"#;
        assert_eq!(problems(ok), Vec::<String>::new());
    }

    #[test]
    fn imports_outside_the_pack_are_refused() {
        for bad in [
            r#"import { X } from "../other/x.slint";"#,
            r#"import { X } from "C:/Windows/x.slint";"#,
            r#"import { X } from "/etc/x.slint";"#,
            r#"import { Button } from "std-widgets.slint";"#,
            r#"import { Focus } from "@tenfoot-core";"#,
            r#"import "C:/Windows/Fonts/arial.ttf";"#,
        ] {
            assert!(!problems(bad).is_empty(), "{bad} passed");
        }
    }

    #[test]
    fn pictures_outside_the_pack_are_refused() {
        for bad in [
            r#"Image { source: @image-url("../secret.png"); }"#,
            r#"Image { source: @image-url("C:/Users/x.png"); }"#,
            r#"Image { source: @image-url("https://example.com/x.png"); }"#,
            r#"Image { source: @image-url("a\\..\\..\\x.png"); }"#,
        ] {
            assert!(!problems(bad).is_empty(), "{bad} passed");
        }
    }

    #[test]
    fn input_elements_timers_and_accessible_ids_are_refused() {
        for bad in [
            "TouchArea { }",
            "FocusScope { }",
            "Timer { interval: 1s; }",
            "Rectangle { accessible-id: \"tile-0-0\"; }",
            "Rectangle { width: animation-tick() / 1ms * 1px; }",
        ] {
            assert!(!problems(bad).is_empty(), "{bad} passed");
        }
    }

    #[test]
    fn writes_to_core_globals_are_refused() {
        for bad in [
            "init => { Tokens.color-focus = transparent; }",
            "init => { Tokens.rem += 1px; }",
            "init => { ShellApi.focused-row = 2; }",
            "property <color> c <=> Tokens.color-focus;",
        ] {
            assert!(!problems(bad).is_empty(), "{bad} passed");
        }
    }

    #[test]
    fn only_bundled_font_families_may_be_named() {
        assert!(problems(r#"Text { font-family: "Lexend"; }"#).is_empty());
        assert!(problems("Text { font-family: Tokens.font-body; }").is_empty());
        assert!(!problems(r#"Text { font-family: "Comic Sans MS"; }"#).is_empty());
    }

    #[test]
    fn animating_layout_or_colour_is_refused() {
        assert!(!problems("animate width { duration: 1ms; }").is_empty());
        assert!(!problems("animate background, x { duration: 1ms; }").is_empty());
    }
}
