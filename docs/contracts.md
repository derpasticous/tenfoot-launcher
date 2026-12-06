# Contracts (frozen at the end of Phase 1 Wave 1, 6 December 2026)

These are the shared interfaces every Wave 2 agent builds against. **They are frozen:** an agent that needs
a change writes it into its report; only the lead changes this file and the code it names, between waves.
Each section names the code that is the source of truth; the tests named there pin the details.

## 1. App and tile registry: `crates/core/src/apps.rs`

- One JSON file per tile, `apps/<id>.json` in the config folder; camelCase keys; unknown keys ignored;
  `schema: 1`. IDs: `a-z`, `0-9`, `-`, 1–40 characters (also the profile folder name).
- `launch.kind`: `website` (url, browser `auto|edge|chrome|brave|firefox`, windowMode `app|fullscreen|kiosk`,
  userAgent `default|television|{custom}`, profile `separate|{shared}`, optional `installedAppId`),
  `program` (command, args, workingDir), `shortcut` (`.lnk`/`.url` path), `storeApp` (appUserModelId).
- **Icons (feature A):** `icon.custom` is the owner's choice (`{from: bundled, name}` or
  `{from: cached, file}`) and always wins. `icon.resolved` is the automatic result
  (`source`, `file` in the icon cache, `dominantColor`). The order is `icon_source_order()`:
  websites `custom > themePack > manifest > appleTouch > favicon > bundled > monogram`; programs,
  shortcuts and Store apps `custom > themePack > executable > bundled > monogram`.
  *Decision:* a theme pack's icon pack replaces automatic icons, never the owner's own choice.
- `tile.background`: `{mode: auto}` (icon's dominant colour, contrast-adjusted) or `{mode: color, color}`.
  `tile.size`: `normal|large`.
- **Fullscreen (feature C):** `fullscreen`: `auto` (default) | `sendF11` | `maximiseOnly` | `off`.
- `rows.json`: `{schema, rows: [{id, title, apps: [appId…]}]}`; missing file = one row "Watch" with every app.

## 2. Skin: `crates/core/src/skin.rs`, mirror `launcher/ui/src/core/skin.ts`

- `SkinV1` (`version: 1`): `name`, `shell`, `colors` (11 roles: background, surface, surfaceStrong, text,
  textMuted, accent, onAccent, focus, focusInner, scrim, warning; `#rrggbb[aa]`), `fonts` (body, display:
  bundled open-licensed family names), `textScale` 1.0–2.0, `radii` (tile, card, dock; rem 0–4),
  `wallpaper` (`ref`: `bundled:<id>` | `pack:<file>` | `user:<file>`, no `..`, `\`, `:` or leading `/`;
  `accent: auto|manual`), `sounds` (off by default), `motion` (focusMs ≤ 150, screenMs ≤ 200,
  focusScale 1.0–1.06, shadows), `shellTokens` (≤ 64, names from the shell's `shell.json`, values a colour or
  a number with `rem`, `%` or `ms`).
- `validate(allowed_shell_tokens)` blocks; `contrast_warnings()` only warns (text 7:1, muted 4.5:1,
  on-accent 4.5:1, focus vs inner ring 3:1).
- **CSS variables** (`css_variables()` / `skinToCssVariables()`, test `css_variable_names`):
  `--color-<role-kebab>`, `--font-body`, `--font-display`, `--text-scale`, `--radius-{tile,card,dock}`
  (rem), `--motion-focus`, `--motion-screen` (ms), `--focus-scale`, `--shadow-opacity-focused` (0/1),
  `--shell-<shell>-<token-kebab>`. The UI multiplies `--text-scale` by `--user-text-scale` (setup screen).
- **Theme codes** (`skin::theme_code`): `TVL1-<base64url(deflate(JSON))>-<crc32 of the JSON, 8 hex>`;
  payload `{skin, packHint?}`; at most 8 192 characters and 32 KiB of JSON; errors `NotACode`,
  `NewerVersion(n)`, `TooLong`, `Damaged`, `InvalidSkin` each with a plain message. Encoding and decoding
  are the theme agent's (`crates/core/src/theme.rs`).
- **Wallpaper** (UI): `theme/apply.ts` sets `--wallpaper-image` from the skin's `wallpaper.ref`;
  `bundled:<id>` is the file `themes/default/wallpapers/<id>.{jpg,png,webp}` (any shell's default skin may
  name one), with its licence in `themes/default/wallpapers/LICENSES.md`. Shells draw the wallpaper with
  `background-image: var(--wallpaper-image)` and never resolve references themselves.

## 3. Config folder: `crates/core/src/config.rs`

`%APPDATA%\tv-launcher` (override: `TV_LAUNCHER_CONFIG`): `config.json` (language, defaultBrowser,
youtubeH264, lite, reduceMotion, activeShell, activeSkin, weather place, temperatureUnit, autolaunch,
shellMode, adminCodeHash, kioskLock), `apps/`, `rows.json`, `skins/<name>.json`, `themes/<pack>/`,
`icons/{auto,custom}/`, `wallpapers/`, `state.json`, `weather.json`, `logs/`. All writes are atomic
(`write_json`). Broken app files are reported, never fatal.

## 4. Messages: `crates/core/src/protocol.rs`, mirror `launcher/ui/src/core/protocol.ts`

JSON lines, `type` tag, camelCase. Pipes `\\.\pipe\tv-launcher-ui` and `\\.\pipe\tv-launcher-ctl`; lines
≤ 1 MiB; bad lines are skipped (`launcherd/src/ipc/mod.rs`). `PROTOCOL_VERSION = 1` in `ready`.

| UI → daemon | |
|---|---|
| `ready {protocol, shell}`, `heartbeat {frameMs}` | plan §3.7; heartbeat every 2 s while visible |
| `launch {appId}`, `home`, `running`, `eject {drive}` | plan §3.7 |
| `theme {action: set{skin} / lite{on} / reset}` | |
| `saveApp {app}`, `deleteApp {appId}`, `saveRows {rows}` | the daemon is the only writer of config files |
| `autolaunch {action: status / enable / disable / openSignInSettings}` | feature B |
| `shellMode {action: status / selfCheck / enable / confirm / disable}` | feature D |
| `update`, `exitToDesktop` | |

| Daemon → UI | |
|---|---|
| `state {state: {name: booting / home / launching{appId} / app{appIds} / returning}}` | |
| `input {action}` | actions: up, down, left, right, ok, back, home, menu, **rowPrev, rowNext**, playPause, stop, fastForward, rewind, volumeUp, volumeDown, mute, digit0–9 |
| `usb`, `running`, `appExited`, `launchFailed {appId, message}`, `configChanged {what}`, `themeReset` | |
| `autolaunch {status}`, `shellMode {status: off / pendingConfirm{secondsLeft, method} / on{method}}`, `selfCheck {items}`, `adminMenu` | features B, D |

**Run-loop seam** (`launcherd/src/ipc/mod.rs`): the pipe servers send `Incoming` (`UiConnected`, `Ui(msg)`,
`UiDisconnected`, `Ctl {request, reply}`) on one `mpsc` channel to the run loop, which writes to the UI
through `UiOutbox` (`Sender<DaemonMessage>`).

`launcherctl` ↔ daemon: `CtlRequest` (`status`, `inject {action}`, `launch {appId}`, `reload {what}`,
`autolaunch`, `shellMode`) → `CtlResponse {ok, message?, status?: DaemonStatus}`. `DaemonStatus` (state,
foreground, running, uiFailures, safeTheme, autolaunch, shellMode) is what the verification skill reads.

## 5. Browsers: `crates/core/src/browsers.rs`

`BrowserBackend` trait, one implementation per engine (`Chromium(Edge|Chrome|Brave)`, `Firefox`);
`H264Method` (`none`, `firefoxPrefs`, `braveExtension`, `tvUserAgent`). The trials pick the defaults in
`config.json` (`defaultBrowser`, `youtubeH264`); nothing else changes when they do. Fullscreen `auto` for a
browser = `--app` + `--start-fullscreen`; profiles `profiles/<id or shared name>-<engine>`.

## 6. UI: shells, data, focus (`launcher/ui/src`)

- **Shell module** `shells/<id>/`: `index.ts` exports a `ShellManifest` (`shells/types.ts`: id, name,
  description, `Home`, optional `Startup`, `defaultSkin` from `skin.json`, `tokens` from `shell.json`,
  `liteFallback`, `preview`). Structural sizes go in `shells/<id>/theme/tokens.css` as `--shell-<id>-*`.
  `shells/registry.ts` lists shells (lead-owned).
- **Data:** shells read only through `core/data/hooks.ts`: `useRows()`, `useWeather()`, `useStatus()`,
  `useNowPlaying()`, `useSession()`, `useDisplay()`, `useNotice()`, `useClock()` (once a minute, stopped
  while hidden). Shapes in `core/data/types.ts` (`Tile` icons are already resolved: `image | monogram |
  symbol`; `Weather` has 5 days and an `attribution` the shell must show). Shells start nothing: they call
  `openTile(tile)` (`core/actions.ts`).
- **Focus and input (`core/focus.tsx`, `core/input.ts`, `core/core.css`):** a shell marks items with
  `useFocusable(id, onSelect, autoFocus)` and spreads `props` on the element. The core owns: arrow keys
  (geometric, `core/navigation.ts`), OK, Back, Home (caught on window in the capture phase, so no shell can
  intercept it), rowPrev/rowNext, daemon `input` messages, mouse hover = focus, click = open, right-click =
  Back, wheel = rows, touch swipe = move, the on-screen Home button while a mouse is in use, and **one item
  always focused**. The focus ring and the Lite-mode limits are `!important` in `core.css`.
- **Display:** `?shell=`, `?lite=1`, `?reduceMotion=1`, `?text=1.5` in the preview; `<html data-mode=lite|full
  data-motion data-pointer data-shell>`.
- **Contract test:** `scripts/shell-contract.mjs` (run by `npm run shots`) on every shell in full and Lite
  mode: every item reachable by arrows, exactly one item focused after every key, ring ≥ 4 px on the
  focused item, Home goes to the first item and sends `home`, no label clips at 1.5× text, Lite animates
  only transform/opacity, mouse hover/Home button/wheel behave.

## 7. Session state machine and watchdog: `crates/launcherd/src/state.rs`, `watchdog.rs`

- `Session::handle(Event, now) -> Vec<Effect>`, pure. Events: `Tick`, `UiReady`, `UiFailed`,
  `LaunchRequested`, `AppWindowAppeared`, `HomePressed`, `AppExited`, `AppsGone`. Effects: `RestartUi
  {after_ms, safe_theme}`, `ThemeReset`, `Spawn`, `HideUi`, `ShowUi`, `RaiseUi`, `RequestClose`,
  `KillTree`, `Notify`, `LaunchFailed`. Timeouts: boot 15 s, launch 20 s, close grace 3 s; backoff 1, 2, 4 …
  60 s; safe theme after 3 failures in a row; the count resets after 60 s of a ready UI. One app at a time.
- `Watchdog::check(&Snapshot, Phase) -> Vec<Action>`, every 500 ms. `Snapshot` lists UI processes, every
  non-hidden top-level window (minimized included), the foreground window, app tree PIDs and the last
  heartbeat. Rules 1, 2, 3, 6 here; 4 and 5 in the state machine. Exceptions never touched:
  `DEFAULT_EXCEPTIONS` (Task Manager, sign-in, UAC, on-screen keyboard, the daemon itself).

## 8. Platform traits: `crates/launcherd/src/platform/mod.rs`

`WindowSystem` (windows, foreground, raise, minimize, close, set_visible), `FullscreenControl`
(tv_monitor, window_rect, is_fullscreen, make_borderless_fullscreen, maximise, send_f11,
set_taskbar_hidden), `AppProcesses` (spawn, pids, exit_code, kill_tree, running), `SessionControl`
(autolaunch, enable/disable_autolaunch, open_sign_in_settings, facts, shell, set_shell). Fakes in
`platform/fake/` record every call. Windows code: one file per owner (`windows/window_list.rs`,
`processes.rs`, `fullscreen.rs` | `session.rs`). Shell method (`winlogonUser` | `shellLauncher`) sits
behind `SessionControl`, so the Windows edition decision changes no other code.

## 9. `launcherctl`: `crates/launcherd/src/cli/`

`mod.rs` routes only; each group (`apps`, `icons`, `theme`, `session` = autolaunch + shell, `daemon` =
status/inject/launch/weather/doctor) is one file with one owner, exposing `HELP` and `run(args)`.
