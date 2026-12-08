#!/usr/bin/env python3
"""Draws the pictures of the home shells (Living Room, Reactor, Meadow, Marquee).

Original artwork, made by this script and nothing else: no logo, photo, font or
picture from any other product. The glows and shadows are blurred here, once,
so the launcher never blurs anything at run time (plan §6.4: shadows are
images). Every picture is static; Lite mode drops only the shadow pictures.

Usage: python -I scripts/make_shell_art.py
Needs Pillow and numpy. Writes into launcher/slint/ui/screens/<shell>/:
- living-room/shelf-shadow.png  the soft shadow under a dock, black
- menu-shell/soft-shadow.png    a soft shadow under a raised panel or card, black
- reactor/orb.png     a glossy green orb, calm (furniture, never the brightest thing)
- reactor/halo.png    a soft round glow, white (the screen tints it)
- reactor/glow.png    a soft glow around a rounded bar, white (the focused blade)
- reactor/room.jpg    the green-black room: a lift behind the menu, faint scanlines
- reactor/gloss.png   a top-lit plastic strip, white (tinted on panel tops)
- meadow/hills.jpg    rolling hills under a blue sky with clouds
- meadow/gloss-bar.png  the glossy blue of the title bars and the taskbar
- marquee/cone.png    a spotlight cone from the top of the stage, white (tinted)
- marquee/vignette.png  the stage's dark edges, black
- marquee/spot.png     a soft round light, white (the Themes preview's mini Marquee)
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


def orb(size=256):
    """A glossy sphere lit from the top left. Calm on purpose (visual redesign
    §3.7): a deep green body, a soft highlight and only a faint glow, so it is
    furniture and never brighter than the focused blade."""
    ys, xs = np.mgrid[0:size, 0:size].astype(np.float32)
    c = (size - 1) / 2
    r = size * 0.36
    dx, dy = (xs - c) / r, (ys - c) / r
    d = np.hypot(dx, dy)
    inside = np.clip((1.0 - d) * r / 1.5, 0, 1)  # anti-aliased rim
    z = np.sqrt(np.clip(1 - d**2, 0, 1))
    light = np.clip(0.1 + 0.9 * (z * 0.6 - dx * 0.25 - dy * 0.35), 0, 1) ** 1.6
    deep = np.array([3, 30, 12], np.float32)
    lit = np.array([52, 150, 78], np.float32)
    body = deep * (1 - light[..., None]) + lit * light[..., None]
    # Light through the glass at the lower rim.
    rim = np.clip((d - 0.8) / 0.2, 0, 1) ** 2 * np.clip(dy + 0.2, 0, 1) * inside
    body = body + np.array([40, 110, 60], np.float32) * rim[..., None] * 0.5
    # A soft window highlight, top left, never white.
    spec = np.clip(1 - np.hypot((dx + 0.32) * 1.1, (dy + 0.45) * 1.6) / 0.42, 0, 1) ** 2.4
    body = body * (1 - spec[..., None] * 0.55) + np.array([170, 220, 180], np.float32) * spec[..., None] * 0.55
    glow = np.clip(1 - (d - 1) / 0.35, 0, 1) ** 3
    alpha = inside + (1 - inside) * glow * 0.35
    rgb = body * inside[..., None] + np.array([40, 150, 70], np.float32) * (1 - inside[..., None])
    img = np.dstack([np.clip(rgb, 0, 255).astype(np.uint8), (np.clip(alpha, 0, 1) * 255).astype(np.uint8)])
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


def black_alpha(alpha):
    a = (np.clip(alpha, 0, 1) * 255).astype(np.uint8)
    return Image.fromarray(np.dstack([np.zeros(a.shape + (3,), np.uint8), a]), "RGBA")


def soft_shadow(w, h, rect, radius, blur, strength):
    """A blurred rounded rectangle, black: a shadow picture stretched under a raised thing."""
    mask = Image.new("L", (w, h), 0)
    ImageDraw.Draw(mask).rounded_rectangle(rect, radius=radius, fill=255)
    soft = np.asarray(mask.filter(ImageFilter.GaussianBlur(blur)), np.float32) / 255
    return black_alpha(soft * strength)


def room(w=1920, h=1080):
    """Reactor's room: green-black, a soft lift behind the menu column and
    scanlines at about 5 % (printed in, so the screen draws one picture)."""
    t = np.linspace(0, 1, h, dtype=np.float32)[:, None, None]
    top = np.array([2, 10, 5], np.float32)
    bottom = np.array([6, 33, 17], np.float32)
    img = np.broadcast_to(top * (1 - t) + bottom * t, (h, w, 3)).copy()
    ys, xs = np.mgrid[0:h, 0:w].astype(np.float32)
    lift = np.clip(1 - np.hypot((xs - 0.24 * w) / 1.25, ys - 0.54 * h) / 820, 0, 1) ** 2
    img += np.array([10, 42, 20], np.float32) * lift[..., None]
    lines = (np.arange(h) % 4 < 1).astype(np.float32)[:, None, None]
    img = img * (1 - 0.05 * lines) + np.array([143, 233, 164], np.float32) * 0.05 * lines * (0.35 + lift[..., None])
    rng = np.random.default_rng(7)
    img += rng.normal(0.0, 0.8, img.shape).astype(np.float32)
    return Image.fromarray(np.clip(img, 0, 255).astype(np.uint8), "RGB")


def gloss_strip(w=480, h=32):
    """Top-lit plastic: a bright edge, then a fading sheen (white; tinted on use)."""
    y = np.linspace(0, 1, h, dtype=np.float32)
    a = 0.26 * np.clip(1 - y / 0.9, 0, 1) ** 1.5
    a[:2] = 0.6
    return white_alpha(np.broadcast_to(a[:, None], (h, w)))


def gloss_bar(h=64):
    """The glossy blue of a title bar: a light rim, a quick sheen, deep blue
    where the white words sit (white on it stays at least 7:1 below the rim)."""
    stops = [(0.0, (79, 134, 230)), (0.07, (44, 98, 208)), (0.2, (30, 76, 184)), (0.6, (26, 69, 170)), (1.0, (22, 59, 148))]
    y = np.linspace(0, 1, h)
    rgb = np.zeros((h, 3), np.float32)
    for (t0, c0), (t1, c1) in zip(stops, stops[1:]):
        m = (y >= t0) & (y <= t1)
        k = ((y[m] - t0) / (t1 - t0))[:, None]
        rgb[m] = np.array(c0) * (1 - k) + np.array(c1) * k
    return Image.fromarray(np.broadcast_to(rgb[:, None, :], (h, 4, 3)).astype(np.uint8), "RGB")


def cone(w=960, h=540):
    """A spotlight from the top centre of the stage, widening downwards (white; tinted)."""
    ys, xs = np.mgrid[0:h, 0:w].astype(np.float32)
    y = ys / h
    half = 0.08 + 0.42 * y  # the cone's half width, as a share of the width
    across = np.abs(xs / w - 0.5) / half
    body = np.clip(1 - across, 0, 1) ** 1.4
    fall = np.clip(1 - y * 0.75, 0, 1) ** 1.2
    pool = np.clip(1 - np.hypot((xs / w - 0.5) / 0.36, (y - 0.92) / 0.1), 0, 1) ** 2 * 0.35
    a = np.clip(body * fall * 0.85 + pool, 0, 1)
    img = white_alpha(a)
    return img.filter(ImageFilter.GaussianBlur(6))


def vignette(w=480, h=270):
    ys, xs = np.mgrid[0:h, 0:w].astype(np.float32)
    d = np.hypot((xs / w - 0.5) / 0.62, (ys / h - 0.45) / 0.62)
    return black_alpha(np.clip(d - 0.55, 0, 1) ** 1.4 * 0.75)


def main():
    for d in ["living-room", "menu-shell", "reactor", "meadow", "marquee"]:
        (SCREENS / d).mkdir(parents=True, exist_ok=True)
    # Under a dock: wide and low, deepest just below the dock's edge.
    soft_shadow(960, 120, [60, 14, 900, 52], 18, 16, 0.55).save(SCREENS / "living-room" / "shelf-shadow.png", optimize=True)
    soft_shadow(440, 300, [40, 52, 400, 268], 20, 18, 0.45).save(SCREENS / "menu-shell" / "soft-shadow.png", optimize=True)
    orb().save(SCREENS / "reactor" / "orb.png", optimize=True)
    white_alpha(radial(256, 0.0, 1.0, 2.2)).save(SCREENS / "reactor" / "halo.png", optimize=True)
    bar_glow().save(SCREENS / "reactor" / "glow.png", optimize=True)
    room().save(SCREENS / "reactor" / "room.jpg", quality=88, optimize=True, subsampling=0)
    gloss_strip().save(SCREENS / "reactor" / "gloss.png", optimize=True)
    hills().save(SCREENS / "meadow" / "hills.jpg", quality=82, optimize=True)
    gloss_bar().save(SCREENS / "meadow" / "gloss-bar.png", optimize=True)
    cone().save(SCREENS / "marquee" / "cone.png", optimize=True)
    vignette().save(SCREENS / "marquee" / "vignette.png", optimize=True)
    # The soft round light the Themes screen's mini Marquee still draws.
    white_alpha(radial(256, 0.0, 1.0, 1.8)).save(SCREENS / "marquee" / "spot.png", optimize=True)
    total = 0
    for p in sorted(SCREENS.glob("*/*.png")) + sorted(SCREENS.glob("*/*.jpg")):
        total += p.stat().st_size
        print(p.relative_to(ROOT), p.stat().st_size, "bytes")
    print("all shell pictures:", total, "bytes")


if __name__ == "__main__":
    main()
