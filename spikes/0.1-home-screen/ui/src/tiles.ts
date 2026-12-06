// Twenty sample tiles: four large (2 x 2) and sixteen small, filling an
// 8 x 4 grid exactly: two large tiles then eight small ones fill the top two
// rows, and the same again fills the bottom two. Names are neutral
// placeholders, not real services.

export type TileSize = "small" | "large";

export interface Tile {
  id: string;
  name: string;
  size: TileSize;
  hue: number;
}

const names: Array<[string, TileSize]> = [
  ["Streaming A", "large"],
  ["Video site", "large"],
  ["Films on USB", "small"],
  ["Music", "small"],
  ["Photos", "small"],
  ["Radio", "small"],
  ["News", "small"],
  ["Weather", "small"],
  ["Video calls", "small"],
  ["Games", "small"],
  ["Streaming B", "large"],
  ["Free films", "large"],
  ["Puzzles", "small"],
  ["Cards", "small"],
  ["TV guide", "small"],
  ["Audiobooks", "small"],
  ["Church service", "small"],
  ["Family album", "small"],
  ["Help", "small"],
  ["Settings", "small"],
];

export const TILES: Tile[] = names.map(([name, size], index) => ({
  id: `tile-${index + 1}`,
  name,
  size,
  hue: (index % 8) + 1,
}));

// The "rows" layout (owner's inspiration, 6 December 2026): a wallpaper, one
// row of tiles shown by default, and further rows reached by moving down.
// The same twenty tiles, as four titled rows of five.
export const ROW_LENGTH = 5;
export const ROW_TITLES = ["Apps", "News and calls", "Play and listen", "Family and help"];
/** Indexes into TILES, row by row. */
export const ROW_ORDER: number[] = [
  0, 1, 10, 11, 2, // Streaming A, Video site, Streaming B, Free films, Films on USB
  6, 14, 16, 8, 7, // News, TV guide, Church service, Video calls, Weather
  3, 5, 15, 9, 12, // Music, Radio, Audiobooks, Games, Puzzles
  17, 4, 13, 18, 19, // Family album, Photos, Cards, Help, Settings
];
