"""Focused regression tests (P0/P1 fixes and window controls), migrated from
``test_hinoki_regressions.py``. Headless, no window.
"""
import json

from PIL import Image

import hinoki
from hinoki_api import (
    FileDialog, WindowControls, col, hex_color, patch, row,
)
from hinoki_helpers import flatten


def _bounds(tree, nid):
    for n in flatten(tree):
        if n["id"] == nid:
            return n["bounds"]
    raise AssertionError("missing node: " + nid)


def test_overlay_excluded_from_row_flex_gap():
    h = hinoki.App()
    h.set_tree(
        col("vp_root", gap=0).child(
            col("test_root", width=200, height=40, gap=0).child(
                row("r", height=40, gap=10).child(
                    col("a", height=20), col("b", height=20),
                    col("ov", width=30, height=10, overlay=True, anchor=[0, 0, 30, 10]),
                ),
            ),
        ).to_json()
    )
    tr = json.loads(h.dump_tree(False))
    assert _bounds(tr, "a")[2] == 95.0 and _bounds(tr, "b")[2] == 95.0, (
        _bounds(tr, "a"), _bounds(tr, "b"),
    )


def test_overlay_excluded_from_column_gaps():
    h = hinoki.App()
    h.set_tree(
        col("col_root", width=100, height=200, gap=10).child(
            col("c1", height=20), col("c2", height=20),
            col("cov", width=30, height=10, overlay=True, anchor=[0, 0, 30, 10]),
        ).to_json()
    )
    tr = json.loads(h.dump_tree(False))
    assert _bounds(tr, "c1")[1] == 0.0 and _bounds(tr, "c2")[1] == 30.0, (
        _bounds(tr, "c1"), _bounds(tr, "c2"),
    )


def test_overlay_excluded_from_wrap_row_natural_height():
    h = hinoki.App()
    h.set_tree(
        col("wrap_root", width=100, height=200).child(
            row("wr", width=100, gap=10, wrap=True).child(
                col("w1", width=60, height=20), col("w2", width=60, height=20),
                col("wov", width=60, height=10, overlay=True, anchor=[0, 0, 60, 10]),
            ),
        ).to_json()
    )
    tr = json.loads(h.dump_tree(False))
    assert _bounds(tr, "wr")[3] == 50.0, _bounds(tr, "wr")


def test_overlay_excluded_from_grid_cells():
    h = hinoki.App()
    h.set_tree(
        col("grid_root", width=200, height=100, gap=10, columns=2).child(
            col("g1", height=20), col("g2", height=20), col("g3", height=20),
            col("gov", width=10, height=10, overlay=True, anchor=[0, 0, 10, 10]),
        ).to_json()
    )
    tr = json.loads(h.dump_tree(False))
    assert _bounds(tr, "g3")[1] == 30.0, _bounds(tr, "g3")


def test_render_png_dump_tree_inspect_share_one_laid_out_tree(tmp_path):
    h = hinoki.App()
    shot = tmp_path / "_regression_viewport.png"
    h.set_tree(col("vp_root", gap=0).child(col("vp_child", height=10)).to_json())
    assert _bounds(json.loads(h.dump_tree(False)), "vp_child")[2] == 960.0
    h.render_png(str(shot), 1200, 720)
    tr = json.loads(h.dump_tree(False))
    assert _bounds(tr, "vp_root") == [0.0, 0.0, 1200.0, 720.0], _bounds(tr, "vp_root")
    assert _bounds(tr, "vp_child")[2] == 1200.0, _bounds(tr, "vp_child")
    assert "vp_child" in h.inspect(2000, 6)


def test_click_events_expose_count():
    h = hinoki.App()
    h.set_tree(col("vp_root", gap=0).child(col("vp_child", height=10)).to_json())
    h.apply_patch(patch("click-count", {"op": "click", "id": "vp_child", "count": 2}))
    ev = json.loads(h.events())
    assert any(
        e.get("type") == "click" and e.get("id") == "vp_child" and e.get("count") == 2 for e in ev
    ), ev
    h.apply_patch(patch("click-default", {"op": "click", "id": "vp_child"}))
    ev = json.loads(h.events())
    assert any(e.get("type") == "click" and e.get("count") == 1 for e in ev), ev


def test_padding_x_padding_y_axis_overrides():
    h = hinoki.App()
    h.set_tree(
        col("p_root", padding=0, padding_x=10, padding_y=5, gap=0).child(col("p_child", height=10)).to_json()
    )
    tr = json.loads(h.dump_tree(False))
    assert _bounds(tr, "p_child")[:2] == [10.0, 5.0], _bounds(tr, "p_child")


def test_file_dialog_caps_huge_directory(tmp_path):
    for i in range(350):
        (tmp_path / f"f{i:03d}.txt").write_text("x")
    h = hinoki.App()
    h.set_tree(col("root", width=800, height=600).to_json())
    dlg = FileDialog("fd", mode="files", start_dir=str(tmp_path), width=780, height=500)
    dlg.show(h)
    tr = json.loads(h.dump_tree(False))
    ids = [n["id"] for n in flatten(tr)]
    rows = [i for i in ids if i.startswith("fd_row_")]
    assert len(rows) == FileDialog.MAX_ROWS, len(rows)
    assert "fd_more" in ids, "missing truncation notice"
    assert any(
        n["id"] == "fd_status" and "共 350 项" in n.get("label", "") for n in flatten(tr)
    ), "status should count all entries"


def test_window_controls_vector_icons_and_hit_targets(tmp_path):
    wc = WindowControls("win", width=44, height=38, bg="#ECECEC", fg="#111111", close_fg="#B3261E")
    els = {c["id"]: c for c in wc.el().data["children"]}
    assert els["win_min"]["icon"] == "min", els["win_min"]
    assert els["win_max"]["icon"] == "max", els["win_max"]
    assert els["win_close"]["icon"] == "close", els["win_close"]
    assert els["win_close"]["label"] == "关闭", "accessible name kept as text"
    assert els["win_close"]["hover_bg"] == hex_color("#E81123"), els["win_close"]
    assert els["win_close"]["hover_fg"] == hex_color("#FFFFFF"), els["win_close"]
    assert els["win_min"]["hover_bg"] is None, "plain buttons use an adaptive scrim"
    wc_max = WindowControls("wx", width=44, height=38)
    assert {c["id"]: c for c in wc_max.el(maximized=True).data["children"]}["wx_max"]["icon"] == "restore", (
        "maximized state draws the restore icon"
    )

    h = hinoki.App()
    page = col("wc_page", width=300, height=60, padding=0, gap=0, bg=hex_color("#FFFFFF"))
    bar = row("wc_row", width=300, height=38, padding=0, gap=0, bg=hex_color("#FFFFFF"))
    bar.child(col("wc_spacer", height=1))
    bar.child(wc.el())
    page.child(bar)
    h.set_tree(page.to_json())
    tr = json.loads(h.dump_tree(False))
    bmin, bmax, bclose = _bounds(tr, "win_min"), _bounds(tr, "win_max"), _bounds(tr, "win_close")
    assert bmin[2] == 44.0 and bmin[3] == 30.0, bmin  # 4px inset top/bottom
    assert abs(bmin[0] + bmin[2] + 2.0 - bmax[0]) < 0.01, (bmin, bmax)
    assert abs(bmax[0] + bmax[2] + 2.0 - bclose[0]) < 0.01, (bmax, bclose)
    assert abs(bmin[1] + bmin[3] / 2.0 - 19.0) < 0.01, bmin  # centred in title bar
    assert abs((bclose[0] + bclose[2]) - 300.0) < 1.0, bclose  # flush right

    img_path = tmp_path / "_wc_regress.png"
    h.render_png(str(img_path), 300, 60)
    px = Image.open(img_path).convert("RGB").load()
    for nid, bn in (("win_min", bmin), ("win_max", bmax), ("win_close", bclose)):
        x0, y0, w0, h0 = int(bn[0]), int(bn[1]), int(bn[2]), int(bn[3])
        pts = [(x, y) for x in range(x0, x0 + w0) for y in range(y0, y0 + h0) if min(px[x, y]) < 160]
        assert pts, nid + " drew no icon"
        xs = [p[0] for p in pts]
        ys = [p[1] for p in pts]
        cx = (min(xs) + max(xs) + 1) / 2.0
        cy = (min(ys) + max(ys) + 1) / 2.0
        assert abs(cx - (bn[0] + bn[2] / 2.0)) <= 1.0, (nid, cx)
        assert abs(cy - (bn[1] + bn[3] / 2.0)) <= 1.0, (nid, cy)
        assert max(xs) - min(xs) + 1 <= 12, (nid, "icon must be a compact stroke")
        assert max(ys) - min(ys) + 1 <= 12, (nid, "icon must be a compact stroke")
