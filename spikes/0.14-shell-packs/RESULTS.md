# Spike 0.14: shell packs (a whole shell as a folder of `.slint` files)

**Question (owner):** can a whole Tenfoot shell, the home-screen layout and not only its colours, be a
folder of `.slint` files and pictures that someone copies from a GitHub repository, and that Tenfoot
switches to at run time? In the owner's words: "the ability to copy paste code from someone's repo to
completely change the vibe".

**Short answer: yes.**
- A pack folder is compiled at run time by `slint-interpreter` in about 10-25 ms. It is shown inside
  the core's own window, and the core keeps its focus walk, Home, Back, mouse, notices, Lite mode and
  overlays.
- Two packs work:
  - **Living Room**, ported from the built-in shell, renders **pixel-identical** to the built-in.
  - **Tall List** is a different layout: a vertical word menu, a sliding app list and a big backdrop.
- A self-check runs the core's contract rules against a pack before it is enabled. It passes both
  packs and refuses all 12 broken or hostile test packs, each for the right reason.
- **What it costs:**
  - **+4.5 MB** exe (+30 %);
  - **+8-16 MB** memory while a pack is loaded;
  - about **25 ms** more to the first frame;
  - Living Room focus moves cost the same as built in (laptop, software renderer).
- **The core must keep two things:** the focus ring and the speed check. A pack can be slow (Tall List
  was until its backdrops were fixed), and some time-dependent tricks get past a static check.

Measured on the build laptop on 7 December 2026, on the software renderer. **Nothing here has been run
on the Dell Wyse 5020** (CLAUDE.md rule 6). The "2 cores, below normal" rows are a rough stand-in, not
the Wyse.

## What was built

All of it sits behind the cargo feature `shell-packs` in `launcher/slint`. Without the feature, the
default build is unchanged:
- the same code, plus an empty `PackHost` component;
- `--shell-pack` prints a `MISSING:` line;
- the exe is the same size, 14,662,144 bytes.

- **Host:** `ui/pack-host/on/pack-host.slint` places a `ComponentContainer` (experimental in Slint 1.19,
  enabled by `ui/pack-host/on/slint-project.json`) on the screen `"pack"`. `ui/pack-host/off/` is the
  empty stand-in. The core's overlays (Home button, notice, "Opening ...") are drawn above it.
- **API files a pack imports:** `ui/pack-api/tenfoot.slint` (`@tenfoot`) and `ui/pack-api/core.slint`
  (`@tenfoot-core`, used only by the core's wrapper). Both are built into the exe and served from a
  virtual folder. The draft contract is in [API.md](API.md).
- **Loading:** `src/packs/`:
  - `manifest.rs` reads and validates `pack.json`;
  - `scan.rs` checks the files and the source text;
  - `load.rs` compiles the pack with a file loader that refuses anything outside the pack and the API;
  - `bridge.rs` mirrors the core's globals into the pack and forwards the pack's focus callbacks.
- **The pack screen:** `src/screens/pack/` passes HomeData and focus to the pack through `ShellApi`.
  `open-settings`, rows and tiles act as they do on the built-in screen.
- **Command line:**
  - `tenfoot --shell-pack <folder>` loads a pack after its checks. On any problem it prints the problems
    plainly and stays on the built-in shell.
  - `tenfoot --check-pack <folder>` runs the full self-check headless in its own process.
  - `--pack-set id=value` sets a pack setting.
- **Packs**, in `spikes/0.14-shell-packs/packs/`:
  - `living-room/`, made by `port_living_room.py`: a copy of the built-in screen. Tile size, dock
    position and the running colour are settings; the weather card is in a widget slot.
  - `tall-list/`: a new layout. Its settings are the marker colour, the menu width and how much to darken
    the picture; the top-right corner is a slot (clock or weather). The backdrops are original, drawn
    by `make_backdrops.py`.
- **Bad packs:** `bad-packs/` holds 13 cases made by `make_bad_packs.py`, with the expected refusal of
  each in `expected.json`.
- **Tests:**
  - `tests/packs.rs` checks both packs and every bad pack.
  - Three ignored tests: `tests/pack_shots.rs` (pictures), `tests/pack_bench.rs` (timings) and
    `spikes/0.14-shell-packs/measure.ps1` (memory and window start).

## Measurements

Raw results: `results/sizes.txt`, `results/selfcheck.txt`, `results/bench.txt` (each run labelled) and
`results/memory.txt`.

### Exe size (release, software renderer)

| Build | Bytes | |
| --- | --- | --- |
| default features | 14,662,144 | |
| `--features shell-packs` | 19,128,832 | **+4.47 MB (+30 %)** |

The extra is `slint-interpreter`: the Slint compiler and the interpreter. It also includes the testing
backend's software renderer, which the self-check uses.

### Compile and show (release, testing backend, software renderer, 1920x1080)

| | Living Room pack | Tall List pack | Built-in |
| --- | --- | --- | --- |
| Compile, first in the process (cold) | 22-24 ms | 11-12 ms | (compiled into the exe) |
| Compile again (warm, median of 5) | 20-22 ms | 11-12 ms | |
| Load to first full frame | 62-92 ms | 53-76 ms | 37-39 ms (first frame) |
| Window exists after start (real window, 1280x720) | 56-73 ms | 39 ms | 24-47 ms |
| Self-check, `--check-pack` (full, Lite, 1.5x) | 3.0 s, 8 items | 2.4 s, 6 items (7.6 s with the SVG backdrops) | |
| 2 cores, below normal (NOT the Wyse): compile / load to first frame | 22 ms / 85 ms | 11 ms / 53 ms | 37 ms |

The laptop is fast, so "2 cores at below-normal priority" changes almost nothing: the work runs on one
thread. Only the Wyse can say how long a pack takes there. As a rough guess, scaling by the 0.13 spike's
laptop-to-Wyse ratios, the compile might take a few hundred ms, once, at start.

### Memory (release, real window 1280x720, `--sample`, after 10 s)

| | Working set | Private |
| --- | --- | --- |
| Built-in shell, default exe | 39.7 MB | 15.9 MB |
| Built-in shell, shell-packs exe | 39.9 MB | 15.9 MB |
| Living Room pack | 56.3 MB | 30.1 MB |
| Tall List pack (SVG backdrops, first version) | 50.1 MB | 23.4 MB |
| Tall List pack (PNG backdrops, as committed; a later run where the built-in showed 35.3 / 15.7 MB) | 51.8 MB | 29.8 MB |

Loading a pack costs about 8-16 MB of working set and 8-14 MB private. Most of it is likely the
interpreter keeping its compiled document, type loader and debug info; Tall List's three decoded
full-screen PNGs are part of its share. The exe that can load packs costs nothing while it shows the built-in
shell.

### Focus-move frame time (release, software renderer, full 1920x1080 redraw per frame)

20 moves per shell, 12 frames each (n = 240), each frame a full `take_snapshot`. These are full-frame
costs; the real window redraws only the dirty part.

| | Median | p95 | Max |
| --- | --- | --- | --- |
| Built-in Living Room | 20.2-21.5 ms | 25-31 ms | 29-33 ms |
| Living Room pack | 21.8-22.0 ms | 29 ms | 31-36 ms |
| Tall List pack, first version (3 full-screen SVGs, `image-fit: cover`) | **91-109 ms** | 120-126 ms | 127-142 ms |
| Tall List pack, the same without its pictures (experiment) | 15.1 ms | 18 ms | 20 ms |
| **Tall List pack as committed** (1920x1080 PNGs, hidden at opacity 0) | **32-36 ms** | 34-48 ms | 40-97 ms |

A Living Room pack draws as fast as the built-in Living Room. **A pack can be slow, though.** Tall
List's first version spent about 75 ms a frame redrawing full-screen SVG pictures on the software
renderer. PNGs at screen size, plus `visible: self.opacity > 0` on the layers that fade out, brought it
to about 34 ms (the remainder is the two-picture cross-fade). Today's self-check does not measure speed.
It should (see "What the core needs").

## The API (draft)

See [API.md](API.md). In short:
- A pack imports one library, `"@tenfoot"`: the skin's `Tokens`, the core's `Focusable` (the only way to
  make something focusable, and it draws the core's ring), `Label` (text that reports clipping),
  `HomeData` (rows, tiles, clock, weather) and `ShellApi`:
  - `api` (version 1);
  - `rows` as shown;
  - the focused row and column, and the last ones;
  - the weather label and credit;
  - `notice`;
  - `safe-theme`.
- A pack exports a component (`Home` by default) and, if it has settings or slots, a `PackSettings`
  global whose properties match `pack.json`.
- Focus ids: `tile-r-c`, `row-r`, `open-settings` (required).

## Safety

What a pack can and cannot reach. ✔ = the core enforces it; ◐ = caught by the self-check;
✘ = not caught today.

| Risk | Status | How |
| --- | --- | --- |
| Read files outside the pack (`@image-url("../..")`, absolute paths) | ✔ | the scan refuses them, and the compiler's file loader answers only paths inside the pack or the API folder |
| `import` from outside the pack, other libraries, `std-widgets` | ✔ | the scan, plus the file loader |
| Network access | ✔ | the Slint language has none; the interpreter loads only local files through our loader |
| Run programs, read the disk, call the daemon | ✔ | the language cannot; callbacks reach only `Focus` (index-of, hover, click, back, wheel), and the core decides what a click does |
| Fonts: import a font file, name a system font | ✔ | font imports are refused; `font-family` must be a bundled family |
| Take input or the keyboard focus (`FocusScope`, `TouchArea`, `TextInput`, `Timer`, popups, windows ...) | ✔ | refused by the scan, so input reaches the core's `FocusScope` |
| Write the core's globals (`Tokens.color-focus = ...`) | ✔ | refused by the scan; `Focus` is not exported to packs |
| Cover Home, the notice or "Opening ..." | ✔ | the core draws them above the pack |
| Animate layout, size or colour (Lite mode rule) | ✔ | only `x`, `y`, `opacity` and `transform-scale-*` may be animated; `animation-tick()` is refused |
| Hide or cover the focus ring, fade it, recolour it | ◐ | the self-check renders frames and needs one ring at least 4 px, on screen, at least 60 % in the focus colour, in full, Lite and 1.5x |
| Go transparent, or show no items | ◐ | the self-check refuses "no focusable items" |
| Unreachable items, broken Home, hover not focusing, clipped labels at 1.5x | ◐ | the self-check |
| Endless motion when nothing changes | ◐ | the self-check requires no active animation when idle |
| Very slow drawing (huge pictures, full-screen SVG) | ✘ | not measured; see "What the core needs" |
| Time-dependent tricks (hide the ring when the clock shows a given minute) | ✘ | a check at one moment cannot prove a property for all states |
| Huge `for` loops or big pictures to stall or fill memory | ◐ | the file limits (64 files, 8 MB per picture, 32 MB in all) bound the inputs, but a `for` over a large number is not bounded |
| Misleading text (a fake "Update now" label) | ✘ | the labels are the pack's own; the core's notice is above it, but nothing checks the words |

**Verdict:** a pack is about as dangerous as a theme. It cannot reach files, the network, programs or
input. The serious remaining risks are that it hides the focus ring in some state the check did not
visit, and that it runs too slowly for the Wyse. The core should own both, rather than trust the check.

## What the core needs before packs ship

1. **A core-drawn focus ring for packs.** Draw the ring as a core overlay at the focused item's place,
   so a pack cannot hide it in any state. `Focusable` would then only report its geometry.
2. **A speed check:** the self-check times focus-move frames on the software renderer and refuses (or
   warns about) a pack above a budget. On the Wyse, a run-time guard should drop back to the built-in
   shell if frames stay slow.
3. **A run-time fallback:** if the pack shows no focusable item, or the ring leaves the screen, go back
   to the built-in shell and say why.
4. **Limits for the check process:** a timeout and a memory cap for `--check-pack` (it already runs in
   its own process), and a bound on `for` repeat counts in the scan.
5. **API freeze:** `Tokens`, `Focusable`, `Label`, `HomeData` and `ShellApi` become a public contract
   (`docs/contracts.md`), versioned by `ShellApi.api`.
6. **Pinning:** `slint-interpreter` is pinned to `=1.19.1` with its `internal` feature
   (`create_embedded`, `debug_info`), which has no stable API. A Slint upgrade must re-run
   `tests/packs.rs`. `ComponentContainer` is still experimental in Slint 1.19.
7. **A settings screen for packs** (later phase): `pack.json` settings are validated today but there is
   no UI.
8. **The 1.19 edition:** the feature build uses edition 1.18 in `slint-project.json`. The build prints a
   warning to review the 1.19 changes.

## Licence notes

- `slint-interpreter` is published under the same licence as Slint itself:
  `GPL-3.0-only OR LicenseRef-Slint-Royalty-free-2.0 OR LicenseRef-Slint-Software-3.0`. Shipping it
  adds no new licence terms beyond what Tenfoot already accepts for Slint.
- A pack is Slint source loaded at run time. Each pack's `pack.json` names its own licence and author.
  Both example packs say "Same licence as Tenfoot". Their art is original: the Living Room focus shadow
  comes from the built-in shell, and the Tall List backdrops are drawn by `make_backdrops.py`.
- A pack copied from someone's repository keeps its author's licence. The core should show
  `name`, `author` and `licence` from `pack.json` before enabling a pack.

## Recommendation: Reactor, Meadow and Marquee

**Build Reactor, Meadow and Marquee as packs**, with the Living Room shell staying built in as the
fallback. The work above shows that:
- a whole different layout fits the pack API;
- the core keeps input, focus, Home, the overlays and accessibility checks;
- a pack draws as fast as the built-in shell when it uses screen-size pictures.

Building the three shells as packs also tests the pack API with real shells before it is frozen.
Conditions:
1. Items 1-3 of "What the core needs" come first: the core-drawn ring, the speed check, and the
   run-time fallback.
2. The three shells are first-party packs: shipped in the installer, checked at build time by
   `tests/packs.rs`, and loadable by the same path as a pack from GitHub.
3. Each shell is measured on the Wyse (focus moves, memory, compile time at start) before it is called
   working. If the extra ~15 MB, or the compile at start, is too much on the Wyse, a shell can still be
   compiled into the exe from the same `.slint` files: the pack API does not stop that.

## Screenshots

Taken by `cargo test -p tenfoot-ui --features shell-packs --test pack_shots -- --ignored` (testing
backend, software renderer, 1920x1080). Stored in `spikes/0.14-shell-packs/shots/` (not committed):

| Picture | Shows |
| --- | --- |
| `pack-living-room-full-1x.png` | the Living Room pack; 0 pixels differ from `builtin-living-room-full-1x.png` |
| `pack-living-room-lite-1x.png`, `pack-living-room-full-1.5x.png` | Lite mode and 1.5x text; identical to the built-in pictures |
| `pack-living-room-move1-right.png`, `pack-living-room-move2-down.png` | after Right, then Down; identical to the built-in |
| `pack-tall-list-full-1x.png` | Tall List: the word menu, "Watch" focused, its apps beside it over the dusk backdrop |
| `pack-tall-list-move1-right.png` ... `move4-right.png` | moving into the app list, back, down to "Make it yours" (night backdrop) and right |
| `pack-tall-list-lite-1x.png`, `pack-tall-list-full-1.5x.png` | Lite mode and 1.5x text |
| `pack-tall-list-settings-changed.png` | the same pack with other `pack.json` settings (marker colour, menu width, darkness) |
