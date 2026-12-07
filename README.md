# Tenfoot

A 10-foot launcher for any Windows PC under a TV (Linux later): large tiles, a clock and weather,
websites in real browser windows, programs, local video, and a guaranteed way back to the home screen
with a remote, gamepad, keyboard or mouse. Open source, for anyone.

**Built to run on very little.** The test target is a Dell Wyse 5020 thin client (a 4-core AMD
GX-415GA, Radeon HD 8330E, 6 GB, a small flash drive): if a feature is smooth there, it is smooth on
almost anything. Nothing is called working until it has run on that device.

**Status:** Phase 1. The Rust/Slint build (`launcher/slint/`, the UI, and `launcherd`, the daemon) is the
main line; it has not yet been proven on the Wyse. The older React/Tauri UI (`launcher/ui/`) stays until
it is retired. What's done and what's left: `docs/STATUS.md`.

| Folder | What is in it |
|---|---|
| `spikes/` | The Phase 0 spikes (Rust programs, a Tauri page, PowerShell run scripts, checklists) |
| `crates/`, `launcher/`, `themes/`, `resources/`, `tests/` | Placeholders for Phase 1 (plan §9.1) |
| `scripts/` | `check.mjs` (all checks), `check_tokens.py`, `shots.mjs` (picture check), `build-dist.ps1` |
| `docs/` | Results template, runbook, decisions, plan amendments |

## Commands (on the Windows laptop)

```
npm install                 once
npm run check               every check (Rust, TypeScript, tokens, PowerShell syntax)
npm run shots               picture check of the spike 0.1 screen (Playwright)
npm run dist                build every spike into dist\ for the Wyse
```

Needs Rust (stable, MSVC), Node.js and Python 3. Then follow `docs/phase0-runbook.md` on the Wyse and fill
in `docs/phase0-results.md`.
