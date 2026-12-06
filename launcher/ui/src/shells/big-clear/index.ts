// Big and Clear shell manifest. PLACEHOLDER from Wave 1: the big-clear agent replaces
// Home.tsx and the styles, and may change everything in this folder.

import type { SkinV1 } from "../../core/skin";
import type { ShellManifest } from "../types";
import { Home } from "./Home";
import shell from "./shell.json";
import skin from "./skin.json";

const manifest: ShellManifest = {
  id: shell.id,
  name: shell.name,
  description: "Very large tiles and text, strong colours and no movement.",
  Home,
  defaultSkin: skin as SkinV1,
  tokens: shell.tokens,
  liteFallback: "Already still: Big and Clear never moves.",
};

export default manifest;
