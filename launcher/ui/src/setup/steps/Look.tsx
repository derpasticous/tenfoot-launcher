// Step 7: the look (shell and its theme) and the text size. Each shell is
// shown as a small still preview drawn with its own skin colours; the one
// that is chosen is applied to the whole screen at once, so the wizard itself
// becomes the live preview. Shell Home screens are not rendered here: they
// register focusable items of their own (see the report for a preview mode).

import type { CSSProperties } from "react";
import { setActiveShell } from "../../core/activeShell";
import { stores } from "../../core/data/store";
import { useDisplay } from "../../core/data/hooks";
import { skinToCssVariables } from "../../core/skin";
import { shells } from "../../shells/registry";
import type { ShellManifest } from "../../shells/types";
import { Button, StepFrame, useWizard } from "../frame";

const SIZES = [
  { scale: 1, name: "Normal" },
  { scale: 1.25, name: "Large" },
  { scale: 1.5, name: "Largest" },
];

function Preview({ shell }: { shell: ShellManifest }) {
  const vars = Object.fromEntries(skinToCssVariables(shell.defaultSkin)) as CSSProperties;
  return (
    <span className="setup-preview" style={vars} aria-hidden="true">
      {shell.preview ? (
        <img className="setup-preview__picture" src={shell.preview} alt="" />
      ) : (
        <>
          <span className="setup-preview__clock">12:30</span>
          <span className="setup-preview__tiles">
            <span className="setup-preview__tile setup-preview__tile--accent" />
            <span className="setup-preview__tile" />
            <span className="setup-preview__tile" />
          </span>
        </>
      )}
    </span>
  );
}

export function Look() {
  const w = useWizard();
  const display = useDisplay();
  const look = w.progress.look ?? { shell: shells[0].id, textScale: display.textScale };

  const save = (next: { shell: string; textScale: number }) => {
    void w.api.call({ kind: "setLook", shell: next.shell, textScale: next.textScale });
    w.update((p) => ({ ...p, look: next }));
  };

  const chooseShell = (shell: ShellManifest) => {
    // App switches the shell and its skin at once; the wizard shows the new colours.
    setActiveShell(shell.id);
    save({ ...look, shell: shell.id });
  };

  const chooseSize = (textScale: number) => {
    stores.display.set({ ...stores.display.get(), textScale });
    save({ ...look, textScale });
  };

  return (
    <StepFrame step="look" intro={<p>Choose how the home screen looks, and how big the words are.</p>}>
      <h2 className="setup-heading">Look</h2>
      <div className="setup-grid setup-grid--wide">
        {shells.map((s, i) => (
          <Button
            key={s.id}
            id={`look-${s.id}`}
            initialFocus={i === 0}
            variant="choice" pressed={look.shell === s.id} onSelect={() => chooseShell(s)}>
            <Preview shell={s} />
            <span className="setup-choice__name">{s.name}</span>
            <span className="setup-choice__detail">{s.description}</span>
            <span className="setup-choice__mark">{look.shell === s.id ? "Chosen" : "Not chosen"}</span>
          </Button>
        ))}
      </div>
      <h2 className="setup-heading">Text size</h2>
      <div className="setup-grid">
        {SIZES.map((size) => (
          <Button
            key={size.scale}
            id={`size-${size.scale}`}
            variant="choice"
            pressed={look.textScale === size.scale}
            onSelect={() => chooseSize(size.scale)}
          >
            <span className="setup-choice__name">{size.name}</span>
            <span className="setup-choice__mark">{look.textScale === size.scale ? "Chosen" : "Not chosen"}</span>
          </Button>
        ))}
      </div>
    </StepFrame>
  );
}
