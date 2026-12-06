// Colour arithmetic for the colour editor: WCAG contrast (the same rules as
// SkinV1::contrast_warnings in crates/core/src/skin.rs) and lighter/darker steps.
// No colour values live here; they come from the skin or from tokens.css.

import type { SkinV1 } from "../core/skin";

export type ColourRole = keyof SkinV1["colors"];

const HEX = /^#([0-9a-f]{6}|[0-9a-f]{8})$/i;

export function isHexColour(text: string): boolean {
  return HEX.test(text.trim());
}

function channels(hex: string): [number, number, number] {
  const h = hex.trim().slice(1);
  return [0, 2, 4].map((i) => parseInt(h.slice(i, i + 2), 16)) as [number, number, number];
}

/** The `aa` part of `#rrggbbaa`, or "". */
export function alphaSuffix(hex: string): string {
  const h = hex.trim();
  return h.length === 9 ? h.slice(7) : "";
}

function toHex(rgb: number[], alpha = ""): string {
  return `#${rgb.map((c) => Math.round(Math.min(255, Math.max(0, c))).toString(16).padStart(2, "0")).join("")}${alpha}`;
}

/** WCAG 2 relative luminance (alpha ignored, as in the Rust check). */
export function luminance(hex: string): number {
  const lin = (c: number) => {
    const s = c / 255;
    return s <= 0.03928 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4;
  };
  const [r, g, b] = channels(hex);
  return 0.2126 * lin(r) + 0.7152 * lin(g) + 0.0722 * lin(b);
}

export function contrast(a: string, b: string): number {
  const [hi, lo] = [luminance(a), luminance(b)].sort((x, y) => y - x);
  return (hi + 0.05) / (lo + 0.05);
}

export interface ContrastWarning {
  foreground: ColourRole;
  background: ColourRole;
  ratio: number;
  needed: number;
  /** Plain words for the TV. */
  message: string;
}

/** The pairs SkinV1::contrast_warnings checks, with the same limits. */
export const CONTRAST_PAIRS: { fg: ColourRole; bg: ColourRole; needed: number; what: string }[] = [
  { fg: "text", bg: "background", needed: 7, what: "Text on the background" },
  { fg: "textMuted", bg: "background", needed: 4.5, what: "Quiet text on the background" },
  { fg: "onAccent", bg: "accent", needed: 4.5, what: "Text on the highlight colour" },
  { fg: "focus", bg: "focusInner", needed: 3, what: "The focus outline against its inner ring" },
];

/** Warnings only: the editor shows them and never blocks saving. */
export function contrastWarnings(skin: SkinV1): ContrastWarning[] {
  const c = skin.colors;
  return CONTRAST_PAIRS.flatMap(({ fg, bg, needed, what }) => {
    const ratio = contrast(c[fg], c[bg]);
    if (ratio >= needed) return [];
    const shown = Math.floor(ratio * 10) / 10;
    return [{ foreground: fg, background: bg, ratio, needed, message: `${what} is hard to read (${shown} to 1; it needs ${needed} to 1).` }];
  });
}

/** One step lighter (`step` > 0) or darker (`step` < 0) in HSL lightness, keeping alpha. */
export function adjustLightness(hex: string, step: number): string {
  const [r, g, b] = channels(hex).map((c) => c / 255);
  const max = Math.max(r, g, b);
  const min = Math.min(r, g, b);
  let l = (max + min) / 2;
  const d = max - min;
  const s = d === 0 ? 0 : d / (1 - Math.abs(2 * l - 1));
  let h = 0;
  if (d !== 0) {
    if (max === r) h = ((g - b) / d) % 6;
    else if (max === g) h = (b - r) / d + 2;
    else h = (r - g) / d + 4;
    h *= 60;
  }
  l = Math.min(1, Math.max(0, l + step));
  const c = (1 - Math.abs(2 * l - 1)) * s;
  const x = c * (1 - Math.abs(((h / 60) % 2) - 1));
  const m = l - c / 2;
  const sector = Math.floor(((h % 360) + 360) % 360 / 60);
  const [r1, g1, b1] = [
    [c, x, 0],
    [x, c, 0],
    [0, c, x],
    [0, x, c],
    [x, 0, c],
    [c, 0, x],
  ][sector];
  return toHex([(r1 + m) * 255, (g1 + m) * 255, (b1 + m) * 255], alphaSuffix(hex));
}

/** Puts `picked` (opaque) in place of `current`, keeping current's transparency. */
export function withAlphaOf(picked: string, current: string): string {
  return toHex(channels(picked), alphaSuffix(current));
}
