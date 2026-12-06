// What a shell is (plan-amendments "Phase 1 design" item 3; docs/contracts.md §6).
// Shells are built into the app; theme packs never add one (no code from packs).

import type { ComponentType } from "react";
import type { SkinV1 } from "../core/skin";

export interface ShellManifest {
  /** Folder name, `a-z0-9-`. Also `SkinV1.shell`. */
  id: string;
  /** Shown in the theme picker. */
  name: string;
  /** One plain sentence for the theme picker. */
  description: string;
  /** The home screen. Reads data only through core/data/hooks. */
  Home: ComponentType;
  /** Optional start-up animation, under 3 s, static in Lite mode, any key skips. */
  Startup?: ComponentType<{ onDone: () => void }>;
  defaultSkin: SkinV1;
  /** The shellTokens names this shell understands (from shell.json). */
  tokens: string[];
  /** What changes in Lite mode, in one sentence (for the audits). */
  liteFallback: string;
  /** Pre-rendered picture for the theme picker (made by npm run shots). */
  preview?: string;
}
