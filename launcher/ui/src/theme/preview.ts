// Live previews: the settings screen shows a copy of the home screen in a
// frame (`?shell=<id>&preview=1`), which is inert (no focus, no clicks) and
// shows whatever skin the settings screen posts to it. A frame keeps the
// preview's focus handling and data apart from the real screen.

import type { SkinV1 } from "../core/skin";

/** Frame -> settings: ready for a skin. */
export const PREVIEW_READY = "tvl-preview-ready";
/** Settings -> frame: `{ type, skin }`. */
export const PREVIEW_SKIN = "tvl-preview-skin";

export function isPreviewFrame(): boolean {
  return window.parent !== window && new URLSearchParams(location.search).get("preview") === "1";
}

/** The address of a preview frame for a shell, keeping Lite mode and reduced motion. */
export function previewUrl(shellId: string, display: { lite: boolean; reduceMotion: boolean; textScale: number }): string {
  const q = new URLSearchParams({ shell: shellId, preview: "1" });
  if (display.lite) q.set("lite", "1");
  if (display.reduceMotion) q.set("reduceMotion", "1");
  if (display.textScale !== 1) q.set("text", String(display.textScale));
  return `${location.pathname}?${q}`;
}

export function postPreviewSkin(frame: HTMLIFrameElement | null, skin: SkinV1): void {
  frame?.contentWindow?.postMessage({ type: PREVIEW_SKIN, skin }, location.origin);
}
