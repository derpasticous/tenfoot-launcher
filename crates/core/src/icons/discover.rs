//! Finding a website's icons (plan §4.2): the page's `<link>` tags and the web
//! app manifest. Pure: the caller downloads, this module reads and ranks.

use scraper::{Html, Selector};
use serde_json::Value;
use url::Url;

use crate::apps::IconSource;

/// At most this many candidates of one kind are tried, so a page with a
/// hundred icon links cannot cause a hundred downloads.
pub const MAX_CANDIDATES: usize = 6;

/// One icon a page or manifest offers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Candidate {
    pub source: IconSource,
    pub url: Url,
    /// The longest declared side in pixels; `ANY_SIZE` for a scalable icon,
    /// 0 when the page did not say.
    pub size: u32,
    /// Declared square (or not declared at all).
    pub square: bool,
    /// The manifest marks it `maskable` (drawn to the edges, looks best on a tile).
    pub maskable: bool,
}

/// `sizes="any"`: an SVG or other scalable icon.
pub const ANY_SIZE: u32 = 4096;

/// What a page's `<head>` says about its icons.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PageLinks {
    pub manifest: Option<Url>,
    pub apple_touch: Vec<Candidate>,
    pub favicons: Vec<Candidate>,
    pub title: Option<String>,
}

/// The parts of a web app manifest the launcher uses. Every field may be missing.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ManifestInfo {
    pub name: Option<String>,
    pub short_name: Option<String>,
    pub theme_color: Option<String>,
    pub background_color: Option<String>,
    pub icons: Vec<Candidate>,
}

/// Reads the page's links. `page_url` is the address after redirects.
/// Without any declared `apple-touch-icon` or favicon, the usual
/// `/apple-touch-icon.png` and `/favicon.ico` are offered.
pub fn parse_page(html: &str, page_url: &Url) -> PageLinks {
    let doc = Html::parse_document(html);
    let selector = |s: &str| Selector::parse(s).expect("built-in selectors are valid");
    let base = doc
        .select(&selector("base[href]"))
        .next()
        .and_then(|b| b.value().attr("href"))
        .and_then(|href| page_url.join(href.trim()).ok())
        .unwrap_or_else(|| page_url.clone());
    let mut links = PageLinks {
        title: doc
            .select(&selector("title"))
            .next()
            .map(|t| t.text().collect::<String>().split_whitespace().collect::<Vec<_>>().join(" "))
            .filter(|t| !t.is_empty()),
        ..PageLinks::default()
    };
    for link in doc.select(&selector("link[rel][href]")) {
        let el = link.value();
        let Some(url) = el.attr("href").and_then(|h| web_url(&base, h)) else { continue };
        let rel = el.attr("rel").unwrap_or_default().to_ascii_lowercase();
        let rels: Vec<&str> = rel.split_ascii_whitespace().collect();
        let (size, square) = parse_sizes(el.attr("sizes"));
        let svg = el.attr("type").is_some_and(|t| t.eq_ignore_ascii_case("image/svg+xml")) || is_svg_path(&url);
        let size = if svg && size == 0 { ANY_SIZE } else { size };
        if rels.contains(&"manifest") {
            links.manifest.get_or_insert(url);
        } else if rels.iter().any(|r| r.starts_with("apple-touch-icon")) {
            // Apple's icons are 180 pixels unless the page says otherwise.
            let size = if size == 0 { 180 } else { size };
            links.apple_touch.push(Candidate { source: IconSource::AppleTouch, url, size, square, maskable: false });
        } else if rels.contains(&"icon") {
            links.favicons.push(Candidate { source: IconSource::Favicon, url, size, square, maskable: false });
        }
    }
    let at_root = |path: &str| page_url.join(path).ok();
    if links.apple_touch.is_empty()
        && let Some(url) = at_root("/apple-touch-icon.png")
    {
        links.apple_touch.push(Candidate {
            source: IconSource::AppleTouch,
            url,
            size: 180,
            square: true,
            maskable: false,
        });
    }
    if links.favicons.is_empty()
        && let Some(url) = at_root("/favicon.ico")
    {
        links.favicons.push(Candidate { source: IconSource::Favicon, url, size: 0, square: true, maskable: false });
    }
    rank(&mut links.apple_touch);
    rank(&mut links.favicons);
    links
}

/// Reads a web app manifest. Icons whose only purpose is `monochrome` are left
/// out (they are a single-colour silhouette, not the app's picture).
pub fn parse_manifest(text: &str, manifest_url: &Url) -> Result<ManifestInfo, String> {
    let value: Value = serde_json::from_str(text.trim_start_matches('\u{feff}'))
        .map_err(|e| format!("the web app manifest is not valid JSON ({e})"))?;
    let text_field =
        |key: &str| value.get(key).and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).map(String::from);
    let mut icons = Vec::new();
    for icon in value.get("icons").and_then(Value::as_array).into_iter().flatten() {
        let Some(url) = icon.get("src").and_then(Value::as_str).and_then(|s| web_url(manifest_url, s)) else {
            continue;
        };
        let purpose = icon.get("purpose").and_then(Value::as_str).unwrap_or("any").to_ascii_lowercase();
        let purposes: Vec<&str> = purpose.split_ascii_whitespace().collect();
        let maskable = purposes.contains(&"maskable");
        if !(maskable || purposes.contains(&"any") || purposes.is_empty()) {
            continue;
        }
        let (size, square) = parse_sizes(icon.get("sizes").and_then(Value::as_str));
        let svg = icon.get("type").and_then(Value::as_str).is_some_and(|t| t.eq_ignore_ascii_case("image/svg+xml"))
            || is_svg_path(&url);
        let size = if svg && size == 0 { ANY_SIZE } else { size };
        icons.push(Candidate { source: IconSource::Manifest, url, size, square, maskable });
    }
    rank(&mut icons);
    Ok(ManifestInfo {
        name: text_field("name"),
        short_name: text_field("short_name"),
        theme_color: text_field("theme_color"),
        background_color: text_field("background_color"),
        icons,
    })
}

/// Best first: square before not square, larger before smaller, `maskable`
/// before `any` at the same size. Keeps at most `MAX_CANDIDATES`, no repeats.
pub fn rank(candidates: &mut Vec<Candidate>) {
    candidates.sort_by_key(|c| (std::cmp::Reverse(c.square), std::cmp::Reverse(c.size), std::cmp::Reverse(c.maskable)));
    let mut seen = std::collections::HashSet::new();
    candidates.retain(|c| seen.insert(c.url.clone()));
    candidates.truncate(MAX_CANDIDATES);
}

/// `"16x16 192x192"` -> (192, true); `"any"` -> (ANY_SIZE, true); missing -> (0, true).
pub fn parse_sizes(sizes: Option<&str>) -> (u32, bool) {
    let Some(sizes) = sizes else { return (0, true) };
    let mut best: Option<(u32, bool)> = None;
    for token in sizes.split_ascii_whitespace() {
        let token = token.to_ascii_lowercase();
        let entry = if token == "any" {
            Some((ANY_SIZE, true))
        } else {
            token.split_once('x').and_then(|(w, h)| {
                let (w, h) = (w.parse::<u32>().ok()?, h.parse::<u32>().ok()?);
                Some((w.max(h).min(ANY_SIZE), w == h))
            })
        };
        if let Some(e) = entry
            && best.is_none_or(|b| (e.1, e.0) > (b.1, b.0))
        {
            best = Some(e);
        }
    }
    best.unwrap_or((0, true))
}

/// Resolves `href` against `base`; only http and https addresses count.
pub fn web_url(base: &Url, href: &str) -> Option<Url> {
    let url = base.join(href.trim()).ok()?;
    matches!(url.scheme(), "http" | "https").then_some(url)
}

fn is_svg_path(url: &Url) -> bool {
    url.path().to_ascii_lowercase().ends_with(".svg")
}

/// The addresses to try for `url`, https first: an `http://` address is tried
/// as `https://` before the plain one.
pub fn https_first(url: &Url) -> Vec<Url> {
    if url.scheme() == "http" {
        let mut secure = url.clone();
        if secure.set_scheme("https").is_ok() {
            return vec![secure, url.clone()];
        }
    }
    vec![url.clone()]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page() -> Url {
        Url::parse("https://tv.example.org/watch/home").unwrap()
    }

    const PAGE: &str = r#"<!doctype html><html><head>
        <title>  Example
            TV </title>
        <link rel="stylesheet" href="/s.css">
        <link rel="manifest" href="/app.webmanifest">
        <link rel="manifest" href="/second.webmanifest">
        <link rel="icon" href="/favicon-16.png" sizes="16x16" type="image/png">
        <link rel="shortcut icon" href="favicon.ico">
        <link rel="icon" href="/logo.svg" type="image/svg+xml">
        <link rel="icon" href="/wide.png" sizes="300x100">
        <link rel="apple-touch-icon" href="/touch-120.png" sizes="120x120">
        <link rel="apple-touch-icon-precomposed" href="https://cdn.example.org/touch.png">
        <link rel="icon" href="javascript:alert(1)">
        <link rel="icon" href="data:image/png;base64,AAAA">
        </head><body></body></html>"#;

    #[test]
    fn reads_page_links() {
        let links = parse_page(PAGE, &page());
        assert_eq!(links.title.as_deref(), Some("Example TV"));
        assert_eq!(links.manifest.unwrap().as_str(), "https://tv.example.org/app.webmanifest");
        let touch: Vec<_> = links.apple_touch.iter().map(|c| (c.url.as_str(), c.size)).collect();
        assert_eq!(touch, [("https://cdn.example.org/touch.png", 180), ("https://tv.example.org/touch-120.png", 120)]);
        let fav: Vec<_> = links.favicons.iter().map(|c| c.url.as_str()).collect();
        assert_eq!(
            fav,
            [
                "https://tv.example.org/logo.svg",
                "https://tv.example.org/favicon-16.png",
                "https://tv.example.org/watch/favicon.ico",
                "https://tv.example.org/wide.png",
            ],
            "scalable first, unknown size after known, not-square last; script and data links dropped"
        );
    }

    #[test]
    fn base_href_and_defaults() {
        let html =
            r#"<html><head><base href="https://static.example.org/a/"><link rel=icon href="i.png"></head></html>"#;
        let links = parse_page(html, &page());
        assert_eq!(links.favicons[0].url.as_str(), "https://static.example.org/a/i.png");
        assert_eq!(links.apple_touch[0].url.as_str(), "https://tv.example.org/apple-touch-icon.png");

        let bare = parse_page("<p>no head at all", &page());
        assert_eq!(bare.manifest, None);
        assert_eq!(bare.favicons[0].url.as_str(), "https://tv.example.org/favicon.ico");
        assert_eq!(bare.title, None);
    }

    const MANIFEST: &str = r##"{
        "name": "Example TV", "short_name": "Example", "theme_color": "#112233",
        "icons": [
            {"src": "icons/192.png", "sizes": "192x192", "type": "image/png"},
            {"src": "icons/512.png", "sizes": "512x512", "type": "image/png", "purpose": "any"},
            {"src": "icons/512-mask.png", "sizes": "512x512", "purpose": "maskable"},
            {"src": "icons/mono.png", "sizes": "1024x1024", "purpose": "monochrome"},
            {"src": "icons/banner.png", "sizes": "1024x500"},
            {"src": "icons/logo.svg", "type": "image/svg+xml", "purpose": "any maskable"},
            {"sizes": "64x64"},
            {"src": "ftp://x/y.png"}
        ]}"##;

    #[test]
    fn manifest_prefers_largest_square_then_maskable() {
        let base = Url::parse("https://tv.example.org/app/manifest.json").unwrap();
        let info = parse_manifest(MANIFEST, &base).unwrap();
        assert_eq!(info.name.as_deref(), Some("Example TV"));
        assert_eq!(info.short_name.as_deref(), Some("Example"));
        assert_eq!(info.theme_color.as_deref(), Some("#112233"));
        let order: Vec<_> = info.icons.iter().map(|c| c.url.path().rsplit('/').next().unwrap().to_owned()).collect();
        assert_eq!(order, ["logo.svg", "512-mask.png", "512.png", "192.png", "banner.png"]);
        assert!(info.icons.iter().all(|c| c.source == IconSource::Manifest));
    }

    #[test]
    fn manifest_tolerates_missing_and_broken_fields() {
        let base = Url::parse("https://x.example/m.json").unwrap();
        let info = parse_manifest("\u{feff}{\"icons\": \"nope\"}", &base).unwrap();
        assert!(info.icons.is_empty() && info.name.is_none());
        assert!(parse_manifest("<html>", &base).is_err());
    }

    #[test]
    fn sizes() {
        assert_eq!(parse_sizes(None), (0, true));
        assert_eq!(parse_sizes(Some("16x16 32X32")), (32, true));
        assert_eq!(parse_sizes(Some("any")), (ANY_SIZE, true));
        assert_eq!(parse_sizes(Some("1024x500 48x48")), (48, true), "a square size beats a larger banner");
        assert_eq!(parse_sizes(Some("300x100")), (300, false));
        assert_eq!(parse_sizes(Some("big")), (0, true));
        assert_eq!(parse_sizes(Some("99999999x99999999")), (ANY_SIZE, true));
    }

    #[test]
    fn https_is_tried_first() {
        let plain = Url::parse("http://a.example/i.png").unwrap();
        let tries: Vec<_> = https_first(&plain).iter().map(Url::to_string).collect();
        assert_eq!(tries, ["https://a.example/i.png", "http://a.example/i.png"]);
        let secure = Url::parse("https://a.example/i.png").unwrap();
        assert_eq!(https_first(&secure).len(), 1);
    }

    #[test]
    fn candidate_count_is_capped() {
        let mut html = String::from("<head>");
        for i in 0..50 {
            html.push_str(&format!(r#"<link rel="icon" href="/i{i}.png" sizes="{i}x{i}">"#));
        }
        let links = parse_page(&html, &page());
        assert_eq!(links.favicons.len(), MAX_CANDIDATES);
        assert_eq!(links.favicons[0].size, 49);
    }
}
