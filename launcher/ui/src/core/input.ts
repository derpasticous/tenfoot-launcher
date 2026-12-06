// Keyboard keys to the plan §4.6 actions. Remotes that act as keyboards send
// these keys; the daemon sends the rest as `input` messages.

import type { Action } from "./protocol";

const KEYS: Record<string, Action> = {
  ArrowUp: "up",
  ArrowDown: "down",
  ArrowLeft: "left",
  ArrowRight: "right",
  Enter: "ok",
  " ": "ok",
  Escape: "back",
  Backspace: "back",
  BrowserBack: "back",
  Home: "home",
  BrowserHome: "home",
  ContextMenu: "menu",
  PageUp: "rowPrev",
  PageDown: "rowNext",
  MediaPlayPause: "playPause",
  MediaStop: "stop",
  MediaFastForward: "fastForward",
  MediaRewind: "rewind",
};

/**
 * Windows virtual-key codes the daemon remaps through input.json. The daemon
 * sends the remapped action as an `input` message, so the UI must not also
 * give the key its own meaning.
 */
let remapped = new Set<number>();

/**
 * For the daemon bridge: the keys input.json remaps (Windows VK codes, which
 * WebView2 reports as KeyboardEvent.keyCode).
 * TODO(protocol): the source is a daemon message carrying input.json's
 * keyboard entries; until it exists nothing calls this and no key is skipped.
 */
export function setRemappedKeys(vks: readonly number[]): void {
  remapped = new Set(vks);
}

/** The action for a key press, or null if the key is not one of ours. */
export function actionForKey(event: KeyboardEvent): Action | null {
  if (event.altKey || event.ctrlKey || event.metaKey) return null;
  // keyCode is deprecated but is the only field that carries the VK code.
  if (remapped.size > 0 && remapped.has(event.keyCode)) return null;
  const target = event.target as HTMLElement | null;
  // Typing in a text field keeps Space and Backspace.
  if (target?.closest("input, textarea") && (event.key === " " || event.key === "Backspace")) return null;
  if (/^[0-9]$/.test(event.key)) return `digit${event.key}` as Action;
  return KEYS[event.key] ?? null;
}
