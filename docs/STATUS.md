# Status and what's left (6 December 2026)

## Done

- Phase 0 is built: eleven spikes, one-command run and cleanup files, the results template and the runbook,
  collected by `npm run dist` into a 4 MB `dist\` folder.
- `npm run check` (8 checks) and `npm run shots` (picture check) pass on the laptop.
- Spike 0.1 has the plan's grid and the wallpaper-and-rows layout, plus four themes (Calm, Console 2001,
  Desktop 2001, Sunset).
- Three local git commits. The remote is set to `https://github.com/qfertig/tenfoot-launcher.git`.

## Left for the owner, in order

1. **Publish the repository.** The GitHub repository is public; make it private (Settings > General >
   Danger zone > Change visibility), then run `git push -u origin main` in the project folder (or allow
   "publish" in Craft Anything's approvals).
2. **Prepare the Wyse:** copy `dist\` to it. Install what the spikes report as missing, most likely the
   WebView2 Runtime, a browser (Brave or Chrome if Edge is gone), and the AMD graphics driver if Windows
   shows "Microsoft Basic Display Adapter".
3. **Run the spikes** (`run-spike.cmd 0.1` ... `0.11`, see `RUNBOOK.md`). Start with 0.10 `check` and 0.1:
   they show quickly whether Tiny10 has what the launcher needs.
   - 0.11 needs mpv in `spike-0.11\tools\mpv\` and test videos (make them with `npm run dist -- -TestMedia`
     on a laptop that has ffmpeg, or use your own files).
   - 0.8 is a desk study: fill in `spike-0.8\checklist.md`.
4. **Fill in `RESULTS-TEMPLATE.md`** and bring it back with the `results\` folder.
5. **Decide**, at the bottom of the results sheet: which Windows build to use, the default browser, whether
   Tauri/WebView2 holds up, the YouTube H.264 method, and whether to build or extend an existing launcher.

## Not yet tested, even on the laptop

- Spike 0.5 end to end (it takes over the screen, so it wasn't run on the owner's laptop; its app list was
  checked with `-DryRun`).
- Spike 0.7's safe-removal step (no USB stick was inserted), and the browser and video scripts
  (0.2, 0.3, 0.4, 0.9, 0.11), which need a person to watch and answer.
- Spike 0.10's shell switch (`shell-on`), which needs a sign-out.

## Housekeeping

- Review the skill `create-verification-skill`: the installer's security scan gave it a medium-risk
  warning (one issue) before it is used in Phase 1.
- Impeccable sends anonymous usage data by default; `npx impeccable telemetry off` stops it.

## After Phase 0 (not started; see `plan-amendments.md`)

- **Phase 1:** `/impeccable init`, the real home screen (rows layout as the starting direction), website,
  program, Store app and shortcut tiles, the daemon with the watchdog, input, settings, `launcherctl`, and
  the default wallpapers and themes.
- **Phase 2:** ad blocking per app, shell replacement, USB file browser and mpv, signed updates, the theme
  editor with any-colour changes and copy-and-paste theme codes, the administrator code, remote help.
- **Phase 3:** keep-in-background apps with per-app settings and a resource limit, "now playing" cards
  (off by default), CEC, on-screen keyboard in web apps, game libraries, Firefox, network media.
