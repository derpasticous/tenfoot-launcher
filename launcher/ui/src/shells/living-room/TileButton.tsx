// One tile in the dock: the app's own colour, its real icon (or a monogram,
// or a launcher symbol) and its name. The core draws the focus ring; this
// tile grows by --focus-scale and fades in its prepared shadow picture.

import { useLayoutEffect, useRef, type CSSProperties } from "react";
import { openTile } from "../../core/actions";
import type { Tile, TileIcon } from "../../core/data/types";
import { useFocusable } from "../../core/focus";
import { SymbolIcon } from "./icons";

interface TileButtonProps {
  tile: Tile;
  /** The first tile of the first row takes the focus at start. */
  first: boolean;
  /** Called when this tile takes the focus. */
  onFocused: () => void;
}

export function TileButton({ tile, first, onFocused }: TileButtonProps) {
  const f = useFocusable(tile.id, () => openTile(tile), first);
  const notify = useRef(onFocused);
  useLayoutEffect(() => {
    notify.current = onFocused;
  });
  useLayoutEffect(() => {
    if (f.focused) notify.current();
  }, [f.focused]);

  // The slot carries the growth and the shadow picture, so nothing inside the
  // button reaches past its edges (the shell contract checks for clipping).
  return (
    <div className="lr-slot" data-active={f.focused}>
      <button
        type="button"
        ref={f.ref}
        {...f.props}
        className="lr-tile"
        data-kind={tile.icon.kind}
        aria-label={tile.running ? `${tile.name}, still open` : tile.name}
        style={{ "--lr-tile-bg": tile.background, color: tile.foreground } as CSSProperties}
      >
        <span className="lr-tile-icon">
          <Icon icon={tile.icon} />
        </span>
        <span className="lr-tile-name">{tile.name}</span>
        {tile.running ? (
          <span className="lr-running" aria-hidden="true">
            Still open
          </span>
        ) : null}
      </button>
    </div>
  );
}

function Icon({ icon }: { icon: TileIcon }) {
  switch (icon.kind) {
    case "image":
      return <img className="lr-tile-image" src={icon.url} alt="" draggable={false} decoding="async" />;
    case "monogram":
      return (
        <span className="lr-tile-monogram" aria-hidden="true">
          {icon.letters}
        </span>
      );
    case "symbol":
      return <SymbolIcon name={icon.name} />;
  }
}
