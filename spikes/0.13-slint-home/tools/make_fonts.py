"""Turns the launcher's variable WOFF2 fonts into static TTF instances for Slint.

Slint reads TrueType/OpenType through fontdb, not WOFF2, and picks a face by
its OS/2 weight class, so each weight the UI uses (450 regular, 650 strong)
becomes one static file. Run with fontTools + brotli installed:
    python tools/make_fonts.py <launcher/ui/src/theme/fonts> <out dir>
"""

import sys
from pathlib import Path

from fontTools.ttLib import TTFont
from fontTools.varLib.instancer import instantiateVariableFont

SRC, OUT = Path(sys.argv[1]), Path(sys.argv[2])
FACES = {"atkinson-hyperlegible-next-latin.woff2": "atkinson", "lexend-latin.woff2": "lexend"}
for src, stem in FACES.items():
    for weight in (450, 650):
        font = TTFont(SRC / src)
        font.flavor = None
        inst = instantiateVariableFont(font, {"wght": weight})
        inst["OS/2"].usWeightClass = weight
        inst.save(OUT / f"{stem}-{weight}.ttf")
        print(OUT / f"{stem}-{weight}.ttf")
