// Small remote-first building blocks for the theme screens: every control is
// focusable with the arrows (useFocusable) and scrolls itself into view when
// it gets the focus, since the settings screen is taller than the TV.

import { useCallback, useEffect, useRef, useState, type ReactNode } from "react";
import { useFocusable, type Focusable } from "../../core/focus";

/** useFocusable plus "keep me on screen". */
export function useThemeFocusable(id: string, onSelect?: () => void): Focusable & { el: HTMLElement | null } {
  const f = useFocusable(id, onSelect);
  const [el, setEl] = useState<HTMLElement | null>(null);
  const register = f.ref;
  const ref = useCallback(
    (node: HTMLElement | null) => {
      register(node);
      setEl(node);
    },
    [register],
  );
  useEffect(() => {
    if (f.focused) el?.scrollIntoView({ block: "nearest", inline: "nearest" });
  }, [f.focused, el]);
  return { ...f, ref, el };
}

export interface FocusButtonProps {
  id: string;
  onSelect: () => void;
  children: ReactNode;
  className?: string;
  /** For choices: shown as chosen, and told to screen readers. */
  pressed?: boolean;
  label?: string;
  onFocusChange?: (focused: boolean) => void;
}

export function FocusButton({ id, onSelect, children, className, pressed, label, onFocusChange }: FocusButtonProps) {
  const f = useThemeFocusable(id, onSelect);
  const report = useRef(onFocusChange);
  useEffect(() => {
    report.current = onFocusChange;
  });
  useEffect(() => report.current?.(f.focused), [f.focused]);
  return (
    <button
      type="button"
      ref={f.ref}
      {...f.props}
      className={`themes-button ${className ?? ""}`}
      aria-pressed={pressed}
      aria-label={label}
    >
      {children}
    </button>
  );
}

/** A plain message line that screen readers announce. */
export function Status({ text, tone = "info" }: { text: string | null; tone?: "info" | "warning" }) {
  return (
    <output className={`themes-status themes-status-${tone}`} aria-live="polite">
      {text ?? ""}
    </output>
  );
}
