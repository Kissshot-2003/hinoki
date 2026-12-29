"""Visual regression tests: regenerate the tracked screenshots headlessly and
compare them against the committed baselines in the repository root.

Metric per image (same as ``tools/screenshot_diff.py``):
  * changed%: share of pixels whose largest RGB channel delta exceeds TOL
  * mean:     mean per-pixel max-channel delta (0..255)
A test fails when changed% > MAX_CHANGED_PCT or mean > MAX_MEAN, and writes an
amplified diff mask plus a side-by-side image to ``HINOKI_DIFF_DIR`` (default
``screenshot-diff/``). Intentional visual changes: re-run the suite with the new
screenshots in ``HINOKI_SHOT_DIR``, then refresh the baselines via
``python tools/screenshot_diff.py <repo root> <shots dir> --update``.
"""
import os
from pathlib import Path

import pytest
from PIL import Image, ImageChops, ImageStat

import hinoki
from hinoki_api import button, col, hex_color, patch, scroll
from hinoki_helpers import (
    PATCH_T5, edit_sequence, edit_ui, new_app, setup_after_t1_t2,
)

ROOT = Path(__file__).resolve().parents[1]
TOL = 16
MAX_CHANGED_PCT = 5.0
MAX_MEAN = 3.0
DIFF_DIR = Path(os.environ.get("HINOKI_DIFF_DIR") or (ROOT / "screenshot-diff"))


def _max_channel_diff(a, b):
    r, g, bl = ImageChops.difference(a, b).split()
    return ImageChops.lighter(ImageChops.lighter(r, g), bl)


def assert_matches_baseline(name, current_path):
    base_path = ROOT / name
    assert base_path.exists(), f"missing baseline: {base_path}"
    assert Path(current_path).exists(), f"missing regenerated screenshot: {current_path}"
    a = Image.open(base_path).convert("RGB")
    b = Image.open(current_path).convert("RGB")
    assert a.size == b.size, f"{name}: size changed {a.size} -> {b.size}"
    m = _max_channel_diff(a, b)
    hist = m.histogram()
    total = a.size[0] * a.size[1]
    changed_pct = sum(hist[TOL + 1:]) * 100.0 / total
    mean = ImageStat.Stat(m).mean[0]
    if changed_pct > MAX_CHANGED_PCT or mean > MAX_MEAN:
        DIFF_DIR.mkdir(parents=True, exist_ok=True)
        m.point(lambda v: 255 if v > TOL else 0).save(DIFF_DIR / name.replace(".png", ".diff.png"))
        side = Image.new("RGB", (a.size[0] * 2, a.size[1]))
        side.paste(a, (0, 0))
        side.paste(b, (a.size[0], 0))
        side.save(DIFF_DIR / name.replace(".png", ".side.png"))
        pytest.fail(
            f"{name}: changed={changed_pct:.3f}% mean={mean:.3f} exceeds "
            f"tol={TOL}, max-changed={MAX_CHANGED_PCT}%, max-mean={MAX_MEAN} "
            f"(diff images in {DIFF_DIR})"
        )
    print(f"[screenshot] {name}: changed={changed_pct:.3f}% mean={mean:.3f} ok")


def _scroll_ui():
    rows = [
        button(
            f"item_{i}", f"Row {i}", height=32, radius=4,
            bg=hex_color("#FF3B30") if i == 19 else hex_color("#216EEA"), fg=hex_color("#FFFFFF"),
        )
        for i in range(20)
    ]
    return (
        col("root", padding=20, gap=12, bg=hex_color("#F4F6FA"))
        .child(
            scroll("list", height=180, width=320, padding=8, gap=8, bg=hex_color("#FFFFFF"), radius=8, children=[])
            .child(*rows)
        )
        .child(button("after_scroll", "外部参照按钮", width=200, bg=hex_color("#22C55E"), fg=hex_color("#FFFFFF")))
    )


def test_main_window_screenshot_matches_baseline(shots_dir):
    # Same state as the old selftest rendered into screenshot.png: the base UI
    # after the t1 (title) and t2 (values/disabled/click) patches.
    app = new_app()
    setup_after_t1_t2(app)
    out = shots_dir / "screenshot.png"
    app.render_png(str(out), 960, 640)
    assert out.stat().st_size > 5000
    assert_matches_baseline("screenshot.png", out)


def test_ime_preedit_screenshot_matches_baseline(shots_dir):
    app = new_app()
    setup_after_t1_t2(app)
    app.apply_patch(PATCH_T5)
    app.set_focus("username")
    app.simulate_ime("enabled")
    app.simulate_ime("preedit", "nan", (0, 3))
    out = shots_dir / "ime_preedit.png"
    app.render_png(str(out), 960, 640)
    assert out.stat().st_size > 5000
    assert_matches_baseline("ime_preedit.png", out)


def test_scroll_top_and_bottom_screenshots_match_baselines(shots_dir):
    sc = hinoki.App()
    sc.set_tree(_scroll_ui().to_json())
    top = shots_dir / "scroll_top.png"
    sc.render_png(str(top), 960, 640)
    assert_matches_baseline("scroll_top.png", top)

    sc.apply_patch(patch("sc-patch", {"op": "set_scroll", "id": "list", "offset": 628}))
    bottom = shots_dir / "scroll_bottom.png"
    sc.render_png(str(bottom), 960, 640)
    assert_matches_baseline("scroll_bottom.png", bottom)


def test_selection_initial_screenshot_matches_baseline(shots_dir):
    ed = hinoki.App()
    ed.set_tree(edit_ui().to_json())
    edit_sequence(ed)
    ed.set_focus("name")
    ed.set_selection("name", 2, 5)
    out = shots_dir / "selection_initial.png"
    ed.render_png(str(out), 960, 640)
    assert_matches_baseline("selection_initial.png", out)
