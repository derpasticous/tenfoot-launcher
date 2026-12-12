#!/usr/bin/env python3
"""Fail if a front-end file contains a hard-coded colour, size or duration
outside the token files.

Usage: check_tokens.py <front-end source folder> [<folder> ...]

Colours, sizes and durations belong in theme/tokens.css (and the generated
theme/generated.css). Every other CSS, TypeScript and TSX file must use the CSS
variables defined there (plan §4.1, §9.4; kickoff fix 2).

What counts as hard-coded:
- colours: #rgb/#rrggbb/#rrggbbaa, rgb(), rgba(), hsl(), hsla(), hwb(), lab(),
  lch(), oklab(), oklch(), color(), color-mix(), and in CSS files the named
  colours such as white or rebeccapurple
- sizes: a number with px, rem, em, vw, vh, vmin, vmax, pt or ch
- durations: a number with ms or s
Unitless numbers, percentages, fr and 0 are allowed.

Slint files (.slint, the Rust-only build in launcher/slint): colours (#hex,
rgb(), rgba(), hsv(), Colors.<name>), a number with px, phx, rem, ms or s and
an easing curve (cubic-bezier()) are allowed only in files named tokens.slint (the shared tokens and each
screen's own). Theme packs and skins used as test data (tests/data) are
content, not source, and are skipped. Folders that do not exist
are skipped, so the check can name folders that only appear in later phases.
"""
import re
import sys
from pathlib import Path

TOKEN_FILES = ("theme/tokens.css", "theme/generated.css")
SOURCE_SUFFIXES = (".css", ".ts", ".tsx", ".slint")
SLINT_TOKEN_FILE = "tokens.slint"
SKIP_DIRS = {"node_modules", "dist", "target"}
SKIP_PATHS = ("tests/data/",)

COLOUR_FUNCTION = re.compile(
    r"#[0-9a-fA-F]{3,8}\b|\b(?:rgba?|hsla?|hwb|lab|lch|oklab|oklch|color|color-mix)\("
)
SIZE_OR_DURATION = re.compile(r"(?<![\w#.-])\d*\.?\d+(?:px|rem|em|vw|vh|vmin|vmax|pt|ch|ms|s)\b")

# CSS named colours (CSS Color Module Level 4), minus "transparent" and
# "currentcolor", which are keywords rather than colour choices.
NAMED_COLOURS = """
aliceblue antiquewhite aqua aquamarine azure beige bisque black blanchedalmond
blue blueviolet brown burlywood cadetblue chartreuse chocolate coral
cornflowerblue cornsilk crimson cyan darkblue darkcyan darkgoldenrod darkgray
darkgreen darkgrey darkkhaki darkmagenta darkolivegreen darkorange darkorchid
darkred darksalmon darkseagreen darkslateblue darkslategray darkslategrey
darkturquoise darkviolet deeppink deepskyblue dimgray dimgrey dodgerblue
firebrick floralwhite forestgreen fuchsia gainsboro ghostwhite gold goldenrod
gray green greenyellow grey honeydew hotpink indianred indigo ivory khaki
lavender lavenderblush lawngreen lemonchiffon lightblue lightcoral lightcyan
lightgoldenrodyellow lightgray lightgreen lightgrey lightpink lightsalmon
lightseagreen lightskyblue lightslategray lightslategrey lightsteelblue
lightyellow lime limegreen linen magenta maroon mediumaquamarine mediumblue
mediumorchid mediumpurple mediumseagreen mediumslateblue mediumspringgreen
mediumturquoise mediumvioletred midnightblue mintcream mistyrose moccasin
navajowhite navy oldlace olive olivedrab orange orangered orchid palegoldenrod
palegreen paleturquoise palevioletred papayawhip peachpuff peru pink plum
powderblue purple rebeccapurple red rosybrown royalblue saddlebrown salmon
sandybrown seagreen seashell sienna silver skyblue slateblue slategray
slategrey snow springgreen steelblue tan teal thistle tomato turquoise violet
wheat white whitesmoke yellow yellowgreen
""".split()
# A named colour as a whole word inside a declaration value ("color: white;").
NAMED_COLOUR = re.compile(
    r":[^;{}]*?(?<![\w-])(" + "|".join(NAMED_COLOURS) + r")(?![\w-])", re.IGNORECASE
)


def strip_comments(text, suffix):
    """Remove comments so that prose in comments is not checked."""
    text = re.sub(r"/\*.*?\*/", lambda m: "\n" * m.group(0).count("\n"), text, flags=re.S)
    if suffix != ".css":
        text = re.sub(r"(?<!:)//[^\n]*", "", text)
    return text


SLINT_COLOUR = re.compile(r"#[0-9a-fA-F]{3,8}(?![0-9a-zA-Z_])|(?<![0-9a-zA-Z_])(?:rgba?|hsva?)[(]|(?<![0-9a-zA-Z_])Colors[.][a-z]")
SLINT_SIZE_OR_DURATION = re.compile(r"(?<![0-9a-zA-Z_#.-])[0-9]*[.]?[0-9]+(?:px|phx|rem|ms|s)(?![0-9a-zA-Z_])")
SLINT_EASING = re.compile(r"(?<![0-9a-zA-Z_-])cubic-bezier[(]")


def problems(line, suffix):
    found = []
    if suffix == ".slint":
        if SLINT_COLOUR.search(line):
            found.append("colour")
        if SLINT_SIZE_OR_DURATION.search(line):
            found.append("size or duration")
        if SLINT_EASING.search(line):
            found.append("easing curve")
        return found
    if COLOUR_FUNCTION.search(line):
        found.append("colour")
    if SIZE_OR_DURATION.search(line):
        found.append("size or duration")
    if suffix == ".css" and NAMED_COLOUR.search(line):
        found.append("named colour")
    return found


def check_folder(root):
    offenders = []
    for path in sorted(root.rglob("*")):
        if not path.is_file() or SKIP_DIRS.intersection(path.parts):
            continue
        if not path.name.endswith(SOURCE_SUFFIXES) or path.name.endswith(".d.ts"):
            continue
        if path.as_posix().endswith(TOKEN_FILES) or path.name == SLINT_TOKEN_FILE:
            continue
        if any(skip in path.as_posix() for skip in SKIP_PATHS):
            continue
        suffix = path.suffix
        text = strip_comments(path.read_text(encoding="utf-8"), suffix)
        for number, line in enumerate(text.splitlines(), 1):
            kinds = problems(line, suffix)
            if kinds:
                offenders.append("%s:%d: [%s] %s" % (path, number, ", ".join(kinds), line.strip()[:90]))
    return offenders


def main():
    if len(sys.argv) < 2:
        sys.exit(__doc__)
    offenders = []
    checked = []
    for folder in sys.argv[1:]:
        root = Path(folder)
        if not root.is_dir():
            continue
        checked.append(folder)
        offenders.extend(check_folder(root))
    if offenders:
        print("Hard-coded colour, size or duration found. Use a theme token instead:")
        print("\n".join(offenders))
        sys.exit(1)
    print("No hard-coded colours, sizes or durations in", ", ".join(checked) or "(no folders found)")


if __name__ == "__main__":
    main()
