"""Compare the Slint screenshots with the last good set.

    python -I scripts/compare_shots.py            report what changed
    python -I scripts/compare_shots.py --accept   make the current pictures the good set

The pictures come from the Slint tests (shots/slint). The good set lives in
shots/baseline (not committed, like every picture in shots/). A picture counts
as changed when more than 0.1 % of its pixels differ by more than a small step,
so the clock's minutes and font smoothing don't trip it. Changed pictures get a
diff image in shots/diff with the changed pixels in magenta.

Exit code: 0 when nothing changed (or when accepting), 1 when something did.
"""

import shutil
import sys
from pathlib import Path

from PIL import Image, ImageChops

ROOT = Path(__file__).resolve().parent.parent
CURRENT = ROOT / "shots" / "slint"
BASELINE = ROOT / "shots" / "baseline"
DIFF = ROOT / "shots" / "diff"
STEP = 24  # Per-channel difference that counts as a changed pixel (of 255).
SHARE = 0.001  # Share of changed pixels that makes a picture "changed".


def pictures(folder: Path) -> dict[str, Path]:
    return {p.relative_to(folder).as_posix(): p for p in folder.rglob("*.png")}


def changed_share(a: Path, b: Path, out: Path) -> float:
    with Image.open(a) as ia, Image.open(b) as ib:
        ia, ib = ia.convert("RGB"), ib.convert("RGB")
        if ia.size != ib.size:
            return 1.0
        mask = ImageChops.difference(ia, ib).convert("L").point(lambda v: 255 if v > STEP else 0)
        bad = mask.histogram()[255]
        share = bad / (ia.size[0] * ia.size[1])
        if share > SHARE:
            out.parent.mkdir(parents=True, exist_ok=True)
            shown = Image.blend(ib, Image.new("RGB", ib.size, "black"), 0.6)
            shown.paste(Image.new("RGB", ib.size, (255, 0, 255)), mask=mask)
            shown.save(out)
        return share


def main() -> int:
    if not CURRENT.is_dir():
        print(f"MISSING: {CURRENT}  How to fix: run the Slint picture tests first.")
        return 1
    if "--accept" in sys.argv:
        shutil.rmtree(BASELINE, ignore_errors=True)
        shutil.copytree(CURRENT, BASELINE)
        print(f"{len(pictures(BASELINE))} pictures are now the good set.")
        return 0
    if not BASELINE.is_dir():
        print("No good set yet. Look at the pictures, then run with --accept.")
        return 0

    now, before = pictures(CURRENT), pictures(BASELINE)
    shutil.rmtree(DIFF, ignore_errors=True)
    changed = []
    for name in sorted(now.keys() & before.keys()):
        share = changed_share(before[name], now[name], DIFF / name)
        if share > SHARE:
            changed.append((name, share))
    new = sorted(now.keys() - before.keys())
    gone = sorted(before.keys() - now.keys())

    for name, share in changed:
        print(f"changed  {name}  ({share:.1%} of pixels)")
    for name in new:
        print(f"new      {name}")
    for name in gone:
        print(f"gone     {name}")
    same = len(now.keys() & before.keys()) - len(changed)
    print(f"{same} same, {len(changed)} changed, {len(new)} new, {len(gone)} gone.")
    if changed:
        print(f"Diff pictures: {DIFF}")
    return 1 if changed or gone else 0


if __name__ == "__main__":
    sys.exit(main())
