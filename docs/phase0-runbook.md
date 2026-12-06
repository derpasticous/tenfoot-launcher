# Phase 0 runbook: running the spikes on the Wyse 5020

## On the laptop

1. `npm install` once, then `npm run dist` (add `-- -TestMedia` if ffmpeg is installed, to make test videos for spike 0.11).
2. Copy the whole `dist` folder to the Wyse (USB stick or network share), for example to `C:\phase0`.

## On the Wyse

Open a command prompt in the copied folder and run one spike at a time:

```
run-spike.cmd 0.1
```

or open the spike's folder and double-click `run.cmd`. Every spike first checks what it needs and prints
`MISSING: ...  How to fix: ...` for anything this Windows build lacks (WebView2, Edge, a browser,
Media Foundation, the graphics driver, mpv, PowerShell). Install what it names and run it again.
Brave or Chrome stand in when Edge is missing.

| Spike | Command | Takes | Needs |
|---|---|---|---|
| 0.1 Home screen | `run-spike.cmd 0.1` | ~5 min | WebView2 Runtime |
| 0.2 Browser matrix | `run-spike.cmd 0.2` | ~30 min | Edge, Chrome or Brave; an account to sign in with |
| 0.3 Streaming | `run-spike.cmd 0.3` | 15 min per service | a browser; Stremio Service for Stremio |
| 0.4 YouTube H.264 | `run-spike.cmd 0.4` | ~15 min | a browser; Firefox, Brave and VacuumTube for those candidates |
| 0.5 Launch and return | `run-spike.cmd 0.5` | ~30-40 min, hands off | nothing extra; browsers are used if present |
| 0.6 Background input | `run-spike.cmd 0.6` | ~10 min | the remote and gamepad |
| 0.7 USB | `run-spike.cmd 0.7` | ~5 min | a USB stick with a film on it |
| 0.8 Existing launchers | read `spike-0.8\checklist.md` | desk study | (on the laptop) |
| 0.9 Typing | `run-spike.cmd 0.9` | ~10 min | a browser |
| 0.10 Without desktop | `run-spike.cmd 0.10 check`, then `shell-on` | ~20 min | sign out and in once |
| 0.11 Local playback | `run-spike.cmd 0.11` | ~5 min | mpv in `spike-0.11\tools\mpv\`, videos in `spike-0.11\media\` |
| 0.12 Now playing (low priority) | `run-spike.cmd 0.12` (`-CheckOnly` for the interface check only) | ~15 min | Brave, Edge, the Spotify app, mpv (any missing one is skipped) |

Results go to `results\spike-0.N\`. Copy the `results` folder back to the laptop together with the
filled-in `RESULTS-TEMPLATE.md`.

## Keeping the flash drive free

Each spike folder has `cleanup.cmd`: it removes that spike's browser profiles and test files from
`%LOCALAPPDATA%\tv-launcher-spikes\` and keeps the results. `cleanup.cmd -RemoveSpike` deletes the spike's
program too. `npm run dist` prints the size of every spike folder.

## Safety

- Spike 0.10 changes this user's shell. The test shell restores Explorer by itself if nobody presses Y within
  30 seconds. Way out at any time: **Ctrl+Alt+Del > Task Manager > File > Run new task > explorer.exe**, then
  `run-spike.cmd 0.10 shell-off`. `spike-0.10\cleanup.cmd` also puts Explorer back.
- Spike 0.7 never writes to a USB stick unless you pass `-TestWrite`.
- Spike 0.12 opens browsers with test profiles: run its `cleanup.cmd` afterwards.
- Spikes 0.2, 0.3 and 0.9 keep your logins in their test profiles: run their `cleanup.cmd` afterwards.
