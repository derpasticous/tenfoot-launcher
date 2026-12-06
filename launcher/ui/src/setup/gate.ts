// Lets the input test (step 3) see button presses before the focus core acts
// on them, so pressing Back or Home during the test is recorded instead of
// leaving the step. installInputGate() must run before FocusProvider adds its
// listeners: SetupWizard calls it in a layout effect, which runs before the
// provider's passive effect, so this listener is first on window.

import { actionForKey } from "../core/input";
import type { Action } from "../core/protocol";
import type { RawPress } from "./protocol";

/** The custom event core/focus.tsx uses for daemon `input` messages (not exported there). */
const ACTION_EVENT = "tvl-action";

type Catcher = (press: RawPress) => void;
let catcher: Catcher | null = null;

/** While set, every key and remote button goes to `fn` and nowhere else. */
export function catchInput(fn: Catcher): () => void {
  catcher = fn;
  return () => {
    if (catcher === fn) catcher = null;
  };
}

/** Presses from the daemon's raw events (gamepads during the test) go the same way. */
export function deliverPress(press: RawPress): boolean {
  if (!catcher) return false;
  catcher(press);
  return true;
}

const digitListeners = new Set<(digit: number) => void>();

/** Number buttons on the remote (the admin code). */
export function onDigit(listener: (digit: number) => void): () => void {
  digitListeners.add(listener);
  return () => digitListeners.delete(listener);
}

export function handleOtherAction(action: Action): void {
  const m = /^digit([0-9])$/.exec(action);
  if (m) for (const l of digitListeners) l(Number(m[1]));
}

export function installInputGate(): () => void {
  const onKey = (e: KeyboardEvent) => {
    if (!catcher) return;
    e.preventDefault();
    e.stopImmediatePropagation();
    if (e.repeat) return;
    catcher({ deviceId: "keyboard", button: e.code || e.key, action: actionForKey(e) });
  };
  const onAction = (e: Event) => {
    if (!catcher) return;
    e.stopImmediatePropagation();
    const action = (e as CustomEvent<Action>).detail;
    catcher({ deviceId: "daemon", button: action, action });
  };
  window.addEventListener("keydown", onKey, { capture: true });
  window.addEventListener(ACTION_EVENT, onAction, { capture: true });
  return () => {
    window.removeEventListener("keydown", onKey, { capture: true });
    window.removeEventListener(ACTION_EVENT, onAction, { capture: true });
  };
}
