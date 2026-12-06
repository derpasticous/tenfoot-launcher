// Messages the setup wizard needs that docs/contracts.md §4 does not have yet.
// PROPOSED, not frozen: the lead moves these into core/protocol.ts and
// crates/core/src/protocol.rs between waves. Until then api.ts sends them
// through the normal daemon link with one cast at the boundary.
//
// One envelope each way, so the frozen unions only gain three members:
//   UI → daemon   { type: "setup", id, request: SetupRequest }
//   daemon → UI   { type: "setupReply", id, ok: true, result } | { ..., ok: false, message }
//                 { type: "setupEvent", event: SetupEvent }
// Everything else the wizard does uses messages that already exist:
// saveApp, launch, home, autolaunch (status / enable / disable / openSignInSettings).

import type { Action } from "../core/protocol";

/** What the system check looks for. The daemon runs scripts/setup/ to install. */
export type ComponentId =
  | "webview2"
  | "browser"
  | "stremioService"
  | "mpv"
  | "vacuumTube"
  | "backWhenTv"
  | "graphicsDriver";
/** Which installer the daemon runs for a component (browser has two). */
export type InstallChoice = "webview2" | "brave" | "chrome" | "stremioService" | "mpv" | "vacuumTube" | "backWhenTv";

export interface ComponentStatus {
  id: ComponentId;
  present: boolean;
  /** "Brave 1.100", "WebView2 131.0" ... for the carer. */
  detail?: string;
  /** The program's full path when present (VacuumTube: the tile's launch.command). */
  path?: string;
  /** Download size in MB, shown before installing (the Wyse's drive is small). */
  downloadMb?: number;
  /** Installers the daemon offers. Empty: instructions only (the graphics driver). */
  installers: InstallChoice[];
}

export type InputDeviceKind = "remote" | "gamepad" | "mouse";

export interface InputDevice {
  /** "keyboard" for every keyboard-like remote, "xinput-0".."xinput-3", "mouse". */
  id: string;
  kind: InputDeviceKind;
  name: string;
}

/** A button press seen while the input test is on. */
export interface RawPress {
  deviceId: string;
  /** Key code ("ArrowUp", "KeyK") or gamepad button ("dpadUp", "a", "guide"). */
  button: string;
  /** What the button does today, or null if it does nothing. */
  action: Action | null;
}

/** Button → action overrides for one device; saved in config.json `inputMap`. */
export type InputMap = Partial<Record<TestAction, string>>;
export type TestAction = "up" | "down" | "left" | "right" | "ok" | "back" | "home";

export interface Country {
  code: string;
  name: string;
}

export interface Place {
  name: string;
  /** Region or state, to tell places with the same name apart. */
  region: string;
  country: string;
  latitude: number;
  longitude: number;
}

export interface SelfTestResult {
  appId: string;
  ok: boolean;
  /** Plain words: "Opened and came back" or what went wrong. */
  message: string;
}

export type TvAccountStatus = { exists: boolean; name?: string };

/** A Jellyfin server: found on the network (UDP 7359 discovery) or typed in. */
export interface JellyfinServer {
  name: string;
  /** Base address, e.g. http://192.168.1.20:8096 (no trailing slash). */
  address: string;
}

export type SetupRequest =
  | { kind: "loadProgress" }
  | { kind: "saveProgress"; progress: unknown }
  /** The daemon hashes the code into config.json adminCodeHash; the UI never stores it. */
  | { kind: "setAdminCode"; code: string }
  | { kind: "systemCheck" }
  /** Runs scripts/setup/<installer>; progress arrives as setupEvent installProgress. */
  | { kind: "install"; installer: InstallChoice }
  /** Opens the AMD/Windows Update page for the graphics driver (no silent install). */
  | { kind: "openDriverHelp" }
  | { kind: "inputDevices" }
  /** While on, the daemon sends setupEvent rawPress instead of `input` for gamepads. */
  | { kind: "inputTest"; on: boolean }
  | { kind: "saveInputMap"; deviceId: string; map: InputMap }
  | { kind: "weatherCountries" }
  /** The larger towns of one country (geocoding, fetched by the daemon). */
  | { kind: "weatherPlaces"; country: string }
  | { kind: "setWeatherPlace"; place: Place }
  /** Active shell and the owner's text size (config.json activeShell, display). */
  | { kind: "setLook"; shell: string; textScale: number }
  | { kind: "tvAccount"; action: "status" | "openSettings" }
  /** Launch the app, wait for its window, press Home, check the launcher is back. */
  | { kind: "selfTest"; appId: string }
  /**
   * Jellyfin servers on the home network: the daemon broadcasts
   * "who is JellyfinServer?" to UDP 7359 and collects the JSON answers
   * ({Address, Id, Name}) for about two seconds.
   */
  | { kind: "jellyfinDiscover" }
  /** The daemon fetches <address>/System/Info/Public to check a typed address. */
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

export type SetupUiMessage = { type: "setup"; id: number; request: SetupRequest };

export type SetupDaemonMessage =
  | { type: "setupReply"; id: number; ok: true; result: unknown }
  | { type: "setupReply"; id: number; ok: false; message: string }
  | { type: "setupEvent"; event: SetupEvent };
