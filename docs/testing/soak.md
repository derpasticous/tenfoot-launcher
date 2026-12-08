# Soak with a memory log

`launcher/slint/tests/soak.rs` (ignored by default). One Tenfoot window on Slint's headless testing
backend with the software renderer, driven from inside the program by the random viewers and the
model daemon of `tests/random`: moves, OK, Back and Home, the mouse, screens opened, apps starting and
ending, the pipe dropping and the daemon restarting, rows rewritten (among them the worst-case names
and 200 apps), home-shell and skin switches, text sizes and Lite. The input rules are checked after
every step (one item focused, one ring, on screen, Home, nothing stuck on "Opening …"). Every 250
steps a 1920×1080 frame is drawn, so the renderer's caches take part. The process's working set,
private bytes (committed memory, `K32GetProcessMemoryInfo`) and the process heap's bytes in use and
committed (`HeapSummary`; `platform::memory` and `platform::heap` in `src/platform/`) go to a CSV
file every 15 seconds. Every 2 000 steps the window is brought back to one state (pipe up, no app,
Living Room, 1× text, the sample rows, home) and the heap's bytes in use are read there.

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
At the end it prints the steps by kind; the start, second-quarter, last-quarter and peak of the
working set, private bytes, heap in use and heap committed, with a least-squares slope over the
second half in MB per hour; the lowest heap-in-use reading in the same state for each quarter; the
private bytes before and after the heap's spare room is given back (`platform::release_heap`); and
one of:

- `SOAK RESULT: LEAK?`: the same state's lowest heap reading rose more than 4 MB from the second
  quarter to the last (the caches make one state's readings differ by a few MB; the creep below
  would have added about 8 MB in a 50-minute run).
- `SOAK RESULT: PLATEAU in use; private bytes still rising`: no leak, but the heap kept more room
  committed for freed blocks (see "Where the growth was").
- `SOAK RESULT: PLATEAU`: neither.

A leak of one block per step shows much sooner in `tests/memory.rs` (in the normal run, ~70 s):
each kind of step repeated in a loop that ends where it began, the heap's bytes in use read after
every loop.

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
but the lows rise as well: 42.7, 44.1, 45.9, 52.9. It looked like a slow creep of about
0.13 MB per 1 000 steps (20 MB an hour at 42 steps a second); it turned out to be room the heap
keeps committed, not a leak (next section). The 7 December soak (20 000 steps,
the sample names only) saw the same order, 0.2 MB per 1 000 steps.

**Where it is not (first look):** the window's own lists are bounded (the screen stack, the Back handlers, the
timers, the inbox; the test's message log is now forgotten), and Slint's caches have limits (glyphs
1 MB, images 5 MB, shaped text swept above about 1 000 entries). Not found here: what grows. Left
to check: fonts loaded for the scripts (fallback fonts are loaded once each, a step, not a slope),
the text-layout caches between frames (the soak draws a frame only every 250 steps, while the real
window draws every change), and heap fragmentation in a debug build.

**What decided it:** the investigation below. There is no leak.

## Where the growth was (8 December 2026, later the same day)

**Not in what the window holds.** Three measurements, each on this laptop in a debug build:

1. *Each kind of step on its own* (now `tests/memory.rs`, in the normal run): moves, screens
   opened, home shells and skins, text sizes and Lite, rows rewritten, apps, the daemon dropping and
   restarting, the mouse, notices, each repeated in a loop that ends where it began. After the first
   loops fill the caches, the process heap's bytes in use come back to within 64 bytes after every
   loop, for every kind (one 16 KB step once, on screens). A leak of 100 bytes per rows rewrite,
   put in on purpose, failed the test (+4 KB over five loops); taken out, it passes.
2. *Every block tagged with its age* (a diagnostic allocator in a throwaway test, not kept: it needs
   unsafe code outside `src/platform`): the soak's exact steps, 120 000 of them in 50 minutes, every
   Rust heap block tagged with the 2 000-step span it was made in. Blocks from spans more than
   10 000 steps old held 0.1 to 1.6 MB in all at every reading, not rising (1.6 MB at step 50 000,
   1.4 MB at step 120 000): a few cache entries (a 450 KB picture, shaped text) that leave when
   pushed out. The creep the first run suggested (0.13 MB per 1 000 steps) would have left about
   14 MB there.
3. *The process heap in one state* (now in the soak): every 2 000 steps the window goes back to the
   same state and the heap's bytes in use are read. The lowest reading of each quarter of the run
   below: 19.0, 18.9, 19.7, 21.7 MB. The readings of that one state still differ by up to 8 MB with
   what the caches and the last screens left (the tagged run shows those blocks are recent and are
   freed later), which is why the soak's verdict allows 4 MB.

**In what the heap keeps committed.** The heap (Windows' process heap, which Rust's allocator and
the Windows libraries share) keeps the room of freed blocks committed for the next ones. As 200 apps,
long names, 2× text and the bigger shells come and go, the room it keeps grows towards the most the
window ever held at once, and freed blocks scattered between live ones keep pages from being given
back. In the run below the heap held 19 to 40 MB in use while 44 to 60 MB stayed committed;
private bytes follow the committed figure. That is the rising floor of the first run, and it is
bounded by the window's peak, not by time: private bytes peaked at 56–61 MB in every 5 minutes after
the first 15.

**The fix.** `platform::release_heap` asks Windows to decommit that spare room
(`HeapSetInformation(HeapOptimizeResources)`), and `platform::trim_memory`, which the window already
calls when it hides behind an app, now calls it before trimming the working set. Tried every 2 000
steps in a 10-minute run it gave back 4.6 to 8.6 MB each time; at the end of the run below, 51.6 →
42.3 MB. `tests/memory.rs` checks that Windows takes the call and that private bytes do not rise.

### After: 45 minutes, 8 December 2026 (debug build, seed 20261207)

112 678 steps (42 a second), every rule held. `SOAK RESULT: PLATEAU in use; private bytes still
rising (+6.9 MB, +12.85 MB/hour): room the heap keeps committed for freed blocks`. Heap in use in the
same state, lowest by quarter: 18.99, 18.88, 19.66, 21.71 MB. Spare room given back at the end:
private bytes 51.6 → 42.3 MB.

| Minutes | Private: lowest | mean | highest | Heap in use: lowest | highest | Heap committed: lowest | highest |
|---|---|---|---|---|---|---|---|
| 0–5 | 10.3 (start) | 40.7 | 46.2 | 7.9 (start) | 35.6 | 8.2 (start) | 49.3 |
| 5–10 | 40.3 | 46.3 | 56.3 | 20.9 | 39.6 | 43.6 | 54.6 |
| 10–15 | 38.8 | 46.1 | 54.3 | 19.6 | 37.1 | 43.7 | 55.5 |
| 15–20 | 39.0 | 47.5 | 60.7 | 19.5 | 38.5 | 46.2 | 58.9 |
| 20–25 | 40.6 | 47.5 | 56.3 | 19.6 | 33.9 | 46.5 | 55.6 |
| 25–30 | 42.8 | 50.9 | 59.2 | 19.8 | 40.2 | 45.9 | 59.8 |
| 30–35 | 44.2 | 52.7 | 60.1 | 21.8 | 38.5 | 46.2 | 59.7 |
| 35–40 | 39.8 | 52.6 | 56.1 | 22.2 | 36.2 | 48.2 | 58.0 |
| 40–45 | 46.1 | 53.2 | 59.8 | 25.5 | 38.9 | 52.0 | 59.2 |

Before and after, side by side: the first run's private-byte lows rose 42.7 → 52.9 MB in 50
minutes and its verdict was `LEAK?`; this run's lows rose 40.3 → 46.1 MB in 45 minutes, its highs
stayed at 56–61 MB from minute 15 on, the same state's heap in use stayed within the caches' range,
and its verdict is a plateau in use. The soak cannot show the fix itself: the test window never
hides (it has no real window to hide), so `trim_memory` does not run during it; the room given back
at the end is what each hiding would give back.

## Left for the Wyse

The overnight run (10 hours or more) belongs on the Wyse or another test machine, run by the owner:
the build laptop is the owner's work PC and runs one heavy job for under an hour. It should show the
same state's heap in use level (`SOAK same state` line) and private bytes levelling off below the
window's peak; the release build and the Wyse's Windows heap may keep a different amount of room.
Also on the Wyse: private bytes in Task Manager before and after an app has been opened (the window
hides and gives the room back; expect several MB less). On the Wyse, also
read tenfoot.exe's working set in Task Manager after an evening of real use (the checklist in
`docs/testing.md`), since the soak drives the window headless and in a debug build.
