# Themes and shells: design brief for Phase 1 onward

Don't build this yet: Phase 0 results come first. Add it to `docs/plan-amendments.md`, and design the theme system in Phase 1 so that everything below fits without a rewrite. My two inspiration images are attached.

## 1. Two levels: skins and shells
- **Skin:** colours, fonts, sizes, corner radius, wallpaper and sounds. It's what a theme code carries, and what the colour editor changes.
- **Shell:** a whole different look and layout for the home screen. Each shell is its own set of React components over the same data (tiles, rows, weather, now playing), so a shell can move the clock, change how rows look, or swap the row dock for something else entirely, the way Jellyfin themes can transform the UI.
- Every shell must support the same things: the focus outline, remote navigation, Lite mode, large text and the Home button. Shells change the look, never the behaviour.
- **Phase 1:** build the shell system plus the default shell, and one second shell as proof that switching works. Build the other shells in Phases 2–3.

## 2. The default shell ("Living Room"), from my inspiration images
- **One row by default.** More rows can be added; press Down to reach them, and the next row peeks in at the bottom. Rows can be renamed, reordered and filled with any tiles.
- Tiles show each app's **real logo or icon** (from the web app manifest, the favicon or a bundled icon), not text on a coloured block.
- A **floating row dock** over a full-screen wallpaper (image 2).
- A **large clock and date**, a **weather card** with units and a 5-day forecast (image 1), and small status icons (network, settings) at the top.
- Keep the current thick yellow focus outline.
- **Wallpapers:** a set of good static defaults, original or properly licensed, in a Material style (soft abstract shapes and gradients) plus a few photographic ones. **Choose your own** from a folder or a USB stick. **Automatic accent colour:** pick the theme's accent from the wallpaper once when it's set, Material You style, with a contrast check.

## 3. Shells to build later
All of these are original designs that evoke an era. No trademarked logos, names, wallpapers, sounds or fonts copied from Microsoft or anyone else.
- **"Reactor"**, inspired by the original-Xbox era: dark green-black background, glowing green translucent panels, a slowly pulsing orb made in CSS/SVG, chunky rounded menu blades and a green focus glow. Optional short original UI sounds, off by default.
- **"Meadow"**, inspired by the Windows XP era: an original rolling-hills-and-blue-sky wallpaper, glossy blue-and-green gradient bars, a start-panel-style app list and rounded bubbly buttons.
- **"Aero Glass"**, inspired by mid-2000s glossy design: glassy reflective tiles, aqua tones and soft light streaks. Glass effects use pre-rendered images, not live blur (§6.4).
- **"Cinema":** dark and minimal, with large posters and artwork from now-playing integrations when enabled, and very little UI chrome.
- **"Big & Clear":** an accessibility shell for my parents. Very large tiles and text, high contrast, no motion, one row. One-press switch from the settings screen.

## 4. Custom themes, codes and the editor
- **Colour editor:** change any colour in the skin with live preview on a copy of the home screen. Warn (don't block) when text contrast falls below WCAG AA. Offer "reset to shell default".
- **Theme codes:** export a skin as a short copy-and-paste text code (compressed, versioned JSON with base64url, a checksum and a readable prefix such as `TVL1-...`), and import one by pasting. A code carries skin values, the shell name and wallpaper references, but not images: for a wallpaper it falls back to a bundled one, or to a full theme pack file. Invalid or newer-version codes fail with a clear message, never a broken screen.
- **Theme packs:** a zip with skin JSON, wallpaper(s), an optional small CSS file and sounds, for sharing complete themes.
- **Safety:** user CSS can't load anything from the internet (`url()` only to files inside the pack, no `@import`). A broken theme falls back to safe theme mode (test T8).

## 5. Now playing (off by default; weather on by default)
- Prefer the **operating system's media session** over a separate integration per service: Windows System Media Transport Controls and Linux MPRIS report what's playing in Brave, Edge, the Spotify app, mpv and others, with title, artist, artwork and play/pause. Check what each source actually reports on the Wyse.
- **Stremio:** check whether the media session already covers Stremio Web. Only if it doesn't, research what Stremio Service or Stremio Web exposes locally.
- **Spotify:** media session first. Use the Spotify Web API only if it adds something needed, and check its current developer terms and sign-in requirements.
- Shows as an optional card or row: artwork, title, play/pause, "open app". Toggle per source in settings.

## 6. The first-run "wow"
- A short, skippable start-up animation in the chosen shell's style (under 3 seconds, static in Lite mode).
- A first-run **theme picker**: live previews of each shell on the TV; choose with the remote; change later in settings.
- A one-screen setup: weather location (pick from a list, no typing), which apps to show, and text size.

## 7. Performance and checks
- Every shell and skin passes the §6.4 rules: in Lite mode only movement and fades are animated, with no live blur, and the orb, glass and glow effects degrade to static images. Measure each shell on the Wyse with the trial 0.1 frame-time meter before calling it done.
- Every shell gets `better-accessibility` and Impeccable `critique` passes, plus Playwright screenshots in full and Lite mode.
