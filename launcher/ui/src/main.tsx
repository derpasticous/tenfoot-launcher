import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { App } from "./App";
import { setActiveShell } from "./core/activeShell";
import { screen } from "./core/actions";
import { stores } from "./core/data/store";
import { loadSampleData } from "./core/data/sample";
import { setLink } from "./core/link";
import { createTauriLink, inTauri, loadHomeIntoStores } from "./core/tauriLink";
import { createDaemonThemeAdapter, setThemeAdapter } from "./theme/adapter";
import "./theme/fonts.css";
import "./theme/tokens.css";
import "./core/core.css";

const query = new URLSearchParams(location.search);

function render(shellId: string | null) {
  const root = document.getElementById("root");
  if (!root) return;
  setActiveShell(shellId);
  createRoot(root).render(
    <StrictMode>
      <App />
    </StrictMode>,
  );
}

if (inTauri) {
  // The launcher window: the daemon over the UI pipe, the real config folder.
  setLink(createTauriLink());
  // Before anything else listens: the daemon answers `ready` with `skin` and `display`.
  setThemeAdapter(createDaemonThemeAdapter());
  loadHomeIntoStores().then(
    // Safe theme mode: the default shell with its own skin (findShell(null)).
    (home) => {
      if (home?.setup) screen.set("setup");
      render(home && !home.safeTheme ? home.shell : null);
    },
    () => render(null),
  );
} else {
  // Preview and the picture check: the mock link and sample data.
  //   ?shell=<id>  ?lite=1  ?reduceMotion=1  ?text=1.5
  //   ?screen=settings|setup  opens that screen; ?firstRun=1 routes to setup
  //   when the (mock) setup has not finished, as the launcher window does.
  stores.display.set({
    lite: query.get("lite") === "1",
    reduceMotion: query.get("reduceMotion") === "1",
    textScale: Number(query.get("text") ?? 1) || 1,
  });
  loadSampleData();
  const start = query.get("screen");
  if (start === "settings" || start === "setup") screen.set(start);
  render(query.get("shell"));
}
