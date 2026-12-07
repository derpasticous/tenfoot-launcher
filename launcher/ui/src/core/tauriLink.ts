// The daemon link inside the Tauri window: JSON lines over
// \\.\pipe\tv-launcher-ui, through the thin bridge in launcher/src-tauri
// (bridge.rs). Also the window's read-only data commands (home.rs): rows,
// weather, app files and the admin code check. In a plain browser (preview,
// npm run shots) none of this runs: main.tsx uses the mock link and sample data.

import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { stores } from "./data/store";
import { setRemappedKeys } from "./input";
import type { Row, Weather } from "./data/types";
import type { DaemonLink } from "./link";
import type { AppEntry, DaemonMessage } from "./protocol";

export const inTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

export function createTauriLink(): DaemonLink {
  const listeners = new Set<(m: DaemonMessage) => void>();
  void listen<DaemonMessage>("daemon-message", (event) => {
    const m = event.payload;
    // Keys input.json remaps arrive as `input` actions; the UI must not act on them twice.
    if (m.type === "inputMap") setRemappedKeys(m.remappedKeys);
    // A plain sentence for the TV (something that did not work); shells show it.
    if (m.type === "notice") stores.notice.set(m.message);
    for (const l of listeners) l(m);
  });
  return {
    send(message) {
      // A message the bridge refuses is a programming error; the daemon is never blocked by it.
      invoke("daemon_send", { message }).catch((e: unknown) => console.warn("daemon_send", e));
    },
    onMessage(listener) {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
  };
}

export interface HomeData {
  rows: Row[];
  shell: string;
  lite: boolean;
  reduceMotion: boolean;
  /** Started with --safe-theme: use the default shell and skin. */
  safeTheme: boolean;
  /** Started with --setup (the installer's last page): open the setup wizard. */
  setup: boolean;
  broken: string[];
}

/** Reads rows and display settings from the config folder into the stores. */
export async function loadHomeIntoStores(): Promise<HomeData | null> {
  try {
    const home = await invoke<HomeData>("load_home");
    stores.rows.set(home.rows);
    const display = stores.display.get();
    stores.display.set({ ...display, lite: home.lite, reduceMotion: home.reduceMotion });
    return home;
  } catch (e) {
    console.warn("load_home", e);
    return null;
  }
}

/** Answers from weather.json unless 30 minutes have passed; keeps the old card when it fails. */
export async function refreshWeatherIntoStore(): Promise<void> {
  try {
    const weather = await invoke<Weather | null>("refresh_weather");
    if (weather) stores.weather.set(weather);
  } catch (e) {
    console.warn("refresh_weather", e);
  }
}

export interface AdminCheck {
  ok: boolean;
  /** No code has been set yet. */
  unset: boolean;
}

/** In the browser preview the code is 1234. */
export function checkAdminCode(code: string): Promise<AdminCheck> {
  if (!inTauri) return Promise.resolve({ ok: code === "1234", unset: false });
  return invoke<AdminCheck>("check_admin_code", { code });
}

const previewApps: AppEntry[] = [
  { schema: 1, id: "stremio", name: "Stremio", launch: { kind: "program", command: "stremio.exe" } },
  { schema: 1, id: "youtube", name: "YouTube", launch: { kind: "website", url: "https://www.youtube.com/tv" }, fullscreen: "sendF11" },
];

export function loadApps(): Promise<AppEntry[]> {
  if (!inTauri) return Promise.resolve(previewApps);
  return invoke<AppEntry[]>("load_apps");
}
