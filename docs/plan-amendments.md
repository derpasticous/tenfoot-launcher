# Amendments to the plan's later phases

These are recorded now and built only in the phase named. Nothing here is Phase 0 work, except where a
spike tests the risky part early.

## Phase 2 maintenance: remote help (kickoff fix 6)

Add an optional screen-sharing tool, for example RustDesk, to the maintenance list alongside SSH and
`launcherctl`, because some problems need the administrator to see the TV screen. Off by default; started
from the administrator menu; never reachable without the administrator code.

## App lifecycle: close or keep in the background (owner's request, 6 December 2026)

Requested: an Android-TV-like choice between closing apps and keeping them open in the background,
closed by default, with a global setting and a per-app setting; a way to close an app from inside it;
and an option to optimise resources.

- **Global default:** apps close when Home is pressed (the plan's current behaviour, §3.6).
- **Per-app setting "Keep open in the background":** Home hides the app instead of closing it; its tile
  shows a "running" marker (the `running` message of §3.7 already exists for this); choosing the tile
  resumes it.
- **Close from inside an app:** a long press of Home (or Menu then "Close app") closes the app instead of
  hiding it; the gamepad equivalent is Back+Start held longer than the Home chord.
- **Optimise resources:** a limit on how many apps stay open (the Wyse has 6 GB), and the daemon closes
  the least recently used background app when memory runs low.
- **Phase:** the plan lists "keeping selected apps running in the background" in Phase 3 (§8.4). Whether
  to move the per-app setting into Phase 1 is a decision for after Phase 0. The daemon's state machine
  (§3.4) needs a `Background` set of apps next to `App`.
- **Tested early:** spike 0.5's `background` ending measures returning home with an app still running and
  bringing the app back; spike 0.3 records each browser's memory, which sets the limit.

## App types (owner's request, 6 December 2026)

The plan's providers are website, program and player (§4.13). The request adds:

| Type | How it starts | Tracking | Phase |
|---|---|---|---|
| Website | Browser in app mode, own profile (§4.3) | Process tree (job object) | 1 |
| Progressive web app | Browser `--app-id` or `--app=<start URL>` with the profile it was installed in | Process tree | 1 |
| Ordinary program (.exe) | Direct start | Process tree | 1 |
| Shortcut (.lnk, .url) | Resolve the target and start it; `.url` through its handler | Process tree, or window match when it hands over to a running program | 1 |
| Store / UWP app | Activation interface (`IApplicationActivationManager`), works without Explorer | Window match: the app runs outside the launcher's process tree | 1, if spike 0.10 shows Store apps exist on the chosen Windows build |
| Programs installed by an MSI | Through the Start Menu shortcuts the installer creates (§4.5); the launcher does not run installers | As shortcut | 1 |

Spike 0.5 already covers programs, browsers, Store apps (`-IncludeStoreApp`) and shortcuts (`-Shortcut`).

## Themes and shells: design brief for Phase 1 onward (owner's brief, 6 December 2026)

**Not built yet: Phase 0 results come first.** This brief replaces the earlier notes on the rows layout,
optional cards, wallpapers and themes. Phase 1 designs the theme system so that everything below fits
without a rewrite (see "Phase 1 design" at the end). The owner's two inspiration images are for
direction only; nothing in them is copied.

### 1. Two levels: skins and shells

- **Skin:** colours, fonts, sizes, corner radius, wallpaper and sounds. A theme code carries a skin, and
  the colour editor changes it.
- **Shell:** a whole different look and layout for the home screen. Each shell is its own set of React
  components over the same data (tiles, rows, weather, now playing). A shell can move the clock, change
  how rows look, or replace the row dock entirely, the way Jellyfin themes transform their interface.
- **Every shell supports the same things:** the focus outline, remote navigation, Lite mode, large text and
  the Home button. Shells change the look, never the behaviour.
- **Phase 1:** the shell system, the default shell, and one second shell as proof that switching works.
  The other shells come in Phases 2–3.

### 2. Default shell: "Living Room" (from the inspiration images)

- **One row by default.** More rows can be added; Down reaches them, and the next row peeks in at the
  bottom. Rows can be renamed, reordered and filled with any tiles.
- **Tiles show each app's real logo or icon:** from the web app manifest or the favicon (plan §4.2), or
  extracted from the program itself for programs and Store apps. The launcher fetches or extracts icons
  on the device when a tile is added. The repository bundles no brand artwork; there is a generic icon
  for anything that has none.
- **A floating row dock** over a full-screen wallpaper.
- **A large clock and date**, a **weather card** with units (°C/°F) and a 5-day forecast (Open-Meteo's
  daily forecast, plan §4.12, with its attribution), and **small status icons** (network, settings) at
  the top.
- **The current thick yellow focus outline stays.**
- **Wallpapers:**
  - A set of good static defaults, original or properly licensed: Material-style soft abstract shapes and
    gradients (generated like spike 0.1's), plus a few photographs. Each photograph's licence is recorded
    in `themes/wallpapers/LICENSES.md`.
  - **Choose your own** from a folder or a USB stick (read-only, plan §4.11). The launcher prepares a copy
    at screen size (plan §6.4 rule 6).
  - **Automatic accent colour:** when a wallpaper is set, the accent is picked from it once, Material You
    style, then adjusted until text on it passes the contrast check. It can be overridden in the editor.

### 3. Shells to build later

All are original designs that evoke an era. No trademarked logos, names, wallpapers, sounds or fonts
copied from Microsoft or anyone else. Fonts are open-licensed and bundled; sounds are original.

| Shell | Look | Notes |
|---|---|---|
| **Reactor** (original-Xbox era) | Dark green-black background, glowing green translucent panels, a slowly pulsing orb made in CSS/SVG, chunky rounded menu blades, a green focus glow | Optional short original UI sounds, off by default. Spike 0.1's "Console 2001" skin is its colour prototype |
| **Meadow** (Windows XP era) | An original rolling-hills-and-blue-sky wallpaper, glossy blue-and-green gradient bars, a start-panel-style app list, rounded bubbly buttons | Spike 0.1's "Desktop 2001" skin is its colour prototype |
| **Aero Glass** (mid-2000s glossy) | Glassy reflective tiles, aqua tones, soft light streaks | Glass is pre-rendered images, never live blur (§6.4) |
| **Cinema** | Dark and minimal, large posters and artwork from now-playing sources when enabled, very little chrome | Needs now playing (section 5) |
| **Big & Clear** (accessibility) | Very large tiles and text, high contrast, no motion, one row | One-press switch from the settings screen |

Every shell keeps the yellow-or-equivalent focus outline at the accessibility floor (contrast, size).
Glow and orb effects become static images in Lite mode.

### 4. Custom themes, codes and the editor

- **Colour editor:** change any colour in the skin with a live preview on a copy of the home screen. Warn,
  without blocking, when text contrast falls below WCAG AA. Offer "reset to shell default".
- **Theme codes:** export a skin as a short copy-and-paste text code, and import one by pasting.
  - Format: `TVL1-<base64url(deflate(JSON))>-<checksum>`. The readable prefix carries the format version;
    the JSON carries the skin values, the shell name and wallpaper references, but no images.
  - A wallpaper reference falls back to a bundled wallpaper, or the code points to a full theme pack file.
  - Invalid codes, or codes from a newer version, fail with a clear message, never a broken screen.
  - Parsing and validation live in the shared Rust library, so `launcherctl theme import <code>` uses the
    same rules.
- **Theme packs:** a zip with the skin JSON, one or more wallpapers, an optional small CSS file and
  sounds, for sharing complete themes (plan §4.8).
- **Safety:** user CSS cannot load anything from the internet: `url()` may point only to files inside the
  pack, and `@import` is refused. Sizes are limited. A broken theme falls back to safe theme mode
  (plan §3.5, test T8).

### 5. Now playing (off by default; weather on by default)

- **Prefer the operating system's media session** over a separate integration per service:
  - Windows: System Media Transport Controls (the global session manager).
  - Linux: MPRIS.
  - These report what's playing in Brave, Edge, the Spotify app, mpv and others, with title, artist,
    artwork and play/pause.
  - Reading sessions and sending play/pause controls other programs, so it lives in the daemon (rule 1);
    the UI only shows it.
  - **Check on the Wyse what each source actually reports.** Tiny10 may have removed the interface.
- **Stremio:** first check whether the media session already covers Stremio Web (browsers publish the
  page's media session). Only if it doesn't, research what Stremio Service or Stremio Web exposes locally.
- **Spotify:** media session first. Use the Spotify Web API only if it adds something needed, after
  checking its current developer terms and sign-in requirements.
- **Display:** an optional card or row with the artwork, title, play/pause and "open app". Each source can
  be switched on or off in settings.
- **Proposed early check (needs the owner's approval, because it is outside plan §8.1):** a small
  spike 0.12 that lists the media sessions Windows reports while Brave, Edge, Stremio Web, Spotify and mpv
  play. It answers the Tiny10 question before Phase 3 depends on it.

### 6. The first-run "wow"

- A short, skippable start-up animation in the chosen shell's style: under 3 seconds, static in Lite mode,
  and any key skips it.
- A first-run **theme picker** with previews of each shell on the TV, chosen with the remote and
  changeable later in settings. To stay within the Wyse's budget, only the highlighted shell is live; the
  others show pre-rendered pictures made by the Playwright picture check at build time.
- A one-screen setup: weather location (picked from a list, no typing), which apps to show, and text size.

### 7. Performance and checks

- Every shell and skin passes the §6.4 rules. In Lite mode only movement and fades are animated, with no
  live blur; the orb, glass and glow effects become static images.
- Each shell is measured on the Wyse with spike 0.1's frame-time meter before it counts as done.
- Every shell gets `better-accessibility` and Impeccable `critique` passes, plus Playwright screenshots in
  full and Lite mode.

### Phase 1 design: what makes this fit without a rewrite

1. **One data model, many views.** The UI keeps rows, tiles, weather, now playing and status in shared
   stores fed by the daemon (plan §3.7). Shells only read them through hooks such as `useRows()`,
   `useWeather()` and `useNowPlaying()`, and never fetch or start anything themselves.
2. **Behaviour outside the shells.** Focus movement, input actions, the Home button, Lite mode, text size
   and sounds live in `launcher/ui/src/core/`. A shell marks its focusable items with a `useFocusable()`
   hook; the core decides where focus goes and draws nothing a shell can turn off. A shell cannot catch
   Home.
3. **A shell is a module with a manifest:** `launcher/ui/src/shells/<id>/` exports its home screen, an
   optional start-up animation, its default skin, its Lite-mode fallbacks and a preview picture. A
   registry lists the installed shells. Shells are built into the app, not loaded from theme packs, so
   theme packs never run code (plan §4.8).
4. **A skin is a versioned JSON document** (`SkinV1`) with named colour roles, open-licensed fonts, a text
   scale, sizes, radii, a wallpaper reference (`bundled:<id>`, `pack:<file>` or `user:<path>`) with
   `accent: auto|manual`, sounds (off by default) and motion settings. It becomes CSS variables through
   the existing token path. Shell-specific tokens are namespaced (`shell.<id>.*`) and validated against
   that shell's list. The token check (§9.4) applies to every shell.
5. **A shared contract test runs every shell:** every tile reachable with the arrow keys, Home works, the
   focus outline is visible on every tile, large text doesn't clip, and Lite mode animates only
   `transform` and `opacity`. The Playwright picture check shoots every shell in full and Lite mode.
6. **Second shell in Phase 1: Big & Clear** (recommended). It proves switching with the most different
   layout, it is the most useful for the parents, and it is the cheapest to make fast. The owner may pick
   another.

### Phases for this brief (proposed)

| Phase | Work |
|---|---|
| 1 | Shell system and skin schema; Living Room shell; Big & Clear shell; real icons; weather card with 5-day forecast and units; status icons; default wallpapers, choose your own, automatic accent; one-screen setup and theme picker |
| 2 | Colour editor; theme codes; theme packs with the CSS safety rules; Reactor and Meadow shells; start-up animation; optional UI sounds |
| 3 | Now playing (media sessions; Stremio and Spotify only if needed); Aero Glass and Cinema shells |

