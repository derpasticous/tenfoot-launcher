"""Writes the Tall List pack's three backdrops: original layered-hill SVGs.

usage: python make_backdrops.py <pack>/backdrops
"""
import pathlib
import sys

out = pathlib.Path(sys.argv[1])
out.mkdir(parents=True, exist_ok=True)

PALETTES = {
    # name: sky top, sky bottom, sun, far hills, mid hills, near hills
    "dusk": ("#1b1033", "#a2466b", "#ffcf8a", "#5a2b5e", "#3a1d47", "#1c0f26"),
    "night": ("#050b1f", "#1c3d63", "#e8f0ff", "#16365a", "#0e2440", "#060f20"),
    "dawn": ("#2d2147", "#e58f6f", "#fff1c2", "#8a4a6a", "#5b2f52", "#2a1630"),
}

TEMPLATE = """<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1920 1080" width="1920" height="1080">
  <defs>
    <linearGradient id="sky" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0" stop-color="{sky_top}"/>
      <stop offset="1" stop-color="{sky_bottom}"/>
    </linearGradient>
    <radialGradient id="glow" cx="0.5" cy="0.5" r="0.5">
      <stop offset="0" stop-color="{sun}" stop-opacity="0.55"/>
      <stop offset="1" stop-color="{sun}" stop-opacity="0"/>
    </radialGradient>
  </defs>
  <rect width="1920" height="1080" fill="url(#sky)"/>
  <circle cx="1460" cy="430" r="260" fill="url(#glow)"/>
  <circle cx="1460" cy="430" r="92" fill="{sun}"/>
  <path d="M0 700 C 240 610 420 640 640 690 S 1060 600 1300 640 S 1700 700 1920 620 L 1920 1080 L 0 1080 Z" fill="{far}"/>
  <path d="M0 800 C 300 720 520 760 760 800 S 1180 740 1440 780 S 1760 840 1920 770 L 1920 1080 L 0 1080 Z" fill="{mid}"/>
  <path d="M0 910 C 260 860 560 880 820 930 S 1300 870 1560 900 S 1820 950 1920 920 L 1920 1080 L 0 1080 Z" fill="{near}"/>
</svg>
"""

for name, (sky_top, sky_bottom, sun, far, mid, near) in PALETTES.items():
    svg = TEMPLATE.format(sky_top=sky_top, sky_bottom=sky_bottom, sun=sun, far=far, mid=mid, near=near)
    (out / f"{name}.svg").write_text(svg, encoding="utf-8", newline="\n")
    print("wrote", out / f"{name}.svg")
