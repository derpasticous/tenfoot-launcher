// Display choices the protocol cannot carry yet ("no movement" and text size;
// Lite mode goes to the daemon as `theme lite`), kept in the window's own
// storage until config.json has fields for them (Wave 2 report). Also the
// date of first use, which decides when shell mode is offered (a week).

const KEY = "tvl.display";
const FIRST_SEEN = "tvl.firstSeen";
const DAY_MS = 24 * 60 * 60 * 1000;
export const SHELL_MODE_AFTER_DAYS = 7;

export const TEXT_SIZES = [
  { value: 1, label: "Normal" },
  { value: 1.25, label: "Large" },
  { value: 1.5, label: "Largest" },
] as const;

export interface DisplayPrefs {
  reduceMotion: boolean;
  textScale: number;
}

function storage(): Storage | null {
  try {
    return window.localStorage;
  } catch {
    return null;
  }
}

export function loadDisplayPrefs(): DisplayPrefs {
  try {
    const saved = JSON.parse(storage()?.getItem(KEY) ?? "{}") as Partial<DisplayPrefs>;
    const textScale = TEXT_SIZES.some((s) => s.value === saved.textScale) ? Number(saved.textScale) : 1;
    return { reduceMotion: saved.reduceMotion === true, textScale };
  } catch {
    return { reduceMotion: false, textScale: 1 };
  }
}

export function saveDisplayPrefs(prefs: DisplayPrefs): void {
  storage()?.setItem(KEY, JSON.stringify(prefs));
}

/** Days since the launcher was first opened on this computer (recorded on first call). */
export function daysOfUse(now = Date.now()): number {
  const store = storage();
  const first = Number(store?.getItem(FIRST_SEEN));
  if (!first) {
    store?.setItem(FIRST_SEEN, String(now));
    return 0;
  }
  return Math.floor((now - first) / DAY_MS);
}
