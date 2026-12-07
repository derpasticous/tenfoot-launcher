// The skin rules of SkinV1::validate (crates/core/src/skin.rs), for the mock
// theme adapter and for checking a draft before it is sent. The daemon checks
// again with the Rust code; this copy only gives the same plain answers sooner.

import type { SkinV1 } from "../core/skin";
import { shells } from "../shells/registry";
import { isHexColour } from "./colour";

const ROLES = [
  "background", "surface", "surfaceStrong", "text", "textMuted", "accent",
  "onAccent", "focus", "focusInner", "scrim", "warning",
] as const;

const between = (n: unknown, lo: number, hi: number) => typeof n === "number" && Number.isFinite(n) && n >= lo && n <= hi;

export function validateSkin(skin: SkinV1): string[] {
  const p: string[] = [];
  if (!skin || typeof skin !== "object") return ["the theme is empty"];
  if (skin.version !== 1) p.push(`this skin is version ${String(skin.version)}; this launcher reads version 1`);
  const name = typeof skin.name === "string" ? skin.name.trim() : "";
  if (name.length === 0 || [...name].length > 40) p.push("the skin name must have 1 to 40 characters");
  const shell = shells.find((s) => s.id === skin.shell);
  if (!shell) p.push(`this launcher has no look called "${String(skin.shell)}"`);
  for (const role of ROLES) {
    if (typeof skin.colors?.[role] !== "string" || !isHexColour(skin.colors[role])) p.push(`the ${role} colour is not a #rrggbb colour`);
  }
  for (const key of ["body", "display"] as const) {
    const font = skin.fonts?.[key];
    if (typeof font !== "string" || !/^[A-Za-z0-9 -]{1,40}$/.test(font)) p.push(`the ${key} font name is not allowed`);
  }
  if (!between(skin.textScale, 1, 2)) p.push("text scale must be between 1.0 and 2.0");
  for (const key of ["tile", "card", "dock"] as const) {
    if (!between(skin.radii?.[key], 0, 4)) p.push(`the ${key} corner radius must be 0 to 4 rem`);
  }
  const ref = skin.wallpaper?.ref;
  // "none": the shell draws no picture (Big and Clear).
  const refOk = ref === "none" || (typeof ref === "string" && /^(bundled|pack|user):[^\\:]{1,120}$/.test(ref) && !ref.includes("..") && !ref.includes(":/"));
  if (!refOk) p.push(`wallpaper "${String(ref)}" must be none, bundled:<id>, pack:<file> or user:<file>`);
  if (!between(skin.motion?.focusMs, 0, 150)) p.push("focus movement may take at most 150 ms");
  if (!between(skin.motion?.screenMs, 0, 200)) p.push("screen changes may take at most 200 ms");
  if (!between(skin.motion?.focusScale, 1, 1.06)) p.push("the focused tile may grow by at most 6 %");
  const tokens = Object.entries(skin.shellTokens ?? {});
  if (tokens.length > 64) p.push("at most 64 shell tokens");
  for (const [token, value] of tokens) {
    if (!shell?.tokens.includes(token)) p.push(`shell ${String(skin.shell)} has no token called "${token}"`);
    else if (!(isHexColour(value) || /^\d*\.?\d+(rem|%|ms)?$/.test(value))) p.push(`token ${token}: "${value}" is not a colour or size`);
  }
  return p;
}
