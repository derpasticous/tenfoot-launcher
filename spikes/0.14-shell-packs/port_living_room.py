"""Copies the built-in Living Room screen into a shell pack (spike 0.14).

usage: python port_living_room.py <launcher/slint dir> <pack dir>
The pack is a copy: the built-in screen is not changed. Every replacement must match exactly
once, so a change to the built-in screen that the port does not know stops it with a message.
"""
import pathlib
import shutil
import sys

src = pathlib.Path(sys.argv[1])
dst = pathlib.Path(sys.argv[2])
dst.mkdir(parents=True, exist_ok=True)

screen = (src / "ui/screens/living-room/screen.slint").read_text(encoding="utf-8")
tokens = (src / "ui/screens/living-room/tokens.slint").read_text(encoding="utf-8")
pack_style = (src / "ui/core/pack.slint").read_text(encoding="utf-8")


def replace(text, old, new, count=1):
    if text.count(old) != count:
        raise SystemExit(f"expected {count}x {old[:60]!r}, found {text.count(old)}")
    return text.replace(old, new)


# ----- shell.slint -----
head_end = screen.index('import { Tokens } from "../../tokens.slint";')
screen = screen[head_end:]
screen = replace(
    screen,
    '''import { Tokens } from "../../tokens.slint";
import { Focusable, Glide, Fade } from "../../core/focus.slint";
import { Label } from "../../core/widgets.slint";
import { HomeData, Nav, TileData, RowData, DayData } from "../../core/data.slint";
import { PackStyle, PartStyle } from "../../core/pack.slint";
import { LivingRoomTokens } from "tokens.slint";

export { LivingRoomTokens }
''',
    '''import { Tokens, Focusable, Glide, Fade, Label, HomeData, TileData, RowData, DayData, ShellApi } from "@tenfoot";
import { PackStyle, PartStyle } from "pack-style.slint";
import { LivingRoomTokens, PackSettings } from "tokens.slint";

export { PackSettings }
''',
)
state_start = screen.index("export global LivingRoomState {")
state_end = screen.index("}\n", state_start) + 2
screen = (
    screen[:state_start]
    + '''// What the built-in screen's Rust module (src/screens/living_room/mod.rs)
// set, here bound to the core's ShellApi: a pack runs no code of its own.
global LivingRoomState {
    out property <[RowData]> rows: ShellApi.rows;
    // -1 = the header (Settings, the network chip), 0.. = a row.
    out property <int> active-row: ShellApi.focused == "open-settings" || ShellApi.focused == "open-network" ? -1 : ShellApi.last-row;
    out property <int> active-col: ShellApi.last-col;
    out property <string> credit: ShellApi.weather-credit;
    out property <string> weather-label: ShellApi.weather-label;
    // The prepared focus shadow (plan §6.4 rule 4).
    out property <image> focus-shadow: @image-url("focus-shadow.png");
}
'''
    + screen[state_end:]
)
screen = replace(screen, '"living-room-settings"', '"open-settings"')
screen = replace(screen, '"living-room-network"', '"open-network"')
screen = replace(screen, "export component LivingRoomScreen inherits Rectangle {", "export component Home inherits Rectangle {")
screen = replace(
    screen,
    '''    // The notice sits above the first dock here, so the core's overlay stays hidden.
    init => {
        Nav.notice-in-screen = true;
    }
''',
    "",
)
notice_start = screen.index("    // A message from the launcher")
screen = screen[:notice_start].rstrip() + "\n}\n"
# The weather card sits in a widget slot the viewer can empty (pack.json "slots").
screen = replace(screen, "            width: max(self.preferred-width, weather.width);\n", "            width: self.preferred-width;\n")
screen = replace(
    screen,
    "                weather := WeatherCard { }\n",
    '                if PackSettings.header-right == "weather": WeatherCard { }\n',
)
if "Nav." in screen:
    raise SystemExit("the screen still uses Nav, which packs cannot reach")
header = '''// Living Room as a shell pack (spike 0.14): a copy of the built-in screen
// (launcher/slint/ui/screens/living-room/screen.slint) that reaches the core
// only through "@tenfoot". Changes from the built-in screen:
// - LivingRoomState is bound to ShellApi instead of being set from Rust;
// - the Settings button's id is the API's "open-settings", the network
//   chip's "open-network";
// - the core draws the notice (a pack cannot hide it), so the screen's own
//   notice is gone;
// - the weather card sits in the "header-right" widget slot;
// - the pack style sheet (pack-style.slint) is a local copy with nothing set.
// Like the built-in screen it slides its rows in a Glide and fades its header
// in a Fade ("@tenfoot"), so fast presses end where slow presses do.
//
// Focus ids: "open-settings", "open-network" and "tile-<row>-<col>" (rows of
// ShellApi.rows).

'''
(dst / "shell.slint").write_text(header + screen, encoding="utf-8", newline="\n")

# ----- tokens.slint -----
tokens = replace(tokens, 'import { Tokens } from "../../tokens.slint";', 'import { Tokens } from "@tenfoot";')
tokens = replace(tokens, "    in property <float> dock-top-rem: 26;", "    in property <float> dock-top-rem: PackSettings.dock-top;")
tokens = replace(tokens, "    in property <float> tile-height-rem: 9.2;", "    in property <float> tile-height-rem: PackSettings.tile-height;")
tokens = replace(tokens, "    in property <float> tile-width-rem: 17.6;", "    in property <float> tile-width-rem: PackSettings.tile-width;")
tokens = replace(tokens, "    in property <color> running: #8ef0b0;", "    in property <color> running: PackSettings.running;")
tokens = replace(
    tokens,
    "export global LivingRoomTokens {",
    '''// The pack's own settings (pack.json "settings" and "slots"): Tenfoot checks
// the values against pack.json and sets them; Themes could show them.
export global PackSettings {
    in property <float> tile-width: 17.6;
    in property <float> tile-height: 9.2;
    in property <float> dock-top: 26;
    in property <color> running: #8ef0b0;
    in property <string> header-right: "weather";
}

export global LivingRoomTokens {''',
)
tokens = "// Copied from launcher/slint/ui/screens/living-room/tokens.slint (spike 0.14).\n" + tokens
(dst / "tokens.slint").write_text(tokens, encoding="utf-8", newline="\n")

# ----- pack-style.slint -----
pack_style = "// Copied from launcher/slint/ui/core/pack.slint: nothing is set, so the skin's look holds.\n" + pack_style
(dst / "pack-style.slint").write_text(pack_style, encoding="utf-8", newline="\n")

shutil.copyfile(src / "ui/screens/living-room/focus-shadow.png", dst / "focus-shadow.png")
print("ported to", dst)
