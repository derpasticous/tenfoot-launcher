//! Release notes in plain words ("What's new" in Settings, Updates; owner,
//! 11 December 2026). Two sources: `CHANGELOG.md` at the repository root,
//! built into the UI for the installed version, and the `notes` of a signed
//! update manifest for the version on offer. Both are cut down here to short
//! plain lines: no Markdown marks, no links, nothing that needs a mouse.

/// At most this many lines are shown for one version.
pub const MAX_LINES: usize = 12;
/// A line longer than this is cut at a word, with "…".
pub const MAX_LINE_CHARS: usize = 220;
/// The most of a manifest's `notes` that is kept (the rest is dropped).
pub const MAX_NOTES_CHARS: usize = 4_000;

/// The body of one version's section in a changelog: the lines under
/// `## 0.1.4` (also `## [0.1.4]` or `## 0.1.4 (9 December 2026)`) up to the
/// next `## ` heading. `version` "Unreleased" finds `## Unreleased`. None
/// when the changelog has no such section or it is empty.
pub fn section<'a>(changelog: &'a str, version: &str) -> Option<&'a str> {
    let mut start = None;
    let mut offset = 0;
    for line in changelog.split_inclusive('\n') {
        let here = offset;
        offset += line.len();
        let Some(heading) = line.trim_end().strip_prefix("## ") else { continue };
        if let Some(start) = start {
            let body = changelog[start..here].trim();
            return (!body.is_empty()).then_some(body);
        }
        if heading_version(heading).eq_ignore_ascii_case(version) {
            start = Some(offset);
        }
    }
    let body = changelog[start?..].trim();
    (!body.is_empty()).then_some(body)
}

/// "0.1.4" from "[0.1.4] (9 December 2026)" or "0.1.4 - 9 December".
fn heading_version(heading: &str) -> &str {
    let first = heading.split_whitespace().next().unwrap_or("");
    first.trim_start_matches('[').trim_end_matches(']')
}

/// Markdown (or plain text) as short plain lines: bullets, heading marks,
/// emphasis, code marks and link targets go; empty lines go; at most
/// [`MAX_LINES`] lines of at most [`MAX_LINE_CHARS`] characters.
pub fn plain_lines(text: &str) -> Vec<String> {
    // One item per bullet, heading or paragraph; an indented line without a
    // bullet carries on the item before it.
    let mut items: Vec<String> = Vec::new();
    let mut open = false;
    for raw in text.lines() {
        let mut line = raw.trim();
        if line.is_empty() {
            open = false;
            continue;
        }
        let heading = line.starts_with('#');
        line = line.trim_start_matches('#').trim_start();
        let mut bullet = false;
        for mark in ["- ", "* ", "+ "] {
            if line == mark.trim_end() {
                line = "";
                bullet = true;
                break;
            }
            if let Some(rest) = line.strip_prefix(mark) {
                line = rest.trim_start();
                bullet = true;
                break;
            }
        }
        let carries_on = open && !heading && !bullet && raw.starts_with(char::is_whitespace);
        match items.last_mut() {
            Some(last) if carries_on => {
                last.push(' ');
                last.push_str(line);
            }
            _ => items.push(line.to_string()),
        }
        open = !heading;
    }
    items.iter().map(|item| cut(&unmark(item), MAX_LINE_CHARS)).filter(|l| !l.is_empty()).take(MAX_LINES).collect()
}

/// Removes `**`, `__`, backticks and turns `[text](url)` into `text`.
fn unmark(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut rest = line;
    while let Some(open) = rest.find('[') {
        let after = &rest[open + 1..];
        let link =
            after.find("](").and_then(|close| after[close + 2..].find(')').map(|end| (close, close + 2 + end + 1)));
        match link {
            Some((close, end)) => {
                out.push_str(&rest[..open]);
                out.push_str(&after[..close]);
                rest = &after[end..];
            }
            None => {
                out.push_str(&rest[..=open]);
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out.replace("**", "").replace("__", "").replace('`', "").split_whitespace().collect::<Vec<_>>().join(" ")
}

/// At most `max` characters, cut at a space with "…" when it was longer.
fn cut(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_string();
    }
    let head: String = text.chars().take(max.saturating_sub(1)).collect();
    let head = match head.rfind(' ') {
        Some(space) if space > max / 2 => &head[..space],
        _ => head.as_str(),
    };
    format!("{}…", head.trim_end())
}

/// A manifest's `notes`, kept short and plain (one line per change, `\n`
/// between them); None when nothing is left.
pub fn manifest_notes(notes: &str) -> Option<String> {
    let lines = plain_lines(&notes.chars().take(MAX_NOTES_CHARS).collect::<String>());
    (!lines.is_empty()).then(|| lines.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOG: &str = "# Changelog\n\nIntro.\n\n## Unreleased\n\n- Go to the desktop.\n\n## 0.1.4 (9 December 2026)\n\n- A town fetches the forecast at once.\n- **Search** says why.\n\n## [0.1.3]\n\n- Alt+Tab is left alone.\n";

    #[test]
    fn a_versions_section_is_found() {
        assert_eq!(section(LOG, "0.1.4"), Some("- A town fetches the forecast at once.\n- **Search** says why."));
        assert_eq!(section(LOG, "0.1.3"), Some("- Alt+Tab is left alone."));
        assert_eq!(section(LOG, "Unreleased"), Some("- Go to the desktop."));
        assert_eq!(section(LOG, "unreleased"), Some("- Go to the desktop."));
    }

    #[test]
    fn a_missing_or_empty_version_is_none() {
        assert_eq!(section(LOG, "0.1.9"), None);
        assert_eq!(section(LOG, "0.1"), None);
        assert_eq!(section("## 0.2.0\n\n## 0.1.0\n- x", "0.2.0"), None);
        assert_eq!(section("", "0.1.4"), None);
    }

    #[test]
    fn markdown_becomes_plain_lines() {
        let lines = plain_lines(
            "### New\n\n- **Bold** and `code`\n* See [the guide](https://example.org/x) now\n+ __under__\nplain [not a link\n",
        );
        assert_eq!(lines, vec!["New", "Bold and code", "See the guide now", "under", "plain [not a link"]);
        let wrapped = plain_lines("- The first test release: the home screen,\n  apps and websites.\n- Next.");
        assert_eq!(wrapped, vec!["The first test release: the home screen, apps and websites.", "Next."]);
    }

    #[test]
    fn long_notes_are_cut_short() {
        let many: String = (0..30).map(|i| format!("- change {i}\n")).collect();
        assert_eq!(plain_lines(&many).len(), MAX_LINES);
        let long = "word ".repeat(100);
        let line = &plain_lines(&long)[0];
        assert!(line.chars().count() <= MAX_LINE_CHARS && line.ends_with('…'), "{line}");
        assert_eq!(manifest_notes("  \n- \n"), None);
        assert_eq!(manifest_notes("- One\n- Two").as_deref(), Some("One\nTwo"));
    }

    #[test]
    fn the_shipped_changelog_has_every_release() {
        let log = include_str!("../../../CHANGELOG.md");
        for v in ["0.1.0", "0.1.1", "0.1.2", "0.1.3", "0.1.4"] {
            assert!(section(log, v).is_some(), "CHANGELOG.md has no section for {v}");
        }
        assert!(!plain_lines(section(log, "0.1.4").unwrap()).is_empty());
    }
}
