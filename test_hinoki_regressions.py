"""Focused regression tests for Hinoki P0/P1 fixes (headless, no window).

Run: python -X utf8 test_hinoki_regressions.py
"""
import json
import os

import hinoki
from hinoki_api import col, patch, row


def flatten(node):
    yield node
    for c in node.get("children", []):
        yield from flatten(c)


def bounds(tree, nid):
    for n in flatten(tree):
        if n["id"] == nid:
            return n["bounds"]
    raise AssertionError("missing node: " + nid)


def main():
    h = hinoki.App()

    # P0 #1: overlay must not consume flex gap in a row
    h.set_tree(col("vp_root", gap=0).child(
        col("test_root", width=200, height=40, gap=0).child(
            row("r", height=40, gap=10).child(
                col("a", height=20), col("b", height=20),
                col("ov", width=30, height=10, overlay=True, anchor=[0, 0, 30, 10]),
            ),
        ),
    ).to_json())
    tr = json.loads(h.dump_tree(False))
    assert bounds(tr, "a")[2] == 95.0 and bounds(tr, "b")[2] == 95.0, (
        bounds(tr, "a"), bounds(tr, "b"))
    print("[PASS] overlay excluded from row flex gap")

    # P0 #1: overlay must not inflate scroll/content_height or column gaps
    h.set_tree(col("col_root", width=100, height=200, gap=10).child(
        col("c1", height=20), col("c2", height=20),
        col("cov", width=30, height=10, overlay=True, anchor=[0, 0, 30, 10]),
    ).to_json())
    tr = json.loads(h.dump_tree(False))
    assert bounds(tr, "c1")[1] == 0.0 and bounds(tr, "c2")[1] == 30.0, (
        bounds(tr, "c1"), bounds(tr, "c2"))
    print("[PASS] overlay excluded from column gaps")

    # P0 #2: overlay must not add a wrap line to natural height
    h.set_tree(col("wrap_root", width=100, height=200).child(
        row("wr", width=100, gap=10, wrap=True).child(
            col("w1", width=60, height=20), col("w2", width=60, height=20),
            col("wov", width=60, height=10, overlay=True, anchor=[0, 0, 60, 10]),
        ),
    ).to_json())
    tr = json.loads(h.dump_tree(False))
    assert bounds(tr, "wr")[3] == 50.0, bounds(tr, "wr")
    print("[PASS] overlay excluded from wrap row natural height")

    # P0 #1: overlay must not take a grid cell
    h.set_tree(col("grid_root", width=200, height=100, gap=10, columns=2).child(
        col("g1", height=20), col("g2", height=20), col("g3", height=20),
        col("gov", width=10, height=10, overlay=True, anchor=[0, 0, 10, 10]),
    ).to_json())
    tr = json.loads(h.dump_tree(False))
    assert bounds(tr, "g3")[1] == 30.0, bounds(tr, "g3")
    print("[PASS] overlay excluded from grid cells")

    # P0 #3: render_png / dump_tree / inspect share the same laid-out tree
    shot = os.path.join(os.path.dirname(os.path.abspath(__file__)), "_regression_viewport.png")
    h.set_tree(col("vp_root", gap=0).child(col("vp_child", height=10)).to_json())
    assert bounds(json.loads(h.dump_tree(False)), "vp_child")[2] == 960.0
    h.render_png(shot, 1200, 720)
    os.remove(shot)
    tr = json.loads(h.dump_tree(False))
    assert bounds(tr, "vp_root") == [0.0, 0.0, 1200.0, 720.0], bounds(tr, "vp_root")
    assert bounds(tr, "vp_child")[2] == 1200.0, bounds(tr, "vp_child")
    assert "vp_child" in h.inspect(2000, 6)
    print("[PASS] render_png / dump_tree / inspect share one laid-out tree")

    # P1 #4: click events expose click count
    h.apply_patch(patch("click-count", {"op": "click", "id": "vp_child", "count": 2}))
    ev = json.loads(h.events())
    assert any(e.get("type") == "click" and e.get("id") == "vp_child" and e.get("count") == 2
               for e in ev), ev
    h.apply_patch(patch("click-default", {"op": "click", "id": "vp_child"}))
    ev = json.loads(h.events())
    assert any(e.get("type") == "click" and e.get("count") == 1 for e in ev), ev
    print("[PASS] click events expose count (double/triple click ready)")

    # P1 #5: axis padding overrides
    h.set_tree(col("p_root", padding=0, padding_x=10, padding_y=5, gap=0).child(
        col("p_child", height=10)).to_json())
    tr = json.loads(h.dump_tree(False))
    assert bounds(tr, "p_child")[:2] == [10.0, 5.0], bounds(tr, "p_child")
    print("[PASS] padding_x / padding_y axis overrides")

    # P1 #6: FileDialog caps huge directories (prevents multi-second freezes)
    import shutil
    import tempfile
    from hinoki_api import FileDialog

    tmp = tempfile.mkdtemp(prefix="hinoki_fd_")
    try:
        for i in range(350):
            with open(os.path.join(tmp, f"f{i:03d}.txt"), "w") as fh:
                fh.write("x")
        h.set_tree(col("root", width=800, height=600).to_json())
        dlg = FileDialog("fd", mode="files", start_dir=tmp, width=780, height=500)
        dlg.show(h)
        tr = json.loads(h.dump_tree(False))
        ids = [n["id"] for n in flatten(tr)]
        rows = [i for i in ids if i.startswith("fd_row_")]
        assert len(rows) == FileDialog.MAX_ROWS, len(rows)
        assert "fd_more" in ids, "missing truncation notice"
        assert any(n["id"] == "fd_status" and "共 350 项" in n.get("label", "")
                   for n in flatten(tr)), "status should count all entries"
    finally:
        shutil.rmtree(tmp, ignore_errors=True)
    print("[PASS] FileDialog caps huge directory rendering")

    # P1 #7: WindowControls — vector icons centred in separated hit targets
    from hinoki_api import WindowControls, hex_color

    wc = WindowControls("win", width=44, height=38, bg="#ECECEC", fg="#111111",
                        close_fg="#B3261E")
    els = {c["id"]: c for c in wc.el().data["children"]}
    assert els["win_min"]["icon"] == "min", els["win_min"]
    assert els["win_max"]["icon"] == "max", els["win_max"]
    assert els["win_close"]["icon"] == "close", els["win_close"]
    assert els["win_close"]["label"] == "关闭", "accessible name kept as text"
    assert els["win_close"]["hover_bg"] == hex_color("#E81123"), els["win_close"]
    assert els["win_close"]["hover_fg"] == hex_color("#FFFFFF"), els["win_close"]
    assert els["win_min"]["hover_bg"] is None, "plain buttons use an adaptive scrim"
    wc_max = WindowControls("wx", width=44, height=38)
    assert {c["id"]: c for c in wc_max.el(maximized=True).data["children"]}[
        "wx_max"]["icon"] == "restore", "maximized state draws the restore icon"

    page = col("wc_page", width=300, height=60, padding=0, gap=0, bg=hex_color("#FFFFFF"))
    bar = row("wc_row", width=300, height=38, padding=0, gap=0, bg=hex_color("#FFFFFF"))
    bar.child(col("wc_spacer", height=1))
    bar.child(wc.el())
    page.child(bar)
    h.set_tree(page.to_json())
    tr = json.loads(h.dump_tree(False))
    bmin, bmax, bclose = bounds(tr, "win_min"), bounds(tr, "win_max"), bounds(tr, "win_close")
    assert bmin[2] == 44.0 and bmin[3] == 30.0, bmin          # 4px inset top/bottom
    assert abs(bmin[0] + bmin[2] + 2.0 - bmax[0]) < 0.01, (bmin, bmax)
    assert abs(bmax[0] + bmax[2] + 2.0 - bclose[0]) < 0.01, (bmax, bclose)
    assert abs(bmin[1] + bmin[3] / 2.0 - 19.0) < 0.01, bmin    # centred in title bar
    assert abs((bclose[0] + bclose[2]) - 300.0) < 1.0, bclose  # flush right

    img_path = "_wc_regress.png"
    h.render_png(img_path, 300, 60)
    try:
        from PIL import Image

        px = Image.open(img_path).convert("RGB").load()
        for nid, bn in (("win_min", bmin), ("win_max", bmax), ("win_close", bclose)):
            x0, y0, w0, h0 = int(bn[0]), int(bn[1]), int(bn[2]), int(bn[3])
            pts = [(x, y) for x in range(x0, x0 + w0) for y in range(y0, y0 + h0)
                   if min(px[x, y]) < 160]
            assert pts, nid + " drew no icon"
            xs = [p[0] for p in pts]
            ys = [p[1] for p in pts]
            cx = (min(xs) + max(xs) + 1) / 2.0
            cy = (min(ys) + max(ys) + 1) / 2.0
            assert abs(cx - (bn[0] + bn[2] / 2.0)) <= 1.0, (nid, cx)
            assert abs(cy - (bn[1] + bn[3] / 2.0)) <= 1.0, (nid, cy)
            assert max(xs) - min(xs) + 1 <= 12, (nid, "icon must be a compact stroke")
            assert max(ys) - min(ys) + 1 <= 12, (nid, "icon must be a compact stroke")
    finally:
        if os.path.exists(img_path):
            os.remove(img_path)
    print("[PASS] WindowControls vector icons, separated hit targets and hover styles")

    print("\nALL REGRESSIONS PASS")


if __name__ == "__main__":
    main()
