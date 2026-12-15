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

## From a USB stick

For a PC with no usable network, or for someone else to run. Put `clips`, `made`, `players/mpv`, `stress.ps1`,
`stress.lua` and `Start the video test.cmd` on a stick (8 GB, exFAT) and double-click the last one. It plays `made`, then
`clips` (about 25 minutes), and leaves two files on the stick: the results, saved after each clip, and the PC's model,
processor, graphics and Windows version. Windows only. A very slow stick can itself cause stutters in the largest clips
(up to 150 Mbps): copy a clip that stutters to the PC's own drive and play it again before blaming the PC.

## Over SSH

A program started over SSH runs outside the signed-in person's session, so its window is not on the TV. Start it
through a task in that session, and remove the task afterwards:

```powershell
schtasks /create /tn TenfootVideoTest /it /sc once /st 23:59 /tr "powershell -NoProfile -ExecutionPolicy Bypass -File C:\kit\stress.ps1 -Mpv C:\kit\mpv\mpv.exe -Media C:\kit\clips"
schtasks /run /tn TenfootVideoTest
schtasks /delete /tn TenfootVideoTest /f
```

Copy clips in batches when the drive is small, and delete them when done. Not yet run on a test machine.
