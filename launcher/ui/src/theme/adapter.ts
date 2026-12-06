// How the theme screens talk to the daemon (CLAUDE.md rule 1: the daemon is the
// only writer of config files). Typed so the screens never build messages.
//
// Today's protocol has `theme {set{skin}, lite, reset}` only. The rest (save a
// skin, switch shell, export, import, and the daemon telling the UI its skin)
// is requested in the theme agent's report; until it exists, the mock below
// answers in the browser with the same rules and messages as the Rust code,
// and still sends the existing `theme` messages so tests can see them.

import { setActiveShell } from "../core/activeShell";
import { link } from "../core/link";
import type { SkinV1 } from "../core/skin";
import { decodeThemeCode, encodeThemeCode } from "./code";
import { validateSkin } from "./validate";

export type ThemeResult = { ok: true; message: string } | { ok: false; message: string };

export interface ThemeAdapter {
  /** The owner's skin for the active shell, or null for the shell's own. */
  current(): Promise<SkinV1 | null>;
  /** Save the skin and make it the active one. */
  save(skin: SkinV1): Promise<ThemeResult>;
  /** Back to the shell's own skin. */
  reset(): Promise<ThemeResult>;
  /** Switch the look; the skin goes back to that look's own. */
  setShell(shellId: string): Promise<ThemeResult>;
  exportCode(skin: SkinV1): Promise<{ ok: true; code: string } | { ok: false; message: string }>;
  /** Read a pasted code. Does not save: call save() with the skin to use it. */
  importCode(code: string): Promise<{ ok: true; skin: SkinV1; message: string } | { ok: false; message: string }>;
}

const STORE_KEY = "tvl-mock-skin";

/** A file name like theme::slug in Rust. */
export function skinFileName(name: string): string {
  const s = name.toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-+|-+$/g, "").slice(0, 40).replace(/-+$/, "");
  return s || "theme";
}

export function createMockThemeAdapter(): ThemeAdapter {
  const read = (): SkinV1 | null => {
    try {
      const text = localStorage.getItem(STORE_KEY);
      const skin = text ? (JSON.parse(text) as SkinV1) : null;
      return skin && validateSkin(skin).length === 0 ? skin : null;
    } catch {
      return null;
    }
  };
  return {
    async current() {
      return read();
    },
    async save(skin) {
      const problems = validateSkin(skin);
      if (problems.length) return { ok: false, message: `This theme cannot be used: ${problems.join("; ")}.` };
      localStorage.setItem(STORE_KEY, JSON.stringify(skin));
      link().send({ type: "theme", action: "set", skin: skinFileName(skin.name) });
      // A skin for another look switches the look too, as theme::set_active_skin does.
      if (document.documentElement.dataset.shell && skin.shell !== document.documentElement.dataset.shell) {
        return this.setShell(skin.shell);
      }
      return { ok: true, message: "Saved. The new colours are in use." };
    },
    async reset() {
      localStorage.removeItem(STORE_KEY);
      link().send({ type: "theme", action: "reset" });
      return { ok: true, message: "The colours are back to the look's own." };
    },
    async setShell(shellId) {
      if (read()?.shell !== shellId) localStorage.removeItem(STORE_KEY);
      // App switches at once; the address keeps the choice for a reload of the preview.
      const q = new URLSearchParams(location.search);
      q.set("shell", shellId);
      history.replaceState(null, "", `${location.pathname}?${q}`);
      setActiveShell(shellId);
      return { ok: true, message: "The new look is in use." };
    },
    async exportCode(skin) {
      return encodeThemeCode(skin);
    },
    async importCode(code) {
      const result = await decodeThemeCode(code);
      if (!result.ok) return result;
      let message = `This code has the theme "${result.skin.name}".`;
      if (result.skin.wallpaper.ref.startsWith("pack:")) {
        message += " Its picture comes with a theme pack, so a built-in picture is shown until the pack is added.";
      }
      return { ok: true, skin: result.skin, message };
    },
  };
}

let current: ThemeAdapter | null = null;

/** For the Tauri bridge, once the protocol has the theme messages. */
export function setThemeAdapter(next: ThemeAdapter): void {
  current = next;
}

export function themeAdapter(): ThemeAdapter {
  if (!current) current = createMockThemeAdapter();
  return current;
}
