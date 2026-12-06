// Living Room shell manifest: the default home screen (themes brief §2;
// design direction in DESIGN.md).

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
  liteFallback: "The focused tile loses its shadow picture; rows and tiles still move only by position and fade.",
};

export default manifest;
