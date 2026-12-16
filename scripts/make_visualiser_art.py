#!/usr/bin/env python3
"""Draws the visualizer's pictures (launcher/slint/ui/core/visualiser), next
to make_glass_art.py.

Original artwork, made by this script and nothing else: every shape is a
formula below. All are white with only their alpha drawn, so the theme's
colors go over them at run time, and soft shapes are prepared here instead of
blurred live. A little noise under the last bit keeps wide glows from showing
steps.

Usage: python -I scripts/make_visualiser_art.py
Needs Pillow and numpy. Writes:
- disc*.png    a circle of light: clear glass with a brighter edge, in three
               sizes (pictures are drawn without smoothing, so a circle
               far from its own size would show steps)
- soft.png     the same out of focus
- glow.png     light around a point
- ring.png     a thin ring with a soft edge, for the waves of a beat
- beam.png     light over the whole background, from above
- dark.png     black from the edges, clear in the middle
- note.svg     stands for a missing cover
"""
from pathlib import Path

import numpy as np
from PIL import Image

ART = Path(__file__).resolve().parents[1] / "launcher" / "slint" / "ui" / "core" / "visualiser"
NOISE = np.random.default_rng(2014)


def save(alpha, name, rgb=255, noise=0.5):
    a = np.clip(alpha, 0, 1) * 255
    a = np.where(a > 0.02, a + NOISE.uniform(-noise, noise, a.shape), a)
    img = np.zeros((*a.shape, 4), np.uint8)
    img[..., :3] = rgb
    img[..., 3] = np.clip(a.round(), 0, 255).astype(np.uint8)
    Image.fromarray(img, "RGBA").save(ART / name, optimize=True)


def field(w, h=None):
    """x and y from -1 to 1 over the picture."""
    h = h or w
    x = ((np.arange(w) + 0.5) / w * 2 - 1)[None, :]
    y = ((np.arange(h) + 0.5) / h * 2 - 1)[:, None]
    return x, y


def edge(r, at, soft):
    """1 inside `at`, 0 outside, over `soft`."""
    t = np.clip((at - r) / soft + 0.5, 0, 1)
    return t * t * (3 - 2 * t)


def disc(n, name, blur):
    x, y = field(n)
    r = np.hypot(x, y)
    body = 0.50 + 0.22 * r**3 + 0.16 * y
    rim = 0.42 * np.exp(-(((r - 0.965) / 0.016) ** 2)) * (0.75 + 0.25 * y)
    save((body + rim) * edge(r, 0.975, blur), name)


def soft(n=256):
    x, y = field(n)
    r = np.hypot(x, y)
    save((0.72 + 0.14 * y) * edge(r, 0.74, 0.5), "soft.png")


def glow(n=256):
    x, y = field(n)
    r = np.hypot(x, y)
    light = np.exp(-((r / 0.42) ** 2)) * 0.75 + np.exp(-((r / 0.16) ** 2)) * 0.25
    save(light * edge(r, 0.82, 0.36), "glow.png")


def ring(n=512):
    x, y = field(n)
    r = np.hypot(x, y)
    line = 0.9 * np.exp(-(((r - 0.94) / 0.009) ** 2))
    inside = 0.34 * np.clip((r - 0.60) / 0.34, 0, 1) ** 3 * edge(r, 0.94, 0.01)
    outside = 0.25 * np.exp(-(np.clip(r - 0.94, 0, 1) / 0.018)) * (r > 0.94)
    save((line + inside + outside) * edge(r, 0.99, 0.02), "ring.png")


def beam(w=960, h=540):
    x, y = field(w, h)
    top = np.exp(-(((x + 0.05) / 0.75) ** 2) - (((y + 0.65) / 0.85) ** 2))
    low = 0.5 * np.exp(-(((x - 0.35) / 0.8) ** 2) - (((y - 1.0) / 0.5) ** 2))
    save(0.92 * top + low, "beam.png")


def dark(w=480, h=270):
    x, y = field(w, h)
    r = np.hypot(x * 0.92, y * 0.86)
    save(0.85 * np.clip((r - 0.55) / 0.75, 0, 1) ** 1.6, "dark.png", 0)


def note():
    (ART / "note.svg").write_text(
        '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path fill="#fff" '
        'd="M9 4L20 2L20 16A3 3 0 1 1 18 13.2L18 6.4L11 7.6L11 18A3 3 0 1 1 9 15.2Z"/></svg>\n',
        encoding="utf-8",
    )


def main():
    ART.mkdir(parents=True, exist_ok=True)
    disc(1024, "disc-big.png", 0.011)
    disc(512, "disc.png", 0.016)
    disc(192, "disc-small.png", 0.034)
    for draw in (soft, glow, ring, beam, dark, note):
        draw()
    print("wrote the visualizer's pictures in", ART)


if __name__ == "__main__":
    main()
