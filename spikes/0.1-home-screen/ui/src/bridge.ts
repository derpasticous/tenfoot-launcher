// Talks to the Tauri side when running in the spike window, and falls back to
// URL parameters and an in-page log when the page runs in a plain browser
// (the Playwright picture check).

import { invoke } from "@tauri-apps/api/core";

export interface SpikeConfig {
  autotour: boolean;
  lite: boolean;
  overlay: boolean;
  layout: "grid" | "rows";
}

interface BrowserLog {
  spikeLog?: string[];
}

const inTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

export async function loadConfig(): Promise<SpikeConfig> {
  const params = new URLSearchParams(window.location.search);
  const overlay = params.get("overlay") !== "0";
  if (inTauri) {
    const fromApp = await invoke<{ autotour: boolean; lite: boolean; rows: boolean }>("config");
    return { autotour: fromApp.autotour, lite: fromApp.lite, overlay, layout: fromApp.rows ? "rows" : "grid" };
  }
  return {
    autotour: params.get("tour") === "1",
    lite: params.get("lite") === "1",
    overlay,
    layout: params.get("layout") === "rows" ? "rows" : "grid",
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
