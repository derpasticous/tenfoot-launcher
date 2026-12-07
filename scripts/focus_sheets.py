"""Comparison sheets for the focus-style prototypes (owner, 7 December 2026).

Reads shots/slint/focus/cases.json, written by
    cargo test -p tenfoot-ui --test focus_shots -- --ignored
and writes one sheet per screen and text size: the four styles in a labelled
2x2 grid, each a 1:1 crop around the focused item (what the eye sees on the
TV), with the whole screen shrunk underneath for context.

    python scripts/focus_sheets.py
"""

import json
import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parent.parent
FOCUS = ROOT / "shots" / "slint" / "focus"
FONT = ROOT / "launcher" / "slint" / "ui" / "fonts" / "atkinson-650.ttf"

LABELS = {
    "bold": "Bold yellow (today; 'Strong focus outline')",
    "a-soft": "A. Soft ring (text colour, thin, with a gap)",
    "b-lift": "B. Lift (thin rim, brightened item)",
    "c-accent": "C. Accent ring (the skin's accent)",
}
ORDER = ["bold", "a-soft", "b-lift", "c-accent"]
CROP = (880, 440)
CONTEXT = (880, 495)
PAD = 24
LABEL_H = 48
SHEET_BG = (24, 24, 28)
SHEET_TEXT = (240, 240, 240)


def crop_around(img, c):
    cx, cy = c["x"] + c["w"] / 2, c["y"] + c["h"] / 2
    w, h = CROP
    x0 = int(min(max(cx - w / 2, 0), img.width - w))
    y0 = int(min(max(cy - h / 2, 0), img.height - h))
    return img.crop((x0, y0, x0 + w, y0 + h))


def sheet(case, scale, entries, font):
    cell_w = CROP[0]
    cell_h = LABEL_H + CROP[1] + PAD + CONTEXT[1]
    out = Image.new("RGB", (2 * cell_w + 3 * PAD, LABEL_H + 2 * cell_h + 3 * PAD), SHEET_BG)
    draw = ImageDraw.Draw(out)
    draw.text((PAD, PAD // 2), f"{case}  ({scale})", fill=SHEET_TEXT, font=font)
    for n, style in enumerate(ORDER):
        c = entries.get(style)
        if c is None:
            continue
        img = Image.open(FOCUS / c["file"]).convert("RGB")
        x = PAD + (n % 2) * (cell_w + PAD)
        y = LABEL_H + PAD + (n // 2) * (cell_h + PAD)
        draw.text((x, y + 6), LABELS[style], fill=SHEET_TEXT, font=font)
        out.paste(crop_around(img, c), (x, y + LABEL_H))
        out.paste(img.resize(CONTEXT, Image.LANCZOS), (x, y + LABEL_H + CROP[1] + PAD))
    return out


def main():
    cases = json.loads((FOCUS / "cases.json").read_text(encoding="utf-8"))
    font = ImageFont.truetype(str(FONT), 28)
    groups = {}
    for c in cases:
        groups.setdefault((c["case"], c["scale"]), {})[c["style"]] = c
    sheets = FOCUS / "sheets"
    sheets.mkdir(exist_ok=True)
    for (case, scale), entries in sorted(groups.items()):
        path = sheets / f"{case}-{scale}.png"
        sheet(case, scale, entries, font).save(path)
        print(path)
    return 0


if __name__ == "__main__":
    sys.exit(main())
