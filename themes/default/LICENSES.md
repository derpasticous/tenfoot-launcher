# Default theme: licences and provenance

Everything in this folder is either original to this project or open-licensed. Nothing is copied from
Microsoft, Google, Apple, Roku or any other company (themes brief §3, PRODUCT.md "Originality").

## Wallpapers (`wallpapers/`)

| File | Used as | Origin |
|---|---|---|
| `dusk.jpg` | `bundled:dusk` (Living Room default) | Original. Drawn by `wallpapers/make_wallpapers.py` |
| `meadow.jpg` | `bundled:meadow` | Original. Same script |
| `ocean.jpg` | `bundled:ocean` | Original. Same script |
| `plum.jpg` | `bundled:plum` | Original. Same script |

The script draws large soft discs in the Material style (gradient fills, soft paper shadows, a little grain)
from fixed colour lists. It uses no source images, no fonts, no third-party artwork and no image
generator. Run it again with `python -I themes/default/wallpapers/make_wallpapers.py` (Pillow and numpy);
the output is deterministic. The script also checks that the clock and status areas stay dark enough for
white text at 7:1, and fails if a wallpaper breaks that.

Licence: the same as this repository's code; the owner may relicense them freely.

## Focus shadow (`launcher/ui/src/shells/living-room/assets/focus-shadow.png`)

Original. Drawn by the same script (a blurred rounded rectangle, black at 55 % opacity). The Living Room
shell shows it under the focused tile, because plan §6.4 allows shadows only as prepared pictures.

## Fonts (`launcher/ui/src/theme/fonts/`)

The launcher's one set of faces, shared by every shell and screen (declared in
`launcher/ui/src/theme/fonts.css`).

| File | Family | Licence |
|---|---|---|
| `atkinson-hyperlegible-next-latin.woff2`, `atkinson-hyperlegible-next-latin-ext.woff2` | Atkinson Hyperlegible Next (variable, weights 200–800), body text | SIL Open Font License 1.1, text in `OFL-atkinson-hyperlegible-next.txt` |
| `lexend-latin.woff2`, `lexend-latin-ext.woff2` | Lexend (variable, weights 100–900), display text | SIL Open Font License 1.1, text in `OFL-lexend.txt` |

- Atkinson Hyperlegible Next: Copyright 2020-2024 The Atkinson Hyperlegible Next Project Authors
  (https://github.com/googlefonts/atkinson-hyperlegible-next), designed for the Braille Institute of America.
  Chosen because it was drawn for readers with low vision (distinct I, l and 1, wide letter shapes).
- Lexend: Copyright 2018 The Lexend Project Authors (https://github.com/googlefonts/lexend), Reserved Font
  Name "RevReading Lexend". Chosen for the clock, temperature and titles: drawn for reading ease, and its
  zero is plain (Atkinson's zero is slashed, which makes a clock read "6:ØØ").

The WOFF2 subsets are the unmodified files Google Fonts serves (latin and latin-ext), fetched with
`impeccable font-fetch`.

## Weather icons, symbols and status icons

Original line drawings in `launcher/ui/src/shells/living-room/icons.tsx` (inline SVG, made for this project).
