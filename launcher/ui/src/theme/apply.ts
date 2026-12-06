// Writes the active skin and the device's display settings onto <html>
// (plan §4.8 hot reload: variables are replaced without a restart).
// Owned by the theme agent from Wave 2.

import type { DisplaySettings } from "../core/data/types";
import { skinToCssVariables, type SkinV1 } from "../core/skin";

let applied: string[] = [];

export function applySkin(skin: SkinV1): void {
  const root = document.documentElement;
  for (const name of applied) root.style.removeProperty(name);
  const vars = skinToCssVariables(skin);
  for (const [name, value] of vars) root.style.setProperty(name, value);
  applied = vars.map(([name]) => name);
  root.dataset.shell = skin.shell;
}

export function applyDisplay(display: DisplaySettings): void {
  const root = document.documentElement;
  root.dataset.mode = display.lite ? "lite" : "full";
  root.dataset.motion = display.reduceMotion ? "reduce" : "normal";
  root.style.setProperty("--user-text-scale", String(display.textScale));
}
