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

## Home-screen layout: wallpaper and rows (owner's inspiration, 6 December 2026)

The owner shared two example launcher screens as inspiration (not to copy): a wallpaper-led screen with the
clock, date and weather at the top, **one row of tiles shown by default**, and further rows reached by moving
down; rows can be added and customised.

- **Default layout:** wallpaper, clock/date/weather, one titled row ("Apps"), the next row peeking in below.
  Down slides the next row into place (only `transform` moves, plan §6.4).
- **Customising:** add, rename, reorder and remove rows; move tiles between rows (settings screen, Phase 1).
- **Tested early:** spike 0.1 now has this "rows" layout next to the plan's grid (key **G**), with an original
  flat wallpaper, and its tour measures both layouts in full and Lite mode on the Wyse.
- `/impeccable init` (start of Phase 1) takes this as the design direction's starting point; tiles stay
  original (no service logos are bundled; icons come from each site's manifest, plan §4.2).

## Optional home-screen cards (owner's request, 6 December 2026)

| Card | Default | Notes | Phase |
|---|---|---|---|
| Weather | **On** | Already in the plan (§4.12) | 1 |
| "Now playing" from Stremio | Off | Needs Stremio Service's local interface; its address and token are still unverified (plan §4.3, spike 0.3) | 3 |
| Music / audio "now playing" (e.g. Spotify) | Off | Windows' media session interface reports what any player is playing, without a per-service integration; a service's own web API needs an account link | 3 |

## Wallpapers and themes (owner's requests, 6 December 2026)

- **Default wallpapers:** a small set of static, original wallpapers (flat Material-style and others), each one
  image prepared at the screen size (plan §6.4 rule 6). **Choose your own** from a USB stick or the
  phone-typing page (plan §4.8 already allows USB). Phase 1 ships the set; choosing your own is Phase 2.
- **More built-in themes**, original designs only (no logos, sounds or artwork from the products that
  inspired them):
  - *Early-2000s console*: dark, glowing green accents, translucent rounded panels, chunky type.
  - *Early-2000s desktop*: bright sky blue bars, a green accent, glossy rounded buttons, rolling-hills wallpaper.
  - *Calm*: the high-contrast default for elderly users (always available; safe theme mode returns to it).
  - *Sunset*: warm dusk colours for evenings.
  - Every theme obeys the accessibility rules (contrast, focus ring, text size) and Lite mode.
  - **Already in spike 0.1** (as token sets, key **H**, `run.cmd -Theme console|desktop|sunset`):
    Calm, Console 2001, Desktop 2001 and Sunset, checked at tile-label contrast of at least 5.8:1, so the
    Wyse measures them too. The editor and share codes below are still Phase 2.
- **Custom themes:** change any colour in the editor (plan §4.8), and **share a theme as a copy-and-paste
  code**: the theme's token JSON, compressed and Base64-encoded, with a version number and a checksum. Import
  validates every token (known names only, size limits) exactly like a theme pack. Export/import of theme
  packs (zip) is already in the plan. Phase 2 (theme editor).
