// The built-in themes of spike 0.1. A theme is only a set of token values in
// theme/tokens.css, selected by the data-theme attribute (plan §4.8).

export type ThemeId = "calm" | "console" | "desktop" | "sunset";

const THEMES: Array<{ id: ThemeId; name: string }> = [
  { id: "calm", name: "Calm" },
  { id: "console", name: "Console 2001" },
  { id: "desktop", name: "Desktop 2001" },
  { id: "sunset", name: "Sunset" },
];

export function nextTheme(current: ThemeId): ThemeId {
  const index = THEMES.findIndex((t) => t.id === current);
  return THEMES[(index + 1) % THEMES.length].id;
}

export function themeName(id: ThemeId): string {
  return THEMES.find((t) => t.id === id)?.name ?? id;
}

export function parseTheme(value: string | null | undefined): ThemeId {
  return THEMES.find((t) => t.id === value)?.id ?? "calm";
}
