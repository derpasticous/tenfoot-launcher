# Testing

Every suite, what it proves, how to run it, and what only the Dell Wyse 5020 can prove. Results on
the build laptop are a baseline only (CLAUDE.md rule 6). Nothing here sends input to the desktop:
the window is driven from inside the program (the core's entry points and Slint window events on
the headless testing backend), the daemon through its own handlers or its control pipe.

## The suites

Times are this laptop's, debug build, one suite at a time.

| Suite | File | What it proves | Run | Time |
|---|---|---|---|---|
| Daemon unit tests | `crates/launcherd/src/**` | the session table row by row, the watchdog's six rules, feature C, setup, input map, IPC framing | `cargo test -p launcherd --lib` | < 1 s |
| Daemon run loop | `crates/launcherd/tests/run_loop.rs` | the state machine, watchdog, feature C and IPC seam together on the fake desktop with a fake clock | `cargo test -p launcherd --test run_loop` | < 1 s |
| Daemon properties | `crates/launcherd/tests/props.rs` | 1 500 random event sequences on `Session::handle`: one app at a time, the UI shown exactly at Home, every change told to the UI, backoff 1, 2, 4 … 60 s and safe theme after 3, timeouts, a restart never overtaken by its own boot timeout, the way home always works; 800 random window lists on the watchdog: never an exception (Task Manager, sign-in, UAC, on-screen keyboard, the daemon), never the UI's own window, never the app in front | `cargo test -p launcherd --test props` | 3 s |
| Daemon stress | `crates/launcherd/tests/stress.rs` | the run loop with a UI that crashes on every start (backoff to a minute, safe theme), a hung UI (restarted at home, left alone behind an app), an app that never shows a window, a launcher stub that exits as its window appears, rapid launch/Home/launch, and 400 random sessions (launches, windows, exits, stubs, UI crashes, hangs, reconnections, time) that must keep one app and one UI and always find their way home | `cargo test -p launcherd --test stress` | 2 s |
| Real fullscreen | `crates/launcherd/tests/real_fullscreen.rs` | feature C on real windows (takes the screen for a minute) | `cargo test -p launcherd --test real_fullscreen -- --ignored --nocapture --test-threads=1` | ignored |
| UI unit tests | `launcher/slint/src/**` | focus core, geometry, keys, skins, packs, the pipe link (heartbeat on its own thread, a hung UI stops it, a new connection sends `ready` first and drops what was queued) | `cargo test -p tenfoot-ui --lib` | < 1 s |
| Shell contract | `launcher/slint/tests/contract.rs` | every screen and view, full and Lite: every item reachable, one focus and one ring after every key, ring ≥ 4 px, Home, no clipped text at 1.5×, Lite animates only position/scale/opacity, the mouse rules, the heartbeat follows the session | `cargo test -p tenfoot-ui --test contract` | ~60 s |
| Behaviour | `launcher/slint/tests/behaviour.rs` | launch and return, a failed launch, Opening covers the screen from the click, Home from anywhere, still open, input capture, below the fold, and the real daemon's handlers joined to the window (add an app, launch, return) | `cargo test -p tenfoot-ui --test behaviour` | ~10 s |
| UI settings | `launcher/slint/tests/ui_settings.rs` | the on-screen keyboard choice in setup and Settings (all three values sent and shown, turned back on with remote keys only), what each does on a text field (Tenfoot keyboard; `off` types in place with the hint; `system` sends `systemKeyboard` show/hide), a real keyboard on a field with `off`, the Jellyfin address; home-screen widgets on, off and moved on both home shells, the defaults unchanged | `cargo test -p tenfoot-ui --test ui_settings` | ~6 s |
| UI stress | `launcher/slint/tests/stress.rs` | random viewers and a random daemon (see below), fast navigation and held keys; prints the software renderer's frame time during a burst | `cargo test -p tenfoot-ui --test stress -- --nocapture` | ~50 s |
| Races | `launcher/slint/tests/races.rs` | named glitches: Home while an app starts, OK twice, OK on a second tile, `appExited` before `app`, `launchFailed` after `app`, the pipe dropping mid-launch and while an app is in front, the daemon restarting mid-launch, rows removed under the focus, a skin change mid-animation, text size changed deep in Settings, `--setup` with a daemon that never answers, a notice under "Opening …" | `cargo test -p tenfoot-ui --test races` | ~8 s |
| Soak | `launcher/slint/tests/soak.rs` | 20 000 random steps on one window with the rules checked after each; working set every 1 000 steps; flags memory that keeps growing | `cargo test -p tenfoot-ui --test soak -- --ignored --nocapture` | ~4.5 min, ignored |
| Shell packs: self-check | `launcher/slint/tests/packs.rs` | the two sample packs pass the pack self-check (the contract rules on a pack, plus the speed check against the built-in Living Room) and every pack in `spikes/0.14-shell-packs/bad-packs/` gets its expected answer (`expected.json`: refused for its own reason, or passed because the core's ring makes its trick harmless) | `cargo test -p tenfoot-ui --features shell-packs --test packs -- --nocapture` | ~9 min (debug) |
| Shell packs: at run time | `launcher/slint/tests/packs_runtime.rs` | the core's ring shows around the focused item whatever a pack does to its own (covers, fades, hides in some states), in every focus style, full/Lite, 1×/1.5×; a Glide in a pack is measured where it ends and fast presses end where slow ones do; the fallback to Living Room for each trigger (no item, slow frames, a panic, a load error) with the notice, the focus on Living Room's first item and the failure remembered until the pack changes; the Living Room pack against the built-in, pixel by pixel | `cargo test -p tenfoot-ui --features shell-packs --test packs_runtime -- --nocapture` | ~45 s |
| Shell packs: pictures, timings | `launcher/slint/tests/pack_shots.rs`, `pack_bench.rs` | pictures of the packs next to the built-in shell; compile, first-frame and focus-move timings into `spikes/0.14-shell-packs/results/bench.txt` | `cargo test -p tenfoot-ui --features shell-packs --test pack_shots -- --ignored` (and `--release --test pack_bench -- --ignored --nocapture`) | ignored |
| Screenshots | `launcher/slint/tests/shots.rs` | every view × full/Lite × 1×/1.5× into `shots/slint/` | `cargo test -p tenfoot-ui --test shots -- --ignored` | ignored |
| End to end | `scripts/e2e-local.ps1` | the real release `launcherd`, `launcherctl` and `tenfoot.exe` on this PC in laptop-test mode: home, launch → app, Home → home with the app closed, tenfoot.exe killed → restarted, the app killed → home | `powershell -File scripts\e2e-local.ps1` | 5 min with the build, 10 s without (`-NoBuild`) |

### The random tests

`launcher/slint/tests/random/mod.rs` holds a small model of launcherd behind the window's link: it
answers like the daemon (`launch` → `launching`, `home` → `returning`, `home`), loses what the UI
sends while the pipe is down, says its state again on every reconnection and hears `ready` again
(as the pipe link resends it), and writes down every message the protocol forbids in its state.
A step is a key (arrows, OK, Back, Home, PageUp/Down, digits, letters, Space, Backspace), a mouse
move, click, right-click, wheel or the on-screen Home button, a daemon `input`, a screen opened, an
app appearing or ending, a launch timing out, `launcherctl launch`, the daemon restarting, the pipe
dropping (for one step or several), `running`, rows rewritten in the config folder, a skin or shell
change (also safe theme), a display change (text size 1–2×, Lite, reduced motion), a notice, the
admin menu, a silent setup helper, a theme reset, or mock time passing mid-animation.

The rows come from the break-ui catalogue, within the app file's limits: no apps at all, forty apps
in one row, many rows with titles from two letters to a sentence, names from one letter to the
40-character maximum, emoji, Arabic, Japanese, Cyrillic, punctuation.

After every step: exactly one item focused (the same in Slint and the core), one focus ring, the
focused item on screen; Home lands on home's first item (the setup wizard may show its step list);
no "Opening …" while the daemon is home and none after Home; the window hidden exactly while an app
is in front; the heartbeat off exactly then; nothing sent that the protocol forbids (a `launch`
while an app starts or runs).

Fast navigation: bursts of 50–120 random arrows and PageUp/Down with 0–20 ms between presses must
end where the same presses end when each one is allowed to finish, on screen, with no tile left
half-grown. A held key (Slint's key repeat every 33 ms) must move as far as single presses.

All random tests are seeded and reproducible. Failures shrink to a minimal sequence and print it
with the screen, focus, text size, Lite and the daemon's state. Other cases:
`TENFOOT_SEED=<n>`; more UI cases: `TENFOOT_CASES=<n>`; a longer soak: `TENFOOT_SOAK_STEPS=<n>`.

## Bugs these tests found (fixed)

| Where | Bug | Fix | Regression test |
|---|---|---|---|
| `launcherd/src/state.rs` | A UI that failed five times in a row was never started again: once the backoff (16 s) was longer than the boot timeout (15 s), the boot timer, counted from the failure, ran out before the restart, counted another failure and pushed the restart further out, for ever. A black screen after a few crashed starts. | Booting counts from the planned restart. | `state.rs` `the_boot_timeout_never_runs_out_before_the_restart_it_waits_for`; `tests/stress.rs` `a_ui_that_crashes_over_and_over_backs_off_to_a_minute_in_safe_theme` |
| `launcherd/src/supervisor.rs` | A launcher stub that started the real program and ended within one 500 ms tick was reported as "The app closed before it opened" and the program was closed: the exit check ran before feature C adopted the new window. | No exit while any window of the app's tree is left, or while it starts and its tree still runs. | `tests/stress.rs` `a_stub_that_exits_while_its_window_lives_is_still_the_app` |
| `launcher/slint/src/app.rs` | A text-size (or skin, or rows) change deep in Settings left the focused item below the fold, off screen, with no ring visible. | The core scrolls the focused item back into view after every daemon message. | `tests/races.rs` `text_size_changes_deep_in_settings`; the random viewers |
| `launcher/slint/src/app.rs` | OK while the pipe was down (the daemon restarting): the launch was lost and "Opening …" stayed for ever, as only an answered launch is cleared by `home`. | When the pipe drops or comes back, an unanswered launch is dropped and the focus goes back to its tile; a daemon that did start it says `launching` again. | `tests/races.rs` `the_pipe_drops_mid_launch_and_comes_back`; the random viewers (`PipeDown`/`PipeUp`) |
| `launcher/slint/ui/app.slint` | A notice that arrived while "Opening …" covered the screen was drawn under it and never seen. | The notice is drawn over the overlay. | `tests/races.rs` `a_notice_while_opening_is_up` |

## Known findings (not fixed: screens, or a design decision)

- **The setup wizard's loading view has no focusable item** (`launcher/slint/src/screens/setup/`,
  `ui/screens/setup/`). Steps: start with `--setup` while the daemon is slow to answer
  `loadProgress`. Expected: one item focused (the input rule), e.g. a "Skip" or "Back" button.
  Actual: nothing is focused and no ring shows until the answer or the 30 s timeout; only Home works.
  The same happens when the wizard's request is lost because the pipe dropped (the soak reached it
  at step 10 733: setup reopened while the pipe was down, "Loading…" with nothing focused).
  `tests/races.rs` prints `KNOWN:` while it lasts; the random checks exempt exactly this case.
- **A setup Look card is taller than the screen at 2× text** (`ui/screens/setup/`). Steps:
  `--setup`, Lite, text size 2×, go to the Look step. Expected: each card fits the 1080 px window.
  Actual: `look-living-room` is 1193 px tall, so its centre and part of its label are off screen
  even when it is focused. The random checks accept an item taller than the window if part of it
  shows.
- **Fixed (7 December 2026): fast and held presses ended elsewhere than slow presses.** The walk
  read item positions mid-slide, and a header on its way out still took the focus. Screens now move
  containers with the core's `Glide` and fade them with `Fade` (`ui/core/focus.slint`); the walk
  measures items where those are heading. The stress test has no known differences left.
- **Frame time on the software renderer.** The stress test prints the time to render one
  1920×1080 frame during a burst (debug build on this laptop: about 300 ms; a release build is much
  faster). It is a number for the Wyse comparison, not a pass/fail here.

## Soak result (7 December 2026, this laptop, debug build)

20 000 steps in 258 s, all rules held. Working set: 33.8 MB at the start, 46.5 MB after 1 000
steps (fonts, images and caches filled), 49.2 MB half way, 51.4 MB at the end: +2.7 MB in the
first half, +2.2 MB in the second, about 0.2 MB per 1 000 steps with ups and downs (19 000 steps:
49.5 MB). It levels off; a slow creep cannot be ruled out, so the Wyse checklist has an evening
soak by hand.

## End-to-end result (7 December 2026, this laptop, release build)

`scripts/e2e-local.ps1`, laptop-test mode, Character Map as the test app. Build 4 min 45 s, then:

| Step | Result |
|---|---|
| 1 home after start | pass: `home` at once, one tenfoot.exe, no UI restarts; the daemon logged laptop-test mode |
| 2 launch → launching → app | pass: `launching` right after `launcherctl launch`, `app` within 2 s, one charmap |
| 3 Home → home | pass: `home` within 1 s, charmap closed, `running` empty, the launcher window back |
| 4 kill tenfoot.exe | pass: a new tenfoot.exe within 2 s, `home`, one UI restart counted |
| 5 launch, kill the app | pass: `app`, then `home` within 2 s of the kill, one tenfoot.exe |
| cleanup | 0 launcher processes left, temp folder removed |

Needs device test: the daemon logged "could not bring the home screen to the front yet; trying
again" every half second while home. Windows refuses a foreground change to a process that has
not had input, and here nothing sends input; `status` showed no foreground window. Whether the
home screen comes to the front after Home on the Wyse (shell mode, real remote input) is in the
checklist below.

## Wyse device-test checklist

What none of the suites above can prove. Run on the Dell Wyse 5020 with the family's remote and
controller, and record the results in `docs/STATUS.md`.

**Remote and gamepad**
- [ ] Every button of the family's remote: arrows, OK, Back, Home, PageUp/Down (or channel), digits,
      play/pause and volume, on the home screen, in Settings, in the setup wizard, in an app.
- [ ] Held arrows: the repeat speed feels right, focus never jumps to the header or another row
      unexpectedly (see Known findings), no lag builds up after letting go.
- [ ] Gamepad: D-pad, A/B, the Home chord and the long chord; hot-plug the controller.
- [ ] Home from inside every app type (website in Brave/Chrome/Edge, program, shortcut, Store app)
      closes it and lands on home's first item within 3 s (8 s at most for a stubborn app).
- [ ] After Home, after a UI restart and after an app ends, the home screen is in front and takes
      the remote's keys at once (on the laptop the daemon could not bring it to the front; see the
      end-to-end result).
- [ ] The admin sequence opens Settings from anywhere.
- [ ] Mouse and touch: hover, click, right-click as Back, wheel, the on-screen Home button.
- [ ] On-screen keyboard choice: with "Windows keyboard", OK on a field opens the Windows touch
      keyboard and its keys type into Tenfoot; Enter or Back closes it. With "None", a USB keyboard
      types into a field and the remote's OK shows the hint. Turn it back to Tenfoot with the remote.
- [ ] Home-screen widgets: turn each off, move one, and look at both home shells from the sofa.

**Graphics and performance**
- [ ] The Radeon HD 8330E driver: the software renderer and the femtovg build; no flicker, no white
      or empty frame on start, on return from an app, or after a UI restart.
- [ ] Frame time during a 200-press burst (compare with the laptop number printed by
      `tests/stress.rs` in a release build); 150 ms focus moves look smooth; Lite mode is calm.
- [ ] Time from power on to home; time from OK to the app in front; time from Home to home.
- [ ] Memory: run `tests/soak.rs`'s pattern by hand for an evening (launch, Home, Settings, back) and
      read tenfoot.exe's working set in Task Manager at the start and the end.
- [ ] Flash drive: free space after install and after a week of use (logs, icons, profiles).
- [ ] Shell packs (a `shell-packs` build): `tenfoot --check-pack` on each sample pack prints its focus-move
      frame time against the built-in Living Room; set the speed factor (2× on the laptop) and the
      run-time limits (frames over 100 ms adding up to 3 s within 20 s; no focusable item for 3 s) from
      what the Wyse shows; the core's ring follows a growing tile and a sliding row without lag; the
      fallback notice appears and Living Room takes the remote at once.

**Tiny10 (or LTSC) missing parts**
- [ ] Every program prints `MISSING: <what>  How to fix: <how>` for what is absent (WebView2, Edge,
      the Store, Media Foundation, XInput, services) and carries on; Brave or Chrome stand in for Edge.
- [ ] `launcherd --check` on a fresh install.
- [ ] Shell Launcher / Winlogon shell mode: sign in, the launcher comes up, the restart loop fix
      holds (no restart loop when the UI is slow to draw its first frame).

**Robustness on the device**
- [ ] Kill tenfoot.exe from Task Manager: restarted within about 2 s at home; three crashes in a
      row start the safe theme with a plain notice; the UI is never left down for good.
- [ ] Unplug the network while on home and in an app (weather, website tiles): plain messages.
- [ ] Sleep and wake the TV and the Wyse; HDMI unplugged and plugged back.
- [ ] A launcher-stub program (a `.lnk` or a game launcher that starts the real program and exits):
      not reported as "closed before it opened".

**Accessibility**
- [ ] Narrator reads every focused item (label, description, checked state) on every screen.
- [ ] Text at 2× is readable from across the room; the focus ring is visible on every tile colour.
- [ ] Reduced motion and Lite: nothing slides or fades beyond position, scale and opacity.
