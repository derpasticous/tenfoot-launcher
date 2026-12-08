# Soak with a memory log

`launcher/slint/tests/soak.rs` (ignored by default). One Tenfoot window on Slint's headless testing
backend with the software renderer, driven from inside the program by the random viewers and the
model daemon of `tests/random`: moves, OK, Back and Home, the mouse, screens opened, apps starting and
ending, the pipe dropping and the daemon restarting, rows rewritten (among them the worst-case names
and 200 apps), home-shell and skin switches, text sizes and Lite. The input rules are checked after
every step (one item focused, one ring, on screen, Home, nothing stuck on "Opening …"). Every 250
steps a 1920×1080 frame is drawn, so the renderer's caches take part. The process's working set and
private bytes (committed memory, `K32GetProcessMemoryInfo` in `src/platform/windows.rs`) go to a CSV
file every 15 seconds.

## Running it

```
# the timed run (this file's results)
TENFOOT_SOAK_MINUTES=50 TENFOOT_SOAK_CSV=soak-memory.csv \
  cargo test -p tenfoot-ui --test soak -- --ignored --nocapture

# overnight on the Wyse: build the test program on the build PC (never on the Wyse) ...
cargo test -p tenfoot-ui --release --test soak --no-run   # prints target\release\deps\soak-<hash>.exe
# ... copy that exe and the repository's themes\ folder to the Wyse, then there:
set TENFOOT_ASSETS=<folder holding themes>
set TENFOOT_SOAK_MINUTES=600
set TENFOOT_SOAK_CSV=soak-overnight.csv
soak-<hash>.exe --ignored --nocapture
```

Without `TENFOOT_SOAK_MINUTES` it runs `TENFOOT_SOAK_STEPS` steps (20 000 by default), as before.
At the end it prints the steps by kind, the start, second-quarter, last-quarter and peak memory, a
least-squares slope over the second half in MB per hour, and `SOAK RESULT: PLATEAU` or
`SOAK RESULT: LEAK?` (private bytes still rising by more than 2 MB over the run and 2 MB an hour).

The model daemon of `tests/random` keeps every message the window sends (other tests count them);
the soak forgets them every 1 000 steps, so they do not count as the window's memory. They are
few: about 270 per 3 000 steps, some 2 MB over a 50-minute run.

## Result on the build laptop (8 December 2026, debug build, seed 20261207)

**The rules.** Three runs stopped on a broken rule before the fourth went the whole way; each was
reproduced from the seed and fixed (`docs/testing.md`, "Bugs these tests found"):

| Run | Stopped at | What | Fix |
|---|---|---|---|
| 1 | step 6 454 (2.7 min) | Meadow: the focused app deep in a long fly-out clipped out of view after the rows were rewritten | the app reports its place when it is made |
| 2 | step 37 387 (15 min) | Reactor at 2×: Settings focused, rows added, the column scrolled away from it | a focused Settings entry is put on show again when the rows change |
| 3 | step 58 156 (24 min) | a test bug: the random "mouse Home" step clicked the Buttons screen's "Home" row | it clicks the mouse's Home button by its id |
| 4 | the full 50 minutes | 126 282 steps (42 a second), every rule held | |

Steps in run 4 by kind: keys 57 997, mouse 17 928, apps 14 823, daemon 8 912, time 8 883,
screens 4 403, other 4 521, shells and skins 2 961, display 2 955, rows 2 899.

**Memory, run 4** (CSV every 15 s, 201 samples; MB):

| Minutes | Private: lowest | mean | highest | Working set: lowest | highest |
|---|---|---|---|---|---|
| 0–10 | 10.2 (start) | 43.6 | 50.7 | 36.2 (start) | 98.7 |
| 10–20 | 42.7 | 48.5 | 58.9 | 91.0 | 106.8 |
| 20–30 | 44.1 | 53.6 | 62.8 | 92.5 | 111.1 |
| 30–40 | 45.9 | 56.3 | 64.2 | 94.7 | 111.4 |
| 40–50 | 52.9 | 62.0 | 70.0 | 100.7 | 117.4 |
| at 50 | 54.3 | | | 101.7 | |

The test's own verdict: `SOAK RESULT: LEAK?`, private bytes +10.8 MB from the second quarter's mean
(50.6) to the last's (61.4), +25 MB an hour over the second half. Memory rises and falls by about
15 MB with what is loaded (200 apps or none, which shell, which text size), so the slope is rough,
but the lows rise as well: 42.7, 44.1, 45.9, 52.9. **Not a plateau yet; a slow creep of about
0.13 MB per 1 000 steps (20 MB an hour at 42 steps a second).** The 7 December soak (20 000 steps,
the sample names only) saw the same order, 0.2 MB per 1 000 steps.

**Where it is not:** the window's own lists are bounded (the screen stack, the Back handlers, the
timers, the inbox; the test's message log is now forgotten), and Slint's caches have limits (glyphs
1 MB, images 5 MB, shaped text swept above about 1 000 entries). Not found here: what grows. Left
to check: fonts loaded for the scripts (fallback fonts are loaded once each, a step, not a slope),
the text-layout caches between frames (the soak draws a frame only every 250 steps, while the real
window draws every change), and heap fragmentation in a debug build.

**What decides it:** the overnight run below, with the CSV. A cache or fragmentation levels off
within hours; a leak keeps the same slope. At 20 MB an hour a TV left on for a day would gain
about 0.5 GB, which the Wyse (6 GB) would survive for days but not for weeks, so the answer matters.

## Left for the Wyse

The overnight run (10 hours or more) belongs on the Wyse or another test machine, run by the owner:
the build laptop is the owner's work PC and runs one heavy job for under an hour. On the Wyse, also
read tenfoot.exe's working set in Task Manager after an evening of real use (the checklist in
`docs/testing.md`), since the soak drives the window headless and in a debug build.
