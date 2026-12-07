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

# name: (what the self-check must say, shell.slint parts, manifest changes)
CASES = {
    "good": ("PASSED", {}, {}),
    "covers-ring": ("hidden or covered", {"after": "Rectangle { background: Tokens.color-background.with-alpha(0.92); }"}, {}),
    "faded": ("hidden or covered", {"content": "opacity: 0.3;"}, {}),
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
        expected[name] = says
    (OUT / "expected.json").write_text(json.dumps(expected, indent=4) + "\n", encoding="utf-8", newline="\n")
    print(f"{len(CASES)} packs in {OUT}")


if __name__ == "__main__":
    main()
