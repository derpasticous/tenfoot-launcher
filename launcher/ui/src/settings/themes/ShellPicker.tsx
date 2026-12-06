// Choose the look (shell). Each look is a card with its picture; the
// highlighted one plays live in the preview next to it.

import { shells } from "../../shells/registry";
import type { ShellManifest } from "../../shells/types";
import { FocusButton } from "./parts";

function Card({
  shell,
  inUse,
  onChoose,
  onHighlight,
}: {
  shell: ShellManifest;
  inUse: boolean;
  onChoose: () => void;
  onHighlight: (focused: boolean) => void;
}) {
  return (
    <FocusButton id={`themes-shell-${shell.id}`} className="themes-card" pressed={inUse} onSelect={onChoose} onFocusChange={onHighlight}>
      {shell.preview ? (
        <img className="themes-card-picture" src={shell.preview} alt="" />
      ) : (
        // Placeholder until `npm run shots` makes the preview pictures.
        <span className="themes-card-picture themes-card-placeholder" aria-hidden="true" />
      )}
      <span className="themes-card-name">
        {shell.name}
        {inUse && <span className="themes-tag">In use</span>}
      </span>
      <span className="themes-card-text">{shell.description}</span>
    </FocusButton>
  );
}

export function ShellPicker({
  activeShell,
  onChoose,
  onHighlight,
}: {
  activeShell: string;
  onChoose: (shellId: string) => void;
  /** A card got (true) or lost (false) the highlight. */
  onHighlight: (shellId: string, focused: boolean) => void;
}) {
  return (
    <div className="themes-cards">
      {shells.map((shell) => (
        <Card
          key={shell.id}
          shell={shell}
          inUse={shell.id === activeShell}
          onChoose={() => onChoose(shell.id)}
          onHighlight={(focused) => onHighlight(shell.id, focused)}
        />
      ))}
    </div>
  );
}
