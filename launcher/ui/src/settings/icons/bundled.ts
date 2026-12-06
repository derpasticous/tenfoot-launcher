// The bundled icon set (resources/icons/*.svg), bundled into the UI too so
// the picker shows it without asking the daemon. Names and labels mirror
// crates/core/src/icons/bundled.rs (ICONS); the daemon checks every name.

const files = import.meta.glob("../../../../../resources/icons/*.svg", {
  query: "?url",
  import: "default",
  eager: true,
}) as Record<string, string>;

export interface BundledIcon {
  name: string;
  label: string;
  url: string;
}

const LABELS: [name: string, label: string][] = [
  ["tv", "TV"],
  ["film", "Films"],
  ["music", "Music"],
  ["radio", "Radio"],
  ["game", "Games"],
  ["web", "Web"],
  ["news", "News"],
  ["photos", "Photos"],
  ["weather", "Weather"],
  ["book", "Reading"],
  ["chat", "Calls"],
  ["sport", "Sport"],
  ["folder", "Files"],
  ["settings", "Settings"],
];

export function bundledUrl(name: string): string | undefined {
  const key = Object.keys(files).find((path) => path.endsWith(`/${name}.svg`));
  return key ? files[key] : undefined;
}

/** The set in the order the grid shows it; icons whose file is missing are left out. */
export const BUNDLED: BundledIcon[] = LABELS.flatMap(([name, label]) => {
  const url = bundledUrl(name);
  return url ? [{ name, label, url }] : [];
});
