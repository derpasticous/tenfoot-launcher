// Remote-first controls for the settings screens: every one is a real button
// registered with the focus core (useFocusable), large enough to read from the
// sofa, and scrolled into view when the remote reaches it.

import { useCallback, useEffect, useRef, type ReactNode } from "react";
import { useFocusable } from "../../core/focus";

/** useFocusable plus "keep the focused item on screen" (the core focuses without scrolling). */
export function useSettingsItem(id: string, onSelect: () => void, startHere = false) {
  const item = useFocusable(id, onSelect, startHere);
  const el = useRef<HTMLElement | null>(null);
  useEffect(() => {
    if (item.focused) el.current?.scrollIntoView({ block: "nearest", inline: "nearest" });
  }, [item.focused]);
  const register = item.ref;
  const ref = useCallback(
    (node: HTMLElement | null) => {
      el.current = node;
      register(node);
    },
    [register],
  );
  return { ref, props: item.props };
}

export function SettingsButton({
  id,
  label,
  hint,
  onSelect,
  startHere,
  wide,
}: {
  id: string;
  label: string;
  hint?: string;
  onSelect: () => void;
  /** Takes the focus when the screen opens. */
  startHere?: boolean;
  wide?: boolean;
}) {
  const item = useSettingsItem(id, onSelect, startHere);
  return (
    <button type="button" className={wide ? "settings-button is-wide" : "settings-button"} ref={item.ref} {...item.props}>
      <span className="settings-button-label">{label}</span>
      {hint && <span className="settings-hint">{hint}</span>}
    </button>
  );
}

/** An on/off switch that says "On" or "Off" in words, not only in colour. */
export function Switch({ id, label, hint, on, onChange }: { id: string; label: string; hint?: string; on: boolean; onChange: (on: boolean) => void }) {
  const item = useSettingsItem(id, () => onChange(!on));
  return (
    <button type="button" role="switch" aria-checked={on} className="settings-button is-wide settings-switch" ref={item.ref} {...item.props}>
      <span className="settings-switch-text">
        <span className="settings-button-label">{label}</span>
        {hint && <span className="settings-hint">{hint}</span>}
      </span>
      <span className={on ? "settings-switch-state is-on" : "settings-switch-state"}>{on ? "On" : "Off"}</span>
    </button>
  );
}

export interface Choice<T> {
  value: T;
  label: string;
}

/** One choice from a few, side by side; the chosen one is marked in words and colour. */
export function ChoiceRow<T extends string | number>({
  id,
  label,
  choices,
  value,
  onChange,
}: {
  id: string;
  label: string;
  choices: readonly Choice<T>[];
  value: T;
  onChange: (value: T) => void;
}) {
  return (
    <fieldset className="settings-choice">
      <legend className="settings-choice-label">{label}</legend>
      <div className="settings-choice-options">
        {choices.map((c) => (
          <ChoiceOption key={String(c.value)} id={`${id}-${c.value}`} label={c.label} chosen={c.value === value} onSelect={() => onChange(c.value)} />
        ))}
      </div>
    </fieldset>
  );
}

function ChoiceOption({ id, label, chosen, onSelect }: { id: string; label: string; chosen: boolean; onSelect: () => void }) {
  const item = useSettingsItem(id, onSelect);
  return (
    <button type="button" aria-pressed={chosen} className={chosen ? "settings-option is-chosen" : "settings-option"} ref={item.ref} {...item.props}>
      {label}
    </button>
  );
}

export function Panel({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section className="settings-panel" aria-label={title}>
      <h2 className="settings-panel-title">{title}</h2>
      {children}
    </section>
  );
}
