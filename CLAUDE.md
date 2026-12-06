# TV launcher: agent instructions

A 10-foot launcher for a Dell Wyse 5020 (AMD GX-415GA, Radeon HD 8330E, 6 GB, small flash drive) used by
elderly people. The plan is `TV-launcher-build-plan.md` (kept by the owner); `docs/decisions.md` records
where the kickoff prompt and the owner's answers changed it, and `docs/plan-amendments.md` records
requests for later phases. Read both before changing anything.

## Current phase: Phase 0 only

- Phase 0 = the eleven spikes of plan §8.1, in `spikes/`, plus their run scripts, cleanup steps and the
  results template (`docs/phase0-results.md`). **Stop after Phase 0** and wait for the owner's results
  from the real device before writing any Phase 1 feature code.
- `crates/core`, `crates/launcherd` and `launcher/` are placeholders until Phase 1.
- **Target platform: Windows** (Tiny10 now, maybe Windows 10 IoT Enterprise LTSC later). Keep each
  spike's `platform` module so Linux can slot in later, but do not write Linux versions now.
- Every spike checks what it needs at startup and prints `MISSING: <what>  How to fix: <how>`. Tiny10 may
  lack WebView2, Edge, the Store, Media Foundation, XInput and services. A missing Edge is never a
  failure: Brave or Chrome stand in.
- Builds happen on the Windows laptop (`npm run dist`), never on the Wyse. Keep every spike small and
  give it a cleanup step.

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

## Checks

- `npm run check` runs everything below and must pass before any commit:
  `cargo fmt --check`, `cargo clippy --workspace --all-targets -D warnings`, `cargo test --workspace`,
  `oxlint --deny-warnings`, the TypeScript type check, `scripts/check_tokens.py`, and a syntax check of
  every PowerShell script with Windows PowerShell 5.1.
- **After every UI change run `npm run shots`** (Playwright picture check) and look at the screenshots in
  `shots/`. It fails on page errors and on a focused tile without a visible focus ring.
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

## Repository

- Commit only when asked; the owner wants a private GitHub repository (URL still to be given).
- Never commit `.claude/settings.local.json`, `dist/`, `shots/`, `target/` or `node_modules/`.
