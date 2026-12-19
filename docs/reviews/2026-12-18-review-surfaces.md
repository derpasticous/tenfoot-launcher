# Surfaces review: Tenfoot Slint build, surfaces and icons

## Scope and method

- **Read:** `ui/tokens.slint` (shape, focus, shadows, glyph sections), `ui/core/focus.slint`, `widgets.slint`, `basics.slint`, `rows.slint`, `frames.slint`, `keyboard.slint`, `code.slint`, `placeholder/`; every shell's `screen.slint` and `tokens.slint` for radii, shadow and glow pictures and icons; every `.svg` in `ui/` (stroke widths, caps, fills); `src/icons.rs` (the symbol set drawn at run time).
- **Checked mechanically:** every `Focusable` whose `radius` differs from its face's `border-radius` (all match, or differ on purpose for focus appearance); every `TopEdge` against its host's radius (all match); every stroked `Path` for `stroke-line-cap`/`-join`; the alpha profile of every shadow and glow PNG.
- **Screenshots:** `estuary/*` (18 Dec), `player/*` (17 Dec), `moving/nebula-cat.png` (18 Dec), `settings-general-middle-full-1x` and `icons-row-full-1x` (16 Dec), `split-horizon-DEMO-1x` (15 Dec), `discover-rail-DEMO-1x` (14 Dec), `focus/living-room-dark-b-lift-1x` (11 Dec).
- **Translated from the web:** `currentColor` means a white SVG with `colorize`, or a `Path` with `stroke`/`fill` from a token. Box shadows are prepared pictures (rule 5). Slint has no forced-colors mode and no `overscroll-behavior` (the core owns scrolling), so those checks do not apply. Hover only moves the focus (`Focusable.has-hover`), so there is no hover style that could stick.
- **Not repeated:** the double light layer on a focused Living Room tile and the bare player Round buttons (overall review); contrast of names on `surface-strong` (overall review, Colors).
- **Owner designs:** Blue Bar (and its glass settings look), Estuary and Crossbar are copies. Items about them are marked **report only**. The music player follows the owner's mockup, so its item is a proposal only. The monogram fold and the default lift focus are intended and are not findings.
- **Conventions kept:** the hairline `TopEdge` ("light from above") stands in for elevation shadows on the software renderer. It is used consistently, so it is a project convention, not a finding.

## Findings

### Shadows are pictures, and the same picture is used the same way

| Severity | Location | Before | After | Why |
| --- | --- | --- | --- | --- |
| MEDIUM | `screens/living-room/screen.slint:466-472` (focus shadow), `:709-714` (shelf shadow); `screens/nebula/screen.slint:218-224` + `nebula/tokens.slint:88-89`; `screens/split-horizon/screen.slint:110-116` + `tokens.slint:69-70`; `screens/rainy-window/screen.slint:106-112` + `tokens.slint:73-74`; `screens/discover-rail/screen.slint:186-191` + `tokens.slint:115-116`. Done right in `screens/estuary/tokens.slint:24`. | Each shadow or glow PNG is stretched over the item with `image-fit: fill`. Its room is a share of the item (`glow-room-x: 0.1`) or a size the image was drawn for (`tile-glow.png`: "40 px around a 307 x 467 tile"). | Load each one the way Estuary does: `@image-url("card-glow.png", nine-slice(12))`, `tile-glow.png` → `nine-slice(28)`, `focus-glow.png` → `nine-slice(84)`, Nebula's → `nine-slice(60 56 50 56)`, Living Room's → `nine-slice(127 109 90 109)` (the measured edge of each picture's solid middle). Then give the room in rem (`glow-room: 1.6 * Tokens.rem`) instead of as a share of the item. | A stretched blur gets thicker on one axis and thinner on the other whenever the item's size changes: Discover Rail's big and small cards already get different glows (48 px vs 36 px wide, 50 px vs 31 px tall), and tiles grow at 1.5x and 2x text. Estuary shows the right way in the same codebase. Note: a pack's runtime shadow (`css.shadow`) comes from Rust and cannot take `nine-slice`, so keep `fill` there. |

### One icon set per surface, one stroke weight

| Severity | Location | Before | After | Why |
| --- | --- | --- | --- | --- |
| MEDIUM | `core/placeholder/tokens.slint:15` (`plus-stroke`), drawn by `core/placeholder/placeholder.slint:85-98` (PlusGlyph) at `screens/living-room/screen.slint:530-535`; its neighbours come from `src/icons.rs:19` | "Add an app" plus: `stroke-width: max(2px, 0.12 * rem)`, a fixed 2.4 px at the 72 px symbol size. The "Add a row", Wallpaper and Themes symbols beside it are `icons.rs` SVGs at `stroke-width="1.6"` on 24, which is **4.8 px** at the same size. | `stroke-width: root.size * Tokens.icon-stroke-share`, with a new `Tokens.icon-stroke-share: 1.6 / 24` (the `icons.rs` value). Or draw the add tile from `icons::symbol("add")`, which already exists, like the other three. | In the "Make it yours" row (`focus/living-room-dark-b-lift-1x.png`, bottom) the plus is half the weight of the three icons next to it. Icons that sit side by side should share one stroke weight. |
| MEDIUM | `core/basics.slint:127-138` (Glyph: Settings rail, rows, notes, chevrons); `core/widgets.slint:118-129` (CheckMark); `screens/lavender/screen.slint:191-202` (arrow); `screens/split/screen.slint:219-226` (plus) | Stroked `Path`s with no `stroke-line-cap` or `stroke-line-join`, so Slint draws butt ends and mitre corners. Every SVG icon (`icons.rs`, `core/files/line-*.svg`, the Discover Rail, Nebula and Crossbar sets) and the player's Icon (`player/screen.slint:57-58`) use round caps and joins. | Add `stroke-line-cap: round; stroke-line-join: round;` to Glyph and CheckMark (it then covers every row glyph and chevron), and to the Lavender arrow and the Split plus. | One line icon, two kinds of ends: the Settings chevrons and the check mark end square, while the Living Room, Files and player icons end round. Square ends also look clipped at small sizes on a TV scaler. |
| MEDIUM | `screens/split-horizon/symbol-film.svg` (used through `split-horizon/tokens.slint:97`) | The film symbol is a solid filled camera (`fill="#fff"`, no stroke). Music, Games, Photos and Web are 7-unit outlines (`split-horizon-DEMO-1x.png`). | Redraw it as an outline in the same set: `stroke-width="7"`, a rounded camera body, the lens wedge and the play triangle as strokes. Keep fill for an "on" state if one is ever needed. | Outline is the resting variant and fill marks an active state. Here one of five tiles is always filled, so Movies looks chosen even when it isn't. |
| LOW | `core/widgets.slint:122-128` with `ui/tokens.slint:276-277` | CheckMark: `check-stroke: max(2px, 0.12 * font-size-label)` on a mark `0.75 * font-size-label` wide, so its stroke is 16 % of its size (3.8 on a 24 grid). At 1080p that is 3.4 px beside 650-weight text. | `check-stroke: max(2px, 0.09 * font-size-label)`, which gives 2.5 px at 28 px text, the weight that matches bold text. | The check on "°F" and on the Settings rail is visibly heavier than the label it marks and than the rail glyphs (1.9 px). |
| LOW | `screens/player/screen.slint:80-83` against `screens/visualiser/screen.slint:162-165` | Play and pause are drawn twice with different shapes: in the player, play is `M7 4v16l13-8z` and the pause bars are 4 wide; in the visualizer, play is `M 7 3 L 21 12 L 7 21 Z` and the bars are 5 wide. | Move the four transport paths into one global (for example `core/now-playing` already has a card) and use it from both screens. | The same icon in two shapes. Moving from the player to the visualizer changes the play button's size and optical centre. |
| LOW (**report only**: Blue Bar copy) | `screens/blue-bar/tokens.slint:97-109`; `key-*-on.svg` | A separate `-on` SVG per transport key, with the glow colour baked in as `#4aa0ff` | If the owner agrees: one white glyph with `colorize: Tokens.color-accent`, plus one shared glow picture under it | The on state cannot follow a colour set: the glow stays blue in every theme. |
| LOW (**report only**: Estuary copy) | `screens/estuary/menu-tv.png` against `menu-music.png`, `menu-games.png`, `menu-addons.png` | The Watch icon is an outline monitor; the others are filled (`estuary-DEMO-menu-1x.png`) | Leave it as it is unless the owner wants it changed (Kodi's Estuary does the same) | It is noted only because it mixes outline and fill in one list. |

### Selected state drawn one way

| Severity | Location | Before | After | Why |
| --- | --- | --- | --- | --- |
| MEDIUM | `screens/icons/screen.slint:203-220` (Action; "In my own order" / "Most used first") | The chosen action gets `color-selected` fill and no mark. Everywhere else a chosen thing gets the fill **plus** the drawn CheckMark: ChoiceOption (`core/rows.slint:228-233`) and the Settings rail (`core/frames.slint:79-82`). The Action also has no `TopEdge`, which every other resting button has. | When `root.pressed`, put `CheckMark { ink: root.filled-in ? Tokens.color-on-lit : Tokens.color-on-selected; }` before the Label, as ChoiceOption does. Add `if !root.pressed: TopEdge { … radius: Tokens.radius-card; }` to match. | `icons-row-full-1x.png`: "In my own order" is chosen, but only a lighter fill says so, while the check mark marks "chosen" on the rail on the same screen. The same state is drawn two ways. The accessibility review may want to rate this higher, because here colour is the only cue. |
| LOW | `core/keyboard.slint:123-136` (Key) against `core/code.slint:36-41` (CodeKey) and `core/widgets.slint:194-199` (Button) | On-screen keyboard keys have no `TopEdge`; code-pad keys and buttons have one | Add `if !root.filled: TopEdge { x: 0; y: 0; width: parent.width; radius: Tokens.radius-control; }` | Two number-pad-like surfaces get different elevation cues. |

### One placeholder, one look

| Severity | Location | Before | After | Why |
| --- | --- | --- | --- | --- |
| MEDIUM | `screens/add-app/screen.slint:198-229`; `screens/add-app/tokens.slint:20-21` | The "what the tile will look like" preview is a second, hand-built monogram: `radius-card` (not the tile radius), fold `0.8 rem` at a fixed `0.5 rem` inset, and no app tint. The real one is `MonogramFace`: fold `0.45 rem`, inset `radius × 0.35`, app colour at 18 %. | Draw it with `MonogramFace { data: …; radius: Tokens.radius-tile; letters-size: Tokens.font-size-display; }`, and delete `AddAppTokens.fold` and `fold-inset` | A preview that doesn't match the tile it previews. Its fold is almost twice the size and its corners are rounder than the tile that then appears on the home screen. |

### Content images get a neutral edge

| Severity | Location | Before | After | Why |
| --- | --- | --- | --- | --- |
| MEDIUM | `screens/player/screen.slint:149-168` (cover); `screens/music/screen.slint:215-218` + `music/tokens.slint:11` | Player cover: no edge. Music cover: a `0.1 rem` (2 px) edge in `MusicTokens.track-back`, a tinted muted text colour. | One rule for both: a last child `Rectangle { border-radius: <the cover's radius>; border-width: Tokens.hairline; border-color: Tokens.image-outline; }`, with new tokens `image-outline: #ffffff1a` (dark skins) and `#0000001a` (light skins). Apply it only when `has-cover`; NoArt doesn't need it. | Album art is often dark at the edges and disappears into a dark page. A pure white or black edge at 10 % defines it without tint, while a muted-text tint shows as a coloured fringe. Right now the two screens treat the same cover two different ways. |

### Nested radii

| Severity | Location | Before | After | Why |
| --- | --- | --- | --- | --- |
| LOW (**proposal**: owner's mockup) | `screens/player/tokens.slint:37-47`, `screen.slint:263` | The transport box is `row-h` 5 rem with `box-radius: 0.9 rem` (18 px). Play is a 4.6 rem circle, so it sits 0.2 rem (4 px) from the box's top and bottom (`player/living-room.png`). | If the owner agrees: `box-radius: PlayerTokens.row-h / 2` (a capsule, concentric with the play circle: 46 + 4 = 50 px). Otherwise give the box `box-pad-y: 0.6 * rem` so the circle has room inside the 18 px corners. | A circle almost touching the straight top of a box with tighter corners looks pinched. Outer radius = inner radius + inset. |

The 15-finding cap excluded nothing.

## Verification

**Checked:**
- The focus ring is concentric in every style: the ring radius = item + gap + width, and the inner line = item + inner (`focus.slint:51-67`).
- Every Focusable's `radius` matches its face, except Pop Sticker's Settings button in the lift style, which rounds a square on purpose for Focus Appearance (`pop-sticker/screen.slint:712`).
- Every `TopEdge` follows its host's radius.
- Every themed icon is a white SVG or a `Path` coloured from a token (`colorize` on 68 sites), so none is recoloured with a separate asset, except Blue Bar's keys (above).
- Lite drops every glow and shadow picture through `shadow-opacity-focused`.

**Not verified:**
- Any shell other than Estuary in the current default focus style (lift) at 1.5x or 2x: the shots are older and no builds were allowed.
- How much each stretched glow actually distorts at 1.5x and 2x text (no fresh shots).
- Whether Slint 1.19 clears `has-hover` after a touch lifts, so that a touch drag across tiles moves the focus. Source reading only.
- Opaque square app icons (`AppPicture`) may also want the image edge. I could not tell from the sample data which icons are transparent.
- The test device (rule 6).

**Outside this review, seen on the way:** Nebula shows "34°FF" (`moving/nebula-cat.png`). `HomeData.temperature` already ends in the unit (`src/data.rs:721`), and `nebula/screen.slint:518` and `:538` add `NebulaState.weather-unit` again.

## Verdict

**Approve, with work to do.** There are 13 findings: 0 HIGH, 7 MEDIUM and 6 LOW. Two of the LOW items are report only (Blue Bar, Estuary), and one is a proposal for the owner's player mockup.
