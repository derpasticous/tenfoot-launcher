#!/usr/bin/env python3
"""Draws the pictures of the home shells (the Living Room's dock shadow).

Original artwork, made by this script and nothing else: no logo, photo, font or
picture from any other product. The shadows are blurred here, once, so the
launcher never blurs anything at run time (plan §6.4: shadows are images).
Every picture is static; Lite mode drops only the shadow pictures.

The pictures of Reactor, Meadow and Marquee (removed on 9 December 2026) were
drawn by an earlier version of this script, still in git history.

Usage: python -I scripts/make_shell_art.py
Needs Pillow and numpy. Writes into launcher/slint/ui/screens/<shell>/:
- living-room/shelf-shadow.png  the soft shadow under a dock, black
"""
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

ROOT = Path(__file__).resolve().parents[1]
SCREENS = ROOT / "launcher" / "slint" / "ui" / "screens"


def black_alpha(alpha):
    a = (np.clip(alpha, 0, 1) * 255).astype(np.uint8)
    return Image.fromarray(np.dstack([np.zeros(a.shape + (3,), np.uint8), a]), "RGBA")


def soft_shadow(w, h, rect, radius, blur, strength):
    """A blurred rounded rectangle, black: a shadow picture stretched under a raised thing."""
    mask = Image.new("L", (w, h), 0)
    ImageDraw.Draw(mask).rounded_rectangle(rect, radius=radius, fill=255)
    soft = np.asarray(mask.filter(ImageFilter.GaussianBlur(blur)), np.float32) / 255
    return black_alpha(soft * strength)


def main():
    (SCREENS / "living-room").mkdir(parents=True, exist_ok=True)
    # Under a dock: wide and low, deepest just below the dock's edge.
    soft_shadow(960, 120, [60, 14, 900, 52], 18, 16, 0.55).save(SCREENS / "living-room" / "shelf-shadow.png", optimize=True)
    total = 0
    for p in sorted(SCREENS.glob("*/*.png")) + sorted(SCREENS.glob("*/*.jpg")):
        total += p.stat().st_size
        print(p.relative_to(ROOT), p.stat().st_size, "bytes")
    print("all shell pictures:", total, "bytes")


if __name__ == "__main__":
    main()
