#!/usr/bin/env python3
"""Generate the small image assets of spike 0.1 without any image library.

- spikes/0.1-home-screen/src-tauri/icons/icon.png and icon.ico (app icon)
- spikes/0.1-home-screen/ui/public/tile-shadow.png (a pre-rendered soft shadow:
  plan §6.4 rule 5 says shadows are images, not live effects)
- spikes/0.1-home-screen/ui/public/wallpaper-material.png (an original flat,
  Material-style wallpaper at 1920 x 1080 for the "rows" layout)

Usage: python scripts/make_spike_assets.py
"""
import math
import struct
import zlib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SPIKE = ROOT / "spikes" / "0.1-home-screen"


def png(width, height, pixel):
    """Encode an RGBA PNG; pixel(x, y) returns (r, g, b, a)."""
    rows = bytearray()
    for y in range(height):
        rows.append(0)
        for x in range(width):
            rows.extend(pixel(x, y))

    def chunk(kind, data):
        body = kind + data
        return struct.pack(">I", len(data)) + body + struct.pack(">I", zlib.crc32(body) & 0xFFFFFFFF)

    header = struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0)
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", header) + chunk(b"IDAT", zlib.compress(bytes(rows), 9)) + chunk(b"IEND", b"")


def icon_pixel(size):
    radius = size * 0.22

    def pixel(x, y):
        # Rounded square with a vertical gradient and a lighter "tile" inside.
        cx = min(max(x, radius), size - 1 - radius)
        cy = min(max(y, radius), size - 1 - radius)
        if math.hypot(x - cx, y - cy) > radius:
            return (0, 0, 0, 0)
        t = y / size
        base = (int(20 + 30 * t), int(90 + 40 * t), int(80 + 30 * t), 255)
        inner = size * 0.28
        if inner < x < size - inner and inner < y < size - inner:
            return (255, 200, 87, 255)
        return base

    return pixel


def shadow_pixel(size):
    centre = size / 2
    inner = size * 0.30

    def pixel(x, y):
        # Distance outside a centred square, faded with a smooth curve.
        dx = max(abs(x + 0.5 - centre) - inner, 0)
        dy = max(abs(y + 0.5 - centre) - inner, 0)
        d = math.hypot(dx, dy) / (centre - inner)
        alpha = max(0.0, 1.0 - d) ** 2.2
        return (0, 0, 0, int(alpha * 150))

    return pixel


def wallpaper_pixel(width, height):
    """A flat, Material-style wallpaper: a deep blue base with layered soft
    bands and two large circles. Flat colour areas keep the PNG small.
    Darker at the top and bottom so white text and tiles stay readable."""
    base = (16, 32, 58)
    layers = [
        # (kind, parameters, colour)
        ("circle", (0.82, 0.18, 0.42), (24, 58, 96)),
        ("circle", (0.12, 1.05, 0.55), (20, 74, 92)),
        ("band", (0.55, -0.35, 0.18), (30, 86, 120)),
        ("band", (0.80, -0.35, 0.10), (44, 110, 140)),
        ("circle", (0.70, 0.62, 0.16), (52, 128, 150)),
    ]
    aspect = width / height

    def inside(kind, p, u, v):
        if kind == "circle":
            cx, cy, r = p
            return math.hypot((u - cx) * aspect, v - cy) < r * aspect * 0.6
        offset, slope, thickness = p
        line = offset + slope * u
        return line - thickness < v < line + thickness

    def pixel(x, y):
        u, v = x / width, y / height
        colour = base
        for kind, p, c in layers:
            if inside(kind, p, u, v):
                colour = c
        # Stepped darkening at the top and bottom (flat steps compress well).
        edge = min(v, 1 - v)
        shade = 0.55 if edge < 0.08 else 0.72 if edge < 0.16 else 0.88 if edge < 0.24 else 1.0
        return (int(colour[0] * shade), int(colour[1] * shade), int(colour[2] * shade), 255)

    return pixel


def ico(png_bytes, size):
    """An .ico file holding one PNG image."""
    header = struct.pack("<HHH", 0, 1, 1)
    entry = struct.pack("<BBBBHHII", size % 256, size % 256, 0, 0, 1, 32, len(png_bytes), 6 + 16)
    return header + entry + png_bytes


def main():
    icons = SPIKE / "src-tauri" / "icons"
    icons.mkdir(parents=True, exist_ok=True)
    icon_png = png(256, 256, icon_pixel(256))
    (icons / "icon.png").write_bytes(icon_png)
    (icons / "icon.ico").write_bytes(ico(icon_png, 256))

    public = SPIKE / "ui" / "public"
    public.mkdir(parents=True, exist_ok=True)
    (public / "tile-shadow.png").write_bytes(png(128, 128, shadow_pixel(128)))
    # One wallpaper prepared at the screen size (plan §6.4 rule 6).
    (public / "wallpaper-material.png").write_bytes(png(1920, 1080, wallpaper_pixel(1920, 1080)))
    print("Wrote", icons / "icon.png", icons / "icon.ico", public / "tile-shadow.png", public / "wallpaper-material.png")


if __name__ == "__main__":
    main()
