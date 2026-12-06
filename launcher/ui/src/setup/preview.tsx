// Browser preview of the wizard alone, until App.tsx routes to it:
//   npm run dev:ui, then open /src/setup/preview.html
//   ?lite=1  ?reduceMotion=1  ?text=1.5  ?setupReset=1 (start again)  ?setupMissing=1
// Uses the mock adapter (mock.ts); nothing is installed or started.

import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { stores } from "../core/data/store";
import { defaultShell } from "../shells/registry";
import { applyDisplay, applySkin } from "../theme/apply";
import { SetupWizard } from "./index";
import "../theme/fonts.css";
import "../theme/tokens.css";
import "../core/core.css";

const query = new URLSearchParams(location.search);
stores.display.set({
  lite: query.get("lite") === "1",
  reduceMotion: query.get("reduceMotion") === "1",
  textScale: Number(query.get("text") ?? 1) || 1,
});
applySkin(defaultShell.defaultSkin);
applyDisplay(stores.display.get());
stores.display.subscribe(() => applyDisplay(stores.display.get()));

const root = document.getElementById("root");
if (root) {
  createRoot(root).render(
    <StrictMode>
      <SetupWizard onDone={() => document.body.setAttribute("data-setup-done", "true")} />
    </StrictMode>,
  );
}
