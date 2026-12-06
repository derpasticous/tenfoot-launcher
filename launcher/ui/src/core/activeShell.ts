// Which shell draws the home screen. App reads this store, so switching the
// look (settings, setup) takes effect at once, without reloading the window.
// main.tsx sets the first value: the daemon's config in the launcher window,
// ?shell= in the preview; null is the default shell (also safe theme mode).

import { createStore } from "./data/store";

export const activeShell = createStore<string | null>(null);

export function setActiveShell(id: string | null): void {
  activeShell.set(id);
}
