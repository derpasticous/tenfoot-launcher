"""Writes the Tall List pack's three backdrops: original layered-hill pictures.

usage: python make_backdrops.py <pack>/backdrops

Writes each backdrop twice: an SVG (the source) and a 1920x1080 PNG drawn from the same shapes with
Pillow. The pack uses the PNGs: on the software renderer a full-screen SVG with `image-fit: cover`
cost about 75 ms a frame during focus moves on the build laptop (see RESULTS.md), a PNG at screen
size costs next to nothing.
"""
import pathlib
import sys

from PIL import Image, ImageDraw

out = pathlib.Path(sys.argv[1])
out.mkdir(parents=True, exist_ok=True)

W, H = 1920, 1080

PALETTES = {
    # name: sky top, sky bottom, sun, far hills, mid hills, near hills
    "dusk": ("#1b1033", "#a2466b", "#ffcf8a", "#5a2b5e", "#3a1d47", "#1c0f26"),
    "night": ("#050b1f", "#1c3d63", "#e8f0ff", "#16365a", "#0e2440", "#060f20"),
    "dawn": ("#2d2147", "#e58f6f", "#fff1c2", "#8a4a6a", "#5b2f52", "#2a1630"),
}

# Each hill: start point, then three cubic segments (the first "C", then two smooth "S" segments
# whose first control point mirrors the previous segment's second one).
HILLS = [
    ((0, 700), (240, 610, 420, 640, 640, 690), (1060, 600, 1300, 640), (1700, 700, 1920, 620)),
    ((0, 800), (300, 720, 520, 760, 760, 800), (1180, 740, 1440, 780), (1760, 840, 1920, 770)),
    ((0, 910), (260, 860, 560, 880, 820, 930), (1300, 870, 1560, 900), (1820, 950, 1920, 920)),
]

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


def rgb(hex_colour):
    return tuple(int(hex_colour[i : i + 2], 16) for i in (1, 3, 5))


def mix(a, b, t):
    return tuple(round(x + (y - x) * t) for x, y in zip(a, b))


def cubic(p0, p1, p2, p3, steps=48):
    for i in range(1, steps + 1):
        t = i / steps
        u = 1 - t
        yield (
            u**3 * p0[0] + 3 * u * u * t * p1[0] + 3 * u * t * t * p2[0] + t**3 * p3[0],
            u**3 * p0[1] + 3 * u * u * t * p1[1] + 3 * u * t * t * p2[1] + t**3 * p3[1],
        )


def hill_points(hill, scale):
    start, first, *smooth = hill
    points = [start]
    p0, c1, c2, p3 = start, first[0:2], first[2:4], first[4:6]
    points += cubic(p0, c1, c2, p3)
    for seg in smooth:
        p0, c1 = p3, (2 * p3[0] - c2[0], 2 * p3[1] - c2[1])
        c2, p3 = seg[0:2], seg[2:4]
        points += cubic(p0, c1, c2, p3)
    points += [(W, H), (0, H)]
    return [(x * scale, y * scale) for x, y in points]


def png(sky_top, sky_bottom, sun, far, mid, near):
    s = 2  # drawn at twice the size, then scaled down: smooth edges
    img = Image.new("RGB", (W * s, H * s))
    draw = ImageDraw.Draw(img)
    top, bottom = rgb(sky_top), rgb(sky_bottom)
    for y in range(H * s):
        draw.line([(0, y), (W * s, y)], fill=mix(top, bottom, y / (H * s - 1)))
    glow = Image.new("RGBA", (520 * s, 520 * s), (0, 0, 0, 0))
    gd = ImageDraw.Draw(glow)
    sun_rgb = rgb(sun)
    for r in range(260 * s, 0, -2):
        gd.ellipse(
            [260 * s - r, 260 * s - r, 260 * s + r, 260 * s + r],
            fill=sun_rgb + (round(255 * 0.55 * (1 - r / (260 * s))),),
        )
    img.paste(glow, ((1460 - 260) * s, (430 - 260) * s), glow)
    draw.ellipse([(1460 - 92) * s, (430 - 92) * s, (1460 + 92) * s, (430 + 92) * s], fill=sun_rgb)
    for hill, colour in zip(HILLS, (far, mid, near)):
        draw.polygon(hill_points(hill, s), fill=rgb(colour))
    return img.resize((W, H), Image.LANCZOS)


for name, (sky_top, sky_bottom, sun, far, mid, near) in PALETTES.items():
    svg = TEMPLATE.format(sky_top=sky_top, sky_bottom=sky_bottom, sun=sun, far=far, mid=mid, near=near)
    (out / f"{name}.svg").write_text(svg, encoding="utf-8", newline="\n")
    png(sky_top, sky_bottom, sun, far, mid, near).save(out / f"{name}.png", optimize=True)
    print("wrote", out / f"{name}.svg", "and", out / f"{name}.png")
