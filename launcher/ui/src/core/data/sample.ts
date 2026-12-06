// Sample data for the browser preview and the picture check, loaded only when
// there is no daemon. Colours are token variables (sample-* in tokens.css);
// no brand artwork is bundled, so sample tiles use monograms.

import { stores } from "./store";
import type { Row, Tile, Weather } from "./types";

const app = (id: string, name: string, letters: string, background: string, foreground = "var(--sample-tile-text)"): Tile => ({
  id,
  name,
  icon: { kind: "monogram", letters },
  background,
  foreground,
  size: "normal",
  action: { kind: "app" },
  running: false,
});

const action = (id: string, name: string, symbol: "settings" | "add" | "picture" | "themes", screen: Tile["action"]): Tile => ({
  id,
  name,
  icon: { kind: "symbol", name: symbol },
  background: "var(--sample-tile-action)",
  foreground: "var(--sample-tile-text)",
  size: "normal",
  action: screen,
  running: false,
});

export const sampleRows: Row[] = [
  {
    id: "watch",
    title: "Watch",
    tiles: [
      app("stremio", "Stremio", "St", "var(--sample-tile-1)"),
      app("roku", "The Roku Channel", "R", "var(--sample-tile-2)"),
      app("youtube", "YouTube", "Yt", "var(--sample-tile-3)", "var(--sample-tile-3-text)"),
      action("settings", "Settings", "settings", { kind: "screen", screen: "settings" }),
    ],
  },
  {
    id: "make-it-yours",
    title: "Make it yours",
    tiles: [
      action("add-app", "Add an app", "add", { kind: "screen", screen: "addApp" }),
      action("add-row", "Add a row", "add", { kind: "screen", screen: "addRow" }),
      action("wallpaper", "Wallpaper", "picture", { kind: "screen", screen: "wallpaper" }),
      action("themes", "Themes", "themes", { kind: "screen", screen: "themes" }),
    ],
  },
];

const day = (offset: number, kind: Weather["now"]["kind"], high: number, low: number) => {
  const d = new Date();
  d.setDate(d.getDate() + offset);
  return { date: d.toISOString().slice(0, 10), kind, high, low };
};

export const sampleWeather: Weather = {
  place: "Sample town",
  unit: "F",
  now: { temperature: 34, kind: "partlyCloudy", description: "Partly cloudy" },
  days: [day(0, "partlyCloudy", 38, 27), day(1, "clear", 41, 30), day(2, "rain", 36, 29), day(3, "snow", 33, 24), day(4, "clear", 39, 28)],
  fetchedAt: new Date().toISOString(),
  stale: false,
  attribution: "Weather data by Open-Meteo.com",
};

export function loadSampleData(): void {
  stores.rows.set(sampleRows);
  stores.weather.set(sampleWeather);
}
