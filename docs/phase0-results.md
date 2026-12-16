# Phase 0 results: Dell Wyse 5020

Fill in one section per spike after running it on the Wyse with the remote and gamepad the family will use.
Set **Status** to `pass`, `partial`, `fail` or leave `not run`. The spikes also write CSV files to `results\`; attach or paste the important lines.

**Device:** Dell Wyse 5020, AMD GX-415GA, Radeon HD 8330E, 6 GB (the one tested on 15 December 2026 has 8 GB)
**Windows build (from `spike-0.10\run.cmd check`):** Windows 10 Enterprise LTSC, 19044
**Graphics driver (Microsoft Basic Display Adapter = no hardware video):** AMD 26.20.12028.2
**Remote / gamepad / keyboard used:**
**Date:**

---

## Known about this device: read before any test on it

Add every new fact here, with its date and source, so nobody has to repeat it.

- **YouTube (owner, 6 and 15 December 2026, not measured yet):** VacuumTube plays it far better than anything else tried:
  1080p with no stutter where Brave stutters, and 720p60 "way better than anything else". Any browser or YouTube test here
  includes VacuumTube as the one to beat.
  - **First YouTube measurement (15 December 2026) is not valid:** on the test network YouTube reached about 1 Mbit/s (720p60
    H.264 needs about 3.5) while three other servers gave 25-28 Mbit/s, so playback stopped to buffer. The reason is not
    known. Check the speed YouTube reports (`getStatsForNerds().bandwidth_kbps`) before judging a player, or play local files in the browser.
  - What it did show: YouTube gives Brave VP9 and VacuumTube 2.1.1 AV1 by default. VacuumTube has its own H.264 setting, off
    by default: `h264ify` in `%APPDATA%\VacuumTube\config.json`; with it on, it got H.264. It has a portable build (not
    signed), runs as a guest, and can be measured from inside with `--remote-debugging-port`.
- **Browsers (15 December 2026; one run each, empty profiles, one at a time).** Brave and Helium 0.23 (both Chromium 159), Waterfox 6.7.10.
  720p60 game footage with sound from the local drive, full screen, rated by a viewer:

  | | H.264 | VP9 (decoded by the processor) |
  |---|---|---|
  | Brave | good, 0 lost | good, 0.2 % lost |
  | Helium | good, 0 lost | good, 5.4 % lost, 96 % speed |
  | Waterfox | good, 0.6 % lost, 92 % speed | a little jerky, 32 % lost |

  | Loaded, then frames a second while scrolling | Wikipedia | BBC News | CNN | GitHub |
  |---|---|---|---|---|
  | Brave | 6.1 s, 57 | 7.5 s, 58 | 30.8 s, 15 | 6.5 s, 27 |
  | Helium | 17.2 s, 59 | 9.7 s, 58 | 31.3 s, not valid (the page did not move) | 6.5 s, 27 |
  | Waterfox | 13.2 s, 58 | 4.5 s, 56 | 14.1 s, 4 | 6.0 s, 14 |

  | The 7 heavy pages of 12 December | Memory | Processor while loading | Then, just sitting there |
  |---|---|---|---|
  | Brave | 1,037 MB | 183 s | 11.2 % |
  | Helium | 1,032 MB | 178 s | 16.6 % |
  | Waterfox | 2,016 MB | 196 s | 20.4 % |

  Reading: H.264 at 720p60 is fine in Brave and Helium. **Helium's big lead on the desktop (0.1 % against 14.6 %) did not show
  here.** Not known why: whether its ad blocker was already working in the empty profile was not checked. Repeat with a used
  profile before changing the default. Waterfox is the weakest here. First page of each browser includes its first start.
  - **Second and later runs, same evening.** The 7 heavy pages with a used profile: Helium 6.8 %, 137 s, 1,078 MB; Brave 7.7 %,
    145 s, 991 MB. So the two are about equal here and Helium stays first. Of three ad addresses Helium blocked one and Brave none
    (a rough check). CNN did not scroll because its "Legal Terms" box covered the page. 720p60 H.264 with the 7 pages open behind
    it: 0 lost in both, processor about 24 %, 1.0-1.1 GB.
- **1080p60 is not reliable in any player here (15 December 2026).** Forza 1080p60 H.264 with sound, full screen at 1600x900, frames
  that reached the screen each second (PresentMon 2.6.1, 12 s), only one player drawing in each log:

  | | Frames a second, every measured run in order | Processor | Memory |
  |---|---|---|---|
  | QMPlay2 26.08.02, hardware decoding on (DXVA2, OpenGL) | 55, 55 | 18-19 % | 246 MB |
  | MPC-BE 1.9.3, default renderer | 48, 43, 43, 41 | 21-22 % | 250 MB |
  | Helium | 60, 55, 40, 41 | 25-54 % | 504-654 MB |
  | Brave | 54, 58, 37, 26 | 19-45 % | 301-307 MB |
  | VLC 3.0.24 | 24 | 17 % | 332 MB |
  | Haruna 1.9.1 (mpv inside; in a window) | 19 | 31 % | 547 MB |
  | QMPlay2, as it comes (decodes on the processor) | 14 | 70 % | 171 MB |
  | mpv, `--vo=gpu --gpu-api=d3d11 --profile=fast` | 11, 11 | 21-25 % | 217 MB |
  | mpv, the same with `--vf=d3d11vpp=scale=0.8333` | 60, 7, 7, 7, 16, 7 | 13-21 % | 229-235 MB |
  | MPC-HC 2.8.6, MPC Video Renderer | 5 | 27 % | 284 MB |

  - The decoding part of the graphics chip is at 84-100 % in every player that uses it (46-60 % at 720p60). That is the
    limit, but it does not explain the differences between players. Not known why QMPlay2 and MPC-BE do better than mpv.
  - Brave and Helium got worse from run to run. Heat or a lower clock is a guess; neither was measured.
  - One perfect mpv run did not repeat in five tries: **never decide here from a single run.**
  - Ratings by eye don't find low frame rates: 14 a second was rated "good". Use them for colors, sound and obvious faults.
- **mpv settings against 1080p60 (16 December 2026, nobody watching; all with `--profile=fast --vo=gpu --gpu-api=d3d11`).** Frames
  shown each second by PresentMon, or lost by mpv's own count where that log is missing:

  | Added setting | Forza 1080p60, every run | Processor |
  |---|---|---|
  | none | 83, 84, 87 % lost (about 11 shown the evening before) | 21-25 % |
  | `--framedrop=decoder+vo` | 32, 36, 27 shown; 31, 33, 35 % lost in three more | 19-27 % |
  | the same and `--vf=d3d11vpp=scale=0.8333` | 60, 60, 29, 36, 28, 24, 60 shown (Subway clip: 23, 39, 19) | 19-28 % |
  | `--vd-queue-enable=yes` | 79 % lost, three times (falls back to `d3d11va-copy`) | 40-43 % |
  | `--gpu-api=opengl --hwdec=dxva2` | 37-48 % lost (not a test of DXVA2: mpv decoded on the processor) | 67-73 % |

  - **`--framedrop=decoder+vo` helps every time and costs nothing at 720p60 (1 % lost) or 1080p30 (0.15 %): use it here.** It skips late
    frames before decoding them. With the video filter as well, 720p60 and 1080p30 lost 0.
  - 1080p60 stays unreliable: with the same settings mpv either keeps up perfectly or falls behind. What decides it is not known.
  - The video filter's colors have not been checked by a person since the color fault was found.
  - Processor, memory, graphics chip and frames of all 81 measured runs: `spikes/0.11-local-playback/results-2026-12-15.csv` (15 have
    no frame log). The mpv and VLC tests earlier that day recorded the processor only, the first browser clips no resources.
- **Other players here (15 December 2026):** 720p60 was good in MPC-BE (59 a second), MPC-HC (59) and QMPlay2 with hardware decoding (59).
  1080p24 HEVC, which this chip can't decode, showed all 24 a second in mpv (0.2 % lost, `--vo=gpu`), MPC-HC and MPC-BE, with 57-63 % of
  the processor; mpv had failed on it earlier that day with other settings. QMPlay2 needs `Renderer=opengl` (its Vulkan does not start on this driver) and
  hardware decoding is off until its decoder is first in the list. Clapper 0.10.0 (GStreamer) crashes at start, also with
  `GSK_RENDERER=cairo`: it gets no OpenGL context. Haruna takes about 18 s for its first start, about 5 s later. Glint needs WebView2, which this PC doesn't have.
- **Scrambled pictures under Linux (owner, December 2026):** Pluto TV and Roku live channels showed green lines and
  scrambled blocks. The plan is a video self-test that compares decoded frames (`docs/plan-amendments.md`, "First-boot
  video self-test").
- **Wrong colors under Windows (15 December 2026; two photos, then a 7-clip test rated by a viewer):** mpv 0.42's default
  video output (`gpu-next`) shows inverted, banded colors when the video fills the screen alone. **`--vo=gpu
  --gpu-api=d3d11` with `--profile=fast` looks normal and lost 0 frames at 1080p30: use it here.** VLC looks normal too.
  - What was seen: mpv's own screenshot is correct at the same moment, and the colors turn normal while another window is
    in front, so the fault is in the last step to the screen, not in decoding or the file.
  - Likely cause, not proven: `gpu-next` hands over more than 8 bits per color (its screenshots are 16-bit, those of
    `--vo=gpu` 8-bit) and the driver shows that wrongly when nothing else is on screen. To try: `--d3d11-output-format=rgba8`.
  - **Is it only this PC? Probably not, but not proven.** Seen here on one PC only. A 2019 report describes inverted colors on an AMD Radeon
    R5 under Windows 10, with mpv full screen and Firefox, and screenshots that looked normal too; a Windows update or a newer AMD driver cured it
    (<https://bugzilla.mozilla.org/show_bug.cgi?id=1571416>). That points to the driver. No matching report in a search of mpv's own tracker (16 December).
  - `--dither`, `d3d11va-copy` and mpv's default settings did not help; decoding on the processor looked normal but lost 72 %.
  - Frame counts and screenshots can't show this fault. Only a person, or a camera, sees it, so a setup check must ask "Does this look right?"
- **Real footage, mpv `--profile=fast`, with sound (15 December 2026):** 1080p30 and 720p60 lost 0 frames and the sound was
  good; 1080p60 lost 87-88 % with sound and 42 % muted. With `--vo=gpu --gpu-api=d3d11` added, 1080p30 and 720p60
  again lost 0 frames and a viewer rated picture and sound good: the settings to use here. VLC had over 500 late pictures at 1080p60. Codec details:
  `spikes/0.11-local-playback/README.md`.

---

## Spike 0.1 Home screen in WebView2

Pass: focus moves under 300 ms without visible stutter; idle CPU under 5 %; memory under 150 MB.
Command: `run-spike.cmd 0.1` (writes `results\spike-0.1\`)

**Status:** not run

| | Full mode | Lite mode |
|---|---|---|
| p95 focus move (ms) | | |
| Worst frame (ms) | | |
| Stutter seen by eye? | | |

Idle CPU: ____ %   Memory (private): ____ MB   WebView2 version: ____

**Notes:**

---

## Spike 0.2 Browser matrix

Pass: still signed in after ten close-and-reopen cycles; each mode fills the screen without borders; command lines written down.
Command: `run-spike.cmd 0.2` (writes `results\spike-0.2\`)

**Status:** not run

| Browser | App mode OK | Fullscreen OK | Kiosk OK | Signed in x/10 |
|---|---|---|---|---|
| Edge (if installed) | | | | |
| Chrome | | | | |
| Brave | | | | |

**Notes:**

---

## Spike 0.3 Streaming services

Pass: each plays 15 minutes at 1080p without dropped frames; Stremio shows the service as online; browser memory written down.
Command: `run-spike.cmd 0.3` (writes `results\spike-0.3\`)

**Status:** not run

| Service | Browser | Played 15 min OK | Resolution | Peak memory (MB) |
|---|---|---|---|---|
| The Roku Channel | | | | |
| YouTube | | | | |
| Stremio Web + Service (online?) | | | | |
| Pluto TV live channel (pluto.tv), 15 min | | | | |
| The Roku Channel live channel, 15 min | | | | |
| BackWhenTV app (live channel), 15 min | | | | |

Green lines, blocks or scrambled picture on any live channel? Which service and browser? ____
(Under Linux on this device, Pluto TV and Roku live channels showed green lines and scrambled
streams; on Windows the AMD driver decodes instead, so this checks whether that problem stays.)

Does any service work only in one browser, or not at all on this Windows build? ____

**Notes:**

---

## Spike 0.4 YouTube on a weak processor

Pass: a 1080p video plays as H.264 (avc1) with hardware decoding and low CPU use.
Command: `run-spike.cmd 0.4` (writes `results\spike-0.4\`)

**Status:** not run

| Candidate | Codec | Resolution | Dropped frames | CPU % | Smooth |
|---|---|---|---|---|---|
| Baseline (nothing forced) | | | | | |
| Firefox, VP9/AV1 off | | | | | |
| Brave + MV3 h264ify port (or "none found") | | | | | |
| YouTube TV interface | | | | | |
| VacuumTube (if installed) | | | | | |

**Owner's early observation (6 December 2026, before the spike):** on this device VacuumTube plays YouTube
at 1080p with no stutter, where Brave stutters. To confirm with the numbers above.

**Which one works on this device:**

**Notes:**

---

## Spike 0.5 Launch and return

Pass: twenty runs of each ending for three apps; home in front within two seconds every time.
Command: `run-spike.cmd 0.5` (add `-IncludeStoreApp` and `-Shortcut <file.lnk>` to cover those app types)

**Status:** not run

| App | close | crash | kill | background + resume |
|---|---|---|---|---|
| dummy | /20 | /20 | /20 | /20 |
| | /20 | /20 | /20 | /20 |
| | /20 | /20 | /20 | /20 |

Which ladder step brought home back most often (`return_step` column)? ____
Any windows outside the process tree (`window_in_tree` = no)? ____

**Notes:**

---

## Spike 0.6 Background input

Pass: Home works in every app; ordinary keys still reach the app.
Command: `run-spike.cmd 0.6`

**Status:** not run

| Input | Seen while browser in front | Home recognised |
|---|---|---|
| Keyboard | | |
| Remote (name it) | | |
| Gamepad Back+Start chord | | |

Key codes of buttons that were not recognised as Home (from the CSV): ____

**Notes:**

---

## Spike 0.7 USB drives

Pass: files open; after "safe to remove" the stick unplugs without warnings.
Command: `run-spike.cmd 0.7` on the desktop, and again from the test shell of spike 0.10.

**Status:** not run

| | With Explorer | Without Explorer |
|---|---|---|
| Stick noticed | | |
| Media files listed and read | | |
| Safe to remove worked | | |
| Unplugged without warning | | |

Deny-write setting tried? ____

**Notes:**

---

## Spike 0.8 Existing launchers

Pass: a written list of which requirements each one meets.
Fill in `spike-0.8\checklist.md` (desk study, on the laptop).

**Status:** not run

**Verdict (build / extend):**

**Notes:**

---

## Spike 0.9 Typing without a keyboard

Pass: at least one working method written down.
Command: `run-spike.cmd 0.9`, then fill in `spike-0.9\checklist.md`.

**Status:** not run

**Working method:**

**Notes:**

---

## Spike 0.10 Life without the desktop

Pass: a written list of what fails, with the launcher's answer for each item.
Command: `run-spike.cmd 0.10 check`, `run-spike.cmd 0.10 shell-on`, then fill in `spike-0.10\checklist.md`.

**Status:** not run

Shell Launcher available: ____   Registry shell value worked: ____

**Notes:**

---

## Spike 0.11 Local playback

Pass: both results written down, so the file browser can warn about formats that stutter.
Command: `run-spike.cmd 0.11` (needs mpv in `spike-0.11\tools\mpv\` and test files in `spike-0.11\media\`)

**Status:** not run

| File | Codec | Decoder (hwdec_current) | Dropped frames | CPU % | Watchable |
|---|---|---|---|---|---|
| H.264 1080p | | | | | |
| VP9 1080p | | | | | |
| HEVC 1080p | | | | | |

**Notes:**

---

## Spike 0.12 Now playing (media sessions)

Pass: a written list of what Windows' media sessions report for each source on this build, or the
finding that this Windows build has no usable media session interface.
Command: `run-spike.cmd 0.12 -CheckOnly`, then `run-spike.cmd 0.12`, then fill in `spike-0.12\checklist.md`.

**Status:** not run

Media session interface usable: ____   (if not, the MISSING line it printed: ____ )

| Source | Session listed | App id | Title / artist right | Artwork | Play/pause worked |
|---|---|---|---|---|---|
| Brave (YouTube) | | | | | |
| Edge (YouTube) | | | | | |
| Stremio Web | | | | | |
| Spotify app | | | | | |
| mpv | | | | | |

**Notes:**

---

## Decisions for Phase 1 (fill in after all spikes)

- Windows build to use (Tiny10 / Windows 10 IoT Enterprise LTSC):
- Default browser for apps:
- Home-screen engine (Tauri/WebView2 holds, or the runner-up in plan §2.3):
- YouTube H.264 method:
- Build or extend an existing launcher:
