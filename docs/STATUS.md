# Status: what has been done and what is left (6 December 2026)

## Done

- Phase 0 is built: eleven spikes, one-command run and cleanup files, the results template and the runbook,
  collected by `npm run dist` into a 4 MB `dist\` folder.
- `npm run check` (8 checks) and `npm run shots` (picture check) pass on the laptop.
- Spike 0.1 has the plan's grid and the wallpaper-and-rows layout, plus four themes (Calm, Console 2001,
  Desktop 2001, Sunset).
- Skills installed and `CLAUDE.md` written (rules, phase scope, skill order).
- Plans recorded for later phases in `plan-amendments.md`: background apps, more app types, remote help,
  and the full themes-and-shells brief (Living Room default shell, five later shells, theme codes and
  packs, now playing, first-run setup) with the Phase 1 design that makes it fit.
- Everything is committed locally. The remote is set to `https://github.com/qfertig/tenfoot-launcher.git` but
  nothing is pushed yet.

## Left for the owner, in order

1. **Publish the repository:** run `npm run push` in the project folder. It offers to make the GitHub
   repository private (it is public now), then pushes. Craft Anything's approvals stop the builder from
   doing this itself unless "publish" is allowed there.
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

- **Phase 1:** `/impeccable init`; the shell and skin system with the "Living Room" shell (one row, floating
  dock, real app icons, big clock, 5-day weather, wallpapers with automatic accent) and a second shell
  ("Big & Clear" recommended); one-screen setup and theme picker; website, program, Store app and shortcut
  tiles; the daemon with the watchdog, input, settings and `launcherctl`.
- **Phase 2:** ad blocking per app, shell replacement, USB file browser and mpv, signed updates, the colour
  editor, `TVL1-` theme codes and theme packs, the Reactor and Meadow shells, the start-up animation, the
  administrator code, remote help.
- **Phase 3:** keep-in-background apps with per-app settings and a resource limit, now playing through the
  system media session (off by default), the Aero Glass and Cinema shells, CEC, the on-screen keyboard in
  web apps, game libraries, Firefox, network media.
- **Waiting for the owner:** approve or skip the proposed spike 0.12 (media sessions on Tiny10), and
  confirm Big & Clear as the second Phase 1 shell. Details: "Themes and shells" in `plan-amendments.md`.
