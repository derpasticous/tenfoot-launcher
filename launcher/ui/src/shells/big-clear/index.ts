// Big and Clear shell manifest (themes brief §3): one line of very large tiles,
// high contrast, no movement.

import type { SkinV1 } from "../../core/skin";
import type { ShellManifest } from "../types";
import { Home } from "./Home";
import shell from "./shell.json";
import skin from "./skin.json";

const manifest: ShellManifest = {
  id: shell.id,
  name: shell.name,
  description: "Very large tiles and text, strong contrast, and nothing moves.",
  Home,
  defaultSkin: skin as SkinV1,
  tokens: shell.tokens,
  liteFallback: "Already still: Big and Clear never moves.",
};

export default manifest;
