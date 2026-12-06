// Big and Clear: the accessibility shell (themes brief §3). One line of very
// large tiles, a big clock, today's weather in words, and the focused tile's
// name repeated in large text. Nothing on this screen moves: focus changes
// colour at once, and the line of tiles jumps (never slides) to keep the
// focused tile in view.

import { useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import { openTile } from "../../core/actions";
import { useClock, useNotice, useRows, useStatus, useWeather } from "../../core/data/hooks";
import type { Row, Tile, Weather } from "../../core/data/types";
import { useFocusable } from "../../core/focus";
import { LineSymbol } from "./LineSymbol";
import "./theme/tokens.css";
import "./big-clear.css";

/**
 * Big and Clear is the accessibility shell: only the apps, plus Settings. The
 * other launcher tiles ("Add an app", "Wallpaper", "Themes" ...) are left out
 * here; they stay in settings.
 */
const belongsInLine = (tile: Tile) => tile.action.kind === "app" || tile.action.screen === "settings";

/** Added at the end when the rows carry no Settings tile, so settings can always be reached. */
const SETTINGS_TILE: Tile = {
  id: "big-clear-settings",
  name: "Settings",
  icon: { kind: "symbol", name: "settings" },
  background: "var(--color-surface-strong)",
  foreground: "var(--color-text)",
  size: "normal",
  action: { kind: "screen", screen: "settings" },
  running: false,
};

/** Every row's apps in one line, each once; `groupStart` marks where a new row began. */
function oneLine(rows: Row[]): { tile: Tile; groupStart: boolean }[] {
  const seen = new Set<string>();
  const line: { tile: Tile; groupStart: boolean }[] = [];
  for (const row of rows) {
    let first = true;
    for (const tile of row.tiles) {
      if (seen.has(tile.id) || !belongsInLine(tile)) continue;
      seen.add(tile.id);
      line.push({ tile, groupStart: first && line.length > 0 });
      first = false;
    }
  }
  if (!line.some(({ tile }) => tile.action.kind === "screen")) line.push({ tile: SETTINGS_TILE, groupStart: line.length > 0 });
  return line;
}

function TileFace({ tile }: { tile: Tile }) {
  const { icon } = tile;
  return (
    <span className="big_clear-plate" aria-hidden="true">
      <span className="big_clear-fill" style={{ background: tile.background, color: tile.foreground }}>
        {icon.kind === "image" && <img className="big_clear-image" src={icon.url} alt="" />}
        {icon.kind === "monogram" && <span className="big_clear-monogram">{icon.letters}</span>}
        {icon.kind === "symbol" && <LineSymbol name={icon.name} className="big_clear-symbol" />}
      </span>
    </span>
  );
}

interface TileProps {
  tile: Tile;
  first: boolean;
  groupStart: boolean;
  onFocused: (tile: Tile, el: HTMLElement) => void;
}

function TileButton({ tile, first, groupStart, onFocused }: TileProps) {
  const f = useFocusable(tile.id, () => openTile(tile), first);
  const el = useRef<HTMLButtonElement | null>(null);
  const { ref } = f;
  const setRef = useCallback(
    (node: HTMLButtonElement | null) => {
      el.current = node;
      ref(node);
    },
    [ref],
  );
  useLayoutEffect(() => {
    if (f.focused && el.current) onFocused(tile, el.current);
  }, [f.focused, tile, onFocused]);

  return (
    <button
      type="button"
      ref={setRef}
      {...f.props}
      className="big_clear-tile"
      data-group-start={groupStart || undefined}
    >
      <TileFace tile={tile} />
      <span className="big_clear-label">{tile.name}</span>
      {tile.running && <span className="big_clear-in-use">In use</span>}
    </button>
  );
}

function WeatherToday({ weather, offline }: { weather: Weather; offline: boolean }) {
  const today = weather.days[0];
  return (
    <section className="big_clear-weather" aria-label="Weather today">
      <p className="big_clear-weather-now">
        {Math.round(weather.now.temperature)}° {weather.now.description}
      </p>
      {today && (
        <p className="big_clear-weather-day">
          High {Math.round(today.high)}°, low {Math.round(today.low)}°
        </p>
      )}
      {weather.stale && !offline && <p className="big_clear-small">This may be out of date.</p>}
      <p className="big_clear-small">{weather.attribution}</p>
    </section>
  );
}

/**
 * Top right: today's weather, or a message such as "The app did not open"
 * while there is one (the message matters more, and at the largest text size
 * the screen has room for one of them). Both message regions are always
 * there, empty when quiet, so screen readers announce new text.
 */
function StatusColumn({ weather, notice, offline }: { weather: Weather | null; notice: string | null; offline: boolean }) {
  return (
    <div className="big_clear-status">
      <output className="big_clear-notice">{notice ?? ""}</output>
      {!notice && weather && <WeatherToday weather={weather} offline={offline} />}
      <output className="big_clear-notice">{offline ? "No internet right now." : ""}</output>
    </div>
  );
}

export function Home() {
  const rows = useRows();
  const weather = useWeather();
  const status = useStatus();
  const notice = useNotice();
  const now = useClock();
  const line = oneLine(rows);

  const track = useRef<HTMLDivElement>(null);
  const focusedEl = useRef<HTMLElement | null>(null);
  const [current, setCurrent] = useState<Tile | null>(null);
  const [more, setMore] = useState({ before: false, after: false });

  /** Keeps the focused tile in view with half a neighbour showing; no sliding. */
  const reveal = useCallback(() => {
    const box = track.current;
    const el = focusedEl.current;
    if (!box || !el?.isConnected) return;
    const peek = el.offsetWidth / 2;
    const left = el.offsetLeft;
    const right = left + el.offsetWidth;
    if (left - peek < box.scrollLeft) box.scrollLeft = Math.max(0, left - peek);
    else if (right + peek > box.scrollLeft + box.clientWidth) box.scrollLeft = right + peek - box.clientWidth;
    const before = box.scrollLeft > 1;
    const after = box.scrollLeft + box.clientWidth < box.scrollWidth - 1;
    setMore((m) => (m.before === before && m.after === after ? m : { before, after }));
  }, []);

  const onFocused = useCallback(
    (tile: Tile, el: HTMLElement) => {
      focusedEl.current = el;
      setCurrent(tile);
      reveal();
    },
    [reveal],
  );

  useEffect(() => {
    window.addEventListener("resize", reveal);
    return () => window.removeEventListener("resize", reveal);
  }, [reveal]);

  const shown = current && line.some(({ tile }) => tile.id === current.id) ? current : null;
  const hint = shown?.running ? "Press OK to go back to it." : "Press OK to open.";

  return (
    <main className="big_clear">
      <h1 className="visually-hidden">Home</h1>
      <header className="big_clear-top">
        <div className="big_clear-when">
          <p className="big_clear-clock">{now.toLocaleTimeString([], { hour: "numeric", minute: "2-digit" })}</p>
          <p className="big_clear-date">{now.toLocaleDateString([], { weekday: "long", day: "numeric", month: "long" })}</p>
        </div>
        <StatusColumn weather={weather} notice={notice} offline={status.network === "offline"} />
      </header>

      <div className="big_clear-middle">
        <div className="big_clear-line">
          <span className="big_clear-more" data-side="before" data-shown={more.before} aria-hidden="true">
            <LineSymbol name="arrowLeft" className="big_clear-arrow" />
          </span>
          <div className="big_clear-track" ref={track}>
            {line.map(({ tile, groupStart }, i) => (
              <TileButton key={tile.id} tile={tile} first={i === 0} groupStart={groupStart} onFocused={onFocused} />
            ))}
          </div>
          <span className="big_clear-more" data-side="after" data-shown={more.after} aria-hidden="true">
            <LineSymbol name="arrowRight" className="big_clear-arrow" />
          </span>
        </div>

        {/* The tile itself carries the name for screen readers; this is for the eyes. */}
        <div className="big_clear-caption" aria-hidden="true">
          <p className="big_clear-name">{shown?.name ?? " "}</p>
          <p className="big_clear-hint">{shown ? hint : " "}</p>
        </div>
      </div>
    </main>
  );
}
