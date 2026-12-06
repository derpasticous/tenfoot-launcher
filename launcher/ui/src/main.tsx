import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { App } from "./App";
import { stores } from "./core/data/store";
import { loadSampleData } from "./core/data/sample";
import { setLink } from "./core/link";
import { createTauriLink, inTauri, loadHomeIntoStores } from "./core/tauriLink";
import { loadDisplayPrefs } from "./settings/general/prefs";
import "./theme/tokens.css";
import "./core/core.css";

const query = new URLSearchParams(location.search);

function render(shellId: string | null) {
  const root = document.getElementById("root");
  if (!root) return;
  createRoot(root).render(
    <StrictMode>
      <App shellId={shellId} />
    </StrictMode>,
  );
}

if (inTauri) {
  // The launcher window: the daemon over the UI pipe, the real config folder.
  setLink(createTauriLink());
  const prefs = loadDisplayPrefs();
  stores.display.set({ lite: false, reduceMotion: prefs.reduceMotion, textScale: prefs.textScale });
  loadHomeIntoStores().then(
    // Safe theme mode: the default shell with its own skin (findShell(null)).
    (home) => render(home && !home.safeTheme ? home.shell : null),
    () => render(null),
  );
} else {
  // Preview and the picture check: the mock link and sample data.
  //   ?shell=<id>  ?lite=1  ?reduceMotion=1  ?text=1.5
  stores.display.set({
    lite: query.get("lite") === "1",
    reduceMotion: query.get("reduceMotion") === "1",
    textScale: Number(query.get("text") ?? 1) || 1,
  });
  loadSampleData();
  render(query.get("shell"));
}
