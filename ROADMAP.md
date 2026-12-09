# Tenfoot roadmap

Where Tenfoot is and where it may go. **Nothing here is a promise.** Plans change after testing on real
hardware, and an item can move, shrink or be dropped. The detailed records are
[`docs/STATUS.md`](docs/STATUS.md) (what is built) and [`docs/plan-amendments.md`](docs/plan-amendments.md)
(what is asked for).

Back to the [README](README.md).

## Done (up to 0.1.2)

Built and tested on development PCs. Tenfoot is for any Windows PC; a low-power Dell Wyse 5020 thin client
is the test machine, because what runs well there runs well almost anywhere. Nothing counts as working
until it has run there with a real remote and controller. That test is still to come.

| Area | What is there |
|---|---|
| Home screens | Three layouts: Living Room (default), Living Room one row, Lavender |
| Looks | A colour editor with live preview and contrast warnings, a separate look per home screen, `TVL2-` theme codes to share a look as text, theme packs (zip), `pack.css` styling for named parts |
| Input | Remote, gamepad, keyboard, mouse and touch on every screen; Home always goes home; a Buttons screen to remap any button |
| Apps | Websites and web-app windows in real browsers (one profile per app), programs, shortcuts, Store apps; an app library of 41 common TV apps; apps found on the PC; web apps installed in Chrome, Edge or Brave, opened in that browser's own profile |
| Now playing | What's playing from Windows media controls (title, artist, album art) with play/pause, next and previous; off by default |
| Home widgets | Clock, date, a 5-day weather forecast and the network chip, each placed or hidden |
| Setup | A first-run wizard: a system check, text size, input test, weather place, apps, sign-ins, look, start with Windows |
| Settings | Wi-Fi, text size from 0.75× to 2×, keyboard choice, start with Windows, TV-only mode, an optional 4-digit settings code with choices for what it protects |
| Accessibility | Text at least 7:1 contrast, a focus ring on every tile colour, large text, Lite mode, movement off |
| Voice | Offline voice typing and simple commands; an optional build, not in the standard installer |
| Install and update | A small per-user installer, a self-updater that checks a signed manifest, automatic rollback after three failed starts |
| Reliability | Logs on the PC, a safe theme after repeated crashes, a background service that restarts the screen |
| Experiments | Shell packs: whole layouts loaded at run time, behind a build option |

## Next

Being worked on or first in line.

- **Problem reports.** "Make a problem report" in Settings and the Start menu: one zip with private details
  removed, saved to the Desktop or a USB stick, never uploaded. After a crash, one quiet line on the next
  start, never a pop-up.
- **Row and app management** in the style of Projectivy Launcher: move, rename, hide and remove apps and
  rows from the remote.
- **Focusing an app that is already running** instead of refusing a second launch.
- **Code signing** for the installer, so Windows SmartScreen stops warning.
- **The device test.** Every feature above on the low-power test PC (a Dell Wyse 5020) with a real remote
  and controller.

## Later

- **Games, wherever they come from:** RetroArch, native PC games, and working with a game launcher such
  as Playnite or Heroic (or a library of Tenfoot's own; still to decide). For e-waste PCs and gaming
  desktops alike.
- **Linux, including the Raspberry Pi:** install Tenfoot on the Linux you already have (AppImage, `.deb`,
  later Flathub), or use the Tenfoot OS, a ready-made Debian system for a dedicated TV box. Both are for
  low-power and powerful PCs and the Raspberry Pi.
- **Theme sharing from GitHub links:** paste a repository or release link (or scan a QR code), see what it
  changes and who made it, then apply.
- **A hand editor** for every skin value with live preview, plus a theme folder to edit on a PC.
- **Custom layouts for everyone:** shell packs on by default, with a Settings screen to install, switch and
  remove them, and docs for theme authors.
- **Live wallpapers:** optional, off in Lite mode, paused when nobody is watching, measured on the
  low-power PC first.
- **Voice typing in the standard installer**, once it is measured on the low-power PC.
- **Linux:** first as an ordinary desktop program (Flatpak or AppImage), then a Debian-based appliance
  image that boots straight into Tenfoot.
- **Android apps through Waydroid,** on Linux only.

## Ideas

Recorded, not scheduled.

- Keep chosen apps open in the background, with a limit on how many.
- An easy "Close" choice for a running app, and one sound at a time (pause other players first).
- More shells: Aero Glass (glossy, pre-drawn glass) and Cinema (posters from now playing).
- Internet radio from the open Radio Browser directory, and a music visualiser.
- Ad blocking per website app, a USB file browser and a video player.
- Turning the TV on and switching its input with HDMI-CEC (through a USB adapter).
- A photo slideshow when idle, an on-screen volume bar, and remote help for whoever maintains the TV.
