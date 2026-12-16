# How Tenfoot starts apps, and how it comes back

What each kind of tile is meant to do, as the code does it today (8 December 2026). The code:
`crates/launcherd/src/supervisor.rs` (`command_for`, `spawn_app`, `launch`, `input`), `state.rs` (the
session state machine), `fullscreen.rs` (finding the main window), `platform/windows/processes.rs`
(starting and ending), `crates/core/src/browsers.rs` (browser arguments), `crates/core/src/catalog.rs`
(how "Add an app" builds a tile). The plan copy (`.plan/`) was not on this PC, so the plan is cited as
the code and `docs/contracts.md` cite it. The real-app results are in `app-launch-results-2026-12-08.md`.

## Rules that hold for every kind

- **One app at a time.** A launch is taken only at home. `launcherctl launch` in any other state says
  "Another app is still open or starting."; the UI's `launch` is ignored.
- **In front:** the daemon looks for the app's main window for 15 s (the largest visible one; a larger one
  replaces it, so a splash or launcher hands over), raises it, makes it fill the screen per `fullscreen`
  (`auto`: borderless for programs, `--start-fullscreen` and F11 if needed for browsers), then hides
  Tenfoot. It brings the window back if it loses fullscreen or focus (at most 3 times in 30 s).
- **Home** (remote, gamepad chord, the UI's `home`, `launcherctl inject home`) **closes the app**:
  WM_CLOSE to its windows, the whole process tree is ended after 3 s, and after 8 s Tenfoot goes home anyway.
  Then Tenfoot is shown and raised. With "Keep open when I go Home" on (`keepOpen`, off by default) Home
  minimises the app instead and is home at once; its tile brings the window back (contracts §7).
- **Back** inside an app goes to the app, not to Tenfoot. Only Home leaves an app.
- **"Already running":** because Home closes the app, a second launch from Tenfoot is always a fresh
  start. Nothing in the code or the contracts says what to do with a copy the user started outside
  Tenfoot (focus it, or start another). What happens then depends on the kind (below), and is
  **not specified**.
- **An app that ends by itself** brings Tenfoot back. A launcher stub that ends while its window lives
  on is not an end. Neither is a shortcut or Store app whose started process ends while it is still
  launching: its window may come from another process, and the 20 s time-out covers one that never
  comes (fixed on 8 December 2026 after the Spotify test).

## Per kind

| Kind | How it starts | Its window is found by | Started outside Tenfoot already | Failure messages (what the user sees) |
|---|---|---|---|---|
| Program (`.exe` + options) | `CreateProcessW`, suspended, in a job object (every child is in the tree; the tree ends if the daemon dies) | its process tree | A new copy starts. A single-instance program passes the request to the old copy and exits: no window in the tree, so the launch fails with "The app closed before it opened. Try again." | "The program was not found: <path>"; "The app could not start: …"; "The app closed before it opened. Try again."; after 20 s without a window "The app did not open. Try again, or ask for help." (the tree is ended) |
| Shortcut `.lnk` | `ShellExecuteExW` "open"; the process it reports, if any, joins the job | its tree, **or any window that is new since the launch** | Same as a program for the target; a hand-over to an old copy opens no new window, so it times out after 20 s | "The shortcut was not found: <path>"; the rest as for a program |
| Shortcut `.url` | `ShellExecuteExW`: the URL's own handler. A web `.url` opens the **default browser** (not one profile per app); `steam://` opens Steam | any new window (the handler is outside the tree) | If the default browser runs already, the page opens as a tab in an existing window: no new window, a 20 s time-out | as for `.lnk` |
| Store app | `IApplicationActivationManager::ActivateApplication`; the PID it returns joins the job if Windows allows | its tree (the activated PID), or any new window | Windows activates the **existing** copy and returns its PID: Tenfoot adopts it, and Home then closes that copy, although Tenfoot did not start it | "The app could not start: Store apps cannot be started on this Windows (error …)" or "… the Store app <id> did not start (error …)" |
| Website tile | The browser of the tile (`auto` = config default, else Edge, Brave, Chrome, Firefox) with `--app=<url> --start-fullscreen --user-data-dir=<%LOCALAPPDATA%\tv-launcher\profiles\<app>-<browser>> --no-first-run` | its tree, plus browser processes whose command line names the profile folder | Each tile has its own profile folder, so the owner's own browser never takes it over. A second Tenfoot launch of the same tile while the first still ran cannot happen (one app at a time) | "No web browser is installed. Ask your helper to install one." (and `MISSING:` in the log) |
| Web app window (PWA) | The same, `windowMode: app`: `--app=<url>`, plus `--start-fullscreen` when `fullscreen` is `auto` | as a website | as a website | as a website |
| Installed PWA (since 9 December 2026) | "Add an app" turns the PWA's own Start-menu shortcut (`chrome_proxy.exe --profile-directory=<p> --app-id=<id>`) into a tile: the tile's browser with `--profile-directory=<p> --app-id=<id>` (`--start-fullscreen` when `auto`), in the person's own profile where the app is installed; no Tenfoot profile, user agent or window size | its tree when the browser was not running; otherwise the browser hands over and the started process ends (not an exit while launching), and the window is matched by being new since the launch, like a shortcut | The browser runs already (the usual case): the window opens in it. Home closes that window (WM_CLOSE) and ends only the started tree, never the person's browser | "This web app needs <browser>, which is not installed." (no other browser stands in: the app is installed in that one). Needs device test |
| Game launchers (Steam, Battle.net, Epic) | as their kind (the catalog adds Steam as `steam.exe -bigpicture`, a program) | the largest window in the first 15 s, so the launcher's real window replaces its splash or updater | Steam/Battle.net/Epic are single-instance: with a copy already running the new process hands over and exits. Program kind: "The app closed before it opened"; `.lnk` kind: a 20 s time-out unless a new window opens | as their kind. A game started from inside the launcher is in the job (a child), so Home ends the launcher **and the game** |

## Where the code and the plan are silent or disagree

1. **Already-running apps are not specified.** Neither `docs/contracts.md` nor the code decides between
   "bring the running copy to the front" and "start another". Today the answer depends on the kind
   (table above) and two cases give a wrong message ("closed before it opened") or a 20 s wait.
2. **Home ends an app the user started outside Tenfoot** when it is a Store app (activation returns the old
   copy) or when its new window is adopted. The rule "only the daemon touches other programs' windows"
   holds, but closing a copy the user started is not something the contracts mention.
3. **A web `.url` shortcut breaks rule 2** (one profile per streaming app): it opens in the default
   browser's normal profile. "Add an app" offers `.url` files from the Start menu as shortcuts.
4. **"New since the launch" is loose for shortcuts and Store apps**: any new top-level window of any
   program (a notification, an updater) can become "the app" in the first 15 s.
5. **Back** is passed to the app. The plan-amendments line "Esc/Back goes back" is about Tenfoot's own
   screens; leaving an app with Back is not specified.
6. Two tiles of one program that runs only once (a second start hands over to the first copy): with one of them
   kept open, the other finds no window of its own.
