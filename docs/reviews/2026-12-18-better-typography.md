# better-typography review: Tenfoot Slint build

## Scope and method

**In scope:** the type tokens (`launcher/slint/ui/tokens.slint` type section, `ui/core/look/tokens.slint` look styles, every `ui/screens/*/tokens.slint`), the bundled faces in `ui/fonts` and their imports in `ui/app.slint`, the shared text parts (`core/widgets.slint` Label, `core/basics.slint`, `core/rows.slint`, `core/frames.slint`), and how each shell sets its text.

**Evidence:**
- `shots/slint/estuary/*` (18 Dec): 1x, 2x, 640x480, many apps.
- `rainy-window-DEMO-1x/settings-2x` (14 Dec), `horizon-minimal-DEMO-settings-1x` (15 Dec) and `settings-general-middle-full-1x` (16 Dec).
- `buttons-full-1x` (7 Dec). This one is older than the 12 Dec size floors, so I used it only to judge line length.

**Font metrics measured, not assumed.** I read every bundled `.ttf` with a small header parser (hhea, OS/2 and hmtx; it ran no build). For each face it gives the natural line height Slint lays text at and whether the digits share one width:

| Face | Natural line (em) | Digits |
| --- | --- | --- |
| Atkinson Hyperlegible Next 450/650 | 1.300 | proportional |
| Lexend 450/650 | 1.250 | proportional |
| M PLUS 1p 400/500 | **1.485** (hhea; USE_TYPO_METRICS off) | tabular |
| Noto Sans 400 | **1.362** | tabular |
| Alata 400 | **1.380** | proportional |
| Inter, Inter Tight | 1.210 | proportional |
| Figtree, Barlow Semi Condensed | 1.200 | proportional |
| Plus Jakarta Sans | 1.260 | proportional |
| Instrument Sans | 1.220 | proportional |
| Space Grotesk 700 | 1.276 | proportional |
| Roboto, Mulish 700, Spline Sans Mono | 1.17 / 1.255 / 1.20 | tabular |

**Slint 1.19.1 capabilities checked in the compiler's `builtin_elements.rs`:**
- `Text` has `letter-spacing`, `line-height-factor` (a factor of the font's natural line, not of the font size), `font-metrics` and `stroke`.
- It has **no** font-feature, tabular-figures or text-transform property.

Web advice is translated to these properties below.

**Not repeated from `2026-12-18-better-interface.md`:** "PLAYING FROM" stored in capitals (the same pattern also appears at `themes/preview.slint:597,1110`, inside the design previews).

**Owner designs:** Blue Bar, Estuary and Crossbar copy the originals. Where a finding touches them, it is marked **report only** and is not a proposed change.

## Findings

### Line height and line boxes

| Severity | Location | Before | After | Why |
| --- | --- | --- | --- | --- |
| MEDIUM | `ui/tokens.slint:144`; used at `screens/living-room/screen.slint:68-69` (LineText), `:86-91` (BoxedLabel), `:174`; `core/basics.slint:244,260,270` (StatusLine); `screens/themes/screen.slint:403`; `screens/one-row/tokens.slint:33` | `line-height: 1.25` (React's CSS value), used as the height of one line for every face | Measure the line instead of assuming it. Use `probe.preferred-height` (BoxedLabel already has a probe), or `self.font-metrics.ascent - self.font-metrics.descent` for one line. Or add `line: float` to `LookStyle` with the measured value of the face (Atkinson 1.30, M PLUS 1p 1.485, Noto Sans 1.362, Alata 1.38, Inter 1.21) and read `Tokens.line-height` from it. | Slint lays each line at the font's natural height, not at 1.25 × size. Boxes come out short: by 4 % for the default Atkinson, 16 % in Estuary's Noto Sans and Nebula's Alata, and **19 % in the Crossbar look's M PLUS 1p**. BoxedLabel centres its natural-height label in a box 0.05 em per line shorter, so a 3-line tile name pushes 0.075 em into its neighbours. StatusLine's reserved line and glyph are sized for a line the text does not have. |
| MEDIUM | `core/widgets.slint:42-54` (the drawn `Text` in Label; every wrapping hint, note and intro uses it); also `core/basics.slint:285` (NoteRow), `core/rows.slint:71-75,153-156` (row hints), `screens/setup/parts.slint:15-19` | No `line-height-factor`, so wrapped text gets the face's own leading: Atkinson 1.30, Figtree and Barlow 1.20, Inter and Inter Tight 1.21, Instrument Sans 1.22 | Add `Tokens.wrap-leading` (target 1.45 em) and set `line-height-factor: root.wrap == TextWrap.word-wrap ? Tokens.wrap-leading / natural : 1`, where `natural` is the per-face value from the row above. That gives about 1.12 for Atkinson and 1.2 for Figtree, Barlow and Inter. Change the BoxedLabel and StatusLine arithmetic in the same pass. | Text that wraps to three or more lines needs at least 1.4. The Buttons note runs to three lines at 1x. At 2x, Settings hints and Setup intros wrap to 3–5 lines at 1.2–1.3. Tight leading is harder to track line to line from the sofa, which is where the large-text user reads them. |

### Measure

| Severity | Location | Before | After | Why |
| --- | --- | --- | --- | --- |
| MEDIUM | `screens/setup/tokens.slint:45` (used at `setup/parts.slint:18`, `setup/screen.slint:126`); `core/basics.slint:285` NoteRow and `core/rows.slint:71-75,153-156` hints have no cap at all | `text-measure: 52 * Tokens.rem` (fixed; does not follow the text size). Hints and notes fill the whole card. | `text-measure: 34 * Tokens.font-size-body`. Give the hint and NoteRow Labels `max-width: Tokens.text-measure` (move the token to `Tokens`). | Measured: Atkinson's average lowercase advance is 0.50 em. At body size, 52 rem holds about 90 characters per line. In `buttons-full-1x.png` the note runs about 96 characters per line, and a long hint in `settings-general-middle-full-1x` can run to about 95. The cap is 60–75. 34 em gives about 68, and because it is in ems the line stays the same length in characters at every text size. |

### Type scale

| Severity | Location | Before | After | Why |
| --- | --- | --- | --- | --- |
| MEDIUM | `ui/tokens.slint:173-179` | `micro` 1.1 rem and `body` 1.15 rem (22 px and 23 px at 1080p, 4 % apart). Each role is floored on its own (`max(floor, k * rem * text-scale * grow)`), so at the 0.75x desk setting `micro`, `body` and `label` all come out at 1 rem (`label` 1.0125 rem). | Merge `micro` into `body` (keep `font-size-micro`/`small` as aliases; its muted colour still marks it as quieter). Then floor one base and derive the rest from it, so the ratios hold at every scale: `base = max(font-size-floor, 1.15 * rem * text-scale * style.grow)`; `label = 1.17 * base`; `title = 1.57 * base`; `display = 2.26 * base`. | A step 1 px from its neighbour is not a step, and below 1x the hint, the row name and the credit line become one size. The hierarchy then rests on weight and colour alone. |
| MEDIUM | `screens/pop-sticker/tokens.slint:50,63,78,106,118,127,131,133`; `screens/rainy-window/tokens.slint:35,79` | `max(Tokens.font-size-label-floor, 0.7–0.9 * Tokens.rem * Tokens.text-scale)` | `max(Tokens.font-size-label-floor, 0.9 * Tokens.rem) * Tokens.text-scale`: floor the 1x size, then scale it | These sizes sit under the 1 rem floor at 1x, so the floor holds them flat until the text scale passes 1/k: Settings text (0.7) until 1.43x, the words (0.8) until 1.25x, and labels, sub lines, keys and counts (0.9) until 1.11x. At 1.25x, the first large-text step, half the words on the Pop Sticker home screen do not grow while the app names do. To the viewer, the text-size control looks broken. |

### Faces and weights

| Severity | Location | Before | After | Why |
| --- | --- | --- | --- | --- |
| MEDIUM | `core/look/tokens.slint:91-93` (Discover Rail: display `Mulish`, regular 400, strong 500); `:100-103` (Nebula: display `Alata`, strong 500); used with `Tokens.font-display` and `font-weight-strong` in 31 places, and with `font-weight-regular` for rail rows (`core/frames.slint:71-73`); `ui/tokens.slint:181` (`font-weight-clock: 500`, Lexend); `core/screensaver/screensaver.slint:136` (`font-weight: 800`, no family, so it follows the skin's body face) | The bundled files are `mulish-700` only, `alata-400` only and `lexend-450/650` (`app.slint:8-38`). A requested weight with no matching file is replaced by the nearest file the family has. | Discover Rail: bundle Mulish 400 and 500 (OFL, same source as the 700), or give `LookStyle` a `display-strong`/`display-regular` pair set to 700. Nebula: draw rail rows and section headers in `font-body` (Instrument Sans 400/500) and keep Alata for titles. Clock: `font-weight-clock: 450` (what renders now). Screensaver: a token such as `ScreensaverTokens.word-weight: Tokens.font-weight-strong` and an explicit family. | In the Discover Rail look, rail rows render Mulish 700 whether chosen or not, and every "strong" label is bolder than the design asked for. In Nebula, strong and regular display text both render Alata 400. The weight step the frame relies on to mark "here" is gone in both looks; colour is still there. A token that names a weight no file has misleads whoever tunes it next. The 800 literal also breaks rule 4 (every value from the tokens). |
| LOW | `core/look/tokens.slint:82,87` (Horizon and Horizon minimal `title: 300`, Inter) | Page titles in Inter Light at `font-size-title`: 36 px at 1080p, 27 px at 0.75x, about 24 px on a 1280 × 720 screen | `title: Tokens.font-size-title >= 28px ? 300 : 400`, or a `title-light-from: 28px` rule in the look | Weights 100–300 need 28 px or more. Below that, Inter Light's strokes thin out on a TV's scaler, and the Wyse-class devices output 720p often. |
| LOW (**report only**: Estuary is a faithful copy) | `screens/estuary/tokens.slint:14,64` | Clock in Roboto 100 at a fixed 3.5 rem. It is about 23 px in `estuary-DEMO-640x480.png`, where the thin strokes are about 1 px. | If the owner agrees: `weight-clock: clock-size >= 28px ? 100 : 400`. Roboto 400 is already bundled. | Same 28 px rule for thin weights. At 1080p (70 px) the clock is fine and matches the original. |

### Changing numbers

| Severity | Location | Before | After | Why |
| --- | --- | --- | --- | --- |
| MEDIUM | `screens/visualiser/screen.slint:103-110` (right-aligned: `x: parent.width - self.width - …`, skin face); `screens/guide/screen.slint:152-158` and `screens/lavender/screen.slint:250-256` (clock in the top-widget row, Barlow and Inter Tight); `screens/split/screen.slint:270-281` (small widgets `alignment: end`, Figtree); `screens/living-room/screen.slint:363-366` (Lexend) | Clocks set in faces whose digits differ in width. Atkinson's digits run from 414 to 650 units; Barlow, Figtree, Inter, Lexend and Alata vary the same way. Slint 1.19 has no font-feature property, so `tnum` cannot be switched on. | Hold a fixed slot: give the clock `width: probe.preferred-width`, where `probe` is a hidden Text with the same font and `HomeData.time` with every digit replaced by `0` (Rust can supply `time-probe`). Then align the clock inside that slot. Faces with tabular digits need nothing: Roboto (Blue Bar, Estuary), M PLUS 1p (Crossbar) and Mulish (Discover Rail clock). | Values that change need a fixed width. Here the right-aligned clock's left edge moves every minute, and in the Guide, Lavender and Split top rows the neighbouring widgets move with it. The player's elapsed time is left-anchored, so only its own end moves; that is acceptable. |

### Tracking and role consistency

| Severity | Location | Before | After | Why |
| --- | --- | --- | --- | --- |
| LOW | `screens/nebula/tokens.slint:51`, used at `screens/nebula/screen.slint:316` | `clock-tracking: -0.075 * Tokens.rem`, a length applied as is | `clock-tracking: -0.0156` (em), applied as `NebulaTokens.clock-tracking * self.font-size`, like the other six shells | Every other shell keeps tracking in em so it follows the size. This one only matches because the clock size happens to be fixed. |
| LOW | `screens/rainy-window/tokens.slint:33` (against the role comment at `ui/tokens.slint:167`) | `clock-size: max(floor, 3.8 * rem * text-scale)`: 152 px at 2x (`rainy-window-DEMO-settings-2x.png`) | `3.8 * Tokens.rem`, fixed like the core `clock` role, or note in the tokens that this shell's clock is meant to scale | The type system says the clock never scales. One shell quietly does the opposite, which takes room from the rows at large text. |

### Punctuation

| Severity | Location | Before | After | Why |
| --- | --- | --- | --- | --- |
| LOW | `src/screens/themes/mod.rs:845`; `ui/screens/themes/screen.slint:836`; straight apostrophes in about 50 rendered strings, e.g. `settings/screen.slint:305,706`, `themes/screen.slint:566,763`, `buttons/screen.slint:180` | `"Reading \"{name}\"..."`, `placeholder: "TVL2-..."`, `"What's playing"`, `"look's"`, `"keyboard's"` | `"Reading “{name}”…"`, `"TVL2-…"`, `"What’s playing"` (U+2019). The project already uses `…` in 73 places, so this is cleanup to that standard. | Rendered text uses typographic characters. Straight quotes and three full stops look typed rather than set, beside the many places that already use the proper characters. |

## Verification

**Checked:**
- Every bundled face is imported in `app.slint`. The requested weights match a shipped file in 9 of 12 looks; the exceptions are listed above.
- No text below weight 400 under 18 px.
- Every type role and shell token is in rem and multiplied by `text-scale`, except the clocks, logos and owner-fixed heroes, which are documented as fixed.
- Tracking is in em everywhere except Nebula.
- No clipping in `estuary-DEMO-home-2x`, `-menu-2x`, `-640x480` or `rainy-window-DEMO-settings-2x`. Long names elide or wrap to two lines with `…` in `estuary-many-apps.png`.
- Font metrics and digit widths were measured from the files themselves.

**Not verified:**
- How far the short line boxes actually overlap on screen. I found no Crossbar or Nebula settings shots at 1.5x or 2x, and I ran nothing.
- What the 0.75x collapse looks like. The `pin-and-text/*-0.75x` shots are from 7 Dec, before the 12 Dec floors.
- Whether Slint's text stack synthesises bold for Mulish or Alata when a heavier weight is asked for than the file has. Source reading only.
- Pop Sticker, Guide, Lavender, Split, Nebula and Crossbar on today's build (no fresh shots).
- Anything on the test device (rule 6).

## Verdict

**Approve, with work to do.** There are 12 findings: 0 HIGH, 7 MEDIUM and 5 LOW. No text was unreadable or clipped in the evidence inspected. The approval covers only the scope above, and the 7 MEDIUM items still need work. Estuary's clock item is for the owner to decide, because Estuary is a faithful copy.
