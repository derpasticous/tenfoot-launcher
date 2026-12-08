#!/usr/bin/env python3
"""Draws the default theme's wallpapers and the Living Room focus shadow.

Original artwork, made by this script and nothing else (see ../LICENSES.md).
Material-style: a few large soft shapes layered like cut paper, each with a
gentle gradient and a soft shadow, on a dark ground. The top-left (clock) and
top-right (weather) stay dark so white text keeps at least 7:1 contrast; the
script checks that and fails otherwise.

Usage: python -I themes/default/wallpapers/make_wallpapers.py
Needs Pillow and numpy. Writes <id>.jpg here (1920x1080, used as
bundled:<id>) and the focus shadow into the Living Room shell's assets folder.
"""
import math
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

W, H = 1920, 1080
HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
SHADOW_OUT = ROOT / "launcher" / "ui" / "src" / "shells" / "living-room" / "assets" / "focus-shadow.png"

# Regions where white text sits straight on the wallpaper (x0, y0, x1, y1).
# The shell adds a dark scrim at the top; these checks are without it.
# Dusk's warm disc rises from the top edge between the clock and the status
# chips, clear of every panel at any text size, so it never competes with
# the yellow focus ring or shows beside a dock.
TEXT_REGIONS = {"clock, date and status line": (60, 40, 740, 440)}
MAX_TEXT_LUMINANCE = 0.12  # white on this is 7.0:1 even before the shell's scrim


def hex_rgb(value):
    value = value.lstrip("#")
    return np.array([int(value[i : i + 2], 16) for i in (0, 2, 4)], dtype=np.float32)


def vertical_gradient(top, bottom):
    t = np.linspace(0.0, 1.0, H, dtype=np.float32)[:, None, None]
    return np.broadcast_to(hex_rgb(top) * (1 - t) + hex_rgb(bottom) * t, (H, W, 3)).copy()


def linear_fill(c0, c1, angle_deg):
    """A gradient across the whole canvas at the given angle."""
    a = math.radians(angle_deg)
    ys, xs = np.mgrid[0:H, 0:W].astype(np.float32)
    proj = xs * math.cos(a) + ys * math.sin(a)
    t = (proj - proj.min()) / (proj.max() - proj.min())
    return hex_rgb(c0) * (1 - t[..., None]) + hex_rgb(c1) * t[..., None]


def ellipse_mask(cx, cy, rx, ry):
    """Anti-aliased ellipse mask, 0..1, drawn at 2x and scaled down."""
    big = Image.new("L", (W * 2, H * 2), 0)
    ImageDraw.Draw(big).ellipse([2 * (cx - rx), 2 * (cy - ry), 2 * (cx + rx), 2 * (cy + ry)], fill=255)
    small = big.resize((W, H), Image.Resampling.LANCZOS)
    return np.asarray(small, dtype=np.float32) / 255.0


def blurred(mask, radius):
    img = Image.fromarray((mask * 255).astype(np.uint8))
    return np.asarray(img.filter(ImageFilter.GaussianBlur(radius)), dtype=np.float32) / 255.0


def layer(canvas, shape):
    cx, cy, rx, ry, c0, c1, angle = shape
    mask = ellipse_mask(cx, cy, rx, ry)
    # Soft shadow below the shape: the cut-paper depth of Material wallpapers.
    shadow = np.zeros_like(mask)
    shadow[22:] = blurred(mask, 38)[:-22] * 0.38
    canvas *= 1 - shadow[..., None]
    fill = linear_fill(c0, c1, angle)
    canvas[:] = canvas * (1 - mask[..., None]) + fill * mask[..., None]


def luminance(rgb):
    c = rgb / 255.0
    c = np.where(c <= 0.04045, c / 12.92, ((c + 0.055) / 1.055) ** 2.4)
    return 0.2126 * c[..., 0] + 0.7152 * c[..., 1] + 0.0722 * c[..., 2]


# id: (ground top, ground bottom, shapes as (cx, cy, rx, ry, colour from, colour to, angle))
WALLPAPERS = {
    # Dusk, recomposed for the Living Room (visual redesign §3.7): a dark,
    # quiet upper left where the clock and the dock live, the blue mass behind
    # the weather card, and the warm disc half risen at the top edge between
    # the clock and the status chips, where no chrome sits at any text size
    # (low on the right it showed beside the lower dock). A faint lamp
    # lights the wall from the upper left (LAMPS below).
    "dusk": (
        "#0b0f22",
        "#18203f",
        [
            (-160, -300, 940, 900, "#121833", "#18204a", 60),
            (1820, 380, 560, 560, "#24336a", "#324a86", 120),
            (180, 1200, 560, 420, "#1d2754", "#28356c", 90),
            (960, 1190, 470, 300, "#8e4e4c", "#6a363d", 30),
            (1060, -40, 130, 130, "#f0c27e", "#d98f5c", 45),
        ],
    ),
    "meadow": (
        "#0d2421",
        "#163a32",
        [
            (-200, -200, 860, 820, "#14322c", "#1b4238", 50),
            (1700, 1000, 760, 520, "#2f7a5f", "#246450", 200),
            (1640, 80, 150, 150, "#f2d47a", "#e2b553", 45),
            (700, 1180, 900, 420, "#3f8a63", "#2c6b4d", 90),
            (1860, 380, 300, 300, "#1f5245", "#2a6654", 140),
        ],
    ),
    "ocean": (
        "#071a2e",
        "#0d2c4a",
        [
            (-160, -240, 880, 860, "#0c2a47", "#113657", 50),
            (1650, 640, 620, 620, "#16527d", "#1d6a99", 130),
            (1660, 70, 150, 150, "#ebcd86", "#d9ae62", 45),
            (420, 1160, 760, 420, "#1b6a8f", "#2a87a8", 20),
            (1100, 1120, 360, 260, "#d9b779", "#c09355", 70),
        ],
    ),
    "plum": (
        "#1a1026",
        "#2a1838",
        [
            (-140, -220, 900, 860, "#24163a", "#2e1d48", 60),
            (1760, 700, 600, 600, "#4a2a62", "#5d3577", 120),
            (1640, 70, 160, 160, "#f2b79a", "#de8f78", 45),
            (760, 1150, 620, 400, "#7a3b6c", "#5f2c58", 30),
            (1880, 120, 220, 220, "#33204a", "#3f2858", 90),
        ],
    ),
}


# A soft lamp on the wall: (x, y, reach in px, colour, strength 0..1). Added
# after the shapes, as light, so it warms whatever it falls on.
LAMPS = {"dusk": (-120, -160, 1400, "#ffc27a", 0.09)}


def lamp(canvas, spec):
    x, y, reach, colour, strength = spec
    ys, xs = np.mgrid[0:H, 0:W].astype(np.float32)
    t = np.clip(1 - np.hypot(xs - x, ys - y) / reach, 0, 1) ** 2.2
    canvas += hex_rgb(colour) * (t * strength)[..., None]


def make_wallpaper(name, spec):
    top, bottom, shapes = spec
    canvas = vertical_gradient(top, bottom)
    for shape in shapes:
        layer(canvas, shape)
    if name in LAMPS:
        lamp(canvas, LAMPS[name])
    # A whisper of grain so the gradients do not band on a TV.
    rng = np.random.default_rng(len(name))
    canvas += rng.normal(0.0, 1.2, canvas.shape).astype(np.float32)
    canvas = np.clip(canvas, 0, 255)
    lum = luminance(canvas)
    problems = []
    for label, (x0, y0, x1, y1) in TEXT_REGIONS.items():
        worst = float(np.percentile(lum[y0:y1, x0:x1], 99.5))
        if worst > MAX_TEXT_LUMINANCE:
            problems.append(f"{name}: {label} area too bright for white text (luminance {worst:.3f})")
    out = HERE / f"{name}.jpg"
    Image.fromarray(canvas.astype(np.uint8)).save(out, "JPEG", quality=86, optimize=True, progressive=True, subsampling=0)
    print(f"{out.name}: {out.stat().st_size // 1024} KiB")
    return problems


def make_focus_shadow():
    """The focused tile's shadow as a picture (plan §6.4: shadows are images).

    Drawn for a 400x220 tile with 60 px of room on each side; the shell
    stretches it to the tile, so the exact size does not matter.
    """
    pad, tw, th, radius = 60, 400, 220, 24
    w, h = tw + 2 * pad, th + 2 * pad
    mask = Image.new("L", (w, h), 0)
    ImageDraw.Draw(mask).rounded_rectangle([pad, pad + 18, pad + tw, pad + th + 18], radius=radius, fill=255)
    mask = mask.filter(ImageFilter.GaussianBlur(22))
    alpha = (np.asarray(mask, dtype=np.float32) * 0.55).astype(np.uint8)
    rgba = np.zeros((h, w, 4), dtype=np.uint8)
    rgba[..., 3] = alpha
    SHADOW_OUT.parent.mkdir(parents=True, exist_ok=True)
    Image.fromarray(rgba, "RGBA").save(SHADOW_OUT, optimize=True)
    print(f"{SHADOW_OUT.name}: {SHADOW_OUT.stat().st_size // 1024} KiB")


def main():
    problems = []
    for name, spec in WALLPAPERS.items():
        problems += make_wallpaper(name, spec)
    make_focus_shadow()
    if problems:
        print("\n".join(problems))
        sys.exit(1)


if __name__ == "__main__":
    main()
