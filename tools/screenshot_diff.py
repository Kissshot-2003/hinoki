"""Compare regenerated headless screenshots against committed baselines.

The selftest overwrites a handful of tracked PNGs in the repo root
(``screenshot.png``, ``ime_preedit.png``, ``scroll_top.png``,
``scroll_bottom.png``, ``selection_initial.png``). CI snapshots those tracked
files before running the selftest, then calls this script to flag rendering
regressions that slip past the loose pixel-count asserts inside selftest.

Usage:
  python tools/screenshot_diff.py BASELINE_DIR CURRENT_DIR
        [--max-changed 5.0] [--max-mean 3.0] [--tol 16]
        [--diff-dir screenshot-diff] [--update]

Metrics per image:
  * changed%: share of pixels whose largest RGB channel delta exceeds --tol
  * mean:     mean per-pixel max-channel delta (0..255 scale)

The command exits non-zero when any image exceeds --max-changed or
--max-mean, or when a baseline is missing in CURRENT_DIR or changed size.
``--update`` copies CURRENT_DIR images over BASELINE_DIR instead (use it to
refresh baselines after an intentional visual change).

Note: baselines are produced on the maintainer's machine; machines with a
different font fallback (e.g. a CI runner without CJK fonts) may legitimately
drift beyond the default thresholds - inspect ``--diff-dir`` output first.
"""
import argparse
import os
import shutil
import sys

from PIL import Image, ImageChops, ImageStat

# Tracked screenshots written by selftest.py.
DEFAULT_NAMES = [
    "screenshot.png",
    "ime_preedit.png",
    "scroll_top.png",
    "scroll_bottom.png",
    "selection_initial.png",
]


def max_channel_diff(a, b):
    """Per-pixel largest RGB channel difference as an 8-bit grayscale image."""
    r, g, bl = ImageChops.difference(a, b).split()
    return ImageChops.lighter(ImageChops.lighter(r, g), bl)


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("baseline_dir")
    ap.add_argument("current_dir")
    ap.add_argument("--names", nargs="*", default=DEFAULT_NAMES)
    ap.add_argument("--tol", type=int, default=16,
                    help="channel delta above which a pixel counts as changed (default 16)")
    ap.add_argument("--max-changed", type=float, default=5.0,
                    help="max allowed share of changed pixels in percent (default 5.0)")
    ap.add_argument("--max-mean", type=float, default=3.0,
                    help="max allowed mean per-pixel max-channel delta (default 3.0)")
    ap.add_argument("--diff-dir", default="screenshot-diff",
                    help="where to write amplified diff images (default screenshot-diff)")
    ap.add_argument("--update", action="store_true",
                    help="copy CURRENT_DIR images over BASELINE_DIR and exit")
    args = ap.parse_args()

    if args.update:
        for name in args.names:
            src = os.path.join(args.current_dir, name)
            if not os.path.exists(src):
                print(f"[update] missing current image: {src}")
                return 1
            shutil.copyfile(src, os.path.join(args.baseline_dir, name))
            print(f"[update] refreshed baseline: {name}")
        return 0

    os.makedirs(args.diff_dir, exist_ok=True)
    failures = 0
    print(f"{'image':24s} {'size':11s} {'changed%':>9s} {'mean':>7s}  verdict")
    for name in args.names:
        base_path = os.path.join(args.baseline_dir, name)
        cur_path = os.path.join(args.current_dir, name)
        if not os.path.exists(base_path):
            print(f"{name:24s} {'-':11s} {'-':>9s} {'-':>7s}  MISSING BASELINE")
            failures += 1
            continue
        if not os.path.exists(cur_path):
            print(f"{name:24s} {'-':11s} {'-':>9s} {'-':>7s}  MISSING CURRENT")
            failures += 1
            continue
        a = Image.open(base_path).convert("RGB")
        b = Image.open(cur_path).convert("RGB")
        if a.size != b.size:
            print(f"{name:24s} {str(a.size):11s} {str(b.size):11s}  SIZE MISMATCH")
            failures += 1
            continue
        m = max_channel_diff(a, b)
        hist = m.histogram()
        total = a.size[0] * a.size[1]
        changed = sum(hist[args.tol + 1:])
        changed_pct = changed * 100.0 / total
        mean = ImageStat.Stat(m).mean[0]
        bad = changed_pct > args.max_changed or mean > args.max_mean
        verdict = "FAIL" if bad else "ok"
        if bad:
            failures += 1
            # Amplified diff (changed pixels only) for artifact inspection.
            mask = m.point(lambda v: 255 if v > args.tol else 0)
            mask.save(os.path.join(args.diff_dir, name.replace(".png", ".diff.png")))
            side = Image.new("RGB", (a.size[0] * 2, a.size[1]))
            side.paste(a, (0, 0))
            side.paste(b, (a.size[0], 0))
            side.save(os.path.join(args.diff_dir, name.replace(".png", ".side.png")))
        print(f"{name:24s} {a.size[0]}x{a.size[1]:<7d} {changed_pct:9.3f} {mean:7.3f}  {verdict}")

    if failures:
        print(f"\nFAIL: {failures} screenshot(s) outside tolerance "
              f"(tol={args.tol}, max-changed={args.max_changed}%, max-mean={args.max_mean}). "
              f"Diffs written to {args.diff_dir}/. "
              f"If the change is intentional, refresh baselines with --update.")
        return 1
    print(f"\nPASS: all {len(args.names)} screenshots within tolerance "
          f"(tol={args.tol}, max-changed={args.max_changed}%, max-mean={args.max_mean})")
    return 0


if __name__ == "__main__":
    sys.exit(main())
