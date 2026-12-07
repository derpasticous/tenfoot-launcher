// TypeScript mirror of crates/core/src/skin.rs (docs/contracts.md §2), and the
// one function that turns a skin into CSS variables. The Rust test
// `css_variable_names` pins the same names.

export interface SkinV1 {
  version: 1;
  name: string;
  shell: string;
  colors: {
    background: string;
    surface: string;
    surfaceStrong: string;
    text: string;
    textMuted: string;
    accent: string;
    onAccent: string;
    focus: string;
    focusInner: string;
    scrim: string;
    warning: string;
  };
  fonts: { body: string; display: string };
  textScale: number;
  radii: { tile: number; card: number; dock: number };
  /** `ref`: "none" (background colour only), "bundled:<id>", "pack:<file>" or "user:<file>". */
  wallpaper: { ref: string; accent: "auto" | "manual" };
  sounds?: { enabled: boolean; pack?: string };
  motion: { focusMs: number; screenMs: number; focusScale: number; shadows: boolean };
  shellTokens?: Record<string, string>;
}

const kebab = (name: string) => name.replace(/[A-Z]/g, (c) => `-${c.toLowerCase()}`);

export function skinToCssVariables(skin: SkinV1): [string, string][] {
  const vars: [string, string][] = Object.entries(skin.colors).map(([role, value]) => [
    `--color-${kebab(role)}`,
    value,
  ]);
  const family = (name: string) => `"${name}", system-ui, sans-serif`;
  const rem = (n: number) => `${n}rem`;
  vars.push(
    ["--font-body", family(skin.fonts.body)],
    ["--font-display", family(skin.fonts.display)],
    ["--text-scale", String(skin.textScale)],
    ["--radius-tile", rem(skin.radii.tile)],
    ["--radius-card", rem(skin.radii.card)],
    ["--radius-dock", rem(skin.radii.dock)],
    ["--motion-focus", `${skin.motion.focusMs}ms`],
    ["--motion-screen", `${skin.motion.screenMs}ms`],
    ["--focus-scale", String(skin.motion.focusScale)],
    ["--shadow-opacity-focused", skin.motion.shadows ? "1" : "0"],
  );
  for (const [name, value] of Object.entries(skin.shellTokens ?? {})) {
    vars.push([`--shell-${skin.shell}-${kebab(name)}`, value]);
  }
  return vars;
}
