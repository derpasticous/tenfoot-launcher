//! Messages between the UI and the daemon (plan §3.7, extended for features
//! A–D of the Phase 1 handoff). One JSON object per line; `type` names it.
//!
//! Frozen contract: `docs/contracts.md` §4. The TypeScript mirror is
//! `launcher/ui/src/core/protocol.ts`; the tests below pin the wire format.

use serde::{Deserialize, Serialize};

use crate::apps::{AppEntry, RowsFile};

/// Sent in `ready`; the daemon refuses a UI with a different number.
pub const PROTOCOL_VERSION: u32 = 1;

/// UI to daemon.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum UiMessage {
    /// The UI has drawn its first frame.
    #[serde(rename_all = "camelCase")]
    Ready {
        protocol: u32,
        shell: String,
    },
    /// Every 2 s while visible (watchdog rule 6), with the worst recent frame time.
    #[serde(rename_all = "camelCase")]
    Heartbeat {
        frame_ms: f64,
    },
    #[serde(rename_all = "camelCase")]
    Launch {
        app_id: String,
    },
    /// Act as if Home was pressed.
    Home,
    /// Ask which apps are running.
    Running,
    Eject {
        drive: String,
    },
    Theme(ThemeRequest),
    /// Settings: write one app file (also how the per-app fullscreen mode changes).
    SaveApp {
        app: Box<AppEntry>,
    },
    #[serde(rename_all = "camelCase")]
    DeleteApp {
        app_id: String,
    },
    SaveRows {
        rows: RowsFile,
    },
    /// Feature B.
    Autolaunch(AutolaunchRequest),
    /// Feature D.
    ShellMode(ShellModeRequest),
    /// Prepare an update (Phase 2).
    Update,
    /// Leave TV mode for this session (admin menu only).
    ExitToDesktop,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "camelCase")]
pub enum ThemeRequest {
    /// Make this skin (already saved in the config folder) the active one.
    Set {
        skin: String,
    },
    Lite {
        on: bool,
    },
    /// Back to the shell's default skin.
    Reset,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "camelCase")]
pub enum AutolaunchRequest {
    Status,
    Enable,
    Disable,
    /// Open the Windows screen for automatic sign-in (the helper explains it first).
    OpenSignInSettings,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "camelCase")]
pub enum ShellModeRequest {
    Status,
    /// Run the self-check; shell mode can be enabled only when every item passes.
    SelfCheck,
    /// Turn shell mode on; starts the 30-second "keep these changes?" timer.
    Enable,
    /// "Keep these changes": stops the revert timer.
    Confirm,
    Disable,
}

/// Daemon to UI.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum DaemonMessage {
    State {
        state: SessionState,
    },
    /// A normalised action while the UI is in front.
    Input {
        action: Action,
    },
    Usb {
        drives: Vec<UsbDrive>,
    },
    #[serde(rename_all = "camelCase")]
    Running {
        app_ids: Vec<String>,
    },
    #[serde(rename_all = "camelCase")]
    AppExited {
        app_id: String,
        code: Option<i32>,
    },
    /// The app could not start or no window appeared in time. `message` is for the TV.
    #[serde(rename_all = "camelCase")]
    LaunchFailed {
        app_id: String,
        message: String,
    },
    /// A config file changed (by `launcherctl` or by hand); reload it.
    ConfigChanged {
        what: ConfigFile,
    },
    /// The skin was reset because the UI failed to start three times (T8).
    ThemeReset {
        reason: String,
    },
    Autolaunch {
        status: AutolaunchStatus,
    },
    ShellMode {
        status: ShellModeStatus,
    },
    SelfCheck {
        items: Vec<CheckItem>,
    },
    /// The hidden admin combination was pressed: ask for the 4-digit code.
    AdminMenu,
}

/// Plan §3.4. `Settings` and the file browser are screens inside `Home`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "name", rename_all = "camelCase")]
pub enum SessionState {
    Booting,
    Home,
    #[serde(rename_all = "camelCase")]
    Launching {
        app_id: String,
    },
    #[serde(rename_all = "camelCase")]
    App {
        app_ids: Vec<String>,
    },
    Returning,
}

/// Plan §4.6: every input device is mapped to these.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Action {
    Up,
    Down,
    Left,
    Right,
    Ok,
    Back,
    Home,
    Menu,
    /// Jump to the previous / next row (gamepad bumpers, Page Up / Page Down).
    RowPrev,
    RowNext,
    PlayPause,
    Stop,
    FastForward,
    Rewind,
    VolumeUp,
    VolumeDown,
    Mute,
    Digit0,
    Digit1,
    Digit2,
    Digit3,
    Digit4,
    Digit5,
    Digit6,
    Digit7,
    Digit8,
    Digit9,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UsbDrive {
    pub id: String,
    pub label: String,
    pub path: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ConfigFile {
    Config,
    Apps,
    Rows,
    Skin,
}

/// Feature B.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AutolaunchStatus {
    pub enabled: bool,
    pub method: AutolaunchMethod,
    /// Windows signs this account in by itself.
    pub auto_sign_in: Option<bool>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AutolaunchMethod {
    None,
    /// Task Scheduler "at log on" task (preferred).
    ScheduledTask,
    /// HKCU Run key (fallback).
    RunKey,
}

/// Feature D.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "camelCase")]
pub enum ShellModeStatus {
    Off,
    /// Enabled; reverts unless confirmed in time.
    #[serde(rename_all = "camelCase")]
    PendingConfirm {
        seconds_left: u32,
        method: ShellMethod,
    },
    On {
        method: ShellMethod,
    },
}

/// Handoff §1: the Windows edition decides; both sit behind one interface.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ShellMethod {
    /// Per-user Winlogon `Shell` value (any edition, including Tiny10).
    WinlogonUser,
    /// Shell Launcher (Enterprise, Education, IoT editions only).
    ShellLauncher,
}

/// One line of a self-check (shell mode, `launcherctl doctor`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CheckItem {
    pub id: String,
    pub ok: bool,
    /// Plain words for the TV.
    pub message: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub how_to_fix: Option<String>,
}

/// `launcherctl` to the running daemon, on its own pipe. Plan §9.6: the
/// automated acceptance tests need to inject input, read the state and the
/// foreground window, and start an app.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum CtlRequest {
    Status,
    Inject {
        action: Action,
    },
    #[serde(rename_all = "camelCase")]
    Launch {
        app_id: String,
    },
    /// Re-read a config file that `launcherctl` changed.
    Reload {
        what: ConfigFile,
    },
    Autolaunch(AutolaunchRequest),
    ShellMode(ShellModeRequest),
}

/// The daemon's answer to every [`CtlRequest`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CtlResponse {
    pub ok: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<DaemonStatus>,
}

/// What `launcherctl status` prints and the verification skill reads.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DaemonStatus {
    pub state: SessionState,
    /// Process name and title of the foreground window.
    pub foreground: Option<String>,
    pub running: Vec<String>,
    pub ui_failures: u32,
    pub safe_theme: bool,
    pub autolaunch: AutolaunchStatus,
    pub shell_mode: ShellModeStatus,
}

/// Named pipes (Windows). Linux would use sockets in the runtime directory.
pub const UI_PIPE: &str = r"\\.\pipe\tv-launcher-ui";
pub const CTL_PIPE: &str = r"\\.\pipe\tv-launcher-ctl";
/// Longest line either side accepts.
pub const MAX_LINE_BYTES: usize = 1 << 20;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ctl_wire_format() {
        let req = CtlRequest::Inject { action: Action::Home };
        assert_eq!(serde_json::to_string(&req).unwrap(), r#"{"type":"inject","action":"home"}"#);
    }

    fn wire<T: Serialize>(m: &T) -> String {
        serde_json::to_string(m).unwrap()
    }

    /// The exact wire format. Changing one of these lines breaks the TypeScript side.
    #[test]
    fn wire_format_is_frozen() {
        let cases: Vec<(UiMessage, &str)> = vec![
            (
                UiMessage::Ready { protocol: 1, shell: "living-room".into() },
                r#"{"type":"ready","protocol":1,"shell":"living-room"}"#,
            ),
            (UiMessage::Heartbeat { frame_ms: 16.5 }, r#"{"type":"heartbeat","frameMs":16.5}"#),
            (UiMessage::Launch { app_id: "youtube".into() }, r#"{"type":"launch","appId":"youtube"}"#),
            (UiMessage::Home, r#"{"type":"home"}"#),
            (UiMessage::Theme(ThemeRequest::Lite { on: true }), r#"{"type":"theme","action":"lite","on":true}"#),
            (
                UiMessage::Autolaunch(AutolaunchRequest::OpenSignInSettings),
                r#"{"type":"autolaunch","action":"openSignInSettings"}"#,
            ),
            (UiMessage::ShellMode(ShellModeRequest::Confirm), r#"{"type":"shellMode","action":"confirm"}"#),
        ];
        for (msg, json) in cases {
            assert_eq!(wire(&msg), json);
            assert_eq!(serde_json::from_str::<UiMessage>(json).unwrap(), msg);
        }

        let cases: Vec<(DaemonMessage, &str)> = vec![
            (
                DaemonMessage::State { state: SessionState::Launching { app_id: "youtube".into() } },
                r#"{"type":"state","state":{"name":"launching","appId":"youtube"}}"#,
            ),
            (DaemonMessage::Input { action: Action::PlayPause }, r#"{"type":"input","action":"playPause"}"#),
            (
                DaemonMessage::ShellMode {
                    status: ShellModeStatus::PendingConfirm { seconds_left: 30, method: ShellMethod::WinlogonUser },
                },
                r#"{"type":"shellMode","status":{"state":"pendingConfirm","secondsLeft":30,"method":"winlogonUser"}}"#,
            ),
            (
                DaemonMessage::Autolaunch {
                    status: AutolaunchStatus {
                        enabled: true,
                        method: AutolaunchMethod::ScheduledTask,
                        auto_sign_in: None,
                    },
                },
                r#"{"type":"autolaunch","status":{"enabled":true,"method":"scheduledTask","autoSignIn":null}}"#,
            ),
            (DaemonMessage::AdminMenu, r#"{"type":"adminMenu"}"#),
        ];
        for (msg, json) in cases {
            assert_eq!(wire(&msg), json);
            assert_eq!(serde_json::from_str::<DaemonMessage>(json).unwrap(), msg);
        }
    }

    #[test]
    fn save_app_carries_the_registry_schema() {
        let json = r#"{"type":"saveApp","app":{"schema":1,"id":"a","name":"A",
            "launch":{"kind":"program","command":"a.exe"},"fullscreen":"off"}}"#;
        let UiMessage::SaveApp { app } = serde_json::from_str(json).unwrap() else {
            panic!("not saveApp");
        };
        assert_eq!(app.fullscreen, crate::apps::FullscreenMode::Off);
    }

    #[test]
    fn unknown_message_is_an_error_not_a_panic() {
        assert!(serde_json::from_str::<UiMessage>(r#"{"type":"selfDestruct"}"#).is_err());
        assert!(serde_json::from_str::<UiMessage>("not json").is_err());
    }
}
