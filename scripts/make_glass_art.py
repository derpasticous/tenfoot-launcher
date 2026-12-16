#!/usr/bin/env python3
"""Draws the pictures of the glass system look (Settings and the other system
screens over Blue Bar), next to make_system_art.py for the default look.

Original artwork, made by this script and nothing else: every shape is a
formula below. Every picture is static, and the two glows are white with only
their alpha drawn, so the theme's colour goes over them at run time.

Usage: python -I scripts/make_glass_art.py
Needs Pillow and numpy. Writes into launcher/slint/ui/core/glass/:
- glow.png    the light inside the focused row: from its top edge at the left
              and from its bottom edge at the right
- sheen.png   the light over the header of the plate
- curve.svg   the glass over the picture of the settings list
- ring.svg    the metal ring around a row's on/off light
- gear.svg    the gear of the settings pages
- fade.png    black from clear (top) to solid, at the end of the left column
"""
import math
from pathlib import Path

import numpy as np
from PIL import Image

ART = Path(__file__).resolve().parents[1] / "launcher" / "slint" / "ui" / "core" / "glass"


def white(alpha, name, rgb=255):
    a = (np.clip(alpha, 0, 1) * 255).round().astype(np.uint8)
    img = np.zeros((*a.shape, 4), np.uint8)
    img[..., :3] = rgb
    img[..., 3] = a
    Image.fromarray(img, "RGBA").save(ART / name, optimize=True)


def bump(x, centre, width):
    return np.exp(-(((x - centre) / width) ** 2))


def ends(x, left, right):
    """0 at both ends, 1 between `left` and 1 - `right`."""
    return np.clip(x / left, 0, 1) * np.clip((1 - x) / right, 0, 1)


def glow(w=256, h=64):
    x = (np.arange(w) + 0.5)[None, :] / w
    y = (np.arange(h) + 0.5)[:, None] / h
    top = bump(x, 0.25, 0.22) * np.clip(1 - y / 0.55, 0, 1) ** 1.3
    bottom = bump(x, 0.84, 0.20) * np.clip(1 - (1 - y) / 0.55, 0, 1) ** 1.3
    left_foot = 0.55 * bump(x, 0.2, 0.22) * np.clip(1 - (1 - y) / 0.3, 0, 1) ** 1.5
    white((0.95 * top + 0.95 * bottom + left_foot) * ends(x, 0.06, 0.04), "glow.png")


def sheen(w=256, h=80):
    x = (np.arange(w) + 0.5)[None, :] / w
    y = (np.arange(h) + 0.5)[:, None] / h
    along = np.clip(np.cos((x - 0.49) / 0.36 * math.pi / 2), 0, 1) * (np.abs(x - 0.49) < 0.36)
    light = 0.23 * (1 - y) ** 0.75 + 0.06 * (1 - y)
    light = np.where(y < 0.1, 0.28, light) * along
    # Its two lines: near the top, and along the bottom edge.
    wide = ends(x, 0.35, 0.35) ** 1.2
    light = np.where(np.abs(y - 0.11) < 0.5 / h + 0.001, 0.62 * wide, light)
    light = np.where(y > 1 - 1.2 / h, 0.32 * wide, light)
    white(light, "sheen.png")


def fade(w=8, h=64):
    t = ((np.arange(h) + 0.5) / h)[:, None]
    white(np.repeat(t * t * (3 - 2 * t), w, axis=1), "fade.png", 0)


def curve():
    (ART / "curve.svg").write_text(
        '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 900 510">'
        '<defs><linearGradient id="g" gradientUnits="userSpaceOnUse" x1="120" y1="60" x2="345" y2="400">'
        '<stop offset="0" stop-color="#fff" stop-opacity="0"/>'
        '<stop offset="1" stop-color="#fff" stop-opacity=".2"/></linearGradient></defs>'
        '<path d="M0 510C110 290 420 80 900 0H0Z" fill="url(#g)"/></svg>\n',
        encoding="utf-8",
    )


def ring():
    (ART / "ring.svg").write_text(
        '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 48 48"><defs>'
        '<linearGradient id="g" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#0c0c0c" stop-opacity=".5"/>'
        '<stop offset=".5" stop-color="#777" stop-opacity=".2"/><stop offset="1" stop-color="#eee" stop-opacity=".6"/>'
        '</linearGradient></defs>'
        '<circle cx="24" cy="24" r="17.5" fill="none" stroke="url(#g)" stroke-width="4"/></svg>\n',
        encoding="utf-8",
    )


def gear(teeth=14):
    def at(r, t):
        return f"{100 + r * math.sin(t):.1f} {100 - r * math.cos(t):.1f}"

    step = 2 * math.pi / teeth
    # A gap at the top, as a gear stands.
    d = "M" + at(74, 0.14 * step)
    for i in range(teeth):
        t = (i + 0.5) * step
        d += f"L{at(87, t - 0.24 * step)}A87 87 0 0 1 {at(87, t + 0.24 * step)}"
        d += f"L{at(74, t + 0.36 * step)}A74 74 0 0 1 {at(74, t + 0.64 * step)}"
    d += "Z M155 100A55 55 0 1 0 45 100A55 55 0 1 0 155 100Z"
    (ART / "gear.svg").write_text(
        '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 200 200"><defs>'
        '<linearGradient id="g" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#fff"/>'
        '<stop offset="1" stop-color="#d8d8d8"/></linearGradient></defs>'
        f'<path fill="url(#g)" fill-rule="evenodd" d="{d}"/></svg>\n',
        encoding="utf-8",
    )


def main():
    ART.mkdir(parents=True, exist_ok=True)
    glow()
    sheen()
    fade()
    curve()
    ring()
    gear()
    print("wrote the glass look's pictures in", ART)


if __name__ == "__main__":
    main()
