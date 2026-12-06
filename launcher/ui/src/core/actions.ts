// What choosing a tile does. Shells call openTile(); they never start
// anything themselves (CLAUDE.md rule 1: only the daemon starts programs).

import { link } from "./link";
import { createStore } from "./data/store";
import type { ScreenName, Tile } from "./data/types";

/** The launcher screen shown over the home screen, if any. */
export const screen = createStore<ScreenName | null>(null);

export function openTile(tile: Tile): void {
  if (tile.action.kind === "app") link().send({ type: "launch", appId: tile.id });
  else screen.set(tile.action.screen);
}
