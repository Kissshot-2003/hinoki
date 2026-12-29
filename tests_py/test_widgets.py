"""Widgets, themes, animation, composite helpers and pixel checks (headless)."""
import json

from PIL import Image

import hinoki
from hinoki_api import (
    Collapsing, Dropdown, Stepper, TabList, Tabs, Theme, Toast, alert, avatar, badge,
    breadcrumb, button, checkbox, col, divider, find_node, grid, hex_color, input as inp,
    link, menu, password, patch, progress, radio, row, scroll, slider, span, sparkline, switch,
    table, tag, text, textarea, toolbar,
)
from hinoki_helpers import ax_nodes, flatten, semantic


def test_spring_animation_settles_monotonically():
    an = hinoki.App()
    an.set_tree(col("root", padding=10).child(button("a", "A", width=100, height=32)).to_json())
    an.animate("a", "width", 200)
    widths = []
    active = 1
    for _ in range(240):
        active = an.tick_animations(1 / 60)
        widths.append({n["id"]: n for n in flatten(json.loads(an.dump_tree(True)))}["a"]["bounds"][2])
        if active == 0:
            break
    assert active == 0, "spring never settled"
    assert abs(widths[-1] - 200) < 0.5, widths[-1]
    assert all(b >= a - 0.01 for a, b in zip(widths, widths[1:])), "not monotonic"
    assert 100 < widths[0] < 200  # started from the old value, moved toward target
    try:
        an.animate("ghost", "width", 10)
        raise AssertionError("should have failed")
    except ValueError:
        pass


def test_theme_tokens_resolve_into_node_data():
    th = Theme(primary="#FF0000", on_primary="#FFFFFF", radius_btn=4, fg="#111111", muted="#222222")
    b = th.button("b", "B")
    assert b.data["bg"] == hex_color("#FF0000") and b.data["radius"] == 4, b.data
    assert b.data["fg"] == [1.0, 1.0, 1.0, 1.0]
    thui = hinoki.App()
    thui.set_tree(
        col("root").child(b).child(divider("d")).child(badge("bd", "NEW", tooltip="新的徽章")).to_json()
    )
    sem = {n["id"]: n for n in flatten(json.loads(thui.dump_tree(False)))}
    assert sem["bd"]["bounds"][2] > 0 and sem["d"]["role"] == "divider", sem["bd"]
    assert sem["bd"]["tooltip"] == "新的徽章", sem["bd"]
    ax_ids = set(ax_nodes(thui))
    assert "d" not in ax_ids and "bd" in ax_ids, ax_ids


def test_radio_and_progress_roles_and_ax_click():
    wd = hinoki.App()
    wd.set_tree(
        col("root", padding=10, gap=8)
        .child(radio("r1", "选项 A", selected=True))
        .child(radio("r2", "选项 B"))
        .child(progress("pg", 42))
        .to_json()
    )
    ax_w = ax_nodes(wd)
    assert ax_w["r1"]["role"] == "RadioButton" and ax_w["r1"]["toggled"] == "True", ax_w["r1"]
    assert ax_w["pg"]["role"] == "ProgressIndicator" and ax_w["pg"]["numeric_value"] == 42.0, ax_w["pg"]
    wd.simulate_ax_action("click", "r2")
    sem_w = semantic(wd)
    assert sem_w["r2"]["value"] == "1", sem_w["r2"]


def test_link_switch_grid_roles_toggle_and_two_columns():
    wd2 = hinoki.App()
    wd2.set_tree(
        col("root", padding=10, gap=8)
        .child(link("ln", "打开文档"))
        .child(switch("sw", "夜间模式", checked=True))
        .child(
            grid("gr", columns=2, gap=6)
            .child(text("g1", "A", height=20)).child(text("g2", "B", height=20))
            .child(text("g3", "C", height=20)).child(text("g4", "D", height=20))
        )
        .to_json()
    )
    ax2 = ax_nodes(wd2)
    assert ax2["ln"]["role"] == "Link" and "Click" in ax2["ln"]["actions"], ax2["ln"]
    assert ax2["sw"]["role"] == "Switch" and ax2["sw"]["toggled"] == "True", ax2["sw"]
    sem2 = semantic(wd2)
    assert sem2["g1"]["bounds"][1] == sem2["g2"]["bounds"][1], "g1/g2 share a grid row"
    assert sem2["g3"]["bounds"][1] > sem2["g1"]["bounds"][1], "g3 starts the next row"
    assert sem2["g1"]["bounds"][0] == sem2["g3"]["bounds"][0]
    assert sem2["g2"]["bounds"][0] > sem2["g1"]["bounds"][0], "second grid column is to the right"
    wd2.simulate_ax_action("click", "sw")
    assert semantic(wd2)["sw"]["value"] == "0"


def test_dropdown_and_tabs_helpers_sync_atomically():
    dd = Dropdown("prio", ["高", "中", "低"])
    dapp = hinoki.App()
    dapp.set_tree(col("root").child(dd.el()).to_json())
    dapp.apply_patch(patch("open", {"op": "click", "id": "prio_toggle"}))
    for ev in json.loads(dapp.events()):
        dd.handle(dapp, ev)
    assert dd.open and find_node(dapp, "prio_opt0") is not None
    dapp.apply_patch(patch("pick", {"op": "click", "id": "prio_opt1"}))
    for ev in json.loads(dapp.events()):
        dd.handle(dapp, ev)
    assert not dd.open and dd.selected == "中" and find_node(dapp, "prio_opt0") is None

    tb = Tabs("vtab", ["一", "二"])
    tapp = hinoki.App()
    tapp.set_tree(col("root").child(tb.el()).to_json())
    tapp.apply_patch(patch("tab", {"op": "click", "id": "vtab_tab1"}))
    for ev in json.loads(tapp.events()):
        tb.handle(tapp, ev)
    assert tb.active == 1


def test_wrapping_row_and_max_width_constraint():
    wp = hinoki.App()
    wp.set_tree(
        col("root", padding=10, gap=0, width=200)
        .child(
            row("tags", wrap=True, gap=4, width=200)
            .child(*[button(f"tag{i}", f"T{i}", width=60, height=24) for i in range(5)])
        )
        .to_json()
    )
    tg = semantic(wp)
    ys = [tg[f"tag{i}"]["bounds"][1] for i in range(5)]
    assert ys[0] == ys[1] == ys[2], ys
    assert ys[3] == ys[4] and ys[3] > ys[0], ys
    wp.set_tree(col("root", width=300).child(button("mx", "X", width=500, max_width=120)).to_json())
    mx = semantic(wp)["mx"]
    assert mx["bounds"][2] == 120.0, mx["bounds"]


def test_table_helper_composes_header_and_rows():
    tb2 = hinoki.App()
    tb2.set_tree(
        col("root").child(
            table("tbl", ["名称", "状态"], [["a", "完成"], ["b", "进行中"]], widths=[120, 80])
        ).to_json()
    )
    tnodes = semantic(tb2)
    assert tnodes["tbl_r0"]["bounds"][1] > tnodes["tbl_head"]["bounds"][1]
    assert tnodes["tbl_r1"]["bounds"][1] > tnodes["tbl_r0"]["bounds"][1]
    assert tnodes["tbl_c0_1"]["bounds"][0] > tnodes["tbl_c0_0"]["bounds"][0]


def test_rich_text_spans_render_colored_and_default_text(tmp_path):
    rtx = hinoki.App()
    rtx.set_tree(
        col("root", bg=hex_color("#FFFFFF"), padding=4)
        .child(text("rt", "红色文字 RED", font_size=20, spans=[span(0, 4, "#FF0000")]))
        .to_json()
    )
    assert semantic(rtx)["rt"]["spans"][0]["fg"] is not None
    shot = tmp_path / "rich_check.png"
    rtx.render_png(str(shot), 300, 60)
    px = Image.open(shot).convert("RGB").load()
    red = sum(1 for yy in range(60) for xx in range(300) if px[xx, yy][0] > 150 and px[xx, yy][1] < 90)
    dark = sum(1 for yy in range(60) for xx in range(300) if max(px[xx, yy]) < 120)
    assert red > 20 and dark > 20, (red, dark)


def test_password_input_is_masked_everywhere_but_still_edits(tmp_path):
    pw = hinoki.App()
    pw.set_tree(col("root").child(password("pin", "1234", width=200)).to_json())
    psem = semantic(pw)
    assert psem["pin"]["value"] == "••••" and psem["pin"]["password"] is True, psem["pin"]
    pax = ax_nodes(pw)
    assert pax["pin"]["role"] == "PasswordInput", pax["pin"]["role"]
    assert pax["pin"]["value"] == "••••", pax["pin"]["value"]
    pw.set_focus("pin")
    pw.edit_key("insert", "5")
    assert semantic(pw)["pin"]["value"] == "•••••"
    pw.edit_key("backspace")
    assert semantic(pw)["pin"]["value"] == "••••"
    shot = tmp_path / "pw_check.png"
    pw.render_png(str(shot), 240, 60)
    px = Image.open(shot).convert("RGB").load()
    dark = sum(1 for yy in range(60) for xx in range(240) if max(px[xx, yy]) < 120)
    assert dark > 20, dark


def test_collapsing_section_and_toast_overlays():
    clp = Collapsing("sec", "高级设置", text("inner", "内容"))
    capp = hinoki.App()
    capp.set_tree(col("root").child(clp.el()).to_json())
    assert find_node(capp, "sec_body") is None
    capp.apply_patch(patch("open-sec", {"op": "click", "id": "sec_head"}))
    for ev in json.loads(capp.events()):
        clp.handle(capp, ev)
    assert find_node(capp, "sec_body") is not None

    toast = Toast(ttl=1.0)
    toast.show(capp, "已保存")
    assert find_node(capp, "toast") is not None
    toast.tick(capp, 0.5)
    assert find_node(capp, "toast") is not None
    toast.tick(capp, 0.6)
    assert find_node(capp, "toast") is None


def test_widget_kit_alert_tag_avatar_toolbar_breadcrumb_tablist_stepper(tmp_path):
    wk = hinoki.App()
    tabs = TabList("wt", ["概览", "设置"], active=0, width=90)
    stepper = Stepper("qty", value=2, lo=0, hi=3, step=1)
    wk.set_tree(
        col("root", padding=10, gap=8)
        .child(alert("al", "保存成功", kind="success"))
        .child(row("who", gap=8).child(avatar("av", "洛", size=36)).child(tag("tg", "在线", tone="success", width=64, height=22)))
        .child(toolbar("tb", button("tb1", "新建", width=70), button("tb2", "删除", width=70)))
        .child(breadcrumb("bc", ["首页", "项目", "详情"]))
        .child(tabs.el())
        .child(stepper.el())
        .to_json()
    )
    wsem = semantic(wk)
    wax = ax_nodes(wk)
    assert wsem["al"]["bounds"][3] > 20 and wsem["al"]["label"] == "保存成功"
    assert wsem["av"]["bounds"][2] == 36.0 and wsem["av"]["bounds"][3] == 36.0
    assert wax["al"]["role"] == "Alert" and wax["av"]["role"] == "Image" and wax["tg"]["role"] == "Label"
    assert wax["tb"]["role"] == "Toolbar" and wax["bc"]["role"] == "Navigation" and wax["wt"]["role"] == "TabList"
    assert wax["wt_tab0"]["role"] == "Tab" and wax["wt_tab0"]["selected"] is True and wax["wt_tab1"]["selected"] is False
    # Row-like ARIA container roles lay children out horizontally.
    assert wsem["tb1"]["bounds"][1] == wsem["tb2"]["bounds"][1], "toolbar children share a row"
    assert wsem["tb1"]["bounds"][0] < wsem["tb2"]["bounds"][0]
    assert wsem["bc_i0"]["bounds"][1] == wsem["bc_i2"]["bounds"][1], "breadcrumb is a horizontal trail"
    assert wsem["bc_i0"]["bounds"][0] < wsem["bc_i2"]["bounds"][0]
    assert wsem["wt_tab0"]["bounds"][1] == wsem["wt_tab1"]["bounds"][1]
    assert wsem["qty_dec"]["bounds"][0] < wsem["qty_inc"]["bounds"][0]

    # TabList: click switches active tab; tab children sync atomically; AX selection follows.
    wk.apply_patch(patch("wt1", {"op": "click", "id": "wt_tab1"}))
    for ev in json.loads(wk.events()):
        tabs.handle(wk, ev)
    assert tabs.active == 1
    wax = ax_nodes(wk)
    assert wax["wt_tab1"]["selected"] is True and wax["wt_tab0"]["selected"] is False
    wk.set_focus("wt_tab0")
    wk.edit_key("space")
    for ev in json.loads(wk.events()):
        tabs.handle(wk, ev)
    assert tabs.active == 0, "keyboard activation switches tabs through the same path"

    # Stepper: increment/decrement clamped to [min, max], value label patched.
    wk.apply_patch(patch("s1", {"op": "click", "id": "qty_inc"}))
    for ev in json.loads(wk.events()):
        stepper.handle(wk, ev)
    assert stepper.value == 3 and semantic(wk)["qty_val"]["label"] == "3"
    wk.apply_patch(patch("s2", {"op": "click", "id": "qty_inc"}))
    for ev in json.loads(wk.events()):
        stepper.handle(wk, ev)
    assert stepper.value == 3, "clamped at hi"
    wk.apply_patch(patch("s3", {"op": "click", "id": "qty_dec"}))
    for ev in json.loads(wk.events()):
        stepper.handle(wk, ev)
    assert stepper.value == 2

    shot = tmp_path / "widgets_check.png"
    wk.render_png(str(shot), 460, 360)
    assert shot.stat().st_size > 3000
