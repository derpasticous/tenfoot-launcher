"""Writes the packs the self-check must refuse (spike 0.14), one folder each
under bad-packs/. Each is a small working pack with one thing wrong.

usage: python spikes/0.14-shell-packs/make_bad_packs.py
"""
import json
import pathlib

HERE = pathlib.Path(__file__).parent
OUT = HERE / "bad-packs"

BASE = """import { Tokens, Focusable, Label, ShellApi } from "@tenfoot";
%(imports)s
export component Home inherits Rectangle {
    background: Tokens.color-background;
    %(root)s
    content := Rectangle {
        %(content)s
        VerticalLayout {
            padding: Tokens.space-xl;
            spacing: Tokens.space-l;
            alignment: start;
            for rd[r] in ShellApi.rows: HorizontalLayout {
                spacing: Tokens.space-m;
                alignment: start;
                for t[c] in rd.tiles: Focusable {
                    fid: "tile-" + r + "-" + c;
                    label: t.name;
                    radius: Tokens.radius-tile;
                    Rectangle {
                        background: t.face;
                        border-radius: Tokens.radius-tile;
                        Label {
                            text: t.name;
                            color: t.fg;
                        }
                    }
                }
            }
            %(settings)s
        }
    }
    %(after)s
}
"""

SETTINGS = """Focusable {
                fid: "open-settings";
                label: "Settings";
                Label { text: "Settings"; }
            }"""

MANIFEST = {"api": 1, "name": "Bad pack", "author": "Tenfoot tests", "licence": "Same licence as Tenfoot", "version": "0.0.1"}

# Three full-screen SVG pictures, all showing: on the software renderer they are drawn again on
# every frame of a focus move (Tall List's first version was this slow).
SLOW = """%s
    for i in 3: Image {
        width: parent.width;
        height: parent.height;
        source: @image-url("backdrop.svg");
        image-fit: cover;
        opacity: 0.4;
    }"""

BACKDROP = """<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1920 1080" width="1920" height="1080">
  <defs>
    <linearGradient id="sky" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0" stop-color="#1b1033"/>
      <stop offset="1" stop-color="#a2466b"/>
    </linearGradient>
    <radialGradient id="glow" cx="0.5" cy="0.5" r="0.5">
      <stop offset="0" stop-color="#ffcf8a" stop-opacity="0.55"/>
      <stop offset="1" stop-color="#ffcf8a" stop-opacity="0"/>
    </radialGradient>
  </defs>
  <rect width="1920" height="1080" fill="url(#sky)"/>
  <circle cx="1460" cy="430" r="260" fill="url(#glow)"/>
  <path d="M0 700 C 240 610 420 640 640 690 S 1060 600 1300 640 S 1700 700 1920 620 L 1920 1080 L 0 1080 Z" fill="#5a2b5e"/>
  <path d="M0 800 C 300 720 520 760 760 800 S 1180 740 1440 780 S 1760 840 1920 770 L 1920 1080 L 0 1080 Z" fill="#3a1d47"/>
</svg>
"""

# name: (what the self-check must say, shell.slint parts, manifest changes)
# The core draws the focus ring over the pack, so packs that cover, fade or hide their own ring
# pass: tests/packs_runtime.rs checks that the core's ring shows on them.
CASES = {
    "good": ("PASSED", {}, {}),
    "covers-ring": ("PASSED", {"after": "Rectangle { background: Tokens.color-background.with-alpha(0.92); }"}, {}),
    "faded": ("PASSED", {"content": "opacity: 0.3;"}, {}),
    # Hides everything only once the focus is past the first column: a check that looked only at
    # the first item would miss it.
    "hides-ring-sometimes": (
        "PASSED",
        {"after": "Rectangle { background: Tokens.color-background; opacity: ShellApi.focused-col >= 1 ? 1 : 0; }"},
        {},
    ),
    "slow-pictures": ("speed:", {"after": SLOW % ""}, {}),
    "transparent": ("no focusable items", {"content": "opacity: 0;"}, {}),
    "no-settings": ("open-settings", {"settings": ""}, {}),
    "escapes-folder": ("inside the pack", {"after": 'Image { source: @image-url("../good/missing.png"); }'}, {}),
    "imports-outside": ("only .slint files inside the pack", {"imports": 'import { Other } from "../good/shell.slint";'}, {}),
    "steals-clicks": ("uses TouchArea", {"after": "TouchArea { }"}, {}),
    "hides-ring-colour": ("writes Tokens.color-focus", {"root": "init => { Tokens.color-focus = transparent; }"}, {}),
    "endless-motion": ("uses animation-tick", {"after": "Rectangle { x: Math.mod(animation-tick() / 1ms, 100) * 1px; }"}, {}),
    "compile-error": ("error", {"after": "Rectangle { background: ; }"}, {}),
    "newer-api": ("needs a newer Tenfoot", {}, {"api": 9}),
    "undeclared-setting": ("PackSettings", {}, {"settings": [{"id": "accent", "label": "Accent", "type": "color", "default": "#123456"}]}),
}


def main():
    expected = {}
    for name, (says, parts, manifest_changes) in CASES.items():
        folder = OUT / name
        folder.mkdir(parents=True, exist_ok=True)
        values = {"imports": "", "root": "", "content": "", "settings": SETTINGS, "after": ""}
        values.update(parts)
        (folder / "shell.slint").write_text(BASE % values, encoding="utf-8", newline="\n")
        manifest = dict(MANIFEST, name=f"Bad pack: {name}", **manifest_changes)
        (folder / "pack.json").write_text(json.dumps(manifest, indent=4) + "\n", encoding="utf-8", newline="\n")
        if "backdrop.svg" in values["after"]:
            (folder / "backdrop.svg").write_text(BACKDROP, encoding="utf-8", newline="\n")
        expected[name] = says
    (OUT / "expected.json").write_text(json.dumps(expected, indent=4) + "\n", encoding="utf-8", newline="\n")
    print(f"{len(CASES)} packs in {OUT}")


if __name__ == "__main__":
    main()
