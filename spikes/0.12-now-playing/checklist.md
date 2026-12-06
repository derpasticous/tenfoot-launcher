# Spike 0.12: now playing (media sessions)

Goal (plan-amendments, "Now playing", section 5): find out what Windows' media sessions (System Media
Transport Controls) report on this Windows build, before Phase 3 depends on them. Low priority.

## Running it

1. `run.cmd -CheckOnly` checks only that the media session interface exists (no media needed).
   `MISSING: ...` here is the answer for this Windows build: write it down below and stop.
2. `run.cmd` goes through Brave, Edge, Stremio Web, the Spotify app and mpv, one at a time. For each it
   offers to open the browser with a test profile (or you use your own window), waits until you say it is
   playing, lists every session Windows reports, sends play/pause twice and asks what you saw.
   `run.cmd -Sources spotify,mpv` runs only some; `-MpvFile <file>` picks mpv's file (default: the first
   file in `spike-0.11\media`).
3. Results: `results\spike-0.12\spike-0.12.csv`. Then `cleanup.cmd` removes the test profiles.

Things to watch: Stremio Web shows up as the browser's session (its app id is the browser's); the title
should be the film or episode, not just "Stremio". mpv only publishes a session in newer builds; if it
shows none, note `mpv --version`.

## Results

Media session interface usable on this build: ____

| Source | Session listed | App id | Title / artist right | Artwork | Play/pause worked | Notes |
|---|---|---|---|---|---|---|
| Brave (YouTube) | | | | | | |
| Edge (YouTube) | | | | | | |
| Stremio Web | | | | | | |
| Spotify app | | | | | | |
| mpv | | | | | | |

**Status:** not run
