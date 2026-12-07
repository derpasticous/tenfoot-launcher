// The text sizes settings offers (the daemon snaps to the same three), and
// the date of first use, which decides when shell mode is offered (a week).
// Display choices themselves live in config.json: the `display` message.

const FIRST_SEEN = "tvl.firstSeen";
const DAY_MS = 24 * 60 * 60 * 1000;
export const SHELL_MODE_AFTER_DAYS = 7;

export const TEXT_SIZES = [
  { value: 1, label: "Normal" },
  { value: 1.25, label: "Large" },
  { value: 1.5, label: "Largest" },
] as const;

function storage(): Storage | null {
  try {
    return window.localStorage;
  } catch {
    return null;
  }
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
