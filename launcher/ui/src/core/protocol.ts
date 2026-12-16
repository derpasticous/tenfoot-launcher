// TypeScript mirror of crates/core/src/protocol.rs (docs/contracts.md §4).
// The Rust tests pin the wire format; keep these types in step with them.

import type { SkinV1 } from "./skin";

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
  | { action: "reset" }
  /** Save an edited skin and make it active. */
  | { action: "save"; skin: SkinV1 }
  /** Switch the shell; the skin goes back to that shell's own. */
  | { action: "shell"; shell: string }
  /** Answered with `themeCode` (or `themeError`). */
  | { action: "export" }
  | { action: "import"; code: string };

export type AutolaunchRequest = { action: "status" | "enable" | "disable" | "openSignInSettings" };
export type ShellModeRequest = { action: "status" | "selfCheck" | "enable" | "confirm" | "disable" };

export type TemperatureUnit = "celsius" | "fahrenheit";

export type WeatherRequest =
  /** Answered with `weatherPlaces` (or a `notice`). */
  | { action: "search"; name: string; country?: string }
  | { action: "set"; place: Place }
  | { action: "unit"; unit: TemperatureUnit };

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
  | { type: "update"; action: "status" | "check" | "install" | "rollback" }
  | { type: "update"; action: "settings"; automatic: boolean }
  | { type: "exitToDesktop" }
  /** Feature A; answered with `icons {reply}`. */
  | { type: "icons"; request: IconsRequest }
  /** The setup wizard; answered with `setupReply` carrying the same id. */
  | { type: "setup"; id: number; request: SetupRequest }
  /** Only the fields given change; text sizes snap to 1, 1.25 or 1.5. */
  | { type: "display"; textScale?: number; reduceMotion?: boolean; lite?: boolean }
  | ({ type: "weather" } & WeatherRequest)
  // ----- Wave 2b (frozen; the daemon answers "not built yet" until then) -----
  | { type: "closeApp"; appId: string }
  | ({ type: "media" } & MediaRequest)
  | { type: "audioLevels"; on: boolean }
  | ({ type: "radio" } & RadioRequest)
  | { type: "visualiser"; action: "listen"; on: boolean }
  | ({ type: "catalog" } & CatalogRequest)
  | { type: "callForHelp"; note?: string };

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
  /** `background`: apps kept open behind the launcher (Wave 2b; empty until then). */
  | { type: "running"; appIds: string[]; background: string[] }
  | { type: "appExited"; appId: string; code: number | null }
  | { type: "launchFailed"; appId: string; message: string }
  | { type: "configChanged"; what: ConfigFile }
  | { type: "themeReset"; reason: string }
  | { type: "autolaunch"; status: AutolaunchStatus }
  | { type: "shellMode"; status: ShellModeStatus }
  | { type: "selfCheck"; items: CheckItem[] }
  | { type: "adminMenu" }
  /** A plain sentence for the TV, usually something that did not work. */
  | { type: "notice"; message: string }
  /** Keyboard keys input.json remaps (virtual-key codes), on ready and after every change. */
  | { type: "inputMap"; remappedKeys: number[] }
  | { type: "icons"; reply: IconsReply }
  /** On ready and after every theme change. `skin: null` = the shell's own skin. */
  | { type: "skin"; shell: string; skin: SkinV1 | null; safe: boolean }
  | { type: "themeCode"; code: string }
  | { type: "themeError"; message: string }
  /** On ready and after every display change. */
  | { type: "display"; textScale: number; reduceMotion: boolean; lite: boolean }
  | { type: "weatherPlaces"; places: Place[] }
  | { type: "setupReply"; id: number; ok: true; result: unknown }
  | { type: "setupReply"; id: number; ok: false; message: string }
  | { type: "setupEvent"; event: SetupEvent }
  // ----- Wave 2b (frozen) -----
  | { type: "nowPlaying"; session: NowPlaying | null }
  | { type: "volume"; level: number; muted: boolean }
  /** Sixteen bands 0–255, at most 30 a second, only after `audioLevels {on: true}`. */
  | { type: "audioLevels"; bands: number[] }
  | { type: "radio"; reply: RadioReply }
  | { type: "visualiser"; reply: VisualiserReply }
  | { type: "catalog"; reply: CatalogReply }
  | { type: "helpSent"; url: string }
  | { type: "helpFailed"; message: string };

// ---- Weather places ----

export interface Country {
  code: string;
  name: string;
}

export interface Place {
  name: string;
  /** Region or state ("" if none). */
  region: string;
  country: string;
  latitude: number;
  longitude: number;
}

// ---- Feature A: icons (crates/core/src/icons/requests.rs) ----

export type IconPick =
  | { from: "bundled"; name: string }
  | { from: "file"; path: string }
  | { from: "program"; path: string };

export interface Crop {
  mode: "fit" | "fill";
  zoom: number;
  centerX: number;
  centerY: number;
}

export type TileBackground = { mode: "auto" } | { mode: "color"; color: string };
export type BrowseWant = "picture" | "program";

export type IconsRequest =
  | { action: "describe"; appId: string }
  | { action: "browse"; path?: string; want: BrowseWant }
  | { action: "preview"; appId: string; pick: IconPick; crop?: Crop }
  | { action: "set"; appId: string; pick: IconPick; crop?: Crop }
  | { action: "reset"; appId: string }
  | { action: "refresh"; appId?: string }
  | { action: "background"; appId: string; background: TileBackground };

export interface IconColors {
  background: string;
  foreground: string;
}

export interface FolderEntry {
  name: string;
  path: string;
  kind: "drive" | "usb" | "folder" | "picture" | "program";
}

export type IconsReply =
  | { kind: "tile"; appId: string; source: IconSource; background: TileBackground; autoColors: IconColors }
  | { kind: "folder"; path: string | null; parent: string | null; entries: FolderEntry[]; more: boolean }
  | { kind: "preview"; appId: string; image: string; colors: IconColors }
  | { kind: "done"; appId: string | null; message: string }
  | { kind: "failed"; appId: string | null; message: string };

// ---- The setup wizard ----

export type ComponentId =
  | "webview2" | "browser" | "stremioService" | "mpv" | "vacuumTube" | "backWhenTv" | "graphicsDriver";
export type InstallChoice = "webview2" | "helium" | "brave" | "chrome" | "stremioService" | "mpv" | "vacuumTube" | "backWhenTv";

export interface ComponentStatus {
  id: ComponentId;
  present: boolean;
  detail?: string;
  path?: string;
  downloadMb?: number;
  installers: InstallChoice[];
}

export type InputDeviceKind = "remote" | "gamepad" | "mouse";

export interface InputDevice {
  /** "keyboard", "xinput-0".."xinput-3", "mouse". */
  id: string;
  kind: InputDeviceKind;
  name: string;
}

export interface RawPress {
  deviceId: string;
  /** Opaque; sent back in saveInputMap: "key:<vk>", "hid:<page>:<usage>", or "a", "lb", "guide", "dpadUp"… */
  button: string;
  action: Action | null;
}

export type TestAction = "up" | "down" | "left" | "right" | "ok" | "back" | "home";

export interface SelfTestResult {
  appId: string;
  ok: boolean;
  message: string;
}

export type TvAccountStatus = { exists: boolean; name?: string };

export interface JellyfinServer {
  name: string;
  /** Base address, e.g. http://192.168.1.20:8096 (no trailing slash). */
  address: string;
}

export type SetupRequest =
  | { kind: "loadProgress" }
  | { kind: "saveProgress"; progress: unknown }
  | { kind: "setAdminCode"; code: string }
  | { kind: "systemCheck" }
  | { kind: "install"; installer: InstallChoice }
  | { kind: "openDriverHelp" }
  | { kind: "inputDevices" }
  | { kind: "inputTest"; on: boolean }
  | { kind: "saveInputMap"; deviceId: string; map: Partial<Record<TestAction, string>> }
  | { kind: "weatherCountries" }
  /** The larger towns of a country, or those matching `name`. */
  | { kind: "weatherPlaces"; country: string; name?: string }
  | { kind: "setWeatherPlace"; place: Place }
  | { kind: "setLook"; shell: string; textScale: number }
  | { kind: "tvAccount"; action: "status" | "openSettings" }
  | { kind: "selfTest"; appId: string }
  | { kind: "jellyfinDiscover" }
  | { kind: "jellyfinCheck"; address: string };

/** The result type for each request kind. */
export interface SetupResults {
  loadProgress: unknown;
  saveProgress: null;
  setAdminCode: null;
  systemCheck: ComponentStatus[];
  install: { ok: boolean; message: string };
  openDriverHelp: null;
  inputDevices: InputDevice[];
  inputTest: null;
  saveInputMap: null;
  weatherCountries: Country[];
  weatherPlaces: Place[];
  setWeatherPlace: null;
  setLook: null;
  tvAccount: TvAccountStatus;
  selfTest: SelfTestResult;
  jellyfinDiscover: JellyfinServer[];
  jellyfinCheck: { ok: true; server: JellyfinServer } | { ok: false; message: string };
}

export type InstallStage = "downloading" | "checking" | "installing" | "done" | "failed";

export type SetupEvent =
  | { kind: "installProgress"; installer: InstallChoice; stage: InstallStage; message: string }
  | { kind: "rawPress"; press: RawPress }
  | { kind: "devicesChanged"; devices: InputDevice[] };

// ---- Wave 2b: media, radio, app finder ----

/** The visualizer (16 December 2026): each number 0–255, about 30 a second while listening. */
export type VisualiserReply =
  | { kind: "levels"; levels: { bands: number[]; bass: number; mid: number; high: number; beat: number } }
  | { kind: "failed"; message: string };

export type MediaRequest =
  | { action: "playPause" | "play" | "pause" | "next" | "previous" | "stop" }
  | { action: "seek"; ms: number };

export interface NowPlaying {
  app?: string;
  title?: string;
  artist?: string;
  playing: boolean;
  canSeek: boolean;
  positionMs?: number;
  durationMs?: number;
}

export type RadioRequest =
  | { action: "search"; query?: string; country?: string; tag?: string }
  | { action: "play"; stationUuid: string }
  | { action: "stop" }
  | { action: "favourite"; stationUuid: string; on: boolean };

export interface Station {
  stationUuid: string;
  name: string;
  urlResolved: string;
  favicon: string;
  country: string;
  /** Comma-separated. */
  tags: string;
  favourite: boolean;
}

export type RadioReply =
  | { kind: "results"; stations: Station[] }
  | { kind: "state"; station: Station | null; playing: boolean }
  | { kind: "failed"; message: string };

export type CatalogRequest =
  | { action: "categories" }
  | { action: "search"; query: string; category?: string }
  | { action: "add"; entryId: string; rowId: string }
  | { action: "install"; entryId: string; rowId?: string; name?: string }
  | { action: "packages"; query: string };

/** A package in the Windows app store (winget's own source or the Microsoft Store). */
export interface Package {
  name: string;
  id: string;
  version?: string | null;
  source: "winget" | "msstore";
}

export interface CatalogEntry {
  id: string;
  name: string;
  kind: "website" | "windowsApp";
  url?: string;
  winget?: string;
  github?: { repo: string; assetPattern: string; tagPrefix?: string };
  checks: ("signed" | "sha256")[];
  remoteFriendly: boolean;
  signIn: boolean;
  region?: string;
  about: string;
  category: string;
}

export type CatalogReply =
  | { kind: "categories"; categories: string[] }
  | { kind: "results"; entries: CatalogEntry[] }
  | { kind: "progress"; entryId: string; stage: InstallStage; message: string }
  | { kind: "done"; entryId: string; appId?: string; message: string }
  | { kind: "failed"; entryId?: string; message: string }
  | { kind: "packages"; query: string; packages: Package[]; message?: string };

// ---- App registry (crates/core/src/apps.rs, docs/contracts.md §1) ----

export type BrowserChoice = "auto" | "edge" | "chrome" | "brave" | "firefox" | "helium" | "librewolf" | "waterfox";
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
  /** Wave 2b: Home hides the app instead of closing it. */
  keepOpen?: boolean;
  /** Wave 2b: started hidden at sign-in. */
  startHidden?: boolean;
}

export interface RowsFile {
  schema: number;
  rows: { id: string; title: string; apps: string[] }[];
}
