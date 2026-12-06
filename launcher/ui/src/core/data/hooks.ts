// The only way shells read data (plan-amendments, "Phase 1 design" item 1).

import { useEffect, useMemo, useState, useSyncExternalStore } from "react";
import { stores, type Store } from "./store";
import type { DisplayView } from "./types";

function useStore<T>(store: Store<T>): T {
  return useSyncExternalStore(store.subscribe, store.get, store.get);
}

export const useRows = () => useStore(stores.rows);
export const useWeather = () => useStore(stores.weather);
export const useStatus = () => useStore(stores.status);
export const useNowPlaying = () => useStore(stores.nowPlaying);
export const useSession = () => useStore(stores.session);

/** Lite mode, movement and text size; `textScaleTotal` includes the skin's own scale. */
export function useDisplay(): DisplayView {
  const display = useStore(stores.display);
  const skinScale = useStore(stores.skinTextScale);
  return useMemo(() => ({ ...display, textScaleTotal: display.textScale * skinScale }), [display, skinScale]);
}

export const useNotice = () => useStore(stores.notice);

/**
 * The current time, re-rendered once a minute on the minute and never while
 * the launcher is hidden (plan §6.4 rule 7).
 */
export function useClock(): Date {
  const [now, setNow] = useState(() => new Date());
  useEffect(() => {
    let timer: number | undefined;
    const schedule = () => {
      const msToNextMinute = 60_000 - (Date.now() % 60_000);
      timer = window.setTimeout(() => {
        setNow(new Date());
        schedule();
      }, msToNextMinute);
    };
    const onVisibility = () => {
      window.clearTimeout(timer);
      if (document.visibilityState === "visible") {
        setNow(new Date());
        schedule();
      }
    };
    schedule();
    document.addEventListener("visibilitychange", onVisibility);
    return () => {
      window.clearTimeout(timer);
      document.removeEventListener("visibilitychange", onVisibility);
    };
  }, []);
  return now;
}
