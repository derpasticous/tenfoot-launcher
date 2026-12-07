//! The 4-digit admin code (shell mode's admin menu, settings, the setup
//! wizard). Stored in `config.json` `adminCodeHash` as
//! `sha256:<salt hex>:<hex of SHA-256(salt + code)>`, where the salt is hashed
//! as its hex text. `launcher/src-tauri/src/home.rs` (`code_matches`) checks
//! the same format.

use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// What the settings code protects, chosen by the family (config.json
/// `codeAsks`, stored by the daemon and sent with `uiSettings`; owner,
/// 7 December 2026). Older files without it read the defaults.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CodeAsks {
    /// Opening Settings.
    pub settings: bool,
    /// The Add an app tile and the app library.
    pub adding_apps: bool,
    /// Joining a new Wi-Fi network and forgetting one (opening the network
    /// screen never asks).
    pub wifi_changes: bool,
    /// Themes and the wallpaper.
    pub look: bool,
    /// Tenfoot starts on a code screen; once the code is right, nothing else
    /// asks until Tenfoot restarts.
    pub on_startup: bool,
}

impl Default for CodeAsks {
    fn default() -> CodeAsks {
        CodeAsks { settings: true, adding_apps: true, wifi_changes: true, look: true, on_startup: false }
    }
}

/// Something the settings code can protect.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Guarded {
    Settings,
    AddingApps,
    WifiChanges,
    Look,
    /// The setup wizard, which can do what each of the switches protects.
    Setup,
    /// The code's own settings: its section in Settings, turning a switch
    /// off, changing the code and removing it. Always asks.
    CodeSettings,
}

/// The one place that decides whether something asks for the code now.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Gate {
    /// A code is set (`adminCodeHash`).
    pub code_set: bool,
    pub asks: CodeAsks,
    /// The startup code screen was answered (until Tenfoot restarts).
    pub startup_unlocked: bool,
    /// The code was typed right since Tenfoot was last on its home screen
    /// (one visit: Settings, then Themes from it, asks once).
    pub visit_ok: bool,
}

impl Gate {
    /// Tenfoot should be on its startup code screen.
    pub fn startup_locked(&self) -> bool {
        self.code_set && self.asks.on_startup && !self.startup_unlocked
    }

    /// True when `what` must ask for the code before it opens or changes.
    pub fn needs_code(&self, what: Guarded) -> bool {
        if !self.code_set || self.visit_ok {
            return false;
        }
        if self.startup_locked() || what == Guarded::CodeSettings {
            return true;
        }
        // Answered at startup: nothing else asks until Tenfoot restarts.
        if self.asks.on_startup {
            return false;
        }
        let a = self.asks;
        match what {
            Guarded::Settings => a.settings,
            Guarded::AddingApps => a.adding_apps,
            Guarded::WifiChanges => a.wifi_changes,
            Guarded::Look => a.look,
            Guarded::Setup => a.settings || a.adding_apps || a.wifi_changes || a.look,
            Guarded::CodeSettings => true,
        }
    }
}

/// True for exactly four digits.
pub fn is_valid_code(code: &str) -> bool {
    code.len() == 4 && code.bytes().all(|b| b.is_ascii_digit())
}

/// The stored form for `code` with this salt.
pub fn hash_code_with_salt(code: &str, salt: &str) -> String {
    let digest = Sha256::digest(format!("{salt}{code}").as_bytes());
    let hex: String = digest.iter().map(|b| format!("{b:02x}")).collect();
    format!("sha256:{salt}:{hex}")
}

/// The stored form for `code` with a fresh 16-byte salt.
pub fn hash_code(code: &str) -> Result<String, String> {
    if !is_valid_code(code) {
        return Err("The code must be four digits.".into());
    }
    Ok(hash_code_with_salt(code, &new_salt()))
}

/// True when `code` matches the stored form.
pub fn code_matches(stored: &str, code: &str) -> bool {
    let mut parts = stored.splitn(3, ':');
    let (Some("sha256"), Some(salt), Some(_)) = (parts.next(), parts.next(), parts.next()) else {
        return false;
    };
    is_valid_code(code) && hash_code_with_salt(code, salt).eq_ignore_ascii_case(stored)
}

/// 16 random bytes as hex. `RandomState` keys come from the operating
/// system's random source, which is enough for a salt (no extra crate).
fn new_salt() -> String {
    (0..2)
        .map(|i: u64| {
            let mut h = RandomState::new().build_hasher();
            h.write_u64(i);
            format!("{:016x}", h.finish())
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn gate(code_set: bool, asks: CodeAsks, startup_unlocked: bool, visit_ok: bool) -> Gate {
        Gate { code_set, asks, startup_unlocked, visit_ok }
    }

    const ALL: [Guarded; 6] = [
        Guarded::Settings,
        Guarded::AddingApps,
        Guarded::WifiChanges,
        Guarded::Look,
        Guarded::Setup,
        Guarded::CodeSettings,
    ];

    const OFF: CodeAsks =
        CodeAsks { settings: false, adding_apps: false, wifi_changes: false, look: false, on_startup: false };

    #[test]
    fn defaults_are_the_owners() {
        let a = CodeAsks::default();
        assert!(a.settings && a.adding_apps && a.wifi_changes && a.look);
        assert!(!a.on_startup);
    }

    #[test]
    fn each_switch_protects_its_own_thing() {
        for (what, asks) in [
            (Guarded::Settings, CodeAsks { settings: true, ..OFF }),
            (Guarded::AddingApps, CodeAsks { adding_apps: true, ..OFF }),
            (Guarded::WifiChanges, CodeAsks { wifi_changes: true, ..OFF }),
            (Guarded::Look, CodeAsks { look: true, ..OFF }),
        ] {
            let g = gate(true, asks, false, false);
            for other in ALL {
                let want = other == what || other == Guarded::Setup || other == Guarded::CodeSettings;
                assert_eq!(g.needs_code(other), want, "{what:?} on, asked about {other:?}");
            }
        }
        // Everything off: only the code's own settings ask.
        let g = gate(true, OFF, false, false);
        for what in ALL {
            assert_eq!(g.needs_code(what), what == Guarded::CodeSettings, "{what:?}");
        }
    }

    #[test]
    fn startup_locks_everything_until_the_code_is_right() {
        // The family that only wants to stop strangers: on startup, the rest off.
        let asks = CodeAsks { on_startup: true, ..OFF };
        let locked = gate(true, asks, false, false);
        assert!(locked.startup_locked());
        assert!(ALL.iter().all(|w| locked.needs_code(*w)), "before the code, everything asks");
        // Once right, nothing else asks until Tenfoot restarts.
        let open = gate(true, CodeAsks { settings: true, look: true, ..asks }, true, false);
        assert!(!open.startup_locked());
        for what in ALL {
            assert_eq!(open.needs_code(what), what == Guarded::CodeSettings, "{what:?}");
        }
    }

    #[test]
    fn startup_switch_off_never_locks() {
        let g = gate(true, CodeAsks::default(), false, false);
        assert!(!g.startup_locked());
        assert!(g.needs_code(Guarded::Settings));
    }

    fn any_asks() -> impl Strategy<Value = CodeAsks> {
        (any::<bool>(), any::<bool>(), any::<bool>(), any::<bool>(), any::<bool>()).prop_map(
            |(settings, adding_apps, wifi_changes, look, on_startup)| CodeAsks {
                settings,
                adding_apps,
                wifi_changes,
                look,
                on_startup,
            },
        )
    }

    proptest! {
        /// No code set: nothing asks, whatever the switches say.
        #[test]
        fn no_code_nothing_asks(asks in any_asks(), unlocked: bool, visit: bool) {
            let g = gate(false, asks, unlocked, visit);
            prop_assert!(!g.startup_locked());
            for what in ALL {
                prop_assert!(!g.needs_code(what));
            }
        }

        /// The code's own settings (turning a switch off, changing or removing
        /// the code) ask whenever a code is set and was not typed in this visit.
        #[test]
        fn code_settings_always_ask(asks in any_asks(), unlocked: bool) {
            prop_assert!(gate(true, asks, unlocked, false).needs_code(Guarded::CodeSettings));
        }

        /// The code typed right in this visit opens everything.
        #[test]
        fn a_right_code_opens_the_visit(asks in any_asks(), unlocked: bool, code: bool) {
            let g = gate(code, asks, unlocked, true);
            for what in ALL {
                prop_assert!(!g.needs_code(what));
            }
        }

        /// The setup wizard can do what each switch protects, so it asks
        /// exactly when any of them would.
        #[test]
        fn setup_asks_when_any_switch_would(asks in any_asks(), unlocked: bool) {
            let g = gate(true, asks, unlocked, false);
            let any = [Guarded::Settings, Guarded::AddingApps, Guarded::WifiChanges, Guarded::Look]
                .iter()
                .any(|w| g.needs_code(*w));
            prop_assert_eq!(g.needs_code(Guarded::Setup), any);
        }

        /// config.json round trip, and any subset of the fields reads with
        /// the defaults for the rest (older files).
        #[test]
        fn asks_round_trip(asks in any_asks(), keep in proptest::collection::vec(any::<bool>(), 5)) {
            let json = serde_json::to_value(asks).unwrap();
            prop_assert_eq!(serde_json::from_value::<CodeAsks>(json.clone()).unwrap(), asks);
            let names = ["settings", "addingApps", "wifiChanges", "look", "onStartup"];
            let mut partial = serde_json::Map::new();
            for (name, k) in names.iter().zip(&keep) {
                if *k {
                    partial.insert((*name).into(), json[*name].clone());
                }
            }
            let read: CodeAsks = serde_json::from_value(serde_json::Value::Object(partial)).unwrap();
            let (d, r) = (serde_json::to_value(CodeAsks::default()).unwrap(), serde_json::to_value(read).unwrap());
            for (name, k) in names.iter().zip(&keep) {
                prop_assert_eq!(&r[*name], if *k { &json[*name] } else { &d[*name] });
            }
        }
    }

    #[test]
    fn hash_and_check() {
        let stored = hash_code("1234").unwrap();
        let parts: Vec<&str> = stored.split(':').collect();
        assert_eq!(parts[0], "sha256");
        assert_eq!(parts[1].len(), 32);
        assert!(parts[1].bytes().all(|b| b.is_ascii_hexdigit()));
        assert_eq!(parts[2].len(), 64);
        assert!(code_matches(&stored, "1234"));
        assert!(!code_matches(&stored, "1235"));
        assert!(!code_matches(&stored, "12345"));
        assert!(!code_matches("plain1234", "1234"));
        assert_ne!(hash_code("1234").unwrap(), stored, "a fresh salt each time");
        assert!(hash_code("12a4").is_err());
    }

    /// The same digest the UI side (`home.rs::code_matches`) computes.
    #[test]
    fn known_vector() {
        // SHA-256("00ff" + "1234")
        let stored = hash_code_with_salt("1234", "00ff");
        assert_eq!(stored, "sha256:00ff:60dfb59aeea14604cda73d3d6d1d95f4fbf93cb8dad2d5d4b4ae93ae28c4e330");
        assert!(code_matches(&stored, "1234"));
    }
}
