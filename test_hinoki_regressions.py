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

    print("\nALL REGRESSIONS PASS")


if __name__ == "__main__":
    main()
