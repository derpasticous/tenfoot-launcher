#!/usr/bin/env python3
"""Draws the pictures of the Reactor, Meadow and Marquee shells.

Original artwork, made by this script and nothing else: no logo, photo, font or
picture from any other product. The glows are blurred here, once, so the
launcher never blurs anything at run time (plan §6.4: shadows are images).

Usage: python -I scripts/make_shell_art.py
Needs Pillow and numpy. Writes into launcher/slint/ui/screens/<shell>/:
- reactor/orb.png    a glowing green orb (drawn in its own colours)
- reactor/halo.png   a soft round glow, white (the screen tints it)
- reactor/glow.png   a soft glow around a rounded bar, white (the focused blade)
- meadow/hills.jpg   rolling hills under a blue sky with clouds
- marquee/spot.png   a soft spotlight, white (tinted with the focused app's colour)
"""
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

ROOT = Path(__file__).resolve().parents[1]
SCREENS = ROOT / "launcher" / "slint" / "ui" / "screens"


def radial(size, inner, outer, power=2.0):
    """Alpha 1 inside `inner`, falling to 0 at `outer` (fractions of the half size)."""
    ys, xs = np.mgrid[0:size, 0:size].astype(np.float32)
    c = (size - 1) / 2
    d = np.hypot(xs - c, ys - c) / c
    t = np.clip((outer - d) / (outer - inner), 0, 1)
    return t**power


def white_alpha(alpha):
    a = (np.clip(alpha, 0, 1) * 255).astype(np.uint8)
    rgb = np.full(a.shape + (3,), 255, np.uint8)
    return Image.fromarray(np.dstack([rgb, a]), "RGBA")


def orb(size=384):
    """A sphere lit from the top left, its core bright green, with an outer glow."""
    ys, xs = np.mgrid[0:size, 0:size].astype(np.float32)
    c = (size - 1) / 2
    r = size * 0.30
    dx, dy = (xs - c) / r, (ys - c) / r
    d = np.hypot(dx, dy)
    inside = np.clip((1.0 - d) * r / 1.5, 0, 1)  # anti-aliased rim
    z = np.sqrt(np.clip(1 - d**2, 0, 1))
    light = np.clip(0.05 + 0.95 * (z * 0.55 - dx * 0.3 - dy * 0.4), 0, 1) ** 1.4
    deep = np.array([2, 36, 12], np.float32)
    bright = np.array([120, 255, 120], np.float32)
    body = deep * (1 - light[..., None]) + bright * light[..., None]
    # The rim glows brighter (light through the glass).
    rim = np.clip((d - 0.75) / 0.25, 0, 1) ** 2 * inside
    body = body * (1 - rim[..., None] * 0.6) + np.array([170, 255, 160], np.float32) * rim[..., None] * 0.6
    # A soft highlight, top left.
    spec = np.clip(1 - np.hypot(dx + 0.35, dy + 0.42) / 0.32, 0, 1) ** 2
    body = body * (1 - spec[..., None]) + 255 * spec[..., None]
    # The glow around it.
    glow = np.clip(1 - (d - 1) / 0.62, 0, 1) ** 2.4
    glow_rgb = np.array([60, 230, 90], np.float32)
    alpha = inside + (1 - inside) * glow * 0.85
    rgb = body * inside[..., None] + glow_rgb * (1 - inside[..., None])
    img = np.dstack([np.clip(rgb, 0, 255).astype(np.uint8), (alpha * 255).astype(np.uint8)])
    return Image.fromarray(img, "RGBA")


def bar_glow(w=320, h=96, pad=28, radius=24):
    """A rounded bar's soft glow: alpha highest at the bar's edge, none inside the middle."""
    big = Image.new("L", (w, h), 0)
    ImageDraw.Draw(big).rounded_rectangle([pad, pad, w - pad, h - pad], radius=radius, fill=255)
    soft = np.asarray(big.filter(ImageFilter.GaussianBlur(pad / 2.2)), np.float32) / 255
    return white_alpha(soft * 0.95)


def hills(w=1280, h=720):
    """A blue sky with soft clouds over three rolling green hills."""
    t = np.linspace(0, 1, h, dtype=np.float32)[:, None, None]
    top = np.array([28, 92, 196], np.float32)
    horizon = np.array([150, 205, 245], np.float32)
    sky = top * (1 - t) + horizon * t
    sky = np.broadcast_to(sky, (h, w, 3)).copy()
    img = Image.fromarray(sky.astype(np.uint8), "RGB")

    clouds = Image.new("L", (w, h), 0)
    cd = ImageDraw.Draw(clouds)
    for cx, cy, s in [(250, 140, 1.0), (760, 95, 1.3), (1120, 190, 0.9), (520, 250, 0.7)]:
        for ox, oy, rx, ry in [(-70, 10, 90, 40), (0, -12, 110, 55), (80, 8, 95, 42), (20, 22, 150, 36)]:
            cd.ellipse([cx + s * (ox - rx), cy + s * (oy - ry), cx + s * (ox + rx), cy + s * (oy + ry)], fill=255)
    clouds = clouds.filter(ImageFilter.GaussianBlur(14))
    white = Image.new("RGB", (w, h), (255, 255, 255))
    img = Image.composite(white, img, clouds.point(lambda v: int(v * 0.85)))

    def hill(points, c0, c1, blur=1.5):
        mask = Image.new("L", (w * 2, h * 2), 0)
        ImageDraw.Draw(mask).polygon([(2 * x, 2 * y) for x, y in points], fill=255)
        mask = mask.resize((w, h), Image.Resampling.LANCZOS).filter(ImageFilter.GaussianBlur(blur))
        ys = np.linspace(0, 1, h, dtype=np.float32)[:, None, None]
        fill = np.array(c0, np.float32) * (1 - ys) + np.array(c1, np.float32) * ys
        fill = Image.fromarray(np.broadcast_to(fill, (h, w, 3)).astype(np.uint8), "RGB")
        return Image.composite(fill, img, mask)

    def curve(y0, amp, phase, freq, y_base=h):
        xs = np.linspace(0, w, 160)
        ys = y0 - amp * np.sin(xs / w * np.pi * freq + phase)
        return [(0, y_base)] + list(zip(xs, ys)) + [(w, y_base)]

    img = hill(curve(430, 60, 0.4, 1.3), (96, 160, 120), (60, 130, 90), blur=3)
    img = hill(curve(500, 90, 2.2, 1.0), (122, 196, 70), (52, 128, 34), blur=1.5)
    img = hill(curve(610, 70, 4.0, 1.6), (88, 170, 52), (30, 96, 24), blur=1)
    return img


def main():
    (SCREENS / "reactor").mkdir(parents=True, exist_ok=True)
    (SCREENS / "meadow").mkdir(parents=True, exist_ok=True)
    (SCREENS / "marquee").mkdir(parents=True, exist_ok=True)
    orb().save(SCREENS / "reactor" / "orb.png", optimize=True)
    white_alpha(radial(256, 0.0, 1.0, 2.2)).save(SCREENS / "reactor" / "halo.png", optimize=True)
    bar_glow().save(SCREENS / "reactor" / "glow.png", optimize=True)
    hills().save(SCREENS / "meadow" / "hills.jpg", quality=82, optimize=True)
    white_alpha(radial(256, 0.0, 1.0, 1.8)).save(SCREENS / "marquee" / "spot.png", optimize=True)
    for p in sorted(SCREENS.glob("*/orb.png")) + sorted(SCREENS.glob("*/*.jpg")):
        print(p.relative_to(ROOT), p.stat().st_size, "bytes")


if __name__ == "__main__":
    main()
