<div align="center">

<img src="assets/logo/tenfoot-256.png" width="128" height="128" alt="">

# Tenfoot

**A TV home screen for any PC, from a small old one to a gaming desktop. Windows now, Linux next.**

Big tiles, the time and the weather, your streaming sites and programs, and a Home button that always
brings you back. Use it with a remote, a gamepad, a keyboard or a mouse. Open source, for anyone.

[![Latest release](https://img.shields.io/github/v/release/tenfoot-tv/tenfoot?label=release)](https://github.com/tenfoot-tv/tenfoot/releases/latest)
[![Windows 10 and 11](https://img.shields.io/badge/Windows-10%20%7C%2011-2f6feb)](#install)
[![Built with Rust and Slint](https://img.shields.io/badge/built%20with-Rust%20%2B%20Slint-b7410e)](#build-from-source)
[![Licence: GPL-3.0-or-later](https://img.shields.io/badge/licence-GPL--3.0--or--later-3b7d4f)](#licence)
[![Early release](https://img.shields.io/badge/status-early-orange)](ROADMAP.md)

### [Download Tenfoot for Windows](https://github.com/tenfoot-tv/tenfoot/releases/latest)

[Features](#features) · [Screenshots](#screenshots) · [Install](#install) · [Roadmap](ROADMAP.md) ·
[If something goes wrong](#if-something-goes-wrong) · [Build from source](#build-from-source)

<img src="docs/images/hero.jpg" alt="The Living Room home screen: a large clock and date at the top left, a weather card with a five-day forecast at the top right, and a row of app tiles on a translucent dock over a dusk-colored wallpaper." width="100%">

</div>

> **Early days.** Tenfoot is in its first public releases. It is made for any PC under a TV, from an old
> e-waste machine to a gaming desktop. A low-power thin client (a Dell Wyse 5020) is the test machine:
> if Tenfoot runs well on something that small, it runs well on almost anything. Nothing is called working until it has run there with a real
> remote and controller. That test is still to come: everything below has been run on development PCs only.
> See [known limits](#known-limits) and the [roadmap](ROADMAP.md).

## Why Tenfoot

- **Home always wins.** A small background service starts, watches and closes every app, so one press of
  Home brings you back, even when an app hangs or a window misbehaves.
- **Readable from the sofa.** Large text, strong contrast and one obvious focus ring on every screen.
- **Nothing to learn.** The same buttons do the same things on every screen and in every layout.
- **Light on the hardware.** One native program, no web view, nothing moving when nothing changes. If it
  is smooth on a low-power thin client, it is smooth on almost anything.
- **Yours to style.** Five home screens, ready-made colors, a color editor, and looks you can share as a short code.

## Features

What is built today. What comes next is in the [roadmap](ROADMAP.md).

### Home screens and looks

| | |
|---|---|
| **Five home screens** | Whole layouts, not recolors: Living Room (the default), Living Room one row, Lavender, Guide and Split. Each has its own movement and original artwork. |
| **A look per home screen** | Each layout keeps its own colors, settings and widgets. Switch back and they return. |
| **Color editor** | Change any color with a live preview. Tenfoot warns when text gets hard to read. |
| **Theme codes** | Share a look as a short text code (`TVL2-…`). Paste one in and Tenfoot checks it, and raises the contrast if it is too low. |
| **Theme packs** | A zip with a skin, wallpapers and icons. A `pack.css` file can style named parts (tiles, dock, clock, weather card) with a safe subset of CSS. It can never move the layout or hide the focus ring. |
| **Widgets** | Clock, date, weather and the network chip, each shown or hidden in one of four places. |
| **Now playing** | Off by default. Turn on "Show what's playing" in Settings and the home screen shows the song or video playing on the PC, with its album art and play, pause, next and previous buttons. It reads Windows' own media controls, so it works with Spotify, browsers and most players. |

### Remote, gamepad, keyboard and mouse

| | |
|---|---|
| **Every input, every screen** | Remote, gamepad, keyboard, mouse and touch work everywhere. One item always has the focus. |
| **Home always works** | Home goes home from any screen and any app. A mouse user gets an on-screen Home button. |
| **Buttons your way** | Remap any remote, keyboard or controller button in Settings. Home, the arrows and OK can never be lost. |
| **On-screen keyboard** | Tenfoot's own keyboard, the Windows touch keyboard, or none. |

### Apps

| | |
|---|---|
| **Websites in real browsers** | Streaming sites open full screen in Edge, Chrome or Brave, each with its own profile, so sign-ins stay put. A site can also open as a web-app window. |
| **Programs and shortcuts** | Any `.exe` (with options), `.lnk` or `.url` shortcut. Tenfoot brings it full screen and closes it on Home. |
| **Store apps** | Apps from the Microsoft Store, found by scanning the PC. |
| **App library** | Search 41 common TV apps in 7 categories and add one with one press. Game launchers and media players are found where they are usually installed. Tenfoot installs nothing by itself. |
| **Games** | A wall of covers of the games Steam has installed on this PC, last played first. No account needed. Home keeps a game open; new, and not yet tried with many real games. |
| **Apps on this PC** | Lists Start-menu and desktop shortcuts and Store apps to add as tiles. |

### Around the home screen

| | |
|---|---|
| **Weather** | Current conditions and a 5-day forecast from Open-Meteo, kept on the PC and marked as old when offline. |
| **Setup wizard** | A first-run guide: a system check, text size, an input test, the weather place, apps, sign-ins, the look and starting with Windows. Progress is saved. |
| **Wi-Fi** | See the connection and join a network from the remote. |
| **Settings code** | An optional 4-digit code. The household chooses what it protects: Settings, adding apps, Wi-Fi, the look, or starting up. |
| **Voice** | Offline voice typing and simple commands ("open YouTube") with whisper.cpp. An optional build; it is not in the standard installer yet. |

### Accessibility

Accessibility is a rule here, not a setting. A screen does not ship until it passes.

| | |
|---|---|
| **Contrast** | Text at least 7:1 on its background, labels at least 4.5:1, checked by tests for every layout and color. |
| **Large text** | Any size from 0.75× to 2×, one step at a time, applied at once. Every screen is tested at both ends. |
| **One way around** | Arrows, OK and Back reach everything, the same on every screen: remote, gamepad, keyboard, mouse or touch. One item is always focused. |
| **Focus ring** | Drawn by Tenfoot's core over every layout, visible on every tile color. A thick outline is available as an option. |
| **Less movement** | Movement can be switched off. Lite mode keeps only simple movement and fades and drops the shadow pictures. |
| **Voice typing** | Say it instead of typing it, fully offline: nothing you say leaves the PC. Experimental, and an optional build for now. |
| **Screen readers** | The focused item is passed to Windows' accessibility tree. Narrator and NVDA still need a real test. |

### Light enough for low-power PCs

| | |
|---|---|
| **Native and small** | One Rust program drawn with Slint's software renderer. No web view, no Electron. The installer is under 10 MB. |
| **Calm by design** | Only position and fade move, focus moves take 150 ms, and nothing runs while nothing changes. |
| **Signed self-updater** | Checks this repository's releases and installs only updates signed with the project's release key. If a new version fails to start three times, it goes back to the previous one by itself. |
| **Logs and a safe theme** | A small log on the PC (never sent anywhere). After three crashes in a row, Tenfoot switches to a plain safe theme. |
| **Missing pieces are named** | Stripped-down Windows builds may lack parts. Tenfoot says what is missing and how to fix it, instead of failing silently. |

## Screenshots

All pictures come from Tenfoot's own screenshot test at 1920×1080
([`scripts/make_readme_images.py`](scripts/make_readme_images.py)), with real apps of a development PC added
through Tenfoot's app library. Tenfoot ships no brand logos: each icon is the one Tenfoot found itself, on
the site's own page or inside the program, as it does on your PC.

<img src="docs/images/home-screens.jpg" alt="The five home screens: Living Room large, with Living Room one row, Lavender, Guide and Split beside it." width="100%">

| | |
|---|---|
| <img src="docs/images/one-row.jpg" alt="Living Room, one row: the clock and weather above a single row of large tiles."> **Living Room, one row.** The same calm room with one big row of apps. | <img src="docs/images/lavender.jpg" alt="Lavender: a deep purple screen with the focused app's name written large and rows of app names as plain words."> **Lavender.** The focused app's name written large; rows as plain words. |
| <img src="docs/images/guide.jpg" alt="Guide: a list like a TV guide, each row's name in capitals over one line per app, the date, time and weather at the top."> **Guide.** One line per app, like a TV guide; the player sits beside the app that plays. | <img src="docs/images/split.jpg" alt="Split: a misty road photo on the left with the focused app's name, the apps in two columns by row on deep teal on the right."> **Split.** A photo with what plays on one side, your apps in two columns on the other. |
| <img src="docs/images/now-playing.jpg" alt="The Living Room home screen with a now-playing card under the clock: a music note where the album art goes, the song and artist, and previous, pause and next buttons."> **Now playing.** What plays on the PC, with its buttons, on the home screen. | <img src="docs/images/large-text.jpg" alt="The Living Room home screen with text at twice the normal size."> **Large text at 2×.** The layout makes room; nothing is cut off. |
| <img src="docs/images/themes-colours.jpg" alt="Look and colors: ready-made color sets and color choices for the Living Room beside a live preview of the home screen."> **Colors.** Ready-made sets, or every color with a live preview and contrast warnings. | <img src="docs/images/theme-code.jpg" alt="Share this look: buttons to show the theme code or save it to a file, beside a live preview."> **Theme codes.** Share a whole look as a short code. |
| <img src="docs/images/add-app.jpg" alt="The app library: categories on the left and a list of common TV apps to add."> **App library.** Search common TV apps and add them in one press. | <img src="docs/images/settings.jpg" alt="The Settings screen with a list of sections."> **Settings.** One list, reachable with the remote alone. |
| <img src="docs/images/setup.jpg" alt="The setup wizard's look step with miniatures of the home screens."> **Setup wizard.** Pick a look on the first start. | |

## Install

1. Download `Tenfoot-Setup-<version>.exe` from the
   [latest release](https://github.com/tenfoot-tv/tenfoot/releases/latest).
2. Run it. It installs for your user only and needs 64-bit Windows 10 or 11.
3. **The installer isn't code-signed yet**, so Windows SmartScreen may say "Windows protected your PC".
   Click **More info**, then **Run anyway**.

Tenfoot updates itself from the same releases page, and only with updates that carry the project's
release signature.

## Quick start

1. Start Tenfoot. The setup wizard opens on the first start and walks you through the rest.
2. Add apps from the app library, from the apps on your PC, or as a website.
3. Press **OK** on a tile to open it. Press **Home** on the remote to come back.
4. Change the look in **Settings → Look and colors**. Text size, Lite mode and the settings code are in Settings too.

## Known limits

- **Not yet proven on the low-power test device.** All results so far come from development PCs.
- Store apps such as Calculator, web `.url` shortcuts and keeping an app in front need testing on a real
  screen ([test results](docs/testing/app-launch-results-2026-12-08.md)).
- A second launch while an app is open is refused rather than switching to it.
- Web apps installed in a browser (installed PWAs) now open in that browser's own profile, but haven't
  been tried on a real screen yet. If one misbehaves, add the site as a website tile instead.
- Windows only for now. Linux is [planned](ROADMAP.md#later): you'll be able to install Tenfoot on the Linux
  you already have, or use the Tenfoot OS, a ready-made system for a dedicated TV box. Both will run on PCs
  and on the Raspberry Pi.
- Screen readers (Narrator, NVDA) are wired up but not yet tried.

## If something goes wrong

Tenfoot keeps a small record on the PC so a problem can be looked at later. Nothing is ever sent
anywhere by Tenfoot.

| File (in `%APPDATA%\tv-launcher\logs\`) | What it holds |
|---|---|
| `launcherd.log` | What the background service did: apps started and closed, apps that failed to start or had to be ended, theme fallbacks, and crashes, with times. Program paths can include the Windows user name. Kept under 1 MB. |
| `launcherd.old.log` | The previous `launcherd.log`, once it grew past 1 MB. |
| `tenfoot.log` | Written only when the Tenfoot screen itself crashes: the error and where it happened. |

Not stored: passwords, browsing history, what you watched, or anything inside the browser profiles.

To open the folder, press Windows + R, type `%APPDATA%\tv-launcher\logs` and press Enter. To report a
problem, [open an issue](https://github.com/tenfoot-tv/tenfoot/issues) and attach those files.
If the screen keeps crashing, Tenfoot switches to a simple safe theme after three failures in a row. A
one-step "Make a problem report" in Settings and in the Start menu is planned ([roadmap](ROADMAP.md#next)).

## Build from source

Builds run on a Windows PC with Rust (stable, MSVC), Node.js and Python 3.

```
npm install                                   once
npm run check                                 every check (Rust, TypeScript, tokens, PowerShell syntax)
cargo run -p tenfoot-ui -- --sample           the home screen with sample apps, no background service
cargo test -p tenfoot-ui --test shots -- --ignored   screenshots of every screen into shots/slint/
npm run dist -- -TenfootOnly -Installer       build Tenfoot and its installer into dist\
```

| Folder | What is in it |
|---|---|
| `launcher/slint/` | The Tenfoot screen (`tenfoot.exe`, Rust and Slint); see its [README](launcher/slint/README.md) |
| `crates/launcherd/` | The background service that starts, watches and closes apps, and `launcherctl` |
| `crates/core/` | Shared code: apps, themes, theme codes, weather, buttons, the app library |
| `installer/` | The NSIS installer |
| `themes/`, `resources/` | Wallpapers, fonts and the app library list |
| `spikes/` | The early hardware trials |
| `docs/` | [Status](docs/STATUS.md), [releasing](docs/releasing.md), decisions, testing notes |

The older React/Tauri screen in `launcher/ui/` stays until it is retired.

## Contributing and themes

Ideas and bug reports are welcome as [issues](https://github.com/tenfoot-tv/tenfoot/issues).
Before changing code, read [`CLAUDE.md`](CLAUDE.md) (the project rules: every color and size from the
theme tokens, accessibility checks that block a screen, `npm run check` before every commit) and
[`docs/STATUS.md`](docs/STATUS.md). Made a look you like? Share its theme code in an issue. Docs for
theme authors are on the [roadmap](ROADMAP.md#later).

## Support Tenfoot

Tenfoot is free and stays free. If it's useful to you, you can buy the developer a coffee on
[Ko-fi](https://ko-fi.com/derpasticous). Nothing in Tenfoot is locked behind it.

## Licence

Copyright © 2026 the Tenfoot contributors. Tenfoot is free and open source under the
[GNU General Public License, version 3 or later](LICENSE). Use it, change it and share it. If you share
or sell a copy, changed or not, it must stay under the same licence with its source code, keep this
notice and say what you changed. Versions up to 0.1.3 were released under MIT or Apache 2.0. The
fonts and pictures carry their own open licences ([`themes/default/LICENSES.md`](themes/default/LICENSES.md)).
Tenfoot uses [Slint](https://slint.dev) under the GNU GPL version 3.
