# TV launcher

A 10-foot launcher for a Dell Wyse 5020: large tiles, a clock and weather, websites in real browser
windows, programs, local video, and a guaranteed way back to the home screen with a remote or gamepad.

**Status: Phase 0.** Only the eleven spikes that test the risky assumptions on the real device exist.
No launcher feature is built until their results are in. What's left: `docs/STATUS.md`.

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
