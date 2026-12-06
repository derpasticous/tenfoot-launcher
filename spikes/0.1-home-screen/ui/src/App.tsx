import { useCallback, useEffect, useRef, useState } from "react";
import { loadConfig, record, signalScreenshotReady } from "./bridge";
import { durationVar, measureMove, percentile, type MoveSample } from "./metrics";
import { directionForKey, nextIndex, type Box } from "./navigation";
import { nextTheme, themeName, type ThemeId } from "./themes";
import { ROW_LENGTH, ROW_ORDER, ROW_TITLES, TILES, type Tile } from "./tiles";

type Mode = "full" | "lite";
/** grid: the plan's 20-tile grid. rows: wallpaper with one row shown and more below. */
type Layout = "grid" | "rows";

const TOUR_STEP_MS = 400;

function useMinuteClock(): Date {
  const [now, setNow] = useState(() => new Date());
  useEffect(() => {
    let timer = 0;
    const schedule = () => {
      const current = new Date();
      setNow(current);
      const untilNextMinute = 60_000 - (current.getSeconds() * 1000 + current.getMilliseconds());
      timer = window.setTimeout(schedule, untilNextMinute);
    };
    const onVisibility = () => {
      window.clearTimeout(timer);
      if (!document.hidden) schedule();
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

function tileBoxes(refs: Array<HTMLButtonElement | null>): Box[] {
  return refs.map((el) => {
    const r = el?.getBoundingClientRect();
    return r ? { x: r.left, y: r.top, width: r.width, height: r.height } : { x: 0, y: 0, width: 0, height: 0 };
  });
}

function rowOf(tileIndex: number): number {
  return Math.floor(ROW_ORDER.indexOf(tileIndex) / ROW_LENGTH);
}

interface Stats {
  moves: number;
  last: MoveSample | null;
  totals: number[];
  worstFrame: number;
}

const emptyStats: Stats = { moves: 0, last: null, totals: [], worstFrame: 0 };

export function App() {
  const [focus, setFocus] = useState(0);
  const [mode, setMode] = useState<Mode>("full");
  const [layout, setLayout] = useState<Layout>("grid");
  const [theme, setTheme] = useState<ThemeId>("calm");
  const [overlay, setOverlay] = useState(true);
  const [stats, setStats] = useState<Stats>(emptyStats);
  const [message, setMessage] = useState<string | null>(null);
  const refs = useRef<Array<HTMLButtonElement | null>>([]);
  const focusRef = useRef(0);
  const modeRef = useRef<Mode>("full");
  const layoutRef = useRef<Layout>("grid");
  const themeRef = useRef<ThemeId>("calm");
  const touring = useRef(false);
  const now = useMinuteClock();

  useEffect(() => {
    document.documentElement.dataset.mode = mode;
    modeRef.current = mode;
  }, [mode]);

  useEffect(() => {
    document.documentElement.dataset.theme = theme;
    themeRef.current = theme;
  }, [theme]);

  useEffect(() => {
    layoutRef.current = layout;
  }, [layout]);

  useEffect(() => {
    focusRef.current = focus;
    refs.current[focus]?.focus({ preventScroll: true });
  }, [focus]);

  const moveTo = useCallback(async (target: number, startedAt: number) => {
    const from = focusRef.current;
    if (target === from) return;
    setFocus(target);
    setMessage(null);
    const changesRow = layoutRef.current === "rows" && rowOf(from) !== rowOf(target);
    const transition = Math.max(durationVar("--motion-focus"), changesRow ? durationVar("--motion-screen") : 0);
    const sample = await measureMove(startedAt, transition);
    setStats((s) => ({
      moves: s.moves + 1,
      last: sample,
      totals: [...s.totals, sample.total],
      worstFrame: Math.max(s.worstFrame, sample.worstFrame),
    }));
    await record({ type: "move", theme: themeRef.current, layout: layoutRef.current, mode: modeRef.current, from, to: target, ...sample });
    return sample;
  }, []);

  // Visits every tile once per layout and mode: grid full, grid Lite, rows
  // full, rows Lite. The steps must run one after another, so they are chained
  // rather than run in parallel.
  const tour = useCallback(async () => {
    if (touring.current) return;
    touring.current = true;
    const pause = () => new Promise((r) => setTimeout(r, TOUR_STEP_MS));
    const tourOne = async (tourLayout: Layout, tourMode: Mode) => {
      setLayout(tourLayout);
      layoutRef.current = tourLayout;
      setMode(tourMode);
      setStats(emptyStats);
      setFocus(0);
      await pause();
      const order = (tourLayout === "rows" ? ROW_ORDER.slice(1) : TILES.map((_, i) => i).slice(1)).concat([0]);
      const samples: MoveSample[] = [];
      await order.reduce(
        (previous, target) =>
          previous.then(async () => {
            const sample = await moveTo(target, performance.now());
            if (sample) samples.push(sample);
            await pause();
          }),
        Promise.resolve(),
      );
      const totals = samples.map((s) => s.total);
      await record({
        type: "tour",
        theme: themeRef.current,
        layout: tourLayout,
        mode: tourMode,
        moves: samples.length,
        p50: percentile(totals, 50),
        p95: percentile(totals, 95),
        max: Math.max(0, ...totals),
        worstFrame: Math.max(0, ...samples.map((s) => s.worstFrame)),
        dropped: samples.reduce((n, s) => n + s.dropped, 0),
      });
    };
    await tourOne("grid", "full");
    await tourOne("grid", "lite");
    await tourOne("rows", "full");
    await tourOne("rows", "lite");
    await record({ type: "tour-complete" });
    touring.current = false;
  }, [moveTo]);

  useEffect(() => {
    loadConfig()
      .then((config) => {
        setOverlay(config.overlay);
        if (config.lite) setMode("lite");
        if (config.layout === "rows") setLayout("rows");
        setTheme(config.theme);
        if (config.autotour) void tour();
        if (config.screenshot) signalScreenshotReady();
      })
      .catch((error: unknown) => console.error("spike config", error));
  }, [tour]);

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      const direction = directionForKey(event.key);
      if (direction) {
        event.preventDefault();
        const target = nextIndex(tileBoxes(refs.current), focusRef.current, direction);
        void moveTo(target, event.timeStamp || performance.now());
        return;
      }
      switch (event.key.toLowerCase()) {
        case "l":
          setMode((m) => (m === "full" ? "lite" : "full"));
          break;
        case "h":
          setTheme((t) => nextTheme(t));
          break;
        case "g":
          setLayout((l) => (l === "grid" ? "rows" : "grid"));
          break;
        case "m":
          setOverlay((o) => !o);
          break;
        case "t":
          void tour();
          break;
        case "enter":
          setMessage(`${TILES[focusRef.current].name} would open now (spike: nothing is started)`);
          break;
        default:
          break;
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [moveTo, tour]);

  const focused = TILES[focus];
  const time = now.toLocaleTimeString([], { hour: "numeric", minute: "2-digit" });
  const date = now.toLocaleDateString([], { weekday: "long", day: "numeric", month: "long" });
  const activeRow = rowOf(focus);

  const tileCell = (tile: Tile, index: number, large: boolean) => (
    <li key={tile.id} className={`tile-cell${large ? " tile--large" : ""}${index === focus ? " has-focus" : ""}`}>
      <button
        type="button"
        ref={(el) => {
          refs.current[index] = el;
        }}
        tabIndex={index === focus ? 0 : -1}
        className={`tile tile--hue-${tile.hue}${large ? " tile--large" : ""}${index === focus ? " is-focused" : ""}`}
        onClick={() => void moveTo(index, performance.now())}
      >
        {tile.name}
      </button>
    </li>
  );

  return (
    <main className={`home home--${layout}`}>
      <header className="topbar">
        <div className="clock">
          <div className="clock-time">{time}</div>
          <div className="clock-date">{date}</div>
        </div>
        <section className="weather" aria-label="Weather">
          <span className="weather-temp">7°</span>
          <span>
            Cloudy, light wind
            <br />
            <span className="weather-note">Sample data (spike 0.1)</span>
          </span>
        </section>
      </header>

      {layout === "grid" ? (
        <ul className="grid" aria-label="Apps">
          {TILES.map((tile, index) => tileCell(tile, index, tile.size === "large"))}
        </ul>
      ) : (
        <div className="rows-viewport">
          <div className="rows-track" style={{ transform: `translateY(calc(var(--row-step) * ${-activeRow}))` }}>
            {ROW_TITLES.map((title, row) => (
              <section key={title} className={`row${row === activeRow ? " row--active" : ""}`} aria-label={title}>
                <h2 className="row-title">{title}</h2>
                <ul className="row-tiles">
                  {ROW_ORDER.slice(row * ROW_LENGTH, (row + 1) * ROW_LENGTH).map((index) =>
                    tileCell(TILES[index], index, false),
                  )}
                </ul>
              </section>
            ))}
          </div>
        </div>
      )}

      <div className="caption" aria-live="polite">
        {message ?? focused.name}
      </div>

      <footer className="hints">
        <span>
          <kbd>← ↑ → ↓</kbd> Move
        </span>
        <span>
          <kbd>OK</kbd> Open
        </span>
        <span>
          <kbd>L</kbd> Lite mode ({mode === "lite" ? "on" : "off"})
        </span>
        <span>
          <kbd>G</kbd> Layout ({layout})
        </span>
        <span>
          <kbd>H</kbd> Theme ({themeName(theme)})
        </span>
        <span>
          <kbd>T</kbd> Tour every tile
        </span>
      </footer>

      {overlay && (
        <div className="overlay" aria-hidden="true">
          <span>
            {layout} / {mode} / {theme}
          </span>
          <span>Moves: {stats.moves}</span>
          <span>Last: {stats.last ? `${stats.last.total.toFixed(0)} ms` : "–"}</span>
          <span>p95: {stats.totals.length ? `${percentile(stats.totals, 95).toFixed(0)} ms` : "–"}</span>
          <span>Worst frame: {stats.worstFrame ? `${stats.worstFrame.toFixed(0)} ms` : "–"}</span>
        </div>
      )}
    </main>
  );
}
