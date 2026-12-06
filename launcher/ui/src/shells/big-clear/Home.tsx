// PLACEHOLDER home screen (Wave 1): just enough to prove the shell contract.

import { openTile } from "../../core/actions";
import { useClock, useRows } from "../../core/data/hooks";
import type { Tile } from "../../core/data/types";
import { useFocusable } from "../../core/focus";
import "./theme/tokens.css";
import "./big-clear.css";

function TileButton({ tile, first }: { tile: Tile; first: boolean }) {
  const f = useFocusable(tile.id, () => openTile(tile), first);
  return (
    <button
      type="button"
      ref={f.ref}
      {...f.props}
      className="big_clear-tile"
      style={{ background: tile.background, color: tile.foreground }}
    >
      {tile.name}
    </button>
  );
}

export function Home() {
  const rows = useRows();
  const now = useClock();
  return (
    <main className="big_clear">
      <p className="big_clear-clock">{now.toLocaleTimeString([], { hour: "numeric", minute: "2-digit" })}</p>
      {rows.map((row, r) => (
        <section key={row.id} className="big_clear-row" aria-label={row.title}>
          <h2 className="big_clear-row-title">{row.title}</h2>
          <div className="big_clear-tiles">
            {row.tiles.map((tile, c) => (
              <TileButton key={tile.id} tile={tile} first={r === 0 && c === 0} />
            ))}
          </div>
        </section>
      ))}
    </main>
  );
}
