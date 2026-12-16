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
