//! The starter apps offered in step 5 (launcher/ui/src/setup/starters.ts).
//! Saved with the existing `saveApp` message; the daemon fetches each icon
//! itself, so no icon is set here. Browser, window mode and the YouTube
//! H.264 method are left to the defaults (docs/contracts.md §5).

use launcher_core::apps::AppEntry;
use launcher_core::protocol::{ComponentId, InstallChoice, JellyfinServer};
use serde_json::json;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Website(&'static str),
    /// An installed program; `fallback` is the website to use without it.
    Program {
        program: ComponentId,
        args: &'static [&'static str],
        fallback: Option<&'static str>,
    },
    /// The server is picked in step 6.
    Jellyfin,
}

#[derive(Clone, Copy, Debug)]
pub struct Starter {
    pub id: &'static str,
    pub name: &'static str,
    /// One short line under the app's name.
    pub about: &'static str,
    /// Needs a sign-in to be useful (step 6).
    pub sign_in: bool,
    pub kind: Kind,
    /// A component the website needs to be useful (a warning, not a block).
    pub helper: Option<ComponentId>,
    /// Only one of a group can be chosen (the two YouTube options).
    pub group: Option<&'static str>,
    /// Not known to work with the remote yet: listed last, "May need a mouse".
    pub trial: bool,
}

impl Starter {
    pub fn program(&self) -> Option<ComponentId> {
        match self.kind {
            Kind::Program { program, .. } => Some(program),
            _ => None,
        }
    }

    pub fn fallback(&self) -> Option<&'static str> {
        match self.kind {
            Kind::Program { fallback, .. } => fallback,
            _ => None,
        }
    }
}

pub const STARTERS: [Starter; 7] = [
    Starter {
        id: "stremio",
        name: "Stremio",
        about: "Films and series. Needs Stremio Service.",
        sign_in: true,
        kind: Kind::Website("https://web.stremio.com"),
        helper: Some(ComponentId::StremioService),
        group: None,
        trial: false,
    },
    Starter {
        id: "roku-channel",
        name: "The Roku Channel",
        about: "Free films and live channels.",
        sign_in: true,
        kind: Kind::Website("https://therokuchannel.roku.com"),
        helper: None,
        group: None,
        trial: false,
    },
    // VacuumTube (github.com/shy1132/VacuumTube): YouTube's TV interface as a
    // program, with its own --fullscreen.
    Starter {
        id: "youtube-tv-app",
        name: "YouTube for TV",
        about: "YouTube made for the remote, without ads.",
        sign_in: true,
        kind: Kind::Program { program: ComponentId::VacuumTube, args: &["--fullscreen"], fallback: None },
        helper: None,
        group: Some("youtube"),
        trial: false,
    },
    Starter {
        id: "youtube",
        name: "YouTube in the browser",
        about: "The YouTube website. Use this if YouTube for TV does not work.",
        sign_in: true,
        kind: Kind::Website("https://www.youtube.com"),
        helper: None,
        group: Some("youtube"),
        trial: false,
    },
    // BackWhenTV (github.com/michaelrobgrove/backwhentv): starts fullscreen by
    // itself; its web player also works with the remote.
    Starter {
        id: "backwhen-tv",
        name: "BackWhenTV",
        about: "Free classic TV channels, like cable in the nineties.",
        sign_in: false,
        kind: Kind::Program {
            program: ComponentId::BackWhenTv,
            args: &[],
            fallback: Some("https://www.backwhentv.com/tv/"),
        },
        helper: None,
        group: None,
        trial: false,
    },
    Starter {
        id: "jellyfin",
        name: "Jellyfin",
        about: "Your own films and series, from a Jellyfin server at home.",
        sign_in: true,
        kind: Kind::Jellyfin,
        helper: None,
        group: None,
        trial: false,
    },
    Starter {
        id: "local-now",
        name: "Local Now",
        about: "Free news, weather and classic TV channels (US only).",
        sign_in: false,
        kind: Kind::Website("https://localnow.com"),
        helper: None,
        group: None,
        trial: true,
    },
];

pub fn find(id: &str) -> Option<&'static Starter> {
    STARTERS.iter().find(|s| s.id == id)
}

pub fn name_of(id: &str) -> String {
    find(id).map_or_else(|| id.to_string(), |s| s.name.to_string())
}

/// The installer for a program component.
pub fn installer_for(program: ComponentId) -> Option<InstallChoice> {
    match program {
        ComponentId::VacuumTube => Some(InstallChoice::VacuumTube),
        ComponentId::BackWhenTv => Some(InstallChoice::BackWhenTv),
        _ => None,
    }
}

pub fn program_name(program: ComponentId) -> &'static str {
    match program {
        ComponentId::VacuumTube => "VacuumTube",
        ComponentId::BackWhenTv => "BackWhenTV",
        _ => "the program",
    }
}

fn base(s: &Starter, launch: serde_json::Value) -> Option<AppEntry> {
    let app = json!({
        "schema": 1,
        "id": s.id,
        "name": s.name,
        "tile": {"background": {"mode": "auto"}, "size": "normal"},
        "fullscreen": "auto",
        "launch": launch,
    });
    serde_json::from_value(app).ok()
}

fn website(s: &Starter, url: &str) -> Option<AppEntry> {
    base(s, json!({"kind": "website", "url": url, "browser": "auto", "profile": "separate"}))
}

/// The tile for a starter, or `None` while it cannot be made yet (a program
/// that is not installed, a Jellyfin server not chosen).
pub fn starter_app(
    s: &Starter,
    program_path: Option<&str>,
    use_fallback: bool,
    jellyfin: Option<&JellyfinServer>,
) -> Option<AppEntry> {
    match s.kind {
        Kind::Website(url) => website(s, url),
        Kind::Program { args, fallback, .. } => match program_path {
            Some(path) => base(s, json!({"kind": "program", "command": path, "args": args})),
            None if use_fallback => fallback.and_then(|url| website(s, url)),
            None => None,
        },
        Kind::Jellyfin => jellyfin.and_then(|j| website(s, &format!("{}/web/", j.address))),
    }
}

/// A typed Jellyfin address made complete: http:// when no scheme is given,
/// Jellyfin's usual port 8096 when no port is given, no trailing slash
/// (`normaliseJellyfinAddress`). `None` when it does not look like an address.
pub fn normalise_jellyfin_address(typed: &str) -> Option<String> {
    let mut a = typed.trim().trim_end_matches('/').to_string();
    if a.to_ascii_lowercase().ends_with("/web") {
        a.truncate(a.len() - 4);
    }
    let lower = a.to_ascii_lowercase();
    let (scheme, rest) = if let Some(r) = lower.strip_prefix("https://") {
        ("https", &a[a.len() - r.len()..])
    } else if let Some(r) = lower.strip_prefix("http://") {
        ("http", &a[a.len() - r.len()..])
    } else if lower.contains("://") {
        return None;
    } else {
        ("http", a.as_str())
    };
    let (host_port, path) = match rest.find('/') {
        Some(i) => (&rest[..i], rest[i..].trim_end_matches('/')),
        None => (rest, ""),
    };
    let (host, port) = match host_port.rsplit_once(':') {
        Some((h, p)) => {
            let port: u16 = p.parse().ok()?;
            (h, Some(port))
        }
        None => (host_port, None),
    };
    let valid = |c: char| c.is_ascii_alphanumeric() || c == '.' || c == '-';
    if host.is_empty() || !host.chars().all(valid) || host.starts_with('.') || host.ends_with('.') {
        return None;
    }
    let host = host.to_ascii_lowercase();
    let port = match (port, scheme) {
        (Some(p), _) => format!(":{p}"),
        (None, "http") => ":8096".into(),
        (None, _) => String::new(),
    };
    Some(format!("{scheme}://{host}{port}{path}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use launcher_core::apps::Launch;

    #[test]
    fn addresses_are_completed() {
        assert_eq!(normalise_jellyfin_address("192.168.1.20").as_deref(), Some("http://192.168.1.20:8096"));
        assert_eq!(normalise_jellyfin_address("192.168.1.20:8920/").as_deref(), Some("http://192.168.1.20:8920"));
        assert_eq!(normalise_jellyfin_address("https://media.home/web").as_deref(), Some("https://media.home"));
        assert_eq!(normalise_jellyfin_address("http://nas:80/jf/").as_deref(), Some("http://nas:80/jf"));
        assert_eq!(normalise_jellyfin_address(""), None);
        assert_eq!(normalise_jellyfin_address("a b"), None);
        assert_eq!(normalise_jellyfin_address("host:port"), None);
    }

    #[test]
    fn starter_tiles() {
        let stremio = find("stremio").expect("stremio");
        let app = starter_app(stremio, None, false, None).expect("a website tile");
        assert!(matches!(app.launch, Launch::Website { ref url, .. } if url == "https://web.stremio.com"));
        assert!(app.validate().is_ok());
        let bwt = find("backwhen-tv").expect("backwhen");
        assert!(starter_app(bwt, None, false, None).is_none());
        assert!(starter_app(bwt, None, true, None).is_some());
        let program = starter_app(bwt, Some("C:/p/BackWhenTV.exe"), false, None).expect("a program tile");
        assert!(matches!(program.launch, Launch::Program { .. }));
        let jf = find("jellyfin").expect("jellyfin");
        let server = JellyfinServer { name: "Home".into(), address: "http://192.168.1.20:8096".into() };
        let app = starter_app(jf, None, false, Some(&server)).expect("a jellyfin tile");
        assert!(matches!(app.launch, Launch::Website { ref url, .. } if url == "http://192.168.1.20:8096/web/"));
    }
}
