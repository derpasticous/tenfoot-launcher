# better-colors review: Tenfoot Slint build (18 December 2026)

## Scope

- **Colour sources:** `crates/core/src/theme/` (`presets.rs`, `contrast.rs`, `shells.rs`), `crates/core/src/skin.rs`, `launcher/slint/ui/tokens.slint`, every `ui/screens/*/skin.json` and `tokens.slint`, and `launcher/slint/src/screens/themes/colour.rs`.
- **Role use:** I grepped every `.slint` file for `color-accent`, `color-selected`, `color-warning` and hard-coded hex values, then read the call sites that put text or a focus mark on a colour.
- **Every built-in skin and all 60 ready-made sets:** I computed 19 role pairs for each with a script (WCAG relative luminance, with alpha laid over the background).
- **Rendered pairs:** measured from the PNG pixels in `shots/slint/estuary/` (today's shots) and `shots/slint/blue-bar/` (15 Dec). Where a set was never rendered, I computed the ratio from a factor measured on the default render and say so.
- **Known issue, not repeated:** the HIGH finding of `2026-12-18-better-interface.md` (theme codes and the colour editor check text only against `background`). Finding M2 lists more cases of the same gap.

Blue Bar and Estuary copy owner-chosen designs. Their findings below report **differences from rule 8**. The proposals are options for the owner, not fixes to apply.

## Findings

### Required contrast: text and focus marks

| Severity | Location | Before | After | Why |
| --- | --- | --- | --- | --- |
| HIGH | `ui/screens/blue-bar/tokens.slint:33` (`dim`); used at `ui/screens/blue-bar/screen.slint:611,634` | Category words that are not chosen ("SYSTEM", "TV SHOWS") are `dim` = text mixed to `#505050`. On the bar body (`#202020` to `#060606`) they measure **2.02 to 2.51:1** (`blue-bar-DEMO-1x.png`, column at x=720, y=620 to 690). | Use `BlueBarTokens.grey` (`#999999`, already in the file): **5.72 to 7.11:1** on the same pixels. Or lighten `dim` to at least `#8a8a8a`. | These words are the main menu: every one can be chosen. A label needs 4.5:1, and from the sofa they read as disabled. This copies the original's `#505050` (owner design), so the owner decides. |
| HIGH | `ui/screens/estuary/screen.slint:113-116` (focus bar = `color-selected`); `estuary/skin.json` `selected #095469`; the same in all three Estuary sets | The menu entry's focus is shown only by the bar's fill. Bar `#095469` against the panel `#0d1315` measures **2.20:1** (`estuary-DEMO-menu-1x.png`). The sets give 1.96 to 2.22:1. | Keep the fill and add a thin `color-text` edge, the way the default "lift" focus does: `#f0f0f0` against the panel is **16.44:1**. Changing the colour alone cannot fix this: a fill that reaches 3:1 against the panel (L ≥ 0.12) cannot also give 7:1 under `#f0f0f0` text (L ≤ 0.08). | Rule 8 blocks a focus mark under 3:1. The accent-coloured icon (3.55:1) is the only other cue. This is a faithful copy of Kodi's look, so the owner decides. |
| HIGH | `ui/screens/blue-bar/screen.slint:907-915` (the row's title "Movies", `Shadowed`, `:81-105`) | White bold text sits right on the bokeh wallpaper. A 1-unit black shadow is its only backing. Behind the glyphs the median pixel is `#0176ca` at **4.18:1**, and the 95th-percentile pixel is `#06a6ff` at **2.35:1** (`blue-bar-DEMO-1x.png`, box 910,400 to 1010,440). | Put a prepared soft dark plate image behind the title (shadows are images, rule 5), or a wider shadow image. Leave the colours alone. | The text changes with the focused row and names it. Even at the 4.5:1 label floor it fails over the bright bokeh, and the wallpaper is an owner design. |
| HIGH | `ui/screens/estuary/screen.slint:296-298` (page = `color-accent.mix(#000000, backdrop-light)`); `crates/core/src/theme/presets.rs:945,965` | Estuary never draws `color-background`: its page is made from the **accent**. In the default render the page next to the shelf headings ("Watch", "Listen") peaks at 0.46 × accent (`#07495b`, 8.59:1, which passes). At the same factor, **High contrast** (`#5fd4ff`) gives white headings at **6.75:1** and **Green** (`#24ca7a`) gives **6.96:1**. The preset test passes them against the declared background, at 21:1 and 12.4:1. | High contrast accent `#5fd4ff` → `#56bfe6` (headings 7.79:1, still 9.99:1 against black). Green `#24ca7a` → `#20b26c` (about 8:1). Then let the preset test (`presets.rs:1037-1061`) check text against `accent × backdrop-light` for Estuary. | The High contrast set gives Estuary less contrast than its default does. The test checks a colour that is never drawn. *Computed* from the factor measured on the default render, because the sets were not rendered. |

### Role mapping and checks

| Severity | Location | Before | After | Why |
| --- | --- | --- | --- | --- |
| MEDIUM | `ui/screens/blue-bar/tokens.slint:36-41` (`blue` = `hsv(hue, 1, 1)`); used at `screen.slint:236` (focused card name), `:418` (network), `:647` (chosen word) | Focused text is drawn in full-strength `#0086ff`. "Jellyfin" on the focused card measures **5.50:1** on `#000c17`, and "MOVIES" measures **4.54 to 5.65:1** on the bar (`blue-bar-DEMO-focus-card.png`, `-1x.png`). | Keep `blue` for the frame and the large word, but draw card names and the network words in `Tokens.color-accent` (`#72bcff`): **9.72:1** on the card and 8.03 to 9.99:1 on the bar. The skin's own comment already says that accent is "a light blue that can be read on every screen". | Card names are text, so they need 7:1. Blue Bar's own skin already has a readable blue that the screen does not use for text. Owner design, so the owner decides. |
| MEDIUM | `crates/core/src/theme/contrast.rs:27-31,41-45`; `crates/core/src/skin.rs:422-426`; `launcher/slint/src/screens/themes/colour.rs:62-70` | **More cases of the known HIGH.** (1) `warning` is in no pair at all, not even against `background`, yet home shells draw it as text (`crossbar/screen.slint:313`, `nebula:296`, `blue-bar:418`, `pop-sticker:473`, `rainy-window:190`, `core/basics.slint:279`). In the daylight test skin (`tests/data/skins/daylight`), `warning` on `surfaceStrong` is **1.57:1**. (2) `accent` used as text (`guide/screen.slint:278`) is never checked against what it sits on. (3) In Estuary the drawn page (`accent × backdrop-light`) is never checked (see the HIGH above). | Add `(warning, background / surface-over-background / surface_strong, 4.5)` to the shared pair list that the better-interface review proposes, and use it in `raise_contrast`, `meets_floor`, `contrast_warnings` and the editor's `pairs()`. For shells that draw text in a colour other than a role, add a per-shell rendered-ground pair. | A theme code or a colour picked in the editor can make network and error text unreadable, and nothing warns. The same root cause as the known HIGH, one fix. |
| MEDIUM | `launcher/slint/src/screens/living_room/contrast.rs:41-58` (only `safe_skin`); sets in `crates/core/src/theme/presets.rs` (Crossbar, Rainy Window, Split Horizon) | Monogram letters (`color-text` on the app colour at 18 % over `surfaceStrong`) are tested at 7:1 for the built-in skins only. On a white app colour (`sample-tile-3`, `#f4f4f4` swatch) the ready-made sets compute: Crossbar Gold **5.58:1**, Rose 5.67, Ember 5.88, Slate 5.92, Moss/Ocean 6.06, Lagoon 6.16, Graphite 6.70; Rainy Window Blue hour **6.41**, Lamplight 6.46; Split Horizon Evergreen **6.28**, Charcoal 6.53. | Run `monogram_letters_read_on_every_app_colour` over `presets(shell)` too, then darken those sets' `surfaceStrong` until the white-face case reaches 7:1. | One press in Themes gives a monogram below the floor that the project set for itself. The letters are large, which is why this is not HIGH. |
| MEDIUM | `ui/screens/estuary/screen.slint:100` (via `Entry`, `:135-141`), `:156,166` (`RoundButton`) | Words on the focused `color-selected` bar, and the icon on the `color-selected` disc, use `color-text` instead of `color-on-selected`. Today `text == onSelected` in every Estuary set, so 7.42:1 is measured. | `Shadowed { color: root.has-focus ? Tokens.color-on-selected : Tokens.color-text }` and `colorize: Tokens.color-on-selected` on the disc. | The rule is to use a token only in its role. A custom Estuary skin with a light `selected` puts white on white, and the editor's on-selected check does not cover it. |
| MEDIUM | `ui/screens/guide/tokens.slint:34` (`banner: #0f213b`), `:86` (`button-focus: #584008`); used at `guide/screen.slint:212,232`, `core/look/backdrop.slint:90`, `themes/preview.slint:587` | The banner and the focused player button are fixed navy and gold, whatever set is chosen. In "Late show" (warm red) the banner stays navy. The contrast passes (kicker 9.28 to 11.28:1, glyph 9.21 to 9.76:1). | Use `Tokens.color-surface-strong` for `banner`. Derive `button-focus` from `color-accent` (for example `Tokens.color-accent.mix(#000000, 0.35)`) and remeasure the glyph. | A set cannot recolour a whole band of the screen, so a red theme shows a blue banner. This is a token failure, not unreadable text. |

### Tokens and polish

| Severity | Location | Before | After | Why |
| --- | --- | --- | --- | --- |
| LOW | `ui/screens/estuary/tokens.slint:21` (`panel #101010`), `:39` (`focus-bar #0f85a5`), `:52` (`button-focus #12a0c7`), `:102` (`frame-color #0f85a5`) | `focus-bar`, `button-focus` and `frame-color` are never read: the screen uses roles. `panel` copies `skin.json` `surface #101010` and is what the cards and menu draw, so a set's `surface` (High contrast `#111111`) is ignored. | **Delete** the three unused tokens. Draw the cards and the menu in `Tokens.color-surface` with the existing alphas. | A token that holds a value but no role drifts. The preset test checks `surface` while the screen draws `panel`. |
| LOW | `ui/screens/estuary/screen.slint:132` (`icon-rest 0.27`) | Menu icons at rest measure **2.18:1** (`#494c4d` on `#0d1112`), and the chosen row shows only by its icon becoming white. | Keep it (Kodi's 44/FF), or raise `icon-rest` to 0.5 (about 4:1). The shelf order already shows the chosen row. | The icons sit next to readable words, so they decorate rather than inform. Owner design. |
| LOW | `ui/screens/estuary/screen.slint:248-254` (focused card frame, `color-accent`) | The 4 px frame measures **2.94 to 3.36:1** against the page beside it (accent `#12a0c7` on `#075064` / `#06465a`) and 5.41:1 against the card inside it. | Keep it: the inner edge passes and the card also grows 12 %. If the owner wants margin, a 1 px `color-text` hairline outside the frame. | This is close to the 3:1 focus floor only at the brightest part of the glow. Owner design. |

The 15-finding cap excluded nothing.

## Verification

**Passed:**

- **Notation and gamut:** every colour is sRGB hex. There is no `oklch()`, no P3 value, and one theme switching mechanism (skin, plus the system palette for system screens).
- **The 60 ready-made sets and 14 built-in skins, against their declared roles:** text on background, surface (over background) and surface-strong reaches 7:1, muted text and warning 4.5:1, on-accent and on-selected pass, and focus reaches 3:1 on the background, the surfaces and its inner ring. This repeats `presets.rs:1037-1061` and agrees with it.
- **Estuary default, rendered** (`estuary-DEMO-menu-1x.png`, `-home-1x.png`):
  - "Watch" on the page 13.46:1, "Play" 8.73:1;
  - "Listen" on the focus bar 7.42:1, "Play" in the menu 16.44:1;
  - card names 15.44 to 16.70:1, clock 17.28:1;
  - grey round buttons 7.26 to 7.35:1, the focused menu icon on its square 3.55:1.
- **Blue Bar, rendered:** sub-menu words (`#999999`) 7.17 to 7.26:1; card names 18.10:1.
- **Crossbar text at 0.92 opacity:** 9.10 to 17.62:1 across its 9 sets plus the default (10.81:1, computed).
- **Tile colours (`tokens.slint:331-332`):** every one reaches the 4.5:1 tile-label floor with its chosen label (lowest 6.21:1, `#a34400`), which matches the token comment.
- **Guide:** kicker on the banner 9.28 to 11.28:1, the focused player glyph 9.21 to 9.76:1, across its sets (computed).

**Not verified:**

- Rendered Crossbar, Nebula, Lavender, Pop Sticker, Guide, Split, One row and Living Room in the current build: there are no current shots in `shots/slint/` for most of them, and building was not allowed.
- The ready-made sets as rendered. The Estuary set figures are computed from the default render's measured glow factor (0.46 at the headings, 0.50 at the peak).
- Blue Bar shots date from 15 Dec. Its bar or wallpaper may have changed since.
- Whether `selected` below 3:1 against the background (Blue Bar 2.17, Discover Rail 1.47, Estuary 1.84, Nebula 1.97, Discover Rail sets 1.65 to 2.23, Blue Bar sets 1.82 to 2.28) is ever the *only* focus cue outside Estuary's menu. Where it marks "chosen" rather than focus, it is fine.
- Light skins other than the daylight test skin, the Wyse panel and the real TV (rule 6).

## Verdict

**Block.** Four HIGH remain:

- Blue Bar's resting category words (2.0 to 2.5:1);
- Estuary's menu focus bar (2.2:1, which no fill alone can fix);
- Blue Bar's row title over the bokeh (4.18:1 median);
- Estuary's High contrast and Green sets, whose headings are computed below 7:1 because Estuary draws its page from the accent.

Three of the four are owner-chosen designs, so they need the owner's decision, not a quiet fix.
