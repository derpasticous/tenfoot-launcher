import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { App } from "./App";
import { stores } from "./core/data/store";
import { loadSampleData } from "./core/data/sample";
import "./theme/tokens.css";
import "./core/core.css";

// Query options for the preview and the picture check:
//   ?shell=<id>  ?lite=1  ?reduceMotion=1  ?text=1.5
const query = new URLSearchParams(location.search);
stores.display.set({
  lite: query.get("lite") === "1",
  reduceMotion: query.get("reduceMotion") === "1",
  textScale: Number(query.get("text") ?? 1) || 1,
});
// The Tauri bridge (Wave 2) replaces the mock link and the sample data.
loadSampleData();

const root = document.getElementById("root");
if (root) {
  createRoot(root).render(
    <StrictMode>
      <App shellId={query.get("shell")} />
    </StrictMode>,
  );
}
