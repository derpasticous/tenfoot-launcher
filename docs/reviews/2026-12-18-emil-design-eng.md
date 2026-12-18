# emil-design-eng review: Tenfoot Slint build, feel and small details

- Branch `slint-rebuild`, HEAD `3317e2a` plus the 18 Dec working tree. Read-only: nothing was built or run.
- Scope: how a press feels (OK, Back, held keys, a tap or a click), how focus feels, how screens and the
  "Opening ..." cover come and go. Read: `ui/core/focus.slint`, `ui/core/overlays.slint`, `ui/app.slint`,
  `ui/screens/living-room/screen.slint`, `src/app/mod.rs` (key, action, hover, click, open, close,
  launch), `src/core/focus.rs`, `src/core/input.rs`, `src/sounds.rs`, the daemon's
  `crates/launcherd/src/input/gamepad.rs`, and the Slint 1.19.1 sources for `KeyEvent.repeat`,
  `TouchArea.clicked` and hover refresh. Screenshots: `shots/slint/living-room-*`,
  `settings-general-*`, `player/*` (some are from 7 and 8 Dec).
- Translated for a TV: hover rules and CSS do not apply. `scale(0.97)` on press becomes an opacity
  veil, because the software renderer ignores transforms and rule 5 caps growth at 6 %. "Never animate
  keyboard actions" is read as: a key press must be answered at once and stay in step with the key.
- Not repeated: everything in the nine 18 Dec reviews. That covers the focus wash, the two-label
  crossfades, the Blue Bar waits, the player's wake time, the notices, the visualizer and picker fades,
  the waiting dots, the list scroll jumps, the code-entry shake, the setup step entrance, and the
  rejected screen crossfade.
- Owner designs: I found no Blue Bar, Estuary or Crossbar differences beyond those already reported.
  Findings 1 to 5 are in the core, so they apply to those shells too, but they change input handling,
  not how the shells look.

## Findings

| # | Severity | Where | Before (now) | After (proposed) | Why |
| --- | --- | --- | --- | --- | --- |
| 1 | HIGH | `ui/app.slint:152-157` (`capture-key-pressed` passes every event, repeats included); `src/app/mod.rs:651-661`; `src/core/input.rs:93`. Compare `crates/launcherd/src/input/gamepad.rs:150-170` | Holding an arrow on a remote or keyboard moves the focus once per Windows auto-repeat. Windows lets the user set this, and the default is around 30 a second after a short delay. Every Glide and tile growth lasts 150 ms, so four or five steps land inside one slide. The row never settles and the ring blurs through the tiles. With sounds on, the move sound plays 30 times a second, and the Wyse redraws without a break. Holding the gamepad's D-pad gives 1 step, a 400 ms pause, then a step every 120 ms. | Pass `event.repeat` (Slint 1.19 `KeyEvent` has it) into `CoreInput.key`. In the core, space out repeated arrows with the gamepad's delay and interval (`repeat_delay_ms` / `repeat_interval_ms`, one shared value) and drop the repeats in between. The first press always acts at once. | Rule 10: input is the same on every device. Each step should be one the viewer can see land. Holding a key should feel steady, not turn into a smear. |
| 2 | HIGH | Same path: `app.slint:152-157` → `src/app/mod.rs:651-661` → `action()` | OK and Back repeat while the key is held. A slow press on a remote, common with older viewers, flips a switch on and off again (Lite mode, No movement, Tenfoot sounds), and Back steps out of more than one screen. The gamepad's A and B only act when first pressed (`gamepad.rs:95, 139`). | Ignore `repeat` for Ok, Back, Home, Menu and PlayPause. Keep it for the paced arrows (#1) and for typed text (`typed()`, so held letters and Backspace still repeat in a text field). | One press, one action, on every input. A switch that undoes itself under a slow thumb feels broken, even though the code did what it was told. |
| 3 | HIGH (needs device test: mouse and touch) | `core/focus.slint:160-164` (hover focuses); `src/app/mod.rs:821-827`; `living-room/screen.slint:819-822` (`shift`: the focused dock takes the first dock's place) and `:922-926` (the column Glide). This holds for any shell where the focused row moves to a fixed line | **Mouse:** the pointer touches the next dock where it shows below the first. The focus moves there, and the whole column glides up by a dock's height. The pointer has not moved, but it is now over the following row, so the next tiny movement focuses that row and the column glides again. A mouse resting near the bottom works its way down through every row. **Touch:** pressing a tile on that lower row focuses it, and the row glides away during the tap. Slint fires `clicked` only if the finger lifts inside the item's new position (`i-slint-core items/input_items.rs:160-166`), so the tap is lost, and a second tap lands on whatever row moved in. **Wheel:** Slint sends a mouse move straight after an accepted wheel event (`input.rs:1854-1871`), so the tile under the pointer can take the focus back before the glide ends. | While the pointer is in use (`Focus.pointer`), hover moves the focus but not the rows: the column stays shifted to the row it was on until a key, the wheel or a click. A click on a tile in a lower row then scrolls it into place and opens it; whether the first click only scrolls is the owner's call. Sideways slides within a row are fine: by their geometry, the tile stays under the pointer. | Nothing should move under a pointer that did not ask for it. At the moment the mouse and touch make the content drift, and a tap can be ignored. Rule 10. |
| 4 | MEDIUM | `src/app/mod.rs:683-689` (the sound plays before the outcome is known), `:718` (end of a row), `:736` (`Outcome::None`), `:738` (OK on an item with `enabled: false` still selects it) | The move sound plays when the focus is at the end of a row and nothing moves. The OK sound plays on an item marked unavailable. The Back sound plays on the home screen, where Back does nothing. | Play the sound after the outcome. Move or Side plays only when the focus moved, OK only when the choice was taken, and Back only when something closed. At the end of a row, play nothing, or a quieter edge sound if a pack has one. Optional, the owner's call: a tvOS-style nudge, where the focused item glides 0.25 rem toward the edge and back (2 × 75 ms, position only, off with movement off). | Feedback has to be true. The sound is the only press feedback this build has (see #5), and when it fires for a move that didn't happen it says the remote worked when nothing changed. |
| 5 | MEDIUM | `core/focus.slint:147-165` (the TouchArea's `pressed` is never read); `app.slint:152` (key-down only, no `key-released`) | A tap, a click or OK draws nothing until the action's result shows. For actions that open a screen this is fine: the new screen is the answer. For slow or background actions (Find this place, joining a network, Check for updates, Add in Add an app, OK on an unavailable item), nothing on screen confirms the press. Sounds are off by default. | Give Focusable a `pressed` state: `touch.pressed \|\| Focus.pressed == fid`. The core sets `Focus.pressed` on OK key-down and clears it on `key-released`, or after `Tokens.motion-focus` if no release arrives. Draw a veil over the face, `Tokens.color-background.with-alpha(Tokens.press-dim)` (about 0.12, a new token). It appears at once and fades out over `motion-focus`. No scale. | This is Emil's "a button must answer the press" in this renderer's terms: instant, and opacity only (rule 5). It is the TV equivalent of `:active`. |
| 6 | MEDIUM | `living-room/screen.slint:480-482` | The face's opacity changes from `Tokens.unfocused-opacity` (0.85) to 1 at once. The lift fill (`:489-497`) and the focus shadow (`:473-477`) on the same tile fade over 150 ms. In one focus move, one layer snaps and two ease, on both the tile that gains the focus and the one that loses it. | Add `animate opacity { duration: Tokens.motion-focus; easing: MotionTokens.ease; }` to that Rectangle (0 ms with movement off, through the token). | This is the same "jump, then keep brightening" the audit found for the core wash, in a layer it did not list. Every part of one state change should arrive together. On the Wyse it costs two tiles' layers for 150 ms. Check the frame time there. |
| 7 | MEDIUM | `core/overlays.slint:93-134`; `src/app/mod.rs:1284-1288` (every launch shows the cover, including a tile marked "Still open") | Choosing a "Still open" app brings its window forward in a fraction of a second, yet the screen first cuts to a full-screen "Opening The Roku Channel / This can take a few seconds. / Press Home…" and then away. The viewer gets a flash of large words too short to read. | Keep the opaque cover appearing at once: it stops the dark or white flash, as its comment says. Hold the words back: they fade in (`motion-screen`) only after a short wait, a new token of about 400 ms. For an app that is still open, say "Back to <name>". | Emil's rule for loaders: don't show one for work that finishes before it can be read. A cover with no words for 0.4 s looks like a smooth switch; a flash of text looks like a glitch. |
| 8 | LOW | `core/overlays.slint:102-133` | The cover is text on a flat surface. Nothing on it links it to the tile that was pressed. | Above the name, draw the tile's own picture (its icon, or the `MonogramFace` with the app's colour) at tile size, centred. It is a still image, so nothing moves. | The eye follows the thing it pressed onto the next screen. It is the cheapest form of the continuity that tvOS gets by zooming the icon, and it needs no animation. |

**Counts: HIGH 3, MEDIUM 4, LOW 1.**

## Checked and fine

- **Screens open and close at once.** Right for key-driven screens that are used tens of times a
  session; the rejected crossfade stays rejected. Back puts the focus on the item that opened the screen
  (`src/app/mod.rs:1162-1190`), and a home screen asks for its own item back. Coming back from an app
  focuses the app's tile. That is the spatial memory a TV needs.
- **The ring grows with the tile** (the corners move, `living-room/screen.slint:610-643`), so ring and
  tile land together. The ring's radius is concentric with the item's (`focus.slint:60-68`).
- **Play and pause change at once** (`src/screens/player/mod.rs:135-136`), without waiting for the
  daemon. That is the right press answer for a toggle.
- **Sideways row slides with a mouse:** the slide moves only as far as the hovered tile needs, so the
  tile stays under the pointer. There is no drift sideways, only vertically (#3).
- **The mouse's Home button** sits above the "Opening ..." cover (`app.slint:325`), so a mouse user can
  always leave.

## Needs the test device

- #1 and #2: the remote's real repeat rate, and a slow OK press by the family.
- #3: a mouse resting on a lower row, and a finger tap on a lower row.
- #6: the frame time of the face's opacity fade on the Wyse.
- #7: how long a "Still open" switch takes, to set the wait for the words.
