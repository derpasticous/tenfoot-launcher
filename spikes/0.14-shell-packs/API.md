# Shell-pack API, draft 1 (spike 0.14)

A draft contract for `docs/contracts.md`, not frozen. It is what the spike's two packs use and what the
core enforces today (`launcher/slint`, feature `shell-packs`).

## A pack is a folder

```
my-pack/
  pack.json        manifest: name, author, licence, version, settings, widget slots
  shell.slint      exports the component named in pack.json ("Home" by default)
                   and, if pack.json declares settings or slots, the global PackSettings
  *.slint          any other files of the pack (imported with relative paths)
  *.png *.jpg *.svg pictures (used with @image-url("relative/path"))
  *.md *.txt *.json  text (README, licence)
```

Limits: 64 files, 4 folder levels, a `.slint` file at most 256 KB, a picture at most 8 MB, 32 MB in all,
no links. Nothing else may be in the folder (no fonts, no programs).

## What a pack imports

Everything comes from one library, `"@tenfoot"`:

```slint
import { Tokens, Focusable, Glide, Fade, Label, HomeData, TileData, RowData, DayData, ShellApi } from "@tenfoot";
```

| Name | What it is | Source |
| --- | --- | --- |
| `Tokens` | every shared colour, font, size and duration of the active skin, the text scale (`text-scale`, `large-text`), `lite`, `reduce-motion`, `motion-focus`, `motion-screen`, `focus-scale`, the focus style, the wallpaper and the corner scrim | `ui/tokens.slint` |
| `HomeData` | `rows` (all rows), `time`, `period`, `date`, `online`, `usb`, the network chip (`network-text`, `network-label`, `network-warning`), weather (`has-weather`, `now-icon`, `temperature`, `summary`, `days`, `credit`, `stale`), the line icons (`network-icon`, `gear-icon`, `usb-icon`, `warning-icon`) | `ui/core/data.slint` |
| `TileData`, `RowData`, `DayData` | the structs in those models | `ui/core/data.slint` |
| `Focusable` | the core's focusable item: `fid`, `label`, `description`, `radius`, `ring-width` (thicker only, bold style), `has-focus`, `has-hover`. Takes hover, click, right-click (Back) and the wheel for the core. **The ring is the core's:** see "The focus ring" | `ui/core/focus.slint` |
| `Glide` | a container of Focusables that slides (`to-x`, `to-y`, `duration`): the core measures its items where the slide ends, so fast presses go where slow presses go. Use it instead of `animate x/y` on a container of items | `ui/core/focus.slint` |
| `Fade` | a container that fades (`to-opacity`, `duration`): items fading out can no longer take the focus, items fading in already can | `ui/core/focus.slint` |
| `Label` | text that reports itself when clipped at 1.5x (the self-check uses it) | `ui/core/widgets.slint` |
| `ShellApi` | see below | `ui/pack-api/tenfoot.slint` |

These are the core's own files, built into `tenfoot.exe` and compiled again for the pack. The core copies
its live values into the pack's copies whenever they change (one change tracker per value; nothing runs while
nothing changes). A test (`bridge.rs`) fails when the core adds a value to `Tokens` or `HomeData` that is not
copied into packs.

### The focus ring

The core draws the focus ring for a pack, over the whole pack, so no pack can hide, cover, fade or recolour
it:
- Packs get a copy of `ui/core/focus.slint` whose ring is fully transparent (`src/packs/load.rs`). It stays in the
  pack's tree only to say how the real ring is shaped: the item's corner radius (`radius`) and, in the bold
  style, a thicker `ring-width`.
- The core's ring (`ui/pack-host/on/pack-host.slint`) sits at the focused item's place. `src/packs/ring.rs`
  reads that place from the live item tree after every focus move, and on every frame while something moves,
  so the ring grows and slides with the item (`src/packs/runtime.rs`). It is drawn in the focus style the viewer
  chose (`Tokens.focus-style`).
- A pack can still style the focused item itself (`has-focus`: grow it, light it up); it cannot change the
  ring.

### ShellApi

| Property | Meaning |
| --- | --- |
| `api` (out) | the API version (1) |
| `rows` | the rows as a home screen shows them: no Settings tile, no empty row, never empty ("Add an app") |
| `focused` | the focused item's id |
| `focused-row`, `focused-col` | for `tile-r-c`: r and c; for `row-r`: r and -1; otherwise -1, -1 |
| `last-row`, `last-col` | the last tile that had the focus (where rows slide back to) |
| `weather-label` | "Weather in Springfield" (screen readers) |
| `weather-credit` | the weather card's last line, with "Last checked at ..." when stale (must be shown when weather is) |
| `notice` | the core's notice text (the core draws it; a pack may react) |
| `safe-theme` | safe theme mode (a pack never runs in it) |

### Focus ids the core acts on

| Id | OK / click does |
| --- | --- |
| `tile-<row>-<col>` | opens `ShellApi.rows[row].tiles[col]` (as a built-in home does) |
| `row-<row>` | moves the focus to `tile-<row>-0` (a menu word) |
| `open-settings` | opens Settings. **Required:** the self-check refuses a pack without it |
| `open-network` | opens the network screen (a network chip; optional) |
| anything else | can be focused; OK does nothing |

Home always goes to the pack's first item (tree order) and tells the daemon; arrows move by geometry;
Back, the on-screen Home button, the notice and "Opening ..." are the core's and are drawn above the pack.

## What a pack cannot do

- Import anything but `"@tenfoot"` and its own `.slint` files (no `..`, no absolute paths, no
  `std-widgets.slint`, no font files: packs use the bundled families).
- Name a font family Tenfoot does not bundle: a `font-family` or `default-font-family` written as text
  must be one of the bundled families (`Tokens.font-body` and the like are always fine). A system font
  would look different on every device.
- Load a picture from outside its folder (`@image-url` takes only relative paths inside the pack).
- Take input or time: `FocusScope`, `TouchArea`, `Flickable`, `ScrollView`, `ListView`, `TextInput`,
  `TextEdit`, `LineEdit`, `Timer`, `PopupWindow`, `Window`, `Dialog`, menus, gesture handlers,
  `SystemTrayIcon`, `ComponentContainer`, `animation-tick()`, `iteration-count`.
- Make anything focusable but `Focusable` (`accessible-id`, accessible actions, `forward-focus` are refused).
- Write the core's globals (`Tokens.x = ...`, `+=`, two-way bindings to `Tokens`, `HomeData`, `ShellApi`).
- Animate anything but `x`, `y`, `opacity`, `transform-scale-x/-y`.
- Reach the core's `Focus` global (not exported): it cannot move the focus, choose an item or press Home.

## pack.json

```json
{
    "api": 1,
    "name": "Tall List",
    "author": "Someone",
    "licence": "MIT",
    "version": "1.0.0",
    "description": "optional, at most 200 characters",
    "component": "Home",
    "settings": [
        { "id": "accent", "label": "Marker colour", "type": "color", "default": "#f2c14e" },
        { "id": "menu-width", "label": "Menu width", "type": "number", "unit": "rem", "default": 34, "min": 24, "max": 44 },
        { "id": "compact", "label": "Compact cards", "type": "bool", "default": false },
        { "id": "style", "label": "Card style", "type": "choice", "default": "round", "options": ["round", "square"] }
    ],
    "slots": [
        { "id": "corner", "label": "Top right corner", "accepts": ["clock", "weather"], "default": "clock" }
    ]
}
```

- `api` at most the core's (else "this pack needs a newer Tenfoot"); `version` like 1.2.3; name, author,
  licence required, at most 200 characters, no control characters; unknown fields refused.
- Setting and slot ids are kebab-case, at most 32 characters, unique; at most 32 settings and 8 slots.
- `number`: finite, `min < max`, default inside; units `rem` (at most 96), `ms` (at most 200, plan §6.4),
  `percent` (0 to 100), none (0 to 1000). `color`: `#rrggbb` or `#rrggbbaa`. `choice`: 1 to 16 options.
- Slots accept only Tenfoot widgets (`clock`, `date`, `weather`, `network`, `usb`, `now-playing`); `none`
  (an empty slot) is always allowed.
- shell.slint's `PackSettings` global must have exactly these ids as properties, typed `color`/`brush`
  (color), a number type (number), `bool`, `string` (choice and slot). Tenfoot sets them from the viewer's
  choices (validated against the limits) or the defaults. Themes could list them from pack.json alone.

## The self-check

`tenfoot --check-pack <folder>` (headless, its own process) or `packs::check::self_check`. It refuses a
pack unless, in full mode, Lite mode and at 1.5x text:

1. the folder, pack.json and source rules pass and it compiles;
2. there are focusable items and `open-settings` is one;
3. exactly one item is focused, and the core's ring sits around it (within 1 px of the item the focus walk
   reports), on screen;
4. the core's ring shows in the focus colour in a rendered frame (it always does unless the core's own
   overlays are over it: a pack cannot cover it; this proves the ring follows the focus);
5. every item that ever shows is reached with the arrows (replayed from Home);
6. Home goes to the first item and tells the daemon;
7. hovering an item focuses it;
8. no `Label` is clipped at 1.5x;
9. with nothing pressed, nothing animates;
10. **speed:** the median frame of a focus move (software renderer, 1920x1080, every frame drawn in full,
    6 moves of 8 frames after one move to warm up) takes at most **2x** the built-in Living Room's, timed the
    same way in the same process. The factor comes from spike 0.14 (release, build laptop): the Living Room
    pack ran at 1.0-1.1x the built-in, Tall List with screen-size PNG backdrops at 1.6-1.7x, Tall List's first
    version with full-screen SVG backdrops at 4.5-5x. 2x passes the first two and refuses the third with room
    on both sides. In the hardened check (release, laptop) the Living Room pack measured 0.88x, Tall List
    0.74x and the `slow-pictures` bad pack (three full-screen SVGs) 5.8x. **The real limit must be set on the
    Dell Wyse 5020 (needs device test).**

The check itself is capped (`--check-pack` only, which runs in a process of its own): 120 seconds
(exit code 3), and 512 MB of committed memory, watched every 100 ms (exit code 4), with a hard cap from
Windows (a Job object holding only the check's process) at 640 MB for an allocation too sudden for the
watch. Each prints a plain line ("FAILED: the check took longer than 120 seconds, so it was stopped and the
pack stays off."). On the build laptop (release) a check takes 4-7 s and at most 38-53 MB; the slow
`slow-pictures` bad pack takes 26 s. Both caps were tried with nested repeaters (`for` 1000 x 1000 hit the
memory cap, 1000 x 250 the timeout).

## While a pack runs

A pack started with `tenfoot --shell-pack <folder>` is watched (`src/packs/runtime.rs`). If it stops working,
Tenfoot switches to the built-in Living Room, puts the focus on its first item, and shows the core's notice
"This look stopped working, so Tenfoot went back to Living Room." Triggers:

| Trigger | Limit (first guess; needs device test) |
| --- | --- |
| the pack does not load, or its component cannot be built in the window | at once |
| a panic in the pack host (the bridge, the ring, building the component) | at once in builds that unwind; the release build aborts on a panic, so the panic hook remembers the pack and the next start (launcherd restarts Tenfoot) skips it |
| slow frames while something moves | frames over 100 ms adding up to 3 s within 20 s (each frame counts at most 500 ms, so one stall is not enough) |
| no focusable item on the pack's home screen | for 3 s |

The failure is remembered in `shell-pack-failures.json` in the config folder (`%APPDATA%\tv-launcher`, or
`TV_LAUNCHER_CONFIG`), next to `weather.json`: the pack's folder, a fingerprint of its files (names, sizes,
times changed), the reason and when. The next start skips that pack (and shows the same notice) until any
of its files changes. Deleting the file forgets every failure.

## Open points for the contract

- The API is versioned by `ShellApi.api`; adding properties is compatible, renaming is not.
- `Focusable`, `Glide`, `Fade`, `Label`, `Tokens` and `HomeData` become public API: changing them later
  breaks packs.
- Widgets for slots are drawn by the pack from `HomeData` today; the core could export ready widgets
  (`Clock`, `WeatherCard`) that fit any slot size.
- Translations (`@tr`) are untested in packs.
- The guide for pack makers should say: full-screen pictures as PNG or JPG at screen size, and
  `visible: self.opacity > 0` on layers that fade out (the speed check refuses full-screen SVGs drawn on
  every frame).
