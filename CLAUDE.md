# TV launcher: agent instructions

A 10-foot launcher for any Windows PC under a TV (Linux later) that is easy to use and good to look at,
for anyone. The test target is a low-spec Dell Wyse 5020 (AMD GX-415GA, Radeon HD 8330E, 6 GB, small flash
drive): every feature must run well there, but nothing may assume it is the only device (no
Wyse-only paths, sizes or names in the product). The plan is `TV-launcher-build-plan.md` (kept by the owner); `docs/decisions.md` records
where the kickoff prompt and the owner's answers changed it, and `docs/plan-amendments.md` records
requests for later phases. Read both before changing anything. `docs/MAP.md` shows what is wired to what.

**Before researching, proposing or calling anything new, run `python scripts/recall.py <words>`** and read what it
finds: the documents, commits and past chats of this project. Add to the existing section; don't start another.
`docs/SKILLS.md` lists every skill, plugin and tool and how to reinstall it; add a line for each new one.
`docs/FEATURES.md` lists what already exists: never build a second one, and give every new feature its line.

## Current phase: Phase 1, alongside the Phase 0 trials

- The owner runs the Phase 0 spikes on the Wyse while Phase 1 is built (`docs/handoff/phase1-handoff.md`,
  which wins over the plan). Phase 0 = the spikes in `spikes/` (0.1–0.12) with their run and cleanup steps.
- Phase 1 is built in waves of parallel agents (handoff §3). The shared interfaces are **frozen** in
  `docs/contracts.md`: an agent that needs a change reports it; only the lead edits contracts between
  waves. Each agent edits only the folders it was given.
- Anything a trial may overturn (browser, YouTube H.264 method, window/focus strategy, Windows edition)
  stays behind an interface until the owner's results settle it. Mark untested behaviour
  "needs device test" in `docs/STATUS.md`.
- The owner's build plan is not in the repository; a local copy for agents is in `.plan/` (gitignored).
- **Target platform: Windows** (Tiny10 now, maybe Windows 10 IoT Enterprise LTSC later). Keep each
  `platform` module so Linux can slot in later, but do not write Linux versions now.
- Every program checks what it needs at startup and prints `MISSING: <what>  How to fix: <how>`. Tiny10 may
  lack WebView2, Edge, the Store, Media Foundation, XInput and services. A missing Edge is never a
  failure: Brave or Chrome stand in.
- Builds happen on the Windows laptop (`npm run dist`), never on the Wyse. Keep it small: the Wyse has a
  small flash drive.

## Rules (plan §9.7, as amended)

1. Two programs, one rule: only the daemon (`launcherd`) touches other programs' windows and processes.
2. Streaming sites run in real browsers with one profile folder per app, never in the launcher's own webview.
3. No component library and no utility-first CSS framework. React, TypeScript and plain CSS with variables
   from the theme tokens.
4. Every colour, size and duration comes from the tokens (`theme/tokens.css`). `scripts/check_tokens.py`
   fails the check otherwise.
5. Movement follows the eight rules of plan §6.4 (only transform and opacity move; 150 ms focus moves;
   at most 6 % growth; no blur; shadows are images; one background; nothing runs when nothing changes;
   movement can be switched off). Lite mode is tested on every screen.
6. Nothing is claimed to work until it has been run on the Dell Wyse 5020 with the family's remote and
   controller. Results from this laptop are a baseline only.
7. No feature beyond the current phase, even if it looks small. Record requests in
   `docs/plan-amendments.md` instead.
8. Accessibility is blocking, not polish: focus visibility, text size and contrast must pass on every
   screen (text at least 7:1 on the background, labels at least 4.5:1, a focus ring visible on every tile
   colour, large text readable from across the room).
9. Unsafe Rust only in Windows platform modules, each block with a `SAFETY` comment.
10. Input works the same on every screen and shell (remote, gamepad, mouse, touch; one item always
   focused): it lives in `launcher/ui/src/core/`, and `npm run shots` runs the shell contract test.

## Safety on the build laptop (owner, after two crashes on 6 December 2026)

The laptop is the owner's work PC. Nothing an agent runs may freeze it, crash it or disturb its windows.

- **No GPU stress tests or renderer comparisons here.** Don't run OpenGL, Skia/GPU or Vulkan render
  benchmarks. Slint and other native UIs run on the software renderer only. GPU measurements belong on the
  Wyse or another test machine. (A hard freeze followed an OpenGL benchmark while a build ran.)
- **One heavy job at a time.** Never run builds, `npm run check`, benchmarks or several app instances in
  parallel, across agents too. Wait for one to finish before starting the next.
- **No synthetic input to the desktop:** no SendInput, keybd_event, SendKeys or similar. The key goes to
  whatever window is in front (a Windows Terminal crashed on one). Drive programs from inside themselves
  or in headless browsers.
- **The daemon runs here only with `TV_LAUNCHER_LAPTOP_TEST=1` and `TV_LAUNCHER_WINDOWED=1`**, and with a
  temporary `TV_LAUNCHER_CONFIG`.
- **Never install, change, roll back or switch drivers, display settings, power plans, the shell,
  autolaunch or registry settings.** Read-only queries are fine.
- **Save results to a file after every measurement,** and commit often, so a crash loses little.

## Checks

- `npm run check` runs everything below and must pass before any commit:
  `cargo fmt --check`, `cargo clippy --workspace --all-targets -D warnings`, `cargo test --workspace`,
  `oxlint --deny-warnings`, the TypeScript type check, `scripts/check_tokens.py`, `scripts/check_map.py`, and a syntax check of
  every PowerShell script with Windows PowerShell 5.1.
- **After every UI change run `npm run shots`** (Playwright picture check) and look at the screenshots in
  `shots/`. It fails on page errors and on any break of the shell contract test
  (`scripts/shell-contract.mjs`): unreachable items, lost focus, a missing focus ring, Home not working,
  clipped large text, Lite mode animating more than transform and opacity, mouse rules.
- There is no CI for now.

## Skills: order of work (plan §6.6)

1. Phase 0 spikes, without any design skill.
2. `/impeccable init` on the project at the start of Phase 1 (writes the design direction), then the
   default theme's token values.
3. Build the home screen with Impeccable, then run its `critique`.
4. Run `better-interface` on the home screen and give its ranked list to Impeccable.
5. Build the focus movement with Emil Kowalski's `animate` skill, then run `review-animations`.
6. For every feature after that: build, lint (Oxlint, Clippy), run `deslop`, extend the verification skill.
7. At the end of each phase: `thermo-nuclear-code-quality-review` with all tests passing, and Impeccable's
   `audit` over all screens.

Ownership (plan §6.3, plus the kickoff's addition): Impeccable owns the visual system (`better-ui`,
`better-typography`, `better-colors` only report); Emil Kowalski's animation skill owns movement
(`better-motion` and Impeccable's `critique` report); `better-interface` owns consistency and wording
(Impeccable's `audit` reports); **`better-accessibility` reviews every screen, and its focus, text-size and
contrast findings block the screen**. Oxlint and `deslop` own TypeScript quality, Clippy and rustfmt own
Rust; the thermo-nuclear review reports on both. The design direction written by `init` settles
disagreements. `heydamir/unslop` only for a screen that still looks generic. `create-verification-skill`
once, when the daemon reports its state (Phase 1).

Added for the Rust/Slint build (owner, 7 December 2026; sources in `.claude/skills/SOURCES.md`):
- `slint` (Slint's own skill, installed per machine) for every `.slint` change.
- `rust-best-practices` for Rust code; Clippy still has the last word.
- `systematic-debugging` before any bug fix: root cause first.
- `verification-before-completion` before claiming anything works (it complements rule 6; it doesn't replace
  the Wyse test).
- `test-driven-development` for bug fixes: a failing regression test first.
- `property-based-testing` (Trail of Bits, installed per machine) for proptest suites.
- `desktop-a11y-testing-coach` (on request) for planning the Narrator/NVDA checks of the screen-reader gate.

## Repository

- Repository: `https://github.com/tenfoot-tv/tenfoot` (public: Tenfoot is open source and for anyone; no personal details in the repository). The owner asked for a
  push after every wave; otherwise commit only when asked.
- Never commit `.claude/settings.local.json`, `dist/`, `shots/`, `target/` or `node_modules/`.
