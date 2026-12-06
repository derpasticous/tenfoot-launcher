// Talks to the Tauri side when running in the spike window, and falls back to
// URL parameters and an in-page log when the page runs in a plain browser
// (the Playwright picture check).

import { invoke } from "@tauri-apps/api/core";
import { parseTheme, type ThemeId } from "./themes";

export interface SpikeConfig {
  autotour: boolean;
  lite: boolean;
  overlay: boolean;
  layout: "grid" | "rows";
  screenshot: boolean;
  theme: ThemeId;
}

const SCREENSHOT_FRAMES = 120;

/** In screenshot mode: waits for about 120 drawn frames, then tells the window to take its picture. */
export function signalScreenshotReady(): void {
  let frames = 0;
  const tick = () => {
    frames += 1;
    if (frames < SCREENSHOT_FRAMES) {
      requestAnimationFrame(tick);
    } else if (inTauri) {
      void invoke("screenshot_ready");
    }
  };
  requestAnimationFrame(tick);
}

interface BrowserLog {
  spikeLog?: string[];
}

const inTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

export async function loadConfig(): Promise<SpikeConfig> {
  const params = new URLSearchParams(window.location.search);
  const overlay = params.get("overlay") !== "0";
  if (inTauri) {
    const fromApp = await invoke<{ autotour: boolean; lite: boolean; rows: boolean; screenshot: boolean; theme: string }>("config");
    return {
      autotour: fromApp.autotour,
      lite: fromApp.lite,
      overlay: overlay && !fromApp.screenshot,
      layout: fromApp.rows ? "rows" : "grid",
      screenshot: fromApp.screenshot,
      theme: parseTheme(fromApp.theme),
    };
  }
  return {
    autotour: params.get("tour") === "1",
    lite: params.get("lite") === "1",
    overlay,
    layout: params.get("layout") === "rows" ? "rows" : "grid",
    screenshot: false,
    theme: parseTheme(params.get("theme")),
  };
}

export async function record(entry: Record<string, unknown>): Promise<void> {
  const line = JSON.stringify({ time: new Date().toISOString(), ...entry });
  if (inTauri) {
    await invoke("record", { line });
    return;
  }
  const holder = window as unknown as BrowserLog;
  holder.spikeLog = [...(holder.spikeLog ?? []), line];
}
