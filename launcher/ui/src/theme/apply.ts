// Writes the active skin and the device's display settings onto <html>
// (plan §4.8 hot reload: variables are replaced without a restart).
//
// Which skin is active:
// 1. inside a preview frame (?preview=1): the skin the settings screen sends;
// 2. safe theme mode (?safe=1, or a `themeReset` from the daemon): the
//    shell's own skin, whatever else was chosen;
// 3. the owner's skin for this shell (theme adapter), if any;
// 4. the shell's own skin, which App passes to applySkin().

import type { DisplaySettings } from "../core/data/types";
import { setActiveShell } from "../core/activeShell";
import { createStore, stores } from "../core/data/store";
import { link } from "../core/link";
import { skinToCssVariables, type SkinV1 } from "../core/skin";
import { themeAdapter } from "./adapter";
import { PREVIEW_READY, PREVIEW_SKIN, isPreviewFrame } from "./preview";
import { loadWallpaper } from "./wallpaper";

export interface ThemeState {
  /** The active shell's own skin, from App. */
  shellDefault: SkinV1 | null;
  /** The owner's saved skin, or null for the shell's own. */
  userSkin: SkinV1 | null;
  /** Safe theme mode for this session. */
  safe: boolean;
  /** Inside a preview frame only: the skin to show. */
  preview: SkinV1 | null;
}

const query = new URLSearchParams(location.search);

export const themeState = createStore<ThemeState>({
  shellDefault: null,
  userSkin: null,
  safe: query.get("safe") === "1",
  preview: null,
});

function update(change: Partial<ThemeState>): void {
  themeState.set({ ...themeState.get(), ...change });
}

/** The skin on screen now, or null before App has passed one in. */
export function activeSkin(state: ThemeState = themeState.get()): SkinV1 | null {
  const base = state.shellDefault;
  if (!base) return null;
  if (state.preview) return state.preview;
  if (state.safe) return base;
  if (state.userSkin && state.userSkin.shell === base.shell) return state.userSkin;
  return base;
}

let applied: string[] = [];
let appliedSkin: SkinV1 | null = null;
let cancelWallpaper = () => {};

function write(skin: SkinV1): void {
  if (skin === appliedSkin) return;
  const root = document.documentElement;
  for (const name of applied) root.style.removeProperty(name);
  const vars = skinToCssVariables(skin);
  for (const [name, value] of vars) root.style.setProperty(name, value);
  applied = vars.map(([name]) => name);
  root.dataset.shell = skin.shell;
  stores.skinTextScale.set(skin.textScale);

  if (appliedSkin?.wallpaper.ref !== skin.wallpaper.ref) {
    cancelWallpaper();
    root.style.setProperty("--wallpaper-image", "var(--wallpaper-fallback)");
    cancelWallpaper = loadWallpaper(skin.wallpaper.ref, (css) => root.style.setProperty("--wallpaper-image", css));
  }
  appliedSkin = skin;
}

function render(): void {
  const skin = activeSkin();
  if (skin) write(skin);
}

let started = false;

/** Listens for the daemon and the owner's skin, once. */
function start(): void {
  if (started) return;
  started = true;
  themeState.subscribe(render);
  if (isPreviewFrame()) return;
  link().onMessage((m) => {
    // The daemon reset the skin (three failed starts, test T8): shell default now.
    if (m.type === "themeReset") update({ userSkin: null, safe: true });
    // The active shell and the owner's skin (null: the shell's own), on ready and after every change.
    if (m.type === "skin") {
      update({ userSkin: m.skin, safe: m.safe });
      setActiveShell(m.shell);
    }
  });
  if (!themeState.get().safe) {
    themeAdapter()
      .current()
      .then((skin) => {
        if (!themeState.get().safe) update({ userSkin: skin });
      })
      .catch(() => {});
  }
}

/** App calls this with the active shell's own skin. */
export function applySkin(skin: SkinV1): void {
  start();
  update({ shellDefault: skin });
  render();
}

/** After the owner saved a skin (or null: back to the shell's own). Leaves safe mode. */
export function setUserSkin(skin: SkinV1 | null): void {
  update({ userSkin: skin, safe: false });
}

/** Windows' "Show animations" switch (and any OS reduced-motion setting) counts as "No movement". */
const osReducedMotion = typeof matchMedia === "function" ? matchMedia("(prefers-reduced-motion: reduce)") : null;
let lastDisplay: DisplaySettings | null = null;
osReducedMotion?.addEventListener("change", () => {
  if (lastDisplay) applyDisplay(lastDisplay);
});

export function applyDisplay(display: DisplaySettings): void {
  lastDisplay = display;
  const root = document.documentElement;
  root.dataset.mode = display.lite ? "lite" : "full";
  root.dataset.motion = display.reduceMotion || osReducedMotion?.matches ? "reduce" : "normal";
  root.style.setProperty("--user-text-scale", String(display.textScale));
}

// A preview frame shows whatever skin the settings screen sends it, and says
// when it is ready for one.
if (isPreviewFrame()) {
  document.documentElement.dataset.preview = "1";
  // The frame's own focus handling must never pull the keyboard away from the
  // settings screen (`inert` alone does not stop element.focus() in Chromium).
  HTMLElement.prototype.focus = function focusDisabledInPreview() {};
  window.addEventListener("message", (event) => {
    if (event.origin !== location.origin || event.source !== window.parent) return;
    const data = event.data as { type?: string; skin?: SkinV1 };
    if (data?.type === PREVIEW_SKIN && data.skin && typeof data.skin === "object") update({ preview: data.skin });
  });
  window.parent.postMessage({ type: PREVIEW_READY }, location.origin);
}
