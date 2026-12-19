# Tools and skills that would help now (18 December 2026)

Read-only research: GitHub and crates.io metadata (release dates and licences checked today with `gh api`
and the crates.io API), project docs and `scripts/recall.py`. Nothing was installed or run.
"Present" means it was found on this PC (`~/.cargo/bin`, `PATH`, `~/.claude/skills`, the project's
`.claude/skills`, `~/.claude/plugins`).

## What is already here (not proposed again)

- **Cargo tools:** clippy, rustfmt, miri, **cargo-mutants** (already used, `scripts/mutants.ps1`),
  rust-analyzer. **Plugin:** `rust-analyzer-lsp` (official marketplace).
- **Skills:** all of the project's `.claude/skills` (design, motion, writing, a11y-coach, TDD, debugging,
  rust-best-practices, thermo-nuclear review, state-machine and more), plus per-machine `slint` (skill only)
  and Trail of Bits `property-based-testing`.
- **Own test machinery that already covers ground:** `scripts/a11y-tree.ps1` (UI Automation read of 49
  views), `tests/a11y_*.rs`, `tests/memory.rs` and `soak.rs`, `scripts/rust-tests.mjs` (parallel test
  runner, half the cores), the shell contract test, NSIS installer with minisign-signed updates.
- **Gaps found in the repo:** no `deny.toml`, no third-party notices for the 895 crates in `Cargo.lock`
  (the dist only ships the font OFL files and wallpaper licences), no reference-image comparison in the
  screenshot tests (shots are only looked at), Slint's MCP server never used.

## Ranked picks

| # | Candidate | What it is | Licence | Last release | Present? |
|---|---|---|---|---|---|
| 1 | cargo-about | Third-party licence notices from `Cargo.lock` | MIT/Apache-2.0 | 0.9.3, 26 Oct 2026 | No |
| 2 | cargo-deny | Licence, advisory, duplicate and source policy for the dependency tree | MIT/Apache-2.0 | 0.22.3, 3 Dec 2026 | No |
| 3 | Slint Claude plugin (full) | slint-lsp, docs MCP, preview MCP, plus the skill already installed | GPL-3.0-only OR Slint licences | 1.19.1 (matches the pinned Slint) | Skill only |
| 4 | Slint embedded MCP server (`--features slint/mcp`) | Agent drives the running app from inside: UI tree, a11y props, screenshots, clicks | part of Slint | Slint 1.17+ (have 1.19.1) | Not used |
| 5 | cargo-nextest | Test runner with per-test processes, test groups, timeouts, retries | MIT/Apache-2.0 | 0.9.154, 14 Dec 2026 | No |
| 6 | Axe.Windows CLI | Microsoft's automated UIA rule checks (the engine of Accessibility Insights) | MIT | 2.4.2, 1 Nov 2024 (repo active Nov 2026) | No |
| 7 | image-compare (crate) or odiff (CLI) | Reference-image diff for the screenshot tests | MIT / MIT | 0.5.0 Aug 2025 / 4.5.1 Dec 2026 | No |
| 8 | cargo-machete or cargo-shear | Unused dependencies | MIT | 0.10.1 Nov 2026 / 1.14.1 Nov 2026 | No |
| 9 | cargo-llvm-cov | Line/branch coverage | MIT/Apache-2.0 | 0.9.4, 6 Dec 2026 | No |
| 10 | Trail of Bits `rust-review` skill | Multi-agent Rust security review (unsafe boundary, FFI, concurrency) | CC BY-SA 4.0 | repo pushed 17 Dec 2026 | No |
| 11 | Accessibility Insights for Windows + NVDA | Manual inspection / the screen-reader gate | MIT / GPL-2.0 | 1.1.2924 Jan 2025 / 2026.3.2 Dec 2026 | No |
| 12 | samply | Sampling profiler (ETW on Windows) for the Wyse | MIT/Apache-2.0 | 0.13.1 Feb 2025, repo active | No |

### 1. cargo-about (highest value: a real licence obligation)
- https://github.com/EmbarkStudios/cargo-about
- **Why Tenfoot:** the shipped `tenfoot.exe` and `launcherd.exe` statically link ~895 crates, most MIT,
  Apache-2.0 or BSD. Those licences require their copyright notices to travel with binaries. GPL-3.0 does
  not remove that duty, and today the dist carries only the font and wallpaper licences. cargo-about
  renders one `THIRD-PARTY-NOTICES.html` (or `.md`) from a template; `build-dist.ps1` would copy it into
  `licenses\`. Also useful later for the Linux appliance image (`docs/research/linux-2026-12/`).
- **Cost/risk:** one binary (prebuilt on GitHub Releases, or `cargo install`, which is a build). An
  `about.toml` lists accepted licences; Slint's triple licence needs a `clarify`/accepted entry. Adds a few
  hundred KB of text to the install (well within the 30 MB budget).

### 2. cargo-deny
- https://github.com/EmbarkStudios/cargo-deny
- **Why Tenfoot:** one `deny.toml` and `cargo deny check` gives four checks in one: **licences** (fails if
  a GPL-3-incompatible crate sneaks in, e.g. something GPL-2.0-only or with a non-free licence),
  **advisories** (RustSec database; covers what `cargo-audit` does, so skip cargo-audit), **bans**
  (duplicates: there are two HTTP stacks today, ureq + native-tls and reqwest + rustls, noted as a TODO in
  `crates/core/Cargo.toml`; deny would list every duplicated crate version) and **sources** (only
  crates.io). Fits as a line in `scripts/check.mjs`: it reads `Cargo.lock` and metadata only, no compile,
  seconds to run, so it respects "one heavy job at a time".
- **Cost/risk:** single binary. The advisory check needs network to fetch the database (git clone of
  rustsec/advisory-db, ~a few MB). Same authors as cargo-about; they share licence config ideas.

### 3. The full Slint Claude plugin
- https://github.com/slint-ui/ai-plugins (generated from the slint monorepo; plugin version 1.19.1)
- **Why Tenfoot:** only the `slint` *skill* was installed via `npx skills add`. The plugin also brings
  (a) **slint-lsp** for `.slint` diagnostics in the editor loop (the binary is not on this PC),
  (b) **slint-docs**, a remote read-only docs MCP (`https://docs.slint.dev/mcp`), and (c) **slint-preview**,
  a local node MCP whose `check_slint` compiles a `.slint` file and returns diagnostics plus a first-frame
  PNG headlessly. For a 30+ screen Slint UI, a per-file compile check without a full cargo build is a
  big saving on a machine where builds are heavy.
- **Note:** `.claude/skills/SOURCES.md` says Slint's skill has "no licence file". The plugin now declares
  `GPL-3.0-only OR LicenseRef-Slint-Royalty-free-2.0 OR LicenseRef-Slint-Software-3.0`; it still isn't a
  clean fit for vendoring into this repo's `.claude/skills`, so keep it per machine.
- **Cost/risk:** slint-lsp is a Rust binary (prebuilt in Slint releases); the preview server is Node and
  runs `--headless` (software, no GPU). The docs MCP sends queries to slint.dev.

### 4. Slint's embedded MCP server, as a dev-only build
- Documented in `~/.claude/skills/slint/guidance/reference/debugging-and-mcp.md`.
- **Why Tenfoot:** `SLINT_EMIT_DEBUG_INFO=1 SLINT_MCP_PORT=<port> cargo run --features slint/mcp` (and
  `SLINT_BACKEND=headless-software`) lets an agent walk the element tree, read accessibility properties,
  take screenshots and click/type *inside the app*. That satisfies the laptop rule "no synthetic input to
  the desktop" while giving agents a way to check a change in the real app instead of only through test
  harnesses, and to spot-check accessible names next to `a11y-tree.ps1`.
- **Cost/risk:** a separate feature build (another target directory's worth of disk: check free space
  first, the target folder already filled C: once). The server binds `127.0.0.1` only, but **it must
  never reach a release build**: do not add `mcp` to `Cargo.toml`, pass it on the command line only, as
  the Slint docs say. Its renderer may differ from the TV's; results stay "laptop baseline".

### 5. cargo-nextest
- https://nexte.st, https://github.com/nextest-rs/nextest
- **Why Tenfoot:** `scripts/rust-tests.mjs` already does process-per-program in parallel. nextest adds what
  that script lacks: **test groups** (`[test-groups] slint-ui = { max-threads = 1 or 2 }` to cap the
  memory-heavy UI suites while light unit tests run wide; this targets the run that died from low memory),
  **slow-test and hard timeouts** (a hung window test is killed instead of stalling the check), retries
  for flaky real-window tests, JUnit output, and Windows job objects that clean up leftover child
  processes. Each test runs in its own process, which suits Slint's "testing backend set once per process".
- **Cost/risk:** single prebuilt binary. Doc tests are not run by nextest (keep `cargo test --doc`).
  Replacing the custom runner is a choice, not required: it can live alongside.

### 6. Axe.Windows CLI (automated UIA accessibility rules)
- https://github.com/microsoft/axe-windows
- **Why Tenfoot:** rule 8 makes accessibility blocking. `a11y-tree.ps1` checks names and focus; Axe.Windows
  runs Microsoft's rule set (missing names, wrong control types, bounding rectangles off-screen,
  focusable-but-offscreen, duplicate names among siblings, etc.) against a process id and writes a
  `.a11ytest` file viewable in Accessibility Insights. AccessKit's mapping from Slint roles is exactly the
  kind of layer these rules catch problems in.
- **Cost/risk:** .NET; CLI is a zip from Releases (also a NuGet package). Read-only on the target window.
  **Slow releases** (last November 2024), though the repo is still maintained. Some rules are written for
  classic Win32/XAML and will give noise on a custom-drawn UI; triage once and keep a baseline.

### 7. Reference-image diff for the screenshot tests
- **image-compare** crate: https://github.com/ChrisRega/image-compare (MIT, SSIM/RMS/hybrid compare,
  returns a diff image). Fits inside the existing Rust shot tests with no new tool.
  **Watch:** single maintainer, last release August 2025.
- **odiff** CLI: https://github.com/dmtrKovalenko/odiff (MIT, very fast, antialiasing-aware, active).
  Fits a script over `shots/` against a reference folder.
- **Why Tenfoot:** dozens of shells, skins, sizes, Lite mode and large text are screenshotted, but a
  regression is only caught if someone looks. A per-shot difference threshold would flag changes for a
  human (or `better-interface`) to judge. The software renderer is deterministic, which makes this
  practical.
- **Avoid as a dependency:** `dssim`/`dssim-core` (AGPL-3.0): fine as a separate CLI, but not worth adding
  AGPL terms to the test code.
- **Cost:** reference images take disk/repo space; keep them out of git (like `shots/`) or keep only a
  small set at one size.

### 8. cargo-machete or cargo-shear (unused dependencies)
- https://github.com/bnjbvr/cargo-machete, https://github.com/Boshen/cargo-shear
- **Why:** after the Tauri-to-Slint move there are likely leftover dependencies; each unused crate is build
  time on the laptop and possibly size. Both are text-based (no compile), seconds to run. cargo-shear is
  more precise (also finds deps that should be dev-deps); machete is the older and more used one. Prefer
  either over `cargo-udeps`, which needs nightly and a full build.
- **Risk:** false positives with macros or `cfg` code; check each before removing.

### 9. cargo-llvm-cov
- https://github.com/taiki-e/cargo-llvm-cov
- **Why:** shows which parts of the daemon (window/focus code, updater, input map) no test touches, to
  aim the next tests and the mutation runs. Pairs with cargo-mutants already in use.
- **Cost/risk:** needs the `llvm-tools-preview` rustup component and an **instrumented second build**:
  heavy and a lot of disk. Run rarely, by itself, after checking free space. Medium priority.

### 10. Trail of Bits `rust-review` (Claude Code skill/plugin)
- https://github.com/trailofbits/skills/tree/main/plugins/rust-review
- **Why:** rule 9 allows `unsafe` only in Windows platform modules; there are ~190 `unsafe` mentions across
  `crates/` and `launcher/slint/src`. This skill runs clustered workers (unsafe boundary, FFI,
  concurrency, DoS) built from RustSec bug classes, with SARIF output. It complements the
  thermo-nuclear review, which is about quality rather than soundness.
- **Cost/risk:** CC BY-SA 4.0 (install per machine, like `property-based-testing`; don't vendor into the
  repo). It spawns many parallel subagents: costs usage; pick `sonnet` workers and scope it to
  `crates/launcherd/src/platform` and `crates/core/src` Windows parts.
- Same repo, lower value here: `supply-chain-risk-auditor` (covers npm/PyPI/Go, **not Cargo**, so it only
  helps for the remaining Node tooling), `open-sourcing` (a checklist for public repos: SECURITY.md,
  licensing metadata; worth one read since the repo is public), `mutation-testing` (uses mewt/muton, not
  cargo-mutants; skip).

### 11. Accessibility Insights for Windows and NVDA (manual, on the TV PC)
- https://github.com/microsoft/accessibility-insights-windows (MIT; **last release January 2025**, repo
  still pushed) and https://www.nvaccess.org (NVDA 2026.3.2, December 2026).
- **Why:** the screen-reader gate (STATUS: "Narrator and NVDA: needs device test") is the blocker for
  merging `slint-rebuild`. Accessibility Insights' live inspect mode plus `desktop-a11y-testing-coach`
  (installed) plan the run. Both are installs, so **owner's call**, and better on the test machine than on
  the work laptop. NVDA has a portable mode that needs no installation.

### 12. samply (performance on the test device)
- https://github.com/mstange/samply (MIT/Apache-2.0; last release February 2025, repo very active)
- **Why:** the software renderer on a GX-415GA is the performance limit. samply records a sampling profile
  of `tenfoot.exe` and opens it in the Firefox Profiler, showing which Slint/Rust functions eat frame time.
- **Cost/risk:** on Windows it uses ETW and needs an **elevated** prompt. Belongs on the Wyse or another
  test machine (the laptop safety rules keep measurements off it). Alternative: Windows Performance
  Recorder from the Windows ADK, heavier.

## Considered and not recommended

| Candidate | Why not |
|---|---|
| cargo-audit | Covered by cargo-deny's `advisories` check. |
| cargo-udeps | Needs nightly and a full build; machete/shear do enough. |
| cargo-vet, cargo-crev | Review-trust workflows sized for teams; too much process for this project. |
| cargo-cyclonedx / cargo-sbom / syft (SBOM) | No one asks Tenfoot for an SBOM yet; cargo-about covers the GPL-side duty. Revisit if a distro or the appliance image needs one. cargo-auditable (embeds the dependency list in the exe for later audits) is a cheap later add. |
| cargo-dist | Builds its own installers and release flow; clashes with the existing NSIS installer and minisign-signed updater. |
| WiX v6/7, MSIX | NSIS is in place and tested. WiX v6+ adds the Open Source Maintenance Fee terms; MSIX needs a paid certificate (`recall`: decided 8 December). |
| cargo-semver-checks | For published library crates; Tenfoot publishes none. |
| cargo-geiger | Counts `unsafe` in all dependencies; noisy, and the project's own `unsafe` is already ruled by Clippy and rule 9. |
| cargo-bloat | Would help the 30 MB budget, but **unmaintained since May 2024** and Windows/PE support is limited. |
| WinAppDriver | **Effectively abandoned** (last release November 2020). |
| ViGEmBus (virtual gamepad for controller tests) | **Archived 2023**, and it is a kernel driver: installing drivers is forbidden on the laptop. Controller logic is better tested through the existing button-map unit tests plus the real controller on the Wyse. |
| Third-party UI Automation MCP servers (FlaUI-MCP, uiautomation-mcp, windows-gui-mcp, DriveNET) | They click and type into real desktop windows from outside, which the laptop rules forbid; young, single-maintainer projects; DriveNET is proprietary. Slint's own MCP (pick 4) does the same job from inside the app. |
| gitleaks / trufflehog | The repo is public and personal details are a concern, but no secrets live in the code today; trufflehog is AGPL. A one-off gitleaks scan of history is reasonable if wanted. |
| zizmor | Lints GitHub Actions; there is no CI. |
| Tracy | Needs code instrumentation; samply needs none. |

## Suggested order

1. cargo-deny + cargo-about together (one config session, both read `Cargo.lock`; closes a licence gap
   before the next public release).
2. Full Slint plugin (slint-lsp, preview MCP) for `.slint` work.
3. Slint MCP dev build for agents to check changes in the running app.
4. nextest with a test group capping the UI suites, if the low-memory failure comes back.
5. Axe.Windows on the next a11y pass; image diff for the shot tests when the screens settle.

## Adopted (owner's OK, 18 December 2026)

- **cargo-deny** 0.22.3: `deny.toml`, a step of `npm run check`. First run: every licence fits; two serde_json
  advisories (RUSTSEC-2026-0649, -0650) fixed by updating to 1.0.157; chrono's "unmaintained" notice is ignored
  with a reason until the jiff move on the backlog.
- **cargo-about** 0.9.3 (installed with `--features cli`): `about.toml` and `resources/licenses/about.hbs`;
  `npm run notices` writes `resources/licenses/THIRD-PARTY-NOTICES.html`, which `build-dist.ps1` copies into
  `licenses\`. Rerun after any dependency change.
- **Slint plugin** 1.19.1 (user scope) with **slint-lsp** 1.19.1: `.slint` diagnostics, the docs server and the
  headless preview.
- **Screenshot compare**: `scripts/compare_shots.py` with Pillow (no new download), `npm run shots:compare` and
  `npm run shots:accept`; the good set lives in `shots/baseline` (not committed).
- **cargo-nextest** 0.9.154 is installed but not wired in: `scripts/rust-tests.mjs` already runs each test
  program as its own process at half the cores; switch only if the low-memory failure comes back.
