//! Reading Windows `.lnk` shortcuts (MS-SHLLINK), for "Add an app": a
//! shortcut to an installed web app (PWA) becomes a web-app tile that opens in
//! the person's own browser profile.
//!
//! Pure Rust, no unsafe code and no COM: the file's bytes are read as the
//! format describes them. Only what "Add an app" needs is read: the target
//! path and the command-line arguments.

use crate::apps::BrowserChoice;

/// What a `.lnk` file points at.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ShellLink {
    /// The target's full path, when the shortcut names one.
    pub target: Option<String>,
    /// The command-line arguments, as one line.
    pub arguments: String,
}

/// A shortcut that starts a web app installed in a browser profile:
/// `chrome_proxy.exe --profile-directory=Default --app-id=<id>`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InstalledWebApp {
    pub browser: BrowserChoice,
    /// The profile folder's name inside the browser's own data folder.
    pub profile_directory: String,
    pub app_id: String,
}

/// The header's size and class ID (MS-SHLLINK 2.1).
const HEADER_SIZE: u32 = 0x4C;
const LINK_CLSID: [u8; 16] = [1, 0x14, 2, 0, 0, 0, 0, 0, 0xC0, 0, 0, 0, 0, 0, 0, 0x46];

// LinkFlags (MS-SHLLINK 2.1.1).
const HAS_ID_LIST: u32 = 1 << 0;
const HAS_LINK_INFO: u32 = 1 << 1;
const HAS_NAME: u32 = 1 << 2;
const HAS_RELATIVE_PATH: u32 = 1 << 3;
const HAS_WORKING_DIR: u32 = 1 << 4;
const HAS_ARGUMENTS: u32 = 1 << 5;
const HAS_ICON_LOCATION: u32 = 1 << 6;
const IS_UNICODE: u32 = 1 << 7;

/// Bounds-checked little-endian reads.
struct Bytes<'a>(&'a [u8]);

impl Bytes<'_> {
    fn u16(&self, at: usize) -> Option<u16> {
        Some(u16::from_le_bytes(self.0.get(at..at.checked_add(2)?)?.try_into().ok()?))
    }

    fn u32(&self, at: usize) -> Option<u32> {
        Some(u32::from_le_bytes(self.0.get(at..at.checked_add(4)?)?.try_into().ok()?))
    }

    /// A NUL-terminated ANSI string (read as Latin-1, enough for a path's file name).
    fn ansi_z(&self, at: usize, end: usize) -> Option<String> {
        let part = self.0.get(at..end.min(self.0.len()))?;
        let len = part.iter().position(|&b| b == 0)?;
        Some(part[..len].iter().map(|&b| char::from(b)).collect())
    }

    /// A NUL-terminated UTF-16 string.
    fn unicode_z(&self, at: usize, end: usize) -> Option<String> {
        let part = self.0.get(at..end.min(self.0.len()))?;
        let units: Vec<u16> = part.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect();
        let len = units.iter().position(|&u| u == 0)?;
        Some(String::from_utf16_lossy(&units[..len]))
    }
}

/// The local path in a LinkInfo structure (MS-SHLLINK 2.3): the Unicode
/// base path when there is one, else the ANSI one, plus the common suffix.
fn link_info_path(b: &Bytes<'_>, start: usize, size: usize) -> Option<String> {
    let end = start.checked_add(size)?;
    let header = b.u32(start + 4)? as usize;
    let flags = b.u32(start + 8)?;
    if flags & 1 == 0 {
        return None; // VolumeIDAndLocalBasePath not set: a network share.
    }
    let base_off = b.u32(start + 0x10)? as usize;
    let suffix_off = b.u32(start + 0x18)? as usize;
    let (base, suffix) = if header >= 0x24 {
        let ubase = b.u32(start + 0x1C)? as usize;
        let usuffix = b.u32(start + 0x20)? as usize;
        (b.unicode_z(start + ubase, end)?, b.unicode_z(start + usuffix, end).unwrap_or_default())
    } else {
        (b.ansi_z(start + base_off, end)?, b.ansi_z(start + suffix_off, end).unwrap_or_default())
    };
    (!base.is_empty()).then(|| base + &suffix)
}

/// Reads a `.lnk` file's target and arguments. `None` when the bytes are not
/// a shell link; a damaged part is left out rather than guessed.
pub fn parse_lnk(bytes: &[u8]) -> Option<ShellLink> {
    let b = Bytes(bytes);
    if b.u32(0)? != HEADER_SIZE || bytes.get(4..20)? != LINK_CLSID {
        return None;
    }
    let flags = b.u32(0x14)?;
    let mut at = HEADER_SIZE as usize;
    if flags & HAS_ID_LIST != 0 {
        at = at.checked_add(2 + b.u16(at)? as usize)?;
    }
    let mut target = None;
    if flags & HAS_LINK_INFO != 0 {
        let size = b.u32(at)? as usize;
        target = link_info_path(&b, at, size);
        at = at.checked_add(size)?;
    }
    let unicode = flags & IS_UNICODE != 0;
    let read_string = |at: &mut usize| -> Option<String> {
        let count = b.u16(*at)? as usize;
        let start = *at + 2;
        let len = if unicode { count * 2 } else { count };
        let raw = bytes.get(start..start.checked_add(len)?)?;
        *at = start + len;
        Some(if unicode {
            let units: Vec<u16> = raw.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect();
            String::from_utf16_lossy(&units)
        } else {
            raw.iter().map(|&c| char::from(c)).collect()
        })
    };
    let mut relative = None;
    let mut working_dir = None;
    let mut arguments = String::new();
    for flag in [HAS_NAME, HAS_RELATIVE_PATH, HAS_WORKING_DIR, HAS_ARGUMENTS, HAS_ICON_LOCATION] {
        if flags & flag == 0 {
            continue;
        }
        let Some(text) = read_string(&mut at) else { break };
        match flag {
            HAS_RELATIVE_PATH => relative = Some(text),
            HAS_WORKING_DIR => working_dir = Some(text),
            HAS_ARGUMENTS => arguments = text,
            _ => {}
        }
    }
    // Without LinkInfo, a relative path next to the working folder still names the program.
    if target.is_none()
        && let Some(rel) = relative.filter(|r| !r.is_empty())
    {
        let file = rel.rsplit(['\\', '/']).next().unwrap_or_default().to_string();
        target = Some(match working_dir.filter(|d| !d.is_empty()) {
            Some(dir) => format!("{}\\{file}", dir.trim_end_matches('\\')),
            None => file,
        });
    }
    Some(ShellLink { target, arguments: arguments.trim().to_string() })
}

/// The browser a shortcut's program is (or forwards to: `*_proxy.exe`).
fn browser_of(target: &str) -> Option<BrowserChoice> {
    let target = target.trim().trim_matches('"');
    let file = target.rsplit(['\\', '/']).next()?.to_ascii_lowercase();
    // Helium's program is also chrome.exe: its folder tells it apart.
    let helium = target.to_ascii_lowercase().replace('/', "\\").contains("\\imput\\helium\\");
    match file.as_str() {
        "chrome.exe" | "chrome_proxy.exe" if helium => Some(BrowserChoice::Helium),
        "chrome.exe" | "chrome_proxy.exe" => Some(BrowserChoice::Chrome),
        "msedge.exe" | "msedge_proxy.exe" => Some(BrowserChoice::Edge),
        "brave.exe" | "brave_proxy.exe" => Some(BrowserChoice::Brave),
        _ => None,
    }
}

/// A Chromium app ID: 32 letters a to p.
pub fn is_app_id(id: &str) -> bool {
    id.len() == 32 && id.bytes().all(|b| (b'a'..=b'p').contains(&b))
}

/// A browser profile's folder name: no path, nothing Windows refuses in a name.
pub fn is_profile_directory(name: &str) -> bool {
    let trimmed = name.trim();
    !trimmed.is_empty()
        && trimmed.chars().count() <= 64
        && trimmed != "."
        && trimmed != ".."
        && !trimmed.contains(['\\', '/', ':', '*', '?', '"', '<', '>', '|'])
        && !trimmed.chars().any(char::is_control)
}

/// The installed web app a shortcut starts, if it is one.
pub fn installed_web_app(link: &ShellLink) -> Option<InstalledWebApp> {
    let browser = browser_of(link.target.as_deref()?)?;
    let args = crate::catalog::split_args(&link.arguments);
    let value = |name: &str| args.iter().find_map(|a| a.strip_prefix(name)).map(str::to_string);
    let app_id = value("--app-id=")?;
    if !is_app_id(&app_id) {
        return None;
    }
    let profile_directory = value("--profile-directory=").unwrap_or_else(|| "Default".into());
    if !is_profile_directory(&profile_directory) {
        return None;
    }
    Some(InstalledWebApp { browser, profile_directory, app_id })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(name: &str) -> Vec<u8> {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/shortcuts").join(name);
        std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
    }

    #[test]
    fn a_windows_made_pwa_shortcut_names_its_target_and_arguments() {
        let link = parse_lnk(&fixture("chrome-pwa.lnk")).expect("a shortcut");
        assert_eq!(link.target.as_deref(), Some(r"C:\Program Files\Google\Chrome\Application\chrome_proxy.exe"));
        assert_eq!(link.arguments, "--profile-directory=Default --app-id=abcdefghijklmnopabcdefghijklmnop");
    }

    #[test]
    fn a_chrome_pwa_shortcut_is_an_installed_web_app() {
        let app = installed_web_app(&parse_lnk(&fixture("chrome-pwa.lnk")).unwrap()).expect("a web app");
        assert_eq!(app.browser, BrowserChoice::Chrome);
        assert_eq!(app.profile_directory, "Default");
        assert_eq!(app.app_id, "abcdefghijklmnopabcdefghijklmnop");
    }

    #[test]
    fn an_edge_pwa_in_another_profile_keeps_the_quoted_profile_name() {
        let link = parse_lnk(&fixture("edge-pwa-profile.lnk")).unwrap();
        assert!(link.target.as_deref().unwrap().ends_with("msedge_proxy.exe"), "{link:?}");
        let app = installed_web_app(&link).expect("a web app");
        assert_eq!(app.browser, BrowserChoice::Edge);
        assert_eq!(app.profile_directory, "Profile 1");
        assert_eq!(app.app_id, "ponmlkjihgfedcbaponmlkjihgfedcba");
    }

    #[test]
    fn a_plain_browser_or_another_program_is_not_a_web_app() {
        let chrome = parse_lnk(&fixture("chrome-plain.lnk")).unwrap();
        assert!(chrome.target.as_deref().unwrap().ends_with("chrome.exe"));
        assert_eq!(installed_web_app(&chrome), None, "no --app-id");
        let notepad = parse_lnk(&fixture("notepad-app-id.lnk")).unwrap();
        assert_eq!(installed_web_app(&notepad), None, "--app-id on a program that is not a browser");
    }

    #[test]
    fn browsers_and_their_proxies_are_recognised_and_the_profile_defaults() {
        let link =
            |target: &str, arguments: &str| ShellLink { target: Some(target.into()), arguments: arguments.into() };
        let id = "abcdefghijklmnopabcdefghijklmnop";
        let cases = [
            (r"C:\B\brave.exe", BrowserChoice::Brave),
            (r"C:\B\BRAVE_PROXY.EXE", BrowserChoice::Brave),
            (r"C:\Users\a\AppData\Local\imput\Helium\Application\chrome_proxy.exe", BrowserChoice::Helium),
            (r"C:\Program Files\Google\Chrome\Application\chrome.exe", BrowserChoice::Chrome),
            (r"C:\B\chrome.exe", BrowserChoice::Chrome),
            (r"C:\B\msedge.exe", BrowserChoice::Edge),
        ];
        for (target, browser) in cases {
            let app = installed_web_app(&link(target, &format!("--app-id={id}"))).expect(target);
            assert_eq!(app.browser, browser);
            assert_eq!(app.profile_directory, "Default", "Chromium's default profile when none is named");
        }
        assert_eq!(installed_web_app(&link(r"C:\B\firefox.exe", &format!("--app-id={id}"))), None);
        assert_eq!(installed_web_app(&link(r"C:\B\chrome.exe", "--app-id=")), None, "an empty ID");
        assert_eq!(installed_web_app(&link(r"C:\B\chrome.exe", "--app-id=../x")), None, "not an app ID");
        assert_eq!(
            installed_web_app(&link(r"C:\B\chrome.exe", &format!("--profile-directory=..\\x --app-id={id}"))),
            None,
            "a profile name that is a path"
        );
    }

    #[test]
    fn short_or_foreign_files_are_not_shortcuts() {
        assert_eq!(parse_lnk(b""), None);
        assert_eq!(parse_lnk(b"[InternetShortcut]\r\nURL=https://a.example\r\n"), None);
        let mut cut = fixture("chrome-pwa.lnk");
        cut.truncate(0x60);
        assert_eq!(parse_lnk(&cut).and_then(|l| l.target), None, "a cut-off file gives no target");
    }

    mod props {
        use super::super::*;
        use proptest::prelude::*;

        proptest! {
            /// Any bytes at all: no panic, no endless loop.
            #[test]
            fn any_bytes_are_read_without_panicking(bytes in proptest::collection::vec(any::<u8>(), 0..2048)) {
                let _ = parse_lnk(&bytes);
            }

            /// A real shortcut with any byte changed: still no panic.
            #[test]
            fn a_damaged_shortcut_is_read_without_panicking(at in 0usize..1149, value in any::<u8>()) {
                let mut bytes = super::fixture("chrome-pwa.lnk");
                let i = at % bytes.len();
                bytes[i] = value;
                let _ = parse_lnk(&bytes);
            }
        }
    }
}
