---
version: 1
slug: "launcher-ui-src-shells-living-room-home-tsx"
primary_target: "launcher/ui/src/shells/living-room/Home.tsx"
related_targets: []
---

Scope: the Living Room shell's home screen (default shell). Mode: Operate, 10-foot.
Audience and job: two elderly parents on the sofa, three metres from a 1080p TV, with a remote. Find a service, press OK, get back with Home. Glance at the time and the weather.
Constraints: Dell Wyse 5020 GPU (transform and opacity only, 150 ms focus, no live blur, shadows as images, Lite mode); tokens only; thick yellow focus ring drawn by the core; text scales to 1.5x without clipping; plain copy.

## Direction contract

THESIS: A calm living-room wall, not an app store: one floating row of big tiles resting over a quiet painted wallpaper, with the time and weather read like a clock on the mantelpiece. Refuses the category default of a dense grid of same-size cards and banners.

OWN-WORLD: Deep dusk ground with large cut-paper discs (indigo, apricot, terracotta) and soft printed shadows; a translucent ink-navy dock with a hairline edge; tiles are solid slabs in each app's own colour carrying its real icon; Atkinson Hyperlegible Next for reading text and Lexend (plain zero) for the clock, temperature and row titles, both used large; white text, a warm sun-yellow for the weather sun, the owner's thick yellow focus ring.

STORY: The viewer sees the time and today's weather at once, sees one row of their apps with the first one already highlighted, moves left and right, presses OK. Down reveals the next row, which already peeks in at the bottom; the clock and weather step back while they browse.

FIRST VIEWPORT: Top-left: time at clock size with a smaller AM/PM and the full date under it. Top-right: a small status line (network, settings) above a weather card: icon, temperature, plain description, high and low, five days, the Open-Meteo credit. Lower third: the floating dock with the row title and four tiles; the next row's dock peeks at the bottom edge. The primary action is the focused first tile.

FORM: Owner-approved reference layout (docs/handoff/design-reference-living-room.dc.html), ported to React and tokens. seed: none (pinned) "match its layout and behaviour" (owner handoff) and "A floating row dock over a full-screen wallpaper ... A large clock and date, a weather card with units and a 5-day forecast" (themes brief). Signature move: the dock slides by rows while the header fades back.

FINISH: unreviewed and undocumented is unfinished; this build ends with the finish review, the verdict, DESIGN.md, and every shipping raster carrying its provenance
