// One small store per kind of data, fed by the daemon link (plan §3.7).
// Shells read them through ./hooks.ts.

import type { SessionState } from "../protocol";
import type { DisplaySettings, NowPlaying, Row, Status, Weather } from "./types";

export interface Store<T> {
  get(): T;
  set(value: T): void;
  subscribe(listener: () => void): () => void;
}

export function createStore<T>(initial: T): Store<T> {
  let value = initial;
  const listeners = new Set<() => void>();
  return {
    get: () => value,
    set(next) {
      if (Object.is(next, value)) return;
      value = next;
      for (const l of listeners) l();
    },
    subscribe(listener) {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
  };
}

export const stores = {
  rows: createStore<Row[]>([]),
  weather: createStore<Weather | null>(null),
  status: createStore<Status>({ network: "online", usb: false }),
  nowPlaying: createStore<NowPlaying | null>(null),
  session: createStore<SessionState>({ name: "booting" }),
  display: createStore<DisplaySettings>({ lite: false, reduceMotion: false, textScale: 1 }),
  /** The active skin's textScale (theme/apply.ts); useDisplay() multiplies it in. */
  skinTextScale: createStore<number>(1),
  /** A message for the home screen, such as "The app did not open". */
  notice: createStore<string | null>(null),
};
