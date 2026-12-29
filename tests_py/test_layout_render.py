"""Scroll/virtualization/overlay layout, CPU rasterizer pixel checks, layout stamp."""
import json

from PIL import Image

import hinoki
from hinoki_api import (
    button, col, hex_color, img, menu, modal, patch, row, scroll, sparkline, text, textarea,
)
from hinoki_helpers import ax_nodes, flatten, semantic


def test_shape_cache_eviction_keeps_pixels_identical(tmp_path):
    ch = hinoki.App()
    ch.set_tree(
        col("root", padding=8, gap=0)
        .child(*[text(f"t{i:04d}", f"项{i}号 标签{i % 7}") for i in range(1150)])
        .to_json()
    )
    a, b = tmp_path / "cache_lru_a.png", tmp_path / "cache_lru_b.png"
    ch.render_png(str(a), 640, 480)
    ch.render_png(str(b), 640, 480)
    assert a.read_bytes() == b.read_bytes(), "evicted/re-shaped labels must render identically"


def _item_y(app, i):
    for n in flatten(json.loads(app.dump_tree(True))):
        if n["id"] == f"item_{i}":
            return n["bounds"][1], n["bounds"]
    raise AssertionError(f"item_{i} missing from semantic tree")


def test_scroll_container_layout_clamp_culling_and_ax_actions(tmp_path):
    sc = hinoki.App()
    rows = [
        button(
            f"item_{i}", f"Row {i}", height=32, radius=4,
            bg=hex_color("#FF3B30") if i == 19 else hex_color("#216EEA"), fg=hex_color("#FFFFFF"),
        )
        for i in range(20)
    ]
    body = (
        col("root", padding=20, gap=12, bg=hex_color("#F4F6FA"))
        .child(
            scroll("list", height=180, width=320, padding=8, gap=8, bg=hex_color("#FFFFFF"), radius=8, children=[])
            .child(*rows)
        )
        .child(button("after_scroll", "外部参照按钮", width=200, bg=hex_color("#22C55E"), fg=hex_color("#FFFFFF")))
    )
    sc.set_tree(body.to_json())
    t0 = json.loads(sc.dump_tree(True))
    sl = t0["children"][0]
    assert sl["role"] == "scroll" and sl["scroll_y"] == 0.0 and sl["scroll_max"] > 400, sl
    # content = 20*32 + 19*8 = 792; inner_h = 180 - 16 = 164 -> max = 628
    assert abs(sl["content_height"] - 792.0) < 0.1 and abs(sl["scroll_max"] - 628.0) < 0.1, sl

    y0_first, _ = _item_y(sc, 0)
    sc.scroll_to("list", 300)
    y1_first, _ = _item_y(sc, 0)
    assert abs((y0_first - y1_first) - 300.0) < 0.01, (y0_first, y1_first)
    assert abs(json.loads(sc.dump_tree(True))["children"][0]["scroll_y"] - 300.0) < 0.01
    sc.scroll_to("list", 99999)
    sl_top = json.loads(sc.dump_tree(True))["children"][0]
    assert sl_top["scroll_y"] == sl_top["scroll_max"], sl_top["scroll_y"]
    sc.scroll_by("list", -1000)
    assert json.loads(sc.dump_tree(True))["children"][0]["scroll_y"] == 0.0

    sc.ensure_visible("item_19")
    _, b19_vis = _item_y(sc, 19)
    sl_now = json.loads(sc.dump_tree(True))["children"][0]
    assert b19_vis[1] >= sl_now["bounds"][1]
    assert b19_vis[1] + b19_vis[3] <= sl_now["bounds"][1] + sl_now["bounds"][3] + 0.5
    sc.ensure_visible("item_0")
    assert json.loads(sc.dump_tree(True))["children"][0]["scroll_y"] == 0.0

    # Clip verification: at scroll_y=0 item_19 is culled, its red pixels never leak below container
    top_png, bot_png = tmp_path / "scroll_top.png", tmp_path / "scroll_bottom.png"
    sc.render_png(str(top_png), 960, 640)
    sc.apply_patch(patch("sc-patch", {"op": "set_scroll", "id": "list", "offset": 628}))
    sc.render_png(str(bot_png), 960, 640)
    px_top = Image.open(top_png).convert("RGB").load()
    px_bot = Image.open(bot_png).convert("RGB").load()
    # Below the scroll viewport (y=200..220) the root background (#F4F6FA) must be untouched by red item_19
    for yy in range(202, 218):
        r, g, b = px_top[280, yy]
        assert r > 230 and g > 230, (yy, (r, g, b))
    # Bottom of scroll container shows red item_19 after scrolling to bottom
    found_red = any(
        px_bot[xx, yy][0] > 200 and px_bot[xx, yy][1] < 110
        for yy in range(150, 200) for xx in range(40, 300, 8)
    )
    assert found_red, "scrolled content item_19 not painted inside viewport"

    # AccessKit ScrollView projection + ScrollUp/ScrollDown/SetScrollOffset/ScrollIntoView
    sc.scroll_to("list", 0)
    ax_sc = ax_nodes(sc)
    assert ax_sc["list"]["role"] == "ScrollView" and ax_sc["list"]["scroll_y_max"] == 628.0
    assert "ScrollDown" in ax_sc["list"]["actions"] and "SetScrollOffset" in ax_sc["list"]["actions"]
    assert "ScrollIntoView" in ax_sc["item_19"]["actions"]
    sc.simulate_ax_action("scroll_down", "list")
    assert json.loads(sc.dump_tree(True))["children"][0]["scroll_y"] == 48.0
    sc.simulate_ax_action("set_scroll_offset", "list", "200")
    assert json.loads(sc.dump_tree(True))["children"][0]["scroll_y"] == 200.0
    sc.simulate_ax_action("scroll_into_view", "item_19")
    assert json.loads(sc.dump_tree(True))["children"][0]["scroll_y"] > 500.0


def test_node_level_virtualization_and_ensure_visible():
    vz = hinoki.App()
    rows_ui = [col(f"row_{i}", height=20).child(text(f"t_{i}", f"Item {i}")) for i in range(50)]
    vz.set_tree(
        col("root", padding=10)
        .child(scroll("list", height=100, width=300, cull=True).child(*rows_ui))
        .to_json()
    )

    def rows_of(sem):
        return {c["id"]: c for c in sem["children"][0]["children"]}

    rows = rows_of(json.loads(vz.dump_tree(False)))
    assert "children" in rows["row_0"] and rows["row_0"].get("culled") is None, rows["row_0"]
    assert rows["row_49"].get("culled") is True and "children" not in rows["row_49"], rows["row_49"]
    assert rows["row_49"]["bounds"][1] > 100.0
    # scroll to the end: tail un-culled, head culled
    vz.scroll_to("list", 99999)
    rows = rows_of(json.loads(vz.dump_tree(False)))
    assert rows["row_0"].get("culled") is True, rows["row_0"]
    assert "children" in rows["row_49"] and rows["row_49"].get("culled") is None
    # ensure_visible forces a full pass so an off-screen target still works
    vz.scroll_to("list", 0)
    vz.ensure_visible("row_40")
    rows = rows_of(json.loads(vz.dump_tree(False)))
    assert "children" in rows["row_40"], rows["row_40"]
    # AX projection prunes culled subtrees exactly like the semantic tree
    ax_v = ax_nodes(vz)
    sem_v = semantic(vz)
    assert set(ax_v) == set(sem_v), (set(ax_v) ^ set(sem_v))


def test_overlay_layer_placement_hit_test_priority_and_backdrop():
    ov = hinoki.App()
    ov.set_tree(
        col("root", padding=10, gap=6)
        .child(button("base", "底层按钮", width=200, height=32))
        .child(*modal("dlg", text("dlg_title", "确认操作"), button("ok", "确定"), button("cancel", "取消"), width=300))
        .to_json()
    )
    sem = semantic(ov)
    assert sem["base"]["bounds"][1] == 10.0, sem["base"]["bounds"]
    assert abs(sem["dlg"]["bounds"][0] - (960 - 300) / 2) < 0.6, sem["dlg"]["bounds"]
    assert abs(sem["dlg"]["bounds"][1] - (640 - sem["dlg"]["bounds"][3]) / 2) < 0.6, sem["dlg"]["bounds"]
    top = ov.hit_test(480, 320)
    assert top not in (None, "base", "dlg_backdrop"), top
    # The backdrop is a modal barrier: it intercepts everything behind the dialog.
    assert ov.hit_test(100, 20) == "dlg_backdrop", ov.hit_test(100, 20)
    assert ov.hit_test(900, 600) == "dlg_backdrop", ov.hit_test(900, 600)

    nob = hinoki.App()
    nob.set_tree(
        col("root", padding=10, gap=6)
        .child(button("base", "底层按钮", width=200, height=32))
        .child(*modal("dlg2", button("ok2", "确定"), width=300, backdrop=False))
        .to_json()
    )
    assert nob.hit_test(100, 20) == "base", nob.hit_test(100, 20)

    ov2 = hinoki.App()
    ov2.set_tree(
        col("root", padding=10)
        .child(menu("mnu", button("m1", "一"), button("m2", "二"), x=50, y=60, width=120))
        .to_json()
    )
    mn = semantic(ov2)
    assert mn["mnu"]["bounds"] == [50.0, 60.0, 120.0, 80.0], mn["mnu"]["bounds"]
    assert ov2.hit_test(100, 70) == "m1", ov2.hit_test(100, 70)


def test_color_emoji_renders_colored_pixels(tmp_path):
    em = hinoki.App()
    em.set_tree(
        col("root", bg=hex_color("#FFFFFF"), padding=0)
        .child(text("e", "😀 彩色", font_size=32, height=40))
        .to_json()
    )
    shot = tmp_path / "emoji_check.png"
    em.render_png(str(shot), 220, 80)
    px = Image.open(shot).convert("RGB").load()
    colored = sum(
        1 for yy in range(80) for xx in range(220)
        if px[xx, yy][0] != px[xx, yy][1] or px[xx, yy][1] != px[xx, yy][2]
    )
    assert colored > 20, f"color glyph path produced too few colored pixels: {colored}"


def test_image_primitive_decodes_and_draws_png(tmp_path):
    src = hinoki.App()
    src.set_tree(col("root", bg=hex_color("#FF0000"), padding=0).child(text("t", "", height=40)).to_json())
    src_png = tmp_path / "img_src.png"
    src.render_png(str(src_png), 40, 40)

    im_app = hinoki.App()
    im_app.set_tree(
        col("root", bg=hex_color("#FFFFFF"))
        .child(img("pic", str(src_png), width=40, height=40))
        .to_json()
    )
    dst_png = tmp_path / "img_dst.png"
    im_app.render_png(str(dst_png), 80, 80)
    px = Image.open(dst_png).convert("RGB").load()
    assert px[10, 10][0] > 200 and px[10, 10][1] < 60, px[10, 10]


def test_sparkline_draws_blue_polyline(tmp_path):
    sp = hinoki.App()
    sp.set_tree(
        col("root", bg=hex_color("#FFFFFF"))
        .child(sparkline("sp", [1, 5, 2, 8, 3], width=100, height=40, fg=hex_color("#0000FF")))
        .to_json()
    )
    shot = tmp_path / "spark_check.png"
    sp.render_png(str(shot), 120, 60)
    px = Image.open(shot).convert("RGB").load()
    blue = sum(1 for yy in range(60) for xx in range(120) if px[xx, yy][2] > 200 and px[xx, yy][0] < 60)
    assert blue > 20, blue


def test_layout_stamp_reuses_unchanged_layout_and_relayouts_once_per_mutation():
    lc = hinoki.App()
    lc.set_tree(
        col("root", padding=8, gap=6)
        .child(text("lt", "layout stamp"))
        .child(button("lb", "按钮", width=80))
        .to_json()
    )
    _, _h0 = lc.viewport()
    n0 = lc.layout_count()
    lc.dump_tree(False)
    n1 = lc.layout_count()
    lc.dump_tree(False)
    lc.hit_test(5, 5)
    lc.inspect(200, 4)
    assert lc.layout_count() == n1, "unchanged tree must not re-layout"
    lc.apply_patch(patch("l1", {"op": "set_label", "id": "lt", "label": "changed"}))
    assert lc.layout_count() == n1 + 1, "mutation must re-layout exactly once"
    assert n0 <= n1
