// A small on-screen keyboard for addresses (the Jellyfin server): digits,
// letters and . : - /. Remote number buttons type digits; a real keyboard
// types too. Back deletes the last character, and leaves when nothing is typed.

import { useEffect } from "react";
import { Button, useBack } from "./frame";
import { onDigit } from "./gate";

const ROWS = ["1234567890", "qwertyuiop", "asdfghjkl:", "zxcvbnm.-/"];
const TYPABLE = /^[a-z0-9.:\-/]$/i;
const MAX_LENGTH = 120;

export interface KeyboardProps {
  idPrefix: string;
  value: string;
  onChange: (next: string) => void;
  /** Back with nothing typed. */
  onLeave: () => void;
}

export function Keyboard({ idPrefix, value, onChange, onLeave }: KeyboardProps) {
  const type = (ch: string) => {
    if (value.length < MAX_LENGTH) onChange(value + ch);
  };

  useBack(true, () => (value ? onChange(value.slice(0, -1)) : onLeave()));

  useEffect(() => onDigit((d) => type(String(d))));

  // Letters and . : - / from a real keyboard (digits arrive through onDigit).
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.altKey || e.ctrlKey || e.metaKey || /^[0-9]$/.test(e.key) || !TYPABLE.test(e.key)) return;
      e.preventDefault();
      type(e.key.toLowerCase());
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  });

  return (
    <>
      <p className="setup-typed" aria-live="polite">
        {value || " "}
      </p>
      <div className="setup-keys">
        {ROWS.flatMap((row) =>
          [...row].map((ch) => (
            <Button
              key={ch}
              id={`${idPrefix}-key-${ch}`}
              className="setup-keys__key"
              // The keyboard opens on request: its first key takes the focus.
              initialFocus={ch === "1" ? "always" : false}
              onSelect={() => type(ch)}
            >
              {ch}
            </Button>
          )),
        )}
        <Button
          id={`${idPrefix}-key-delete`}
          className="setup-keys__key setup-keys__wide"
          onSelect={() => onChange(value.slice(0, -1))}
        >
          Delete
        </Button>
        <Button id={`${idPrefix}-key-clear`} className="setup-keys__key setup-keys__wide" onSelect={() => onChange("")}>
          Clear
        </Button>
      </div>
    </>
  );
}
