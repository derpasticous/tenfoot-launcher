// TypeScript mirror of crates/core/src/protocol.rs (docs/contracts.md §4).
// The Rust tests pin the wire format; keep these types in step with them.

export const PROTOCOL_VERSION = 1;

export type Action =
  | "up" | "down" | "left" | "right" | "ok" | "back" | "home" | "menu" | "rowPrev" | "rowNext"
  | "playPause" | "stop" | "fastForward" | "rewind"
  | "volumeUp" | "volumeDown" | "mute"
  | "digit0" | "digit1" | "digit2" | "digit3" | "digit4"
  | "digit5" | "digit6" | "digit7" | "digit8" | "digit9";

export type SessionState =
  | { name: "booting" }
  | { name: "home" }
  | { name: "launching"; appId: string }
  | { name: "app"; appIds: string[] }
  | { name: "returning" };

export type ThemeRequest =
  | { action: "set"; skin: string }
  | { action: "lite"; on: boolean }
  | { action: "reset" };

export type AutolaunchRequest = { action: "status" | "enable" | "disable" | "openSignInSettings" };
export type ShellModeRequest = { action: "status" | "selfCheck" | "enable" | "confirm" | "disable" };

export type UiMessage =
  | { type: "ready"; protocol: number; shell: string }
  | { type: "heartbeat"; frameMs: number }
  | { type: "launch"; appId: string }
  | { type: "home" }
  | { type: "running" }
  | { type: "eject"; drive: string }
  | ({ type: "theme" } & ThemeRequest)
  | { type: "saveApp"; app: AppEntry }
  | { type: "deleteApp"; appId: string }
  | { type: "saveRows"; rows: RowsFile }
  | ({ type: "autolaunch" } & AutolaunchRequest)
  | ({ type: "shellMode" } & ShellModeRequest)
  | { type: "update" }
  | { type: "exitToDesktop" };

export type AutolaunchMethod = "none" | "scheduledTask" | "runKey";
export interface AutolaunchStatus {
  enabled: boolean;
  method: AutolaunchMethod;
  autoSignIn: boolean | null;
}

export type ShellMethod = "winlogonUser" | "shellLauncher";
export type ShellModeStatus =
  | { state: "off" }
  | { state: "pendingConfirm"; secondsLeft: number; method: ShellMethod }
  | { state: "on"; method: ShellMethod };

export interface CheckItem {
  id: string;
  ok: boolean;
  message: string;
  howToFix?: string;
}

export interface UsbDrive {
  id: string;
  label: string;
  path: string;
}

export type ConfigFile = "config" | "apps" | "rows" | "skin";

export type DaemonMessage =
  | { type: "state"; state: SessionState }
  | { type: "input"; action: Action }
  | { type: "usb"; drives: UsbDrive[] }
  | { type: "running"; appIds: string[] }
  | { type: "appExited"; appId: string; code: number | null }
  | { type: "launchFailed"; appId: string; message: string }
  | { type: "configChanged"; what: ConfigFile }
  | { type: "themeReset"; reason: string }
  | { type: "autolaunch"; status: AutolaunchStatus }
  | { type: "shellMode"; status: ShellModeStatus }
  | { type: "selfCheck"; items: CheckItem[] }
  | { type: "adminMenu" };

// ---- App registry (crates/core/src/apps.rs, docs/contracts.md §1) ----

export type BrowserChoice = "auto" | "edge" | "chrome" | "brave" | "firefox";
export type WindowMode = "app" | "fullscreen" | "kiosk";
export type FullscreenMode = "auto" | "sendF11" | "maximiseOnly" | "off";
export type UserAgent = "default" | "television" | { custom: string };
export type ProfileMode = "separate" | { shared: string };

export type Launch =
  | {
      kind: "website";
      url: string;
      browser?: BrowserChoice;
      windowMode?: WindowMode;
      userAgent?: UserAgent;
      profile?: ProfileMode;
      installedAppId?: string;
    }
  | { kind: "program"; command: string; args?: string[]; workingDir?: string }
  | { kind: "shortcut"; path: string }
  | { kind: "storeApp"; appUserModelId: string };

export type IconSource =
  | "custom" | "themePack" | "manifest" | "appleTouch" | "favicon" | "executable" | "bundled" | "monogram";

export type IconRef = { from: "bundled"; name: string } | { from: "cached"; file: string };

export interface AppEntry {
  schema: number;
  id: string;
  name: string;
  launch: Launch;
  icon?: {
    custom?: IconRef;
    resolved?: { source: IconSource; file: string; dominantColor?: string };
  };
  tile?: {
    background?: { mode: "auto" } | { mode: "color"; color: string };
    size?: "normal" | "large";
  };
  fullscreen?: FullscreenMode;
}

export interface RowsFile {
  schema: number;
  rows: { id: string; title: string; apps: string[] }[];
}
