<div align="center">

# Tenfoot

**A TV home screen for any Windows PC, even a small, old one.**

Big tiles, the time and the weather, your streaming sites and programs, and a Home button that always
brings you back. Use it with a remote, a gamepad, a keyboard or a mouse. Open source, for anyone.

[![Latest release](https://img.shields.io/github/v/release/derpasticous/tenfoot-launcher?label=release)](https://github.com/derpasticous/tenfoot-launcher/releases/latest)
[![Windows 10 and 11](https://img.shields.io/badge/Windows-10%20%7C%2011-2f6feb)](#install)
[![Built with Rust and Slint](https://img.shields.io/badge/built%20with-Rust%20%2B%20Slint-b7410e)](#build-from-source)
[![Early release](https://img.shields.io/badge/status-early-orange)](ROADMAP.md)

### [Download Tenfoot for Windows](https://github.com/derpasticous/tenfoot-launcher/releases/latest)

[Features](#features) · [Screenshots](#screenshots) · [Install](#install) · [Roadmap](ROADMAP.md) ·
[If something goes wrong](#if-something-goes-wrong) · [Build from source](#build-from-source)

<img src="docs/images/hero.jpg" alt="The Living Room home screen: a large clock and date at the top left, a weather card with a five-day forecast at the top right, and a row of app tiles on a translucent dock over a dusk-coloured wallpaper." width="100%">

</div>

> **Early days.** Tenfoot 0.1.1 is the first public release. It is built for a low-power thin client,
> the Dell Wyse 5020, and nothing is called working until it has run there with a real remote and
> controller. That test is still to come: everything below has been run on development PCs only.
> See [known limits](#known-limits) and the [roadmap](ROADMAP.md).

## Why Tenfoot

- **Home always wins.** A small background service starts, watches and closes every app, so one press of
  Home brings you back, even when an app hangs or a window misbehaves.
- **Readable from the sofa.** Large text, strong contrast and one obvious focus ring on every screen.
- **Nothing to learn.** The same buttons do the same things on every screen and in every layout.
- **Light on the hardware.** One native program, no web view, nothing moving when nothing changes. If it
  is smooth on a low-power thin client, it is smooth on almost anything.
- **Yours to style.** Seven home screens, a colour editor, and looks you can share as a short code.

## Features

What is built today. What comes next is in the [roadmap](ROADMAP.md).

### Home screens and looks

| | |
|---|---|
| **Seven home screens** | Whole layouts, not recolours: Living Room (the default), Living Room one row, Lavender, Big & Clear, Reactor, Meadow and Marquee. Each has its own movement and original artwork. |
| **A look per home screen** | Each layout keeps its own colours, settings and widgets. Switch back and they return. |
| **Colour editor** | Change any colour with a live preview. Tenfoot warns when text gets hard to read. |
| **Theme codes** | Share a look as a short text code (`TVL2-…`). Paste one in and Tenfoot checks it, and raises the contrast if it is too low. |
| **Theme packs** | A zip with a skin, wallpapers and icons. A `pack.css` file can style named parts (tiles, dock, clock, weather card) with a safe subset of CSS. It can never move the layout or hide the focus ring. |
| **Widgets** | Clock, date, weather and the network chip, each shown or hidden in one of four places. |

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
| **Contrast** | Text at least 7:1 on its background, labels at least 4.5:1, checked by tests for every layout and colour. |
| **Large text** | Any size from 0.75× to 2×, one step at a time, applied at once. Every screen is tested at both ends. |
| **Focus ring** | Drawn by Tenfoot's core over every layout, visible on every tile colour. A thick outline is available as an option. |
| **Lite mode** | Keeps only simple movement and fades and drops the shadow pictures. Movement can also be switched off. |
| **Screen readers** | The focused item is passed to Windows' accessibility tree. Narrator and NVDA still need a real test. |

### Built for low-power PCs

| | |
|---|---|
| **Native and small** | One Rust program drawn with Slint's software renderer. No web view, no Electron. The installer is under 10 MB. |
| **Calm by design** | Only position and fade move, focus moves take 150 ms, and nothing runs while nothing changes. |
| **Signed self-updater** | Checks this repository's releases and installs only updates signed with the project's release key. If a new version fails to start three times, it goes back to the previous one by itself. |
| **Logs and a safe theme** | A small log on the PC (never sent anywhere). After three crashes in a row, Tenfoot switches to a plain safe theme. |
| **Missing pieces are named** | Stripped-down Windows builds may lack parts. Tenfoot says what is missing and how to fix it, instead of failing silently. |

## Screenshots

All pictures come from Tenfoot's own screenshot test at 1920×1080 with sample apps
([`scripts/make_readme_images.py`](scripts/make_readme_images.py)). App names are text only: Tenfoot ships
no brand logos.

<img src="docs/images/home-screens.jpg" alt="The seven home screens side by side: Living Room, Living Room one row, Lavender, Big & Clear, Reactor, Meadow and Marquee." width="100%">

| | |
|---|---|
| <img src="docs/images/one-row.jpg" alt="Living Room, one row: the clock and weather above a single row of large tiles."> **Living Room, one row.** The same calm room with one big row of apps. | <img src="docs/images/lavender.jpg" alt="Lavender: a deep purple screen with the focused app's name written large and rows of app names as plain words."> **Lavender.** The focused app's name written large; rows as plain words. |
| <img src="docs/images/big-clear.jpg" alt="Big & Clear: very large tiles and text in high contrast."> **Big & Clear.** Very large tiles and text, high contrast. | <img src="docs/images/reactor.jpg" alt="Reactor: menu blades around a glowing orb on a dark green background."> **Reactor.** Menu blades around a glowing orb, with an early-2000s console feel. |
| <img src="docs/images/meadow.jpg" alt="Meadow: rolling hills under a blue sky with a glossy bar and a start panel."> **Meadow.** Rolling hills, a glossy bar and a start panel, with an early-2000s desktop feel. | <img src="docs/images/marquee.jpg" alt="Marquee: large words gliding through a band, with the row's apps beside them on a lit stage."> **Marquee.** Big words glide through a band; the stage takes the focused app's colour. |
| <img src="docs/images/themes-colours.jpg" alt="The colour editor: colour choices for the Living Room beside a live preview of the home screen."> **Colour editor.** Every colour with a live preview and contrast warnings. | <img src="docs/images/theme-code.jpg" alt="Share this look: buttons to show the theme code or save it to a file, beside a live preview."> **Theme codes.** Share a whole look as a short code. |
| <img src="docs/images/add-app.jpg" alt="The app library: categories on the left and a list of common TV apps to add."> **App library.** Search common TV apps and add them in one press. | <img src="docs/images/settings.jpg" alt="The Settings screen with a list of sections."> **Settings.** One list, reachable with the remote alone. |
| <img src="docs/images/setup.jpg" alt="The setup wizard's look step with miniatures of each home screen."> **Setup wizard.** Pick a look on the first start. | <img src="docs/images/large-text.jpg" alt="The Living Room home screen with text at twice the normal size."> **Large text at 2×.** The layout makes room; nothing is cut off. |

## Install

1. Download `Tenfoot-Setup-<version>.exe` from the
   [latest release](https://github.com/derpasticous/tenfoot-launcher/releases/latest).
2. Run it. It installs for your user only and needs 64-bit Windows 10 or 11.
3. **The installer isn't code-signed yet**, so Windows SmartScreen may say "Windows protected your PC".
   Click **More info**, then **Run anyway**.

Tenfoot updates itself from the same releases page, and only with updates that carry the project's
release signature.

## Quick start

1. Start Tenfoot. The setup wizard opens on the first start and walks you through the rest.
2. Add apps from the app library, from the apps on your PC, or as a website.
3. Press **OK** on a tile to open it. Press **Home** on the remote to come back.
4. Change the look in **Settings → Look and colours**. Text size, Lite mode and the settings code are in Settings too.

## Known limits

- **Not yet proven on the low-power test device.** All results so far come from development PCs.
- Store apps such as Calculator, web `.url` shortcuts and keeping an app in front need testing on a real
  screen ([test results](docs/testing/app-launch-results-2026-12-08.md)).
- A second launch while an app is open is refused rather than switching to it.
- Web apps installed in a browser (installed PWAs) don't open correctly yet; add the site as a website
  tile instead.
- Windows only for now. Linux is [planned](ROADMAP.md#later).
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
problem, [open an issue](https://github.com/derpasticous/tenfoot-launcher/issues) and attach those files.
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

Ideas and bug reports are welcome as [issues](https://github.com/derpasticous/tenfoot-launcher/issues).
Before changing code, read [`CLAUDE.md`](CLAUDE.md) (the project rules: every colour and size from the
theme tokens, accessibility checks that block a screen, `npm run check` before every commit) and
[`docs/STATUS.md`](docs/STATUS.md). Made a look you like? Share its theme code in an issue. Docs for
theme authors are on the [roadmap](ROADMAP.md#later).

## Licence

Tenfoot is meant to be permissive open source that anyone may use, change and share, and it is never to
become closed source. No licence file has been added yet, so until it is, the default copyright rules apply. The
fonts and pictures carry their own open licences ([`themes/default/LICENSES.md`](themes/default/LICENSES.md)).
Tenfoot uses [Slint](https://slint.dev) under its Royalty-free 2.0 licence.
