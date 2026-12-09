# launcher

The Tauri application (plan §9.1). `ui/` is the React front end: `src/core/` (focus, input, data stores,
the daemon link, the shared CSS), `src/shells/<id>/` (one folder per shell), `src/theme/` (tokens and
skin application), `src/settings/`, `src/setup/` (first-run wizard). `src-tauri/` (window, IPC bridge,
heartbeat) is added in Phase 1 Wave 2. Preview in a browser with `npm run dev:ui`
(`?shell=living-room&lite=1&text=1.5`). Contracts: `docs/contracts.md`.
