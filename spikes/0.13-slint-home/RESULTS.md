# Spike 0.13: the Living Room home screen in Slint

**Question (owner):** can the home screen in a native Rust UI (Slint) look as good as the current
React/WebView2 Living Room shell, while using clearly less memory and starting faster?

**Short answer:** NUMBERS_SUMMARY

Everything below was measured on this laptop on 6 December 2026. **Nothing here has been run on the
Dell Wyse 5020** (CLAUDE.md rule 6): the "weak device" row is an approximation only.

## What was built

`spikes/0.13-slint-home/` (crate `slint-home-spike`, binary `tenfoot-slint`), Slint 1.19.1:

- `ui/app.slint`: the Living Room home (wallpaper, both scrims, clock and date in Lexend, the network
  chip and the Settings button, the weather card with a 5-day forecast and the shell's own line icons,
  floating docks with titles, 4 tiles per dock width with the next row peeking in) and a minimal
  **Big & Clear** one-line layout from the same rows and skin (F7 switches).
- Focus: the core's thick ring (0.3 rem at 0.25 rem offset plus the dark inner ring), growth by the
  skin's `focusScale` (≤ 1.06) in `focusMs` (150 ms), the same prepared `focus-shadow.png` faded in (no
  blur), Down slides the rows so the focused row takes the first row's place and fades the header, Up
  from the first row reaches Settings, wide rows slide sideways only as far as needed. Lite mode drops
  the shadow; the only things that move are scale, opacity and position.
- `src/skin.rs`: loads a SkinV1 at run time (a `skin.json` or a `TVL1-` theme code, decoded and
  validated with `launcher_core::theme`), F5 cycles the skins given on the command line.
- `src/style.rs`: the "Tenfoot style sheet" (pack.css) proof, parsed with `cssparser`, F6 reloads it.
- `src/data.rs`, `src/icons.rs`: the sample rows and weather of `core/data/sample.ts`; the icons are the
  shell's own SVG paths, rasterised by Slint at the size drawn.
- Input: arrows, Enter, Esc, Home; `--text 1.5`; `--lite` (F8 toggles). `--keys down,right` and
  `--bench-focus 20` drive focus from inside the program (no synthetic keys reach the desktop).
- Accessibility: tiles and the Settings button carry `accessible-role: button` and a label; a polite
  live region names the focused item (see "Accessibility").

Run (from the worktree root):

```
cargo build --release -p slint-home-spike                      # femtovg (default)
cargo build --release -p slint-home-spike --no-default-features --features skia
cargo build --release -p slint-home-spike --no-default-features --features software
target\release\tenfoot-slint.exe --skin launcher\ui\src\shells\living-room\skin.json ^
    --skin spikes\0.13-slint-home\skins\daylight\skin.json ^
    --skin spikes\0.13-slint-home\skins\plum-night.code.txt --skin spikes\0.13-slint-home\packs\ocean\skin.json
```

Keys: F5 next skin, F6 reload pack.css, F7 Living Room / Big & Clear, F8 Lite on/off.

MEASUREMENTS

## Screenshots

All under `C:\Users\fertigq\Projects\tenfoot-launcher\.claude\worktrees\agent-aeeef2093ddc56ad5\spikes\0.13-slint-home\shots\`
(gitignored). Slint pictures come from the app's own `take_snapshot()` at 1920×1080; React pictures
from headless Edge (Playwright, 1920×1080) serving the main checkout's built `launcher/ui/dist`
(read-only), with the sample data.

| What | React (WebView2 engine) | Slint (femtovg) |
| --- | --- | --- |
| Full, 1× text | `react-full-1x.png` | `slint-full-1x.png` |
| Full, 1.5× text | `react-full-1.5x.png` | `slint-full-1.5x.png` |
| Lite, 1× | `react-lite-1x.png` | `slint-lite-1x.png` |
| Lite, 1.5× | `react-lite-1.5x.png` | `slint-lite-1.5x.png` |
| Down pressed (rows slide, header fades) | `react-skin-default-down.png` | `slint-full-1x-down.png` |
| Settings focused (Up from row 1) | (not taken) | `slint-full-1x-settings.png` |
| Skin: Living Room default | `react-skin-default.png` | `slint-skin-default.png` |
| Skin: Daylight (light, other fonts and radii) | `react-skin-daylight.png` | `slint-skin-daylight.png` (+ `-down`) |
| Skin: Plum night (from a `TVL1-` code) | `react-skin-plum-night.png` | `slint-skin-plum-night.png` (+ `-down`) |
| Pack: Ocean (pack wallpaper, pack icon, pack.css) | (React has no pack.css) | `slint-pack-ocean.png`, `slint-pack-ocean-right.png` |
| Pack: refused sheet (look unchanged) | | `slint-pack-bad-refused.png` |
| Big & Clear (second layout) | | `slint-bigclear-default.png`, `-daylight`, `-ocean`, `-1.5x` |
| Focused tile close-up (React / Slint full / Slint Lite) | `crop-shadow-compare.png` | |
| Software renderer | | `slint-software-full-1x.png` |

## Visual comparison (honest)

At 1× text the two are hard to tell apart side by side: same wallpaper, scrims, fonts, sizes, positions
(within 2–4 px), ring, tile colours, icons and forecast. Every difference found:

| Difference | Seen | Fixable? |
| --- | --- | --- |
| **Font rendering.** Slint rasterises glyphs itself; Edge (Skia + its own hinting) gives slightly crisper, thinner stems on the small text. Shapes, weights, spacing and kerning are the same (same TTF files, static 450 and 650 instances): at 2× zoom the weather card lines up letter for letter. | `crop-text-compare.png` (top React, bottom Slint, 2×) | Not exactly, and not needed: it reads equally crisp from the sofa. |
| **Anti-aliasing of shapes.** Rounded rectangles, the ring and the line icons: no difference visible at 2×. | crops | Same. |
| **The ring.** Same width (0.3 rem), offset and inner dark ring; corner radii follow the tile. | `crop-shadow-compare.png` | Same. |
| **The shadow.** The same `focus-shadow.png`, same insets, faded in over 150 ms. Identical. | crop | Same. |
| **The scrims.** The top-to-bottom gradient is identical; the corner scrim is a CSS radial gradient in React and a 256×256 prepared picture in Slint (Slint has a `@radial-gradient`, but only circles at the centre). The banding is invisible at 1×. | full shots | Same to the eye. |
| **Line height.** Tile names on two lines (1.5×, "The Roku Channel") sit slightly tighter in React (CSS 1.25) than in Slint (font default); the 1.5× dock starts ~8 px lower in Slint. | `*-1.5x.png` | Yes, with explicit line boxes like the clock. |
| **Weather days at 1.5×.** React's grid (`minmax(max-content, 1fr)`) makes the card ~60 px wider with more room between a day name and its icon. | `*-1.5x.png` | Yes (a width rule in the Slint layout). |
| **Day names.** React's sample data builds dates with `toISOString()` (UTC), so in the evening (US time) React shows "Today, Tue, Wed…" on a Sunday; Slint shows "Today, Mon, Tue…". A React sample-data quirk, not Slint. | weather card | React side. |
| **Lite mode in React keeps the shadow.** The skin's inline `--shadow-opacity-focused: 1` on `<html>` beats the `:root[data-mode="lite"]` rule in `theme/tokens.css`; checked in headless Edge: `data-mode=lite`, computed `--shadow-opacity-focused: 1`, the focused slot's `::before` opacity 1. React's full and Lite pictures are pixel-identical. Slint's Lite drops the shadow. | `react-lite-1x.png` | **A React bug to fix in Phase 1** (not touched here). |
| **A light skin with `wallpaper: none` in React** still draws the shell's dark fallback gradient under the light colours, so Daylight's dark clock is nearly unreadable (`react-skin-daylight.png`). Slint draws the skin's `background` colour. | daylight shots | **A React bug** (the Living Room's `--shell-living-room-wallpaper-gradient` layer is always drawn). |
| Settings tile: both shells leave it out of the rows (the header has a Settings button). | | Same. |

Verdict on looks: **no visible downgrade** in the Slint version at normal viewing; the differences are
sub-pixel text rendering and two layout details at 1.5× that are fixable.

CUSTOM

## What was hard

- **Line height.** Slint's `Text` has no `line-height`. The clock and temperature use CSS `line-height: 1`;
  the first version sat 20–40 px lower than React until each got a box one font-size tall with the
  glyphs centred, and "PM" placed on the clock's baseline by hand from `font-metrics`. Multi-line tile
  names still use the font's own line spacing, not 1.25.
- **Components have no size by default.** The focus ring, written as a component placed inside a tile,
  drew as a 10 px yellow dot in the middle of the tile until it was given `x, y, width, height`
  explicitly. The same applied to a theme pack's icon (it drew at its natural size, over the dock title).
  Easy to fix, easy to miss: a screen test like the shell contract test would be needed in Slint too.
- **Measuring layout.** React measures the docks (`offsetTop`) to slide the rows; Slint needs a
  `changed height` callback writing the first dock's height back to a property. It works, but it is the
  kind of two-way binding Slint warns about.
- **No CSS cascade.** Every themable property is an explicit `set-x ? x : default` expression per part,
  which is why the style sheet is limited to named parts and an allow-list.
- **Build time.** A clean release build of the crate (LTO, one codegen unit) takes about 5 minutes on
  this laptop; an incremental one about 2. The Skia build takes longer (it downloads a prebuilt Skia).
- **Accessibility property rules.** `accessible-role` must be a constant expression, so one Chip
  component cannot be "text" or "button" by a property; the role is set where it is used.

## Slint's licences, for an open-source project

Checked on slint.dev/pricing and the repository's `LICENSE.md` (6 December 2026):

| Licence | What it allows | What it means for Tenfoot |
| --- | --- | --- |
| **GPLv3** | Any application, including embedded systems, if the application is GPLv3 too. | Tenfoot would have to be released under GPLv3 (or a compatible licence). Fine for an open-source project that is happy with copyleft; it rules out a permissive (MIT/Apache) licence for the UI binary. The workspace `Cargo.toml` says `license = "UNLICENSED"` today, so the owner must choose. |
| **Royalty-free 2.0** | Proprietary **desktop, mobile and web** applications at no cost, *if you disclose that you use Slint* (for example the `AboutSlint` widget or the Slint badge). **Embedded systems are excluded**; it targets "one application among many" on a general-purpose computer. | Lets Tenfoot keep a permissive licence on Windows if an "About" line names Slint. **Guess, to check with Slint:** a Wyse or Raspberry Pi sold or set up as a single-purpose TV appliance (the Debian appliance) may count as an embedded system, which this licence does not cover. GPLv3 covers it. |
| **Commercial** | Proprietary applications including embedded; paid subscriptions (Startup/Individual, Small Enterprise, Enterprise) and, for embedded, per-device royalties. | Not needed for an open-source project. |

Plain reading: if Tenfoot is GPLv3, Slint is free everywhere, the appliance included. If Tenfoot wants a
permissive licence, Windows desktop is fine with the disclosure line, but the appliance needs a check.

## Accessibility (AccessKit and UI Automation)

- Slint 1.19 with the `accessibility` feature uses **AccessKit** through `accesskit_winit`
  (`accesskit_windows` 0.35 is in `Cargo.lock`), which exposes the element tree to **UI Automation** on
  Windows (Narrator, NVDA). Elements take `accessible-role`, `accessible-label`,
  `accessible-description`, `accessible-item-selected`, `accessible-live-region` and others (read from
  the Slint 1.19 compiler's property list).
- In the spike: every tile is a `button` with the app's name and `item-selected` when focused; the
  Settings button is a `button`, the network chip `text`; a polite live region names the focused item.
- **Not done, and needs work:** Tenfoot's focus is one `FocusScope` that moves a highlight, so UI
  Automation's focus stays on that scope; a screen reader hears the live region but cannot walk the
  tiles as focusable items. Slint has `accessible-delegate-focus` for this; wiring it to the
  row/column focus model is a real piece of work. **Not tested with Narrator or NVDA** (needs a test).
- The WebView2 version gets the browser's whole accessibility tree (ARIA, headings, `aria-label`) for
  free; today's React shell uses it.
- The visual accessibility rules (ring ≥ 4 px, 7:1 text, large text) carry over: the ring is drawn by
  the shell outside every themable part, and the skin's `contrast_warnings()` runs at load.

## Theme packs

Pieces a pack carries (plan-amendments "Themes and shells" §4, plus the owner's additions):

| Pack part | In the Slint prototype |
| --- | --- |
| `skin.json` | Loaded at run time, every field (table above). |
| Wallpapers (`pack:<file>`) | Works: `packs/ocean/wallpapers/ocean.jpg` (shot `slint-pack-ocean.png`). React's preview shows a built-in picture for `pack:` refs until the pack is installed. |
| Pack icons (`icons/<tile id>.svg|png`) | Works: `packs/ocean/icons/stremio.svg` replaces Stremio's monogram (`slint-pack-ocean-right.png`); `currentColor` takes the tile's text colour. |
| Small CSS file | Replaced by the **Tenfoot style sheet** (pack.css), below. |
| Theme code (`TVL1-…`) | Decoded with `launcher_core::theme::code` (`skins/plum-night.code.txt`); `--make-code` writes one. |
| Sounds | Not in the prototype (off by default in the plan; Slint has no audio, the daemon or a small crate would play them). |

### The Tenfoot style sheet (pack.css)

`src/style.rs`, about 300 lines with tests. `cssparser`'s tokenizer, then a hand-written reader:

- **Selectors:** `.tile`, `.tile:focus`, `.dock`, `.dock-title`, `.header`, `.clock`, `.weather-card`,
  `.chip`. Nothing else (no `body`, no combinators, no other pseudo-classes).
- **Properties:** `color`; `background` (colour, `linear-gradient(<deg>|to <side>, 2–3 stops)`, or
  `url(<file in the pack>)`); `border-color`, `border-width` (rem, at most 0.6), `border-radius` (rem);
  `font-family` (a bundled family only), `font-size` (rem, at least 1.2), `font-weight`; `padding`, `gap`
  (rem); `opacity` (0.6 to 1, so text keeps its contrast); `box-shadow: url(<picture in the pack>)` only.
- **Refusals,** one plain line each, and the whole sheet is refused (the skin's look stays):
  `outline`/ring properties ("the focus ring is drawn by the launcher and cannot be changed"), unknown
  properties ("layout stays with the shell"), blurred shadows, text under 1.2 rem, `!important`,
  `@import`/`@media`, web addresses or `..` in `url()`, unknown fonts, unknown parts. Real output for
  `packs/bad/pack.css`:

  ```
  The style sheet spikes\0.13-slint-home\packs\bad\pack.css is not allowed:
    - .tile:focus: tile:focus { outline }: the focus ring is drawn by the launcher and cannot be changed
    - .tile: display is not one of the properties a pack may set (layout stays with the shell)
    - .tile: box-shadow may only name a prepared picture: url(shadow.png); blurred shadows are not allowed
    - .dock-title: font-size 0.6rem is too small to read from the sofa (at least 1.2rem)
    - "body" is not a part name; use one of .tile, .tile:focus, .dock, .dock-title, .header, .clock, .weather-card, .chip
  ```
- **The ring cannot be touched:** it is not a part, ring properties are refused, and it is drawn after
  and outside the tile's own opacity, so even `opacity` on `.tile` cannot fade it.
- Text-on-background contrast under 4.5:1 on one part is a warning (printed), not a refusal.
- Two sheets, two looks: `packs/ocean/pack.css` (gradient docks, small radii, a light focused tile, an
  Atkinson clock) and `skins/daylight/pack.css` (flat white cards, a larger blue row title, a darker
  tile edge). F6 reloads the sheet without a restart.

**How much of a typical theme pack this covers (estimate, not measured on real packs):** the things a
pack usually changes on this screen (colours of each surface, gradients, a texture or picture behind a
dock, corner radii, borders, the font of a part, its size and weight, spacing inside a part, a prepared
shadow) are covered: roughly 80–90 % of what a "re-skin" wants. **It cannot:** move or resize anything
(the dock's position, tile width, the number of tiles across, header layout); hide or add elements;
animate anything (keyframes, a pulsing orb such as the "Reactor" idea); use blur, filters or
`backdrop-filter`; style states beyond `:focus`; target one tile. Those need a **shell** (built into the
app), or shell tokens in the skin (which already move the dock, the gaps and the tile size).

## Raspberry Pi note

- Slint's **LinuxKMS** backend draws straight to the display through DRM/KMS, with no X11 or Wayland:
  femtovg on **OpenGL ES 2.0**, Skia on GLES 2.0 or Vulkan, or the software renderer with no GPU at all;
  input through libinput (Slint docs, 6 December 2026; the docs call the backend "still experimental").
  `i-slint-backend-linuxkms` 1.19.1 is already in this workspace's registry.
- A Pi 4/5 (VideoCore VI/VII, GLES 3.1) should run the femtovg build; the software renderer is the
  fallback with no GPU driver. **Guess:** the 1080p wallpaper plus scrims is the heaviest part; the
  software renderer redraws only damaged regions, so focus moves should stay cheap. **Not tested on a
  Pi or the Wyse.**
- WebKitGTK on a Pi is the alternative the plan names; it was not measured here.

RECOMMENDATION
