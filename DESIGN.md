# Design: Tenfoot launcher

> **Being replaced (7 December 2026):** the visual redesign in `docs/handoff/visual-redesign-prompt.md` is the
> design direction now: the fixed "Instrument" palette for system screens, the six type roles, focus vs
> selected, per-shell art direction. Where this file and that prompt disagree, the prompt wins. This file is
> rewritten from the built result at the end of the redesign.

Taken from the built Living Room shell (React, `launcher/ui/src/shells/living-room/`), the default home
screen, before the Rust/Slint rebuild. Where this file and the code disagree, the code and
`launcher/slint/ui/tokens.slint` are right.

## Direction

- **Mode: Operate.** The screen is a tool used from a sofa, three metres away, by anyone with a
  TV remote. Calm and precise; nothing competes with the focused tile.
- **Thesis: a calm living-room wall.** A clock on the mantelpiece (top left), a weather card
  (top right) and the family's apps on a floating dock over a picture.
- **World:** a deep dusk background with large cut-paper discs (indigo, apricot, terracotta) and
  soft shadows printed into the picture, a translucent ink-navy dock with a hairline edge, and tiles
  as solid slabs in each app's own colour.

## Layout (1920×1080, 1rem = the TV base size)

- The clock and date sit top left. Under them is a status line: a network chip, a USB chip when a
  stick is in, and the **Settings** button, which has both a gear and the word "Settings".
- The weather card sits top right: the current temperature with its unit, one line of conditions
  ("Partly cloudy. High 38°, low 27°"), 5 days (high in bold, low muted, the condition spoken) and
  the Open-Meteo credit.
- The first row's dock starts at `--shell-living-room-dock-top`. Four tiles fill its width exactly,
  and the next row's title peeks in at the bottom.
- Pressing Down slides the rows up, so the focused row takes the first row's place, and the
  header fades out. Pressing Up on the first row reaches the Settings button. Wide rows slide
  sideways only as far as they need to.
- At 1.25x text and above (`data-large`), a compact layout applies: smaller icons, and the
  forecast days on two lines. The header steps back only if the first row would cover it.

## Type

- **Atkinson Hyperlegible Next** for body text, labels and tile names. It is built for low vision.
- **Lexend** for the clock, the temperature and row titles. Its zero is plain; Atkinson's slashed
  zero made the clock read "6:ØØ".
- Every size comes from the `--font-size-*` tokens. The clock and temperature have caps, so 1.5x
  text grows everything else without pushing the dock off the screen.
- Numbers use tabular figures.

## Colour

- Text is white on an ink-navy surface (`#0a0f24cc` over the wallpaper). Muted text is `#d6dcf0`.
- Accents: a sun yellow for weather suns, a pale blue for rain, a green dot for "Still open". The
  focused item gets a soft gray fill (the text colour at 19 %) and a thin edge in the text colour, drawn
  by the core (the owner's pick, 17 December 2026, as on Roku, Steam Big Picture and PS5). A home screen
  that marks the focus its own way keeps its mark (Blue Bar as in Kodi, the glass looks, Crossbar's glow).
  The thick yellow outline is the "Strong focus outline" option (`--focus-style bold`); the accent-coloured
  ring of before stays as `--focus-style c`.
- Two scrims (one in the top-left corner, one top to bottom) keep the clock legible on any picture.
- **Measured:** every text is at least 7:1, both on Dusk and on a pure white photo (lowest 8.0:1).

## Surfaces and depth

- The radii come from the skin: tile 1.2rem, card 1.4rem, dock 1.8rem.
- Each tile has a hairline light edge on an opaque base, so a white app colour still has a shape.
- Depth is only a prepared image: `assets/focus-shadow.png`, faded in under the focused tile. No
  `box-shadow` stacks, no blur and no backdrop-filter.

## Motion (plan §6.4)

- Only transform and opacity move. A focus move takes 150 ms and grows the tile by at most
  `--focus-scale` (1.06). The rows slide and the header fades at `--motion-screen`.
- **Lite mode:** the focused tile loses its shadow image. Everything else still moves only by
  position and fade.
- Nothing runs while nothing changes. The clock re-renders only when the core's `useClock` ticks.

## Tiles

- A tile shows the app's real icon, or a monogram in a rounded square, or a line symbol.
- Under the icon is the name, up to two lines.
- When the app is still running, the tile shows a "Still open" pill with a dot, and its spoken
  name ends in ", still open".

## Wallpapers

- `themes/default/wallpapers/make_wallpapers.py` draws Dusk, Meadow, Ocean and Plum, and checks
  that the clock area stays dark.
- `bundled:<id>` names one of them. The theme sets `--wallpaper-image`, and a token gradient stands
  in when it is missing.

## Copy

- Plain words, no jargon. Examples: "Opening YouTube", "This can take a few seconds.", "Press Home
  on the remote to come back here.", "No internet", "USB stick plugged in", "The weather will show
  here once the TV is online."
