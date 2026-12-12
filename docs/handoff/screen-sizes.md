# Screen sizes: plan and results (started 12 December 2026)

A handoff so this work survives a context reset. Each step is small; do them one at a time and write
the result under it before starting the next.

## Why

Every size in the Slint UI comes from `Tokens.rem` = window width / 96 (`ui/tokens.slint`, 20 px at
1920 px wide). All tests and screenshots run at 1920x1080 only (`tests/common/mod.rs` `SIZE`).
Tenfoot is for any PC under any TV, so it must also work on:

| Screen | Size | Worry |
|---|---|---|
| 480p TV / SD capture | 640x480, 720x480 | rem is about 7 px: the smallest text would be about 7 px, unreadable |
| Old 4:3 monitor or CRT | 800x600, 1024x768 | more height than 16:9; probably fine, check gaps |
| Cheap 720p panel / laptop | 1280x720, 1366x768 | rem 13-14 px; check the smallest text |
| 1080p | 1920x1080 | the baseline every test uses |
| 1440p | 2560x1440 | should be 1080p scaled up |
| Ultrawide | 2560x1080, 3440x1440 | rem from the width makes text too tall for the height |
| 4K TV | 3840x2160 | should be 1080p doubled; check pictures stay sharp |

How to look: draw screens in memory with the software renderer (no real window, no display changes),
like `npm run shots` does, at each size, and read the pictures. Never change this PC's display settings.

## Steps

1. [ ] Render home (Living Room), Settings and the keyboard at every size above; save the pictures to
   `shots/sizes/` (not committed) and note what breaks.
2. [ ] Decide the rule with the owner if it changes the look: e.g. rem = min(width/96, height/54) so
   ultrawide fits, and a floor for small screens so text never goes under a readable pixel size.
3. [ ] Implement the rule (tokens/core), with a test that renders each size and runs the shell
   contract checks (no clipped text, every item reachable, focus ring visible).
4. [ ] Extend `npm run shots` (or a new ignored test) to cover the sizes.
5. [ ] Add a step to the brother's checklist if a real small TV is around.

## Results

### Owner's decision (12 December 2026)

- Small screens: **bigger text, less fits.** Text keeps a readable minimum pixel size; on small
  screens fewer tiles fit and the rest scroll, as large text mode does today.
- Ultrawide: rem limited by the height too (no look change on 16:9), decided by the lead as a plain fix.

### Step 1, first run (12 December 2026, 11:30)

Test: `launcher/slint/tests/sizes.rs` (ignored; `cargo test -p tenfoot-ui --test sizes -- --ignored
--nocapture`, about 2 minutes). Pictures and `report.md` in `shots/sizes/`.

- No clipped text and every item reachable at all 10 sizes (the shell contract checks).
- The "off screen" failures at 2560x1440 and 3840x2160 are the test's own fault:
  `common/checks.rs` `one_focus` compares against the fixed 1920x1080 `SIZE`. Fix: pass the
  window's real size.
- **640x480 and 720x480: everything fits, but small text is tiny.** 1 rem = 6.7 px, so the weather
  days, "Partly cloudy" and the credit are 6-8 px tall: unreadable on a real 480p TV. Needs a pixel
  floor (step 2).
- **2560x1080 (ultrawide): the clock, the weather, the top chips and the second row are gone.** 1 rem
  = 26.7 px from the width makes everything too tall; the screen shows only the "Watch" row. Needs
  rem limited by the height too (e.g. min(width/96, height/54)), step 2.
- 1024x768, 1280x720, 1366x768, 1920x1080: look right at first glance (still to view each picture).
- 4K (3840x2160): exactly 1080p doubled, sharp text and icons. Good.
- 1440p: same rule as 4K (rem 26.7 px, 16:9), so it scales the same way.

### Steps 2-4, done (12 December 2026, 11:30)

The rule (`ui/tokens.slint`, `ui/app.slint`):
- `rem = min(width / 96, height / 54)` (`Tokens.rem-for`, set on width and height changes). 16:9 is
  unchanged (20 px at 1080p, 40 px at 4K); 2560x1080 now gets 20 px and shows the whole home
  screen (clock, weather, chips, both rows) like 1080p; 4:3 keeps width / 96.
- `font-size-least: 12px`: the floors are `max(1 rem, 12 px)`, and `text-scale` is at least
  `12 px / rem`. On a small screen the text grows and the shells switch to their large-text
  layouts (fewer tiles, the rest scroll), as the owner chose. Nothing changes at 1080p (12/20 is
  under 1) unless a skin asks for under 0.6x text.
- Effective text scale: 640x480 1.8x, 720x480 1.6x, 800x600 1.44x, 1024x768 1.125x, 1280x720 and up 1x.

Tests: `tests/sizes.rs` `sizes_contract` (always run, about 40 s): Living Room, One row, Lavender,
Guide, Split, Settings and Setup at 640x480, 1024x768, 2560x1080 and 3840x2160 — one focus on
screen, every item reachable, Home works, no clipped text (normal and Lite). Passes.
`common/checks.rs` `one_focus` now uses the window's real size.

Pictures checked (ignored `sizes` test): 640x480 home (compact layout, every text readable, 12 px+),
640x480 Settings (code pad fits), 1024x768 home (unchanged look, slightly larger small text),
2560x1080 home (whole screen back), 1920x1080 home (same as before, as `docs/images/hero.jpg`).

Still open: a real small TV or CRT (needs device test); step 5 (checklist step) if one is around.

### Tile pictures on small screens (12 December 2026, 12:10)

At 640x480 the tile pictures had stayed tiny (about 24 px badges, 14 px symbols) while the names grew.
New token `LivingRoomTokens.icon-least` = 3 x `Tokens.font-size-least` (36 px): the tile picture
(`icon-size`) and the launcher's own symbols (`symbol-size`) are never drawn smaller. One row uses the
same tokens. At 720p and up 3.6 rem is already larger, so nothing changes there. Lavender, Guide and
Split draw their own icons and were not touched (owner designs).

Pictures checked: 640x480 Living Room and One row (badges and symbols 36 px, everything still fits),
1920x1080 Living Room (unchanged).
