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

/** The action for a key press, or null if the key is not one of ours. */
export function actionForKey(event: KeyboardEvent): Action | null {
  if (event.altKey || event.ctrlKey || event.metaKey) return null;
  const target = event.target as HTMLElement | null;
  // Typing in a text field keeps Space and Backspace.
  if (target?.closest("input, textarea") && (event.key === " " || event.key === "Backspace")) return null;
  if (/^[0-9]$/.test(event.key)) return `digit${event.key}` as Action;
  return KEYS[event.key] ?? null;
}
