//! A pretend daemon for offline mode (`--sample`, the contract test and the
//! screenshots): launcher/ui/src/setup/mock.ts. Progress is kept in memory
//! for the session, so "restart halfway" can be tried. Nothing here installs
//! or starts anything.

use std::time::Duration;

use launcher_core::protocol::{
    AutolaunchMethod, AutolaunchRequest, AutolaunchStatus, ComponentId, ComponentStatus, Country, DaemonMessage,
    InputDevice, InputDeviceKind, InstallChoice, InstallResult, InstallStage, JellyfinCheck, JellyfinServer, Place,
    SelfTestResult, SessionState, SetupEvent, SetupRequest, TvAccountAction, TvAccountStatus, UiMessage,
};
use serde::Serialize;
use serde_json::Value;

use super::wiz::Local;

/// Short pauses so `--sample` shows the waiting states (answers that only
/// fill the screen come at once, so the screenshots show the step itself).
const STEP: Duration = Duration::from_millis(700);
const AT_ONCE: Duration = Duration::ZERO;

pub enum Out {
    Local(Local),
    Daemon(DaemonMessage),
}

#[derive(Default)]
pub struct Mock {
    saved: Option<Value>,
    installed: Vec<InstallChoice>,
    /// Reduced motion and Lite, for the `display` answer to `setLook`.
    pub display: (bool, bool),
}

const COUNTRIES: [(&str, &str); 5] =
    [("US", "United States"), ("GB", "United Kingdom"), ("CA", "Canada"), ("IE", "Ireland"), ("AU", "Australia")];

fn places(country: &str) -> Vec<Place> {
    let list: &[(&str, &str, f64, f64)] = match country {
        "US" => &[
            ("Chicago", "Illinois", 41.88, -87.63),
            ("Columbus", "Ohio", 39.96, -83.0),
            ("Denver", "Colorado", 39.74, -104.99),
            ("Houston", "Texas", 29.76, -95.37),
            ("Los Angeles", "California", 34.05, -118.24),
            ("Miami", "Florida", 25.77, -80.19),
            ("New York", "New York", 40.71, -74.01),
            ("Phoenix", "Arizona", 33.45, -112.07),
            ("Portland", "Oregon", 45.52, -122.68),
            ("Seattle", "Washington", 47.61, -122.33),
        ],
        "GB" => &[
            ("Birmingham", "England", 52.48, -1.9),
            ("Cardiff", "Wales", 51.48, -3.18),
            ("Edinburgh", "Scotland", 55.95, -3.19),
            ("Leeds", "England", 53.8, -1.55),
            ("London", "England", 51.51, -0.13),
            ("Manchester", "England", 53.48, -2.24),
        ],
        "CA" => &[
            ("Calgary", "Alberta", 51.05, -114.07),
            ("Montreal", "Quebec", 45.5, -73.57),
            ("Toronto", "Ontario", 43.65, -79.38),
            ("Vancouver", "British Columbia", 49.28, -123.12),
        ],
        "IE" => &[
            ("Cork", "Munster", 51.9, -8.47),
            ("Dublin", "Leinster", 53.35, -6.26),
            ("Galway", "Connacht", 53.27, -9.05),
        ],
        "AU" => &[
            ("Adelaide", "South Australia", -34.93, 138.6),
            ("Brisbane", "Queensland", -27.47, 153.03),
            ("Melbourne", "Victoria", -37.81, 144.96),
            ("Perth", "Western Australia", -31.95, 115.86),
            ("Sydney", "New South Wales", -33.87, 151.21),
        ],
        _ => &[],
    };
    list.iter()
        .map(|(name, region, latitude, longitude)| Place {
            name: (*name).into(),
            region: (*region).into(),
            country: country.into(),
            latitude: *latitude,
            longitude: *longitude,
        })
        .collect()
}

fn ok<T: Serialize>(id: u64, delay: Duration, value: &T) -> (Duration, Out) {
    let result = serde_json::to_value(value).map_err(|e| e.to_string());
    (delay, Out::Local(Local::Reply { id, result }))
}

impl Mock {
    /// A pretend install (Settings, This computer, offline): it is there now.
    pub fn install(&mut self, installer: InstallChoice) -> InstallResult {
        if !self.installed.contains(&installer) {
            self.installed.push(installer);
        }
        InstallResult { ok: true, message: "Installed.".into() }
    }

    pub fn components(&self) -> Vec<ComponentStatus> {
        let status = |id, present, detail: Option<&str>, installers: Vec<InstallChoice>| ComponentStatus {
            id,
            present,
            detail: detail.map(str::to_string),
            path: None,
            download_mb: None,
            installers,
        };
        let program = |id, installer: InstallChoice, mb: u32, path: &str| {
            let present = self.installed.contains(&installer);
            ComponentStatus {
                id,
                present,
                detail: None,
                path: present.then(|| path.to_string()),
                download_mb: Some(mb),
                installers: vec![installer],
            }
        };
        vec![
            status(ComponentId::Webview2, true, Some("WebView2 131.0"), vec![InstallChoice::Webview2]),
            // Edge is on every Windows; Helium is offered until it is added.
            if self.installed.contains(&InstallChoice::Helium) {
                status(ComponentId::Browser, true, Some("Helium, Edge"), vec![])
            } else {
                status(ComponentId::Browser, true, Some("Edge"), vec![InstallChoice::Helium])
            },
            status(ComponentId::StremioService, true, None, vec![InstallChoice::StremioService]),
            status(ComponentId::Mpv, true, None, vec![InstallChoice::Mpv]),
            program(
                ComponentId::VacuumTube,
                InstallChoice::VacuumTube,
                241,
                "C:/Users/tv/AppData/Local/Programs/VacuumTube/VacuumTube.exe",
            ),
            program(
                ComponentId::BackWhenTv,
                InstallChoice::BackWhenTv,
                74,
                "C:/Users/tv/AppData/Local/Programs/backwhentv-windows/BackWhenTV.exe",
            ),
            status(ComponentId::GraphicsDriver, true, Some("AMD Radeon HD 8330E"), Vec::new()),
        ]
    }

    /// The answers to one request, each after its delay.
    pub fn answer(&mut self, id: u64, request: &SetupRequest) -> Vec<(Duration, Out)> {
        match request {
            SetupRequest::LoadProgress => vec![ok(id, AT_ONCE, &self.saved.clone().unwrap_or(Value::Null))],
            SetupRequest::SaveProgress { progress } => {
                self.saved = Some(progress.clone());
                vec![ok(id, AT_ONCE, &Value::Null)]
            }
            SetupRequest::SystemCheck => vec![ok(id, AT_ONCE, &self.components())],
            SetupRequest::Install { installer } => {
                if !self.installed.contains(installer) {
                    self.installed.push(*installer);
                }
                let event = |stage| {
                    Out::Local(Local::Event(SetupEvent::InstallProgress {
                        installer: *installer,
                        stage,
                        message: String::new(),
                    }))
                };
                vec![
                    (AT_ONCE, event(InstallStage::Downloading)),
                    (STEP, event(InstallStage::Checking)),
                    (STEP * 2, event(InstallStage::Installing)),
                    (STEP * 3, event(InstallStage::Done)),
                    ok(id, STEP * 3, &InstallResult { ok: true, message: "Installed.".into() }),
                ]
            }
            SetupRequest::InputDevices => vec![ok(
                id,
                AT_ONCE,
                &[
                    InputDevice {
                        id: "keyboard".into(),
                        kind: InputDeviceKind::Remote,
                        name: "Remote or keyboard".into(),
                    },
                    InputDevice { id: "mouse".into(), kind: InputDeviceKind::Mouse, name: "Mouse".into() },
                ],
            )],
            SetupRequest::WeatherCountries => {
                let list: Vec<Country> = COUNTRIES
                    .iter()
                    .map(|(code, name)| Country { code: (*code).into(), name: (*name).into() })
                    .collect();
                vec![ok(id, AT_ONCE, &list)]
            }
            SetupRequest::WeatherPlaces { country, .. } => vec![ok(id, AT_ONCE, &places(country))],
            SetupRequest::SetLook { shell, text_scale } => {
                let (reduce_motion, lite) = self.display;
                vec![
                    ok(id, AT_ONCE, &Value::Null),
                    (AT_ONCE, Out::Daemon(DaemonMessage::Skin { shell: shell.clone(), skin: None, safe: false })),
                    (AT_ONCE, Out::Daemon(DaemonMessage::Display { text_scale: *text_scale, reduce_motion, lite })),
                ]
            }
            SetupRequest::TvAccount { action: TvAccountAction::Status } => {
                vec![ok(id, AT_ONCE, &TvAccountStatus { exists: false, name: None })]
            }
            SetupRequest::JellyfinDiscover => vec![ok(
                id,
                STEP * 2,
                &[JellyfinServer { name: "Living room server".into(), address: "http://192.168.1.20:8096".into() }],
            )],
            SetupRequest::JellyfinCheck { address } => {
                let rest = address.strip_prefix("http://").or_else(|| address.strip_prefix("https://"));
                let looks_right = rest.is_some_and(|r| {
                    !r.is_empty() && r.chars().all(|c| c.is_ascii_alphanumeric() || ".-:_".contains(c))
                });
                let answer = if looks_right {
                    JellyfinCheck::found(JellyfinServer { name: "Jellyfin".into(), address: address.clone() })
                } else {
                    JellyfinCheck::failed("No Jellyfin server answered at that address.")
                };
                vec![ok(id, STEP, &answer)]
            }
            SetupRequest::SelfTest { app_id } => vec![ok(
                id,
                STEP * 2,
                &SelfTestResult { app_id: app_id.clone(), ok: true, message: "Opened and came back.".into() },
            )],
            // setAdminCode, openDriverHelp, inputTest, saveInputMap,
            // setWeatherPlace, tvAccount openSettings: null.
            _ => vec![ok(id, AT_ONCE, &Value::Null)],
        }
    }

    /// What the pretend daemon does with other messages.
    pub fn on_send(&mut self, message: &UiMessage) -> Vec<(Duration, Out)> {
        let status = |enabled: bool| AutolaunchStatus {
            enabled,
            method: if enabled { AutolaunchMethod::ScheduledTask } else { AutolaunchMethod::None },
            auto_sign_in: Some(false),
        };
        match message {
            // The offline link answers `launching`; the app "comes back" later.
            UiMessage::Launch { .. } => {
                vec![(STEP * 2, Out::Daemon(DaemonMessage::State { state: SessionState::Home }))]
            }
            UiMessage::Autolaunch(request) => {
                let enabled = match request {
                    AutolaunchRequest::Status | AutolaunchRequest::Disable => false,
                    AutolaunchRequest::Enable => true,
                    AutolaunchRequest::OpenSignInSettings => return Vec::new(),
                };
                vec![(STEP / 2, Out::Daemon(DaemonMessage::Autolaunch { status: status(enabled) }))]
            }
            _ => Vec::new(),
        }
    }
}
