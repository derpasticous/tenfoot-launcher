// The settings frame (plan §4.9): opens behind the 4-digit admin code, typed
// with the remote's number keys or the on-screen number pad, then lists the
// sections. Back leaves a section for the list (useBackHandler), and the list
// for home. Each section is its owner's: general/ (this frame's agent), icons/
// (feature A), themes/ (theme system). "Run setup again" opens the wizard.

import { useCallback, useEffect, useState } from "react";
import { screen } from "../core/actions";
import { useBackHandler } from "../core/focus";
import type { Action } from "../core/protocol";
import { checkAdminCode } from "../core/tauriLink";
import { GeneralSection } from "./general";
import { SettingsButton, useSettingsItem } from "./general/controls";
import { IconsSection } from "./icons";
import { ThemesSection } from "./themes";

export type SettingsSection = "general" | "icons" | "themes";
type View = "locked" | "list" | SettingsSection;

const SECTIONS = [
  { view: "general", title: "General", hint: "Starting up, text size, movement, how apps fill the screen", Section: GeneralSection },
  { view: "icons", title: "Icons", hint: "Change the picture on a tile", Section: IconsSection },
  { view: "themes", title: "Look and colours", hint: "Colours, pictures and layouts", Section: ThemesSection },
] as const;

const CODE_LENGTH = 4;

// App.tsx forwards the number keys while settings is open.
let actionHandler: ((action: Action) => void) | null = null;

/** Number keys from the remote or keyboard (`digit0`–`digit9`). */
export function settingsAction(action: Action): void {
  actionHandler?.(action);
}

/** `start`: the section to open once the code is typed (the Themes tile opens Look and colours). */
export function Settings({ start = null, onClose }: { start?: SettingsSection | null; onClose: () => void }) {
  const [view, setView] = useState<View>("locked");
  const unlock = useCallback(() => setView(start ?? "list"), [start]);
  // In a section, Back goes to the list; from the list or the code, App closes settings.
  useBackHandler(() => setView("list"), view !== "locked" && view !== "list");

  if (view === "locked") return <CodeEntry onOpen={unlock} onCancel={onClose} />;

  const section = SECTIONS.find((s) => s.view === view);
  if (section) {
    const { Section } = section;
    return (
      <main className="settings" aria-label={`Settings: ${section.title}`}>
        <div className="settings-section-header">
          <SettingsButton id="settings-back" label="Back" onSelect={() => setView("list")} startHere />
          <h1 className="settings-title">{section.title}</h1>
        </div>
        <Section />
      </main>
    );
  }

  return (
    <main className="settings" aria-label="Settings">
      <h1 className="settings-title">Settings</h1>
      <div className="settings-list">
        {SECTIONS.map((s, i) => (
          <SettingsButton key={s.view} id={`settings-${s.view}`} label={s.title} hint={s.hint} onSelect={() => setView(s.view)} startHere={i === 0} wide />
        ))}
        <SettingsButton id="settings-setup" label="Run setup again" hint="Go through the first-time steps once more" onSelect={() => screen.set("setup")} wide />
        <SettingsButton id="settings-close" label="Back to home" onSelect={onClose} wide />
      </div>
    </main>
  );
}

const DIGITS: Partial<Record<Action, string>> = {
  digit0: "0", digit1: "1", digit2: "2", digit3: "3", digit4: "4",
  digit5: "5", digit6: "6", digit7: "7", digit8: "8", digit9: "9",
};

function CodeEntry({ onOpen, onCancel }: { onOpen: () => void; onCancel: () => void }) {
  const [code, setCode] = useState("");
  const [wrong, setWrong] = useState(false);

  // No code set yet (before setup): nothing to protect, open straight away.
  useEffect(() => {
    let live = true;
    checkAdminCode("")
      .then((r) => live && r.unset && onOpen())
      .catch(() => {});
    return () => {
      live = false;
    };
  }, [onOpen]);

  useEffect(() => {
    if (code.length < CODE_LENGTH) return;
    let live = true;
    checkAdminCode(code)
      .then((r) => {
        if (!live) return;
        if (r.ok) onOpen();
        else {
          setWrong(true);
          setCode("");
        }
      })
      .catch(() => live && setCode(""));
    return () => {
      live = false;
    };
  }, [code, onOpen]);

  const press = useCallback((digit: string) => {
    setWrong(false);
    setCode((c) => (c.length < CODE_LENGTH ? c + digit : c));
  }, []);

  useEffect(() => {
    actionHandler = (action) => {
      const digit = DIGITS[action];
      if (digit) press(digit);
    };
    return () => {
      actionHandler = null;
    };
  }, [press]);

  return (
    <main className="settings" aria-label="Settings code">
      <h1 className="settings-title">Settings</h1>
      <p className="settings-lead">Type the 4-digit settings code with the number buttons.</p>
      <output className="settings-code" aria-label={`${code.length} of ${CODE_LENGTH} numbers typed`}>
        {Array.from({ length: CODE_LENGTH }, (_, i) => (
          <span key={i} className={i < code.length ? "settings-code-box is-filled" : "settings-code-box"}>
            {i < code.length ? "•" : ""}
          </span>
        ))}
      </output>
      {wrong && (
        <p className="settings-warning" role="alert">
          That code is not right. Please try again.
        </p>
      )}
      <div className="settings-keypad">
        {["1", "2", "3", "4", "5", "6", "7", "8", "9"].map((d) => (
          <Key key={d} id={`code-${d}`} label={d} onSelect={() => press(d)} startHere={d === "1"} />
        ))}
        <Key id="code-cancel" label="Cancel" onSelect={onCancel} word />
        <Key id="code-0" label="0" onSelect={() => press("0")} />
        <Key id="code-delete" label="Delete" onSelect={() => setCode((c) => c.slice(0, -1))} word />
      </div>
    </main>
  );
}

function Key({ id, label, onSelect, startHere, word }: { id: string; label: string; onSelect: () => void; startHere?: boolean; word?: boolean }) {
  const item = useSettingsItem(id, onSelect, startHere);
  return (
    <button type="button" className={word ? "settings-key is-word" : "settings-key"} ref={item.ref} {...item.props}>
      {label}
    </button>
  );
}
