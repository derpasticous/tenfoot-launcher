"""Make the README pictures in docs/images/ from the Slint screenshot test.

1. Take the screenshots (software renderer, headless, real apps of this PC
   with the icons Tenfoot finds for them; see that test's header):
     cargo test -p tenfoot-ui --test readme_shots readme_apps -- --ignored
     cargo test -p tenfoot-ui --test readme_shots readme_pictures -- --ignored
   They land in shots/slint/readme/ (gitignored).
2. Run:  python -I scripts/make_readme_images.py
   It writes compressed JPEGs and one collage of the home screens.

Needs Pillow. Deterministic for the same screenshots.
"""

from __future__ import annotations

import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parent.parent
SHOTS = ROOT / "shots" / "slint" / "readme"
OUT = ROOT / "docs" / "images"

# (output name, screenshot under shots/slint/readme/, width)
PICTURES = [
    ("hero.jpg", "living-room.png", 1600),
    ("one-row.jpg", "one-row.png", 1280),
    ("lavender.jpg", "lavender.png", 1280),
    ("guide.jpg", "guide.png", 1280),
    ("split.jpg", "split.png", 1280),
    ("settings.jpg", "settings.png", 1280),
    ("themes-colours.jpg", "themes-colours.png", 1280),
    ("theme-code.jpg", "themes-share.png", 1280),
    ("add-app.jpg", "add-app.png", 1280),
    ("setup.jpg", "setup-look.png", 1280),
    ("large-text.jpg", "living-room-2x.png", 1280),
    ("now-playing.jpg", "now-playing.png", 1280),
]

# The collage: the five home screens, the default one large.
COLLAGE = [
    ("Living Room", "living-room.png"),
    ("Living Room, one row", "one-row.png"),
    ("Lavender", "lavender.png"),
    ("Guide", "guide.png"),
    ("Split", "split.png"),
]

QUALITY = 85
BACKGROUND = (13, 17, 23)
LABEL = (240, 243, 246)


def load(name: str) -> Image.Image:
    path = SHOTS / name
    if not path.exists():
        sys.exit(f"MISSING: {path}  How to fix: run the screenshot tests (see this script's header)")
    return Image.open(path).convert("RGB")


def save(img: Image.Image, name: str) -> None:
    path = OUT / name
    img.save(path, "JPEG", quality=QUALITY, optimize=True, progressive=True)
    print(f"{name}: {path.stat().st_size // 1024} KB")


def scaled(img: Image.Image, width: int) -> Image.Image:
    height = round(img.height * width / img.width)
    return img.resize((width, height), Image.Resampling.LANCZOS)


def label_font(size: int) -> ImageFont.ImageFont | ImageFont.FreeTypeFont:
    for candidate in ("segoeuib.ttf", "DejaVuSans-Bold.ttf", "arial.ttf"):
        try:
            return ImageFont.truetype(candidate, size)
        except OSError:
            continue
    return ImageFont.load_default()


def collage() -> Image.Image:
    """A large Living Room on the left, the other four in a 2 x 2 grid beside it.

    The grid is as tall as the large picture with its label, so the edges
    line up."""
    gap, pad, label_h = 16, 24, 40
    small_w = 640
    small_h = round(small_w * 9 / 16)
    cell_h = small_h + label_h
    grid_w = small_w * 2 + gap
    grid_h = cell_h * 2 + gap
    big_h = grid_h - label_h
    big_w = round(big_h * 16 / 9)
    width = pad * 2 + big_w + gap + grid_w
    height = pad * 2 + grid_h
    sheet = Image.new("RGB", (width, height), BACKGROUND)
    draw = ImageDraw.Draw(sheet)
    font = label_font(22)

    name, file = COLLAGE[0]
    sheet.paste(load(file).resize((big_w, big_h), Image.Resampling.LANCZOS), (pad, pad))
    draw.text((pad, pad + big_h + 8), name, fill=LABEL, font=font)

    for i, (name, file) in enumerate(COLLAGE[1:]):
        col, row = i % 2, i // 2
        x = pad + big_w + gap + col * (small_w + gap)
        y = pad + row * (cell_h + gap)
        sheet.paste(load(file).resize((small_w, small_h), Image.Resampling.LANCZOS), (x, y))
        draw.text((x, y + small_h + 8), name, fill=LABEL, font=font)
    return sheet


def main() -> None:
    OUT.mkdir(parents=True, exist_ok=True)
    for name, file, width in PICTURES:
        save(scaled(load(file), width), name)
    save(collage(), "home-screens.jpg")


if __name__ == "__main__":
    main()
