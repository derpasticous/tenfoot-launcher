// The Living Room home screen (default shell): the time and the weather like
// a clock on the mantelpiece, and the family's apps in a floating dock over
// the wallpaper. One row shows by default; the next row peeks in at the
// bottom and Down brings it up while the clock and weather step back.
//
// Reads data only through core/data/hooks, starts nothing (openTile), and
// leaves focus, keys and the focus ring to the core.

import { useLayoutEffect, useRef, useState } from "react";
import { useDisplay, useNotice, useRows, useSession } from "../../core/data/hooks";
import type { Row, Tile } from "../../core/data/types";
import { Header } from "./Header";
import { WarningIcon } from "./icons";
import { TileButton } from "./TileButton";
import "./theme/tokens.css";
import "./living-room.css";

/** Shown when there are no rows yet, so one item is always focusable. */
const ADD_APP: Tile = {
  id: "living-room-add-app",
  name: "Add an app",
  icon: { kind: "symbol", name: "add" },
  background: "var(--color-surface-strong)",
  foreground: "var(--color-text)",
  size: "normal",
  action: { kind: "screen", screen: "addApp" },
  running: false,
};

/** The text size on screen from which the compact large-text layout applies. */
const LARGE_TEXT = 1.25;

const isSettingsTile = (t: Tile) => t.action.kind === "screen" && t.action.screen === "settings";

const FALLBACK_ROWS: Row[] = [{ id: "living-room-empty", title: "Your apps", tiles: [ADD_APP] }];

export function Home() {
  // The header has its own Settings button, so the Settings tile the rows carry is left out here.
  const stored = useRows().map((r) => ({ ...r, tiles: r.tiles.filter((t) => !isSettingsTile(t)) }));
  const rows = stored.some((r) => r.tiles.length > 0) ? stored.filter((r) => r.tiles.length > 0) : FALLBACK_ROWS;
  /** The row holding the focus; -1 while the settings button in the header has it. */
  const [activeRow, setActiveRow] = useState(0);
  const [slide, setSlide] = useState({ shift: 0, fitted: false });
  const docks = useRef<(HTMLElement | null)[]>([]);
  const column = useRef<HTMLDivElement>(null);

  // Slide the docks so the focused row sits where the first one starts. If it
  // still does not fit (very large text), slide on until its bottom is on
  // screen. Measured from layout (offsetTop ignores transforms), and again
  // whenever the docks change size, so it never drifts.
  useLayoutEffect(() => {
    const measure = () => {
      const col = column.current;
      const first = docks.current[0];
      const current = docks.current[Math.max(activeRow, 0)];
      if (!col || !first || !current) return setSlide({ shift: 0, fitted: false });
      const shift = current.offsetTop - first.offsetTop;
      const screen = col.parentElement?.clientHeight ?? window.innerHeight;
      const margin = parseFloat(getComputedStyle(col).rowGap) / 2 || 0;
      const bottom = col.offsetTop + first.offsetTop + current.offsetHeight;
      const overflow = activeRow < 0 ? 0 : Math.max(0, bottom + margin - screen);
      // The header steps back only if the slid dock would cover its content.
      const header = col.parentElement?.querySelector<HTMLElement>(".lr-header");
      const headerBottom = header
        ? header.offsetTop + Math.max(0, ...[...header.children].map((c) => (c as HTMLElement).offsetTop + (c as HTMLElement).offsetHeight))
        : 0;
      const dockTop = col.offsetTop + first.offsetTop - overflow;
      setSlide({ shift: shift + overflow, fitted: overflow > 0 && dockTop < headerBottom + margin });
    };
    return observeSize(column.current, measure);
  }, [activeRow]);

  // The clock and weather step back while a lower row, or an oversized first
  // row, needs their space.
  const browsing = activeRow > 0 || slide.fitted;
  // Large text (1.25x and up, the skin's scale times the owner's) uses a more
  // compact layout so the first row still fits under the clock and weather.
  const large = useDisplay().textScaleTotal >= LARGE_TEXT;
  return (
    <main className="lr" data-browsing={browsing} data-large={large}>
      <h1 className="visually-hidden">Home</h1>
      <div className="lr-wallpaper" aria-hidden="true" />
      {/* The rows come first in the document so Home lands on the first tile. */}
      <div className="lr-rows" ref={column} style={{ transform: `translateY(${-slide.shift}px)` }}>
        {rows.map((row, r) => (
          <RowDock
            key={row.id}
            row={row}
            index={r}
            first={r === 0}
            dockRef={(el) => {
              docks.current[r] = el;
            }}
            onFocusRow={setActiveRow}
          />
        ))}
      </div>
      <Header hidden={browsing} onFocusHeader={() => setActiveRow(-1)} />
      <Notice />
      <Opening rows={rows} />
    </main>
  );
}

interface RowDockProps {
  row: Row;
  index: number;
  first: boolean;
  dockRef: (el: HTMLElement | null) => void;
  onFocusRow: (row: number) => void;
}

/** One floating dock: the row's title over its tiles. Wide rows slide sideways. */
function RowDock({ row, index, first, dockRef, onFocusRow }: RowDockProps) {
  const track = useRef<HTMLDivElement>(null);
  const [col, setCol] = useState(0);
  const [slide, setSlide] = useState(0);

  // Keep the focused tile inside the dock: slide only as far as needed.
  useLayoutEffect(() => {
    const el = track.current;
    const measure = () => {
      const tile = el?.children[col] as HTMLElement | undefined;
      const view = el?.parentElement;
      if (!el || !tile || !view) return;
      const pad = getComputedStyle(view);
      const width = view.clientWidth - parseFloat(pad.paddingLeft) - parseFloat(pad.paddingRight);
      setSlide((current) => {
        const left = tile.offsetLeft;
        const right = left + tile.offsetWidth;
        if (right - current > width) return Math.min(right - width, el.scrollWidth - width);
        if (left < current) return left;
        return current;
      });
    };
    return observeSize(el, measure);
  }, [col]);

  const titleId = `lr-row-${index}`;
  return (
    <section className="lr-dock" ref={dockRef} aria-labelledby={titleId}>
      <h2 className="lr-row-title" id={titleId}>
        {row.title}
      </h2>
      <div className="lr-track-view">
        <div className="lr-track" ref={track} style={{ transform: `translateX(${-slide}px)` }}>
          {row.tiles.map((tile, c) => (
            <TileButton
              key={tile.id}
              tile={tile}
              first={first && c === 0}
              onFocused={() => {
                onFocusRow(index);
                setCol(c);
              }}
            />
          ))}
        </div>
      </div>
    </section>
  );
}

/** A message from the launcher, such as an app that did not open. */
function Notice() {
  const notice = useNotice();
  return (
    <output className="lr-notice" data-open={notice !== null}>
      {notice ? (
        <>
          <WarningIcon />
          <span>{notice}</span>
        </>
      ) : null}
    </output>
  );
}

/** While an app is starting: its name, and how to come back. */
function Opening({ rows }: { rows: Row[] }) {
  const session = useSession();
  const appId = session.name === "launching" ? session.appId : null;
  const tile = appId ? rows.flatMap((r) => r.tiles).find((t) => t.id === appId) : undefined;
  return (
    <output className="lr-opening" data-open={appId !== null}>
      {appId ? (
        <>
          <span className="lr-opening-title">Opening {tile?.name ?? "your app"}</span>
          <span className="lr-opening-hints">
            <span>This can take a few seconds.</span>
            <span>Press Home on the remote to come back here.</span>
          </span>
        </>
      ) : null}
    </output>
  );
}

/** Runs `measure` now and whenever `el` changes size; returns the cleanup. */
function observeSize(el: Element | null, measure: () => void): (() => void) | undefined {
  measure();
  if (!el) return undefined;
  const observer = new ResizeObserver(measure);
  observer.observe(el);
  return () => observer.disconnect();
}
