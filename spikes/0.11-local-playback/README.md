# Spike 0.11: local playback

`run.ps1` asks the viewer about each file. `stress.ps1` runs by itself over a whole folder and saves a CSV
after every clip.

## The stress run

**Clips.** Jellyfin's test videos (<https://repo.jellyfin.org/?path=/test-videos>, CC BY-SA 4.0): 1080p, 4K and
8K in H.264, HEVC, AV1, HDR10 and Dolby Vision, 30 seconds each. The seven opened on 15 December 2026 were all
60 fps, and there is no 720p. The missing sizes and speeds (1080p at 30 and 24, 720p at 60, 30 and 24, 480p at
30) are re-encoded from them with ffmpeg, in H.264 and HEVC; share those under the same license.

**Player.** mpv's own release (`mpv-v*-x86_64-pc-windows-msvc.zip`), never a `-v3` build: those need AVX2, which
old low-power processors lack.

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File stress.ps1 -Mpv <kit>\players\mpv\mpv.exe -Media <kit>\clips
```

Run it once per folder (`clips`, then `made`).
Add `-Software` for a second pass on the processor alone.

| Verdict | Means |
|---|---|
| SMOOTH | at most 0.5 % of frames dropped, at full speed |
| SMALL STUTTERS | at most 3 % dropped, at least 95 % speed |
| NOT WATCHABLE | worse than that |
| DID NOT PLAY | no picture, or stuck |

`hwdec` says `no` when the processor did the work. Dropped frames are mpv's own count; someone in the room
still confirms that it looks smooth. The verdict limits are our choice, not a standard.

## Results: Dell Wyse 5020 (15 December 2026)

GX-415GA, Radeon HD 8330E (driver 26.20.12028.2), Windows 10 LTSC, mpv 0.42.0, clips on its own drive, screen at
1600x900 and 60 Hz (not yet 1080p). Frames dropped, 20 seconds a clip with mpv's defaults, 15 with the others:

| Clip | Defaults | `--profile=fast` | Processor |
|---|---|---|---|
| 480p30 H.264 | 7.1 % | 0 | 7 % |
| 720p30 H.264 | 26.1 % | 0 | 7 % |
| 720p60 H.264 | 60.9 % | 1.4 % | 10 % |
| 1080p30 H.264 | 26.1 % | 0 | 8 % |
| 1080p60 H.264 (5, 10, 20 Mbps) | not run | 50 to 55 %, at 85 to 87 % speed | 7 % |
| 480p30 HEVC | 0 | not run | 25 % |
| 720p24 HEVC | 0 | not run | 40 % |
| 1080p24 HEVC | 42.3 % | 41.6 % | 64 % |
| 1080p30 HEVC | 67.9 % | 67.8 % | 68 % |
| 720p60 HEVC | 73.6 % | 74.9 % | 65 % |

- The graphics chip decodes H.264 (`d3d11va`, no decoder drops); mpv's default scaling is what it can't keep up
  with. **Our player must use `--profile=fast` on weak graphics.** `--vo=gpu` and `--vo=direct3d` did no better.
- `--video-sync=display-resample` (the video follows the screen's rhythm): 720p60 H.264 had no missed frames, at 98 %
  speed. 1080p60 then misses none either but runs at 87 % speed, about 52 frames a second. The bitrate makes no
  difference and the processor is idle, so the graphics chip is the limit for these clips (another 1080p60 file
  played perfectly, see below). Ask servers for 1080p30 or 720p60 here.
- HEVC is decoded by the processor here. mpv manages 480p30 and 720p24, not 1080p24: it ran at 55 % speed with
  `--profile=fast --video-sync=display-resample`, the same with `--vo=gpu`, and lost 67 % of the frames with `--vo=direct3d`.
  **VLC 3.0.24 plays the same clip at full speed** (5 and 6 late pictures in two runs, 42 % processor; rated good).
  Decoding alone is fast enough in mpv (the 30 s clip in 19-22 s, off screen), and its MSVC and MinGW builds are equally
  fast on this PC, so the time goes between decoding and the screen.
  `--vd-queue-enable=yes` did not help (64 % lost).
- Last round, at real speed with a moving bar and a seconds clock, rated by a viewer: 1080p30 H.264 (0 lost) and 720p60
  H.264 (0.09 % lost) in mpv with `--profile=fast` alone: good. 1080p24 HEVC: VLC good (14 late), mpv a little jerky.
- **1080p60 H.264 depends on the file.** A clip made with x264 (9 Mbit/s, 4 reference frames, B-frames, the bottom fifth
  black) played perfectly in mpv with `--profile=fast`: 0 lost, 99.9 % speed, rated good. `display-resample` gave 97.6 %
  speed, and VLC had 386 late pictures; both were also rated good. Jellyfin's clips at the same size, rate and bitrate
  (1 reference frame) do not keep up. **Two real game recordings from YouTube (6 Mbit/s) lost
  87-88 % with sound, and one lost 42 % muted: don't choose 1080p60 here.** At 1080p30 and 720p60 the same recording lost none.
- **Colors were wrong on that real footage; `--vo=gpu --gpu-api=d3d11` fixes it** (see "Known about this device" in `docs/phase0-results.md`).
- The Jellyfin 1080p60 clips were too much for both players: VLC had 423 late pictures in 20 s and was rated bad (second run, after the
  antivirus had scanned it); mpv ran at 90 % speed; `--vo=direct3d --hwdec=d3d11va-copy` lost 84 %.
- **`display-resample` hides slowness:** it plays in slow motion instead of dropping frames, and the viewer rated clips at
  55 % speed "good". Always read `speedPercent`, and judge by eye only with a clip that shows a clock and a moving bar.
- `ask.ps1` shows a full-screen question with big buttons: a Start page before a run, and "How did it look?" after each clip.
- 4K at 60 (H.264 and HEVC, 40 Mbps) does not play: the processor decodes both, about 2 of 60 frames a second reach the
  screen. The player must not try it here: ask the server for 1080p30, or say plainly that this PC can't play it.
- A person watched five labelled clips with `--profile=fast --video-sync=display-resample` (1080p30, 1080p60, 720p60,
  1080p24, 720p30) and called them all good. Measured: 98 to 99 % speed, 1080p60 at 90 %, no missed frames.
- Not run yet: 1080p60 with other decode methods or the High performance power plan, a 1080p screen, sound.
- **mpv's official build does not start without Microsoft's Visual C++ files** (`vcruntime140.dll`,
  `vcruntime140_1.dll`): put them beside `mpv.exe`, and ship them with Tenfoot's player.

## From a USB stick

For a PC with no usable network, or for someone else to run. Put `clips`, `made`, `players/mpv`, `stress.ps1`,
`stress.lua` and `Start the video test.cmd` on a stick (8 GB, exFAT) and double-click the last one. It plays `made`, then
`clips` (about 25 minutes), and leaves two files on the stick: the results, saved after each clip, and the PC's model,
processor, graphics and Windows version. Windows only. A very slow stick can itself cause stutters in the largest clips
(up to 150 Mbps): copy a clip that stutters to the PC's own drive and play it again before blaming the PC.

## Live frame counter

Each run also writes a `.log` beside the CSV: one line a second with the frames shown, the frames missed and who decodes.
It reads mpv's own counters, so nothing else runs. Follow it from another PC while a clip plays:

```powershell
ssh <user>@<pc> powershell -NoProfile -Command "Get-Content C:\kit\results.log -Wait -Tail 5"
```

Each clip shows its number, size, speed and codec in the top left corner, and the CSV has the same number, so someone
watching can say "clip 3 was jerky".

## Over SSH

A program started over SSH runs outside the signed-in person's session, so its window is not on the TV. Start it
through a task in that session, and remove the task afterwards:

```powershell
schtasks /create /tn TenfootVideoTest /it /sc once /st 23:59 /tr "powershell -NoProfile -ExecutionPolicy Bypass -File C:\kit\stress.ps1 -Mpv C:\kit\mpv\mpv.exe -Media C:\kit\clips"
schtasks /run /tn TenfootVideoTest
schtasks /delete /tn TenfootVideoTest /f
```

Copy clips in batches when the drive is small, and delete them when done. Not yet run on a test machine.
