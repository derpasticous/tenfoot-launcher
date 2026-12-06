// Living Room shell manifest. PLACEHOLDER from Wave 1: the living-room agent replaces
// Home.tsx and the styles, and may change everything in this folder.

import type { SkinV1 } from "../../core/skin";
import type { ShellManifest } from "../types";
import { Home } from "./Home";
import shell from "./shell.json";
import skin from "./skin.json";

const manifest: ShellManifest = {
  id: shell.id,
  name: shell.name,
  description: "Your apps in a floating row over a calm picture, with the time and the weather.",
  Home,
  defaultSkin: skin as SkinV1,
  tokens: shell.tokens,
  liteFallback: "No shadow under the focused tile; movement only by position and fade.",
};

export default manifest;
