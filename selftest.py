"""Hinoki v2 self-test: AI protocol, diff, trace replay, controls, dirty-frame gating."""
import json
import os
import subprocess
import sys
import time

import hinoki
from hinoki_api import (
    alert, avatar, badge, breadcrumb, button, checkbox, col, Collapsing, divider, Dropdown,
    find_node, grid, hex_color, img, input as inp, link, menu, modal, patch, password,
    progress, radio, row, scroll, slider, span, sparkline, Stepper, switch, table, TabList,
    Tabs, tag, text, textarea, Theme, Toast, toolbar,
)


def _flatten(node):
    yield node
    for c in node.get("children", []):
        yield from _flatten(c)


def build_ui():
    return (
        col("root", padding=24, gap=12, bg=hex_color("#F4F6FA"))
        .child(text("title", "Hinoki · Rust wgpu + Python", font_size=22, height=34, fg=hex_color("#141E33")))
        .child(text("subtitle", "UI 即数据：语义树 = 无障碍树 = AI 检查树", font_size=14, fg=hex_color("#4B5870")))
        .child(
            col("card", padding=16, gap=10, bg=hex_color("#FFFFFF"), radius=10)
            .child(text("card_title", "AI 可读写同一棵语义树", font_size=16, fg=hex_color("#1F2A40")))
            .child(inp("username", "洛橙", width=240, fg=hex_color("#141E33")))
            .child(checkbox("agree", "启用 AI 自动操作", checked=True, fg=hex_color("#1F2A40")))
            .child(slider("volume", 65, width=240))
            .child(
                row("actions", gap=10)
                .child(button("btn_primary", "确认", width=120, bg=hex_color("#216EEA"), fg=hex_color("#FFFFFF"), radius=8))
                .child(button("btn_cancel", "取消", width=120, bg=hex_color("#E5E9F2"), fg=hex_color("#33415C"), radius=8))
            )
        )
        .child(button("btn_hello", "点击我", width=180, bg=hex_color("#216EEA"), fg=hex_color("#FFFFFF"), radius=8))
    )


def main():
    ui = build_ui()
    app = hinoki.App()
    app.start_trace("trace.jsonl")
    app.set_tree(ui.to_json())

    # 1. semantic tree + bounds
    tree = json.loads(app.dump_tree(True))
    assert tree["bounds"] == [0.0, 0.0, 960.0, 640.0], tree["bounds"]
    by_id = {n["id"]: n for n in tree["children"][2]["children"]}
    assert by_id["username"]["value"] == "洛橙"
    assert by_id["agree"]["value"] == "1"
    assert by_id["volume"]["value"] == "65"
    print("[PASS] semantic tree + layout bounds + control values")

    # 2. token budget
    view = json.loads(app.inspect(320, 5))
    assert view["truncated"] is True
    assert view["est_tokens"] <= 320, view["est_tokens"]
    roots = {n["id"]: n for n in view["tree"]["children"]}
    assert "card" in roots, roots.keys()
    ids = [n["id"] for n in roots["card"]["children"]]
    assert ids and ids[0] in ("username", "agree", "volume", "btn_primary", "btn_cancel"), ids
    print(f"[PASS] inspect token budget: est={view['est_tokens']}, interactive-first={ids}")

    # 3. diff -> apply_patch roundtrip
    first = json.loads(app.diff_tree())
    assert first.get("initial") is True
    assert app.apply_patch(json.dumps(first))  # initial payload is a safe no-op
    app.apply_patch(patch("t1", {"op": "set_label", "id": "title", "label": "AI 已接管"}))
    d = json.loads(app.diff_tree())
    assert d["ops"] == [{"op": "set_label", "id": "title", "label": "AI 已接管"}], d["ops"]
    assert app.apply_patch(json.dumps(d))
    print("[PASS] diff_tree -> apply_patch closed loop")

    # 4. atomic rollback
    try:
        app.apply_patch(patch("bad", {"op": "set_label", "id": "title", "label": "不该生效"},
                              {"op": "set_label", "id": "ghost", "label": "x"}))
        raise AssertionError("should have failed")
    except ValueError as e:
        assert "rolled back" in str(e)
    assert json.loads(app.dump_tree(True))["children"][0]["label"] == "AI 已接管"
    print("[PASS] atomic transaction rollback")

    # 4b. patch protocol: schema version + idempotency key
    res = json.loads(app.apply_patch(json.dumps({
        "tx": "idem", "version": 1, "idempotency_key": "selftest-1",
        "ops": [{"op": "set_label", "id": "title", "label": "幂等第一次"}]})))
    assert res["applied"] is True and res["duplicate"] is False, res
    res = json.loads(app.apply_patch(json.dumps({
        "tx": "idem", "version": 1, "idempotency_key": "selftest-1",
        "ops": [{"op": "set_label", "id": "title", "label": "不应生效"}]})))
    assert res["applied"] is False and res["duplicate"] is True, res
    assert json.loads(app.dump_tree(True))["children"][0]["label"] == "幂等第一次"
    # a failed patch does not burn its key: the same key retried with valid ops applies
    try:
        app.apply_patch(json.dumps({"idempotency_key": "selftest-2", "ops": [
            {"op": "set_label", "id": "ghost", "label": "x"}]}))
        raise AssertionError("should have failed")
    except ValueError:
        pass
    res = json.loads(app.apply_patch(json.dumps({
        "idempotency_key": "selftest-2",
        "ops": [{"op": "set_label", "id": "title", "label": "重试成功"}]})))
    assert res["applied"] is True, res
    # unknown schema versions are rejected before any op runs
    for bad_version in (0, 2, 99):
        try:
            app.apply_patch(json.dumps({"version": bad_version, "ops": [
                {"op": "set_label", "id": "title", "label": "不应生效"}]}))
            raise AssertionError(f"version {bad_version} accepted")
        except ValueError as e:
            assert "unsupported patch version" in str(e)
    assert json.loads(app.dump_tree(True))["children"][0]["label"] == "重试成功"
    app.events()
    print("[PASS] patch protocol: schema version guard + idempotency key")

    # 5. controls + programmatically patched state + scripted click
    app.apply_patch(patch("t2",
        {"op": "set_value", "id": "username", "value": "WorkBuddy"},
        {"op": "set_value", "id": "agree", "value": "0"},
        {"op": "set_value", "id": "volume", "value": "88"},
        {"op": "set_enabled", "id": "btn_cancel", "enabled": False},
        {"op": "click", "id": "btn_primary"},
    ))
    evs = json.loads(app.events())
    assert any(e.get("id") == "btn_primary" for e in evs), evs
    try:
        app.apply_patch(patch("t3", {"op": "click", "id": "btn_cancel"}))
        raise AssertionError("disabled click should fail")
    except ValueError:
        pass
    print("[PASS] controls + disabled guard + scripted events")

    # 5.5 event queue stays bounded when the consumer never drains it
    app.apply_patch(patch("cap", *[{"op": "click", "id": "btn_primary"}] * 1100))
    capped = json.loads(app.events())
    assert len(capped) == 1024, len(capped)
    print("[PASS] event queue capped at 1024 (oldest dropped)")

    # 5.6 spring animation: deterministic ticks, monotonic approach, auto-settle
    an = hinoki.App()
    an.set_tree(col("root", padding=10).child(button("a", "A", width=100, height=32)).to_json())
    an.animate("a", "width", 200)
    widths = []
    active = 1
    for _ in range(240):
        active = an.tick_animations(1 / 60)
        widths.append({n["id"]: n for n in _flatten(json.loads(an.dump_tree(True)))}["a"]["bounds"][2])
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
    print(f"[PASS] spring animation 100->200: {len(widths)} ticks, settled at {widths[-1]:.1f}")

    # 5.7 theme tokens resolve into node data (styles stay data, visible to AI/AX)
    th = Theme(primary="#FF0000", on_primary="#FFFFFF", radius_btn=4, fg="#111111", muted="#222222")
    b = th.button("b", "B")
    assert b.data["bg"] == hex_color("#FF0000") and b.data["radius"] == 4, b.data
    assert b.data["fg"] == [1.0, 1.0, 1.0, 1.0]
    thui = hinoki.App()
    thui.set_tree(col("root").child(b).child(divider("d")).child(badge("bd", "NEW", tooltip="新的徽章")).to_json())
    sem = {n["id"]: n for n in _flatten(json.loads(thui.dump_tree(False)))}
    assert sem["bd"]["bounds"][2] > 0 and sem["d"]["role"] == "divider", sem["bd"]
    assert sem["bd"]["tooltip"] == "新的徽章", sem["bd"]
    ax_ids = {n["id"] for n in json.loads(thui.ax_tree())}
    assert "d" not in ax_ids and "bd" in ax_ids, ax_ids
    print("[PASS] theme tokens -> node data + tooltip in semantic tree + divider skipped in AX")

    # 5.8 radio/progress widgets: rendered roles + AX actions
    wd = hinoki.App()
    wd.set_tree(col("root", padding=10, gap=8)
                .child(radio("r1", "选项 A", selected=True))
                .child(radio("r2", "选项 B"))
                .child(progress("pg", 42)).to_json())
    ax_w = {n["id"]: n for n in json.loads(wd.ax_tree())}
    assert ax_w["r1"]["role"] == "RadioButton" and ax_w["r1"]["toggled"] == "True", ax_w["r1"]
    assert ax_w["pg"]["role"] == "ProgressIndicator" and ax_w["pg"]["numeric_value"] == 42.0, ax_w["pg"]
    wd.simulate_ax_action("click", "r2")
    sem_w = {n["id"]: n for n in _flatten(json.loads(wd.dump_tree(False)))}
    assert sem_w["r2"]["value"] == "1", sem_w["r2"]
    print("[PASS] radio/progress widgets: roles + AX click")

    # 5.8b link/switch/grid: AX roles, toggling, 2-column layout
    wd2 = hinoki.App()
    wd2.set_tree(col("root", padding=10, gap=8)
                 .child(link("ln", "打开文档"))
                 .child(switch("sw", "夜间模式", checked=True))
                 .child(grid("gr", columns=2, gap=6)
                        .child(text("g1", "A", height=20)).child(text("g2", "B", height=20))
                        .child(text("g3", "C", height=20)).child(text("g4", "D", height=20))).to_json())
    ax2 = {n["id"]: n for n in json.loads(wd2.ax_tree())}
    assert ax2["ln"]["role"] == "Link" and "Click" in ax2["ln"]["actions"], ax2["ln"]
    assert ax2["sw"]["role"] == "Switch" and ax2["sw"]["toggled"] == "True", ax2["sw"]
    sem2 = {n["id"]: n for n in _flatten(json.loads(wd2.dump_tree(False)))}
    assert sem2["g1"]["bounds"][1] == sem2["g2"]["bounds"][1], "g1/g2 share a grid row"
    assert sem2["g3"]["bounds"][1] > sem2["g1"]["bounds"][1], "g3 starts the next row"
    assert sem2["g1"]["bounds"][0] == sem2["g3"]["bounds"][0]
    assert sem2["g2"]["bounds"][0] > sem2["g1"]["bounds"][0], "second grid column is to the right"
    wd2.simulate_ax_action("click", "sw")
    assert {n["id"]: n for n in _flatten(json.loads(wd2.dump_tree(False)))}["sw"]["value"] == "0"
    print("[PASS] link/switch/grid: roles, toggling, 2-column layout")

    # 5.8c dropdown/tabs helpers: state + atomic subtree sync through the app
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
    print("[PASS] dropdown/tabs helpers: open/select/tab switch sync atomically")

    # 5.8d wrapping row + min/max width constraints
    wp = hinoki.App()
    wp.set_tree(col("root", padding=10, gap=0, width=200)
                .child(row("tags", wrap=True, gap=4, width=200)
                       .child(*[button(f"tag{i}", f"T{i}", width=60, height=24) for i in range(5)])).to_json())
    tg = {n["id"]: n for n in _flatten(json.loads(wp.dump_tree(False)))}
    ys = [tg[f"tag{i}"]["bounds"][1] for i in range(5)]
    assert ys[0] == ys[1] == ys[2], ys
    assert ys[3] == ys[4] and ys[3] > ys[0], ys
    wp.set_tree(col("root", width=300).child(button("mx", "X", width=500, max_width=120)).to_json())
    mx = {n["id"]: n for n in _flatten(json.loads(wp.dump_tree(False)))}["mx"]
    assert mx["bounds"][2] == 120.0, mx["bounds"]
    print("[PASS] wrapping row + max_width constraint")

    # 5.9 Tab focus traversal (forward, wrap, shift reverse)
    nav = hinoki.App()
    nav.set_tree(col("root").child(button("b1", "B1")).child(inp("i1", "")).child(checkbox("c1", "C")).to_json())

    def focused():
        return json.loads(nav.selection_state())["id"]

    nav.edit_key("tab")
    assert focused() == "b1", focused()
    nav.edit_key("tab")
    assert focused() == "i1", focused()
    nav.edit_key("tab")
    assert focused() == "c1", focused()
    nav.edit_key("tab")
    assert focused() == "b1", "tab must wrap"
    nav.edit_key("tab", shift=True)
    assert focused() == "c1", "shift+tab must go backwards"
    print("[PASS] Tab focus traversal: forward, wrap, shift reverse")

    # 5.9b keyboard operation of focused controls (same dispatch_action path as clicks)
    kb = hinoki.App()
    kb.set_tree(col("root", padding=10, gap=8)
                .child(button("kbtn", "执行"))
                .child(checkbox("kchk", "同意"))
                .child(switch("ksw", "开关"))
                .child(radio("krd", "单选"))
                .child(link("klnk", "链接"))
                .child(slider("ksld", 50, width=200))
                .child(inp("ktxt", "ab")).to_json())

    def kb_val(node_id):
        return {n["id"]: n for n in _flatten(json.loads(kb.dump_tree(False)))}[node_id]["value"]

    def kb_drain():
        return json.loads(kb.events())

    kb_drain()
    kb.set_focus("kbtn")
    assert kb.edit_key("enter") is True
    ev = kb_drain()
    assert any(e["type"] == "click" and e["id"] == "kbtn" for e in ev), ev
    assert json.loads(kb.selection_state())["id"] == "kbtn", "keyboard activation keeps focus"
    kb.set_focus("kchk")
    kb.edit_key("space")
    assert kb_val("kchk") == "1", kb_val("kchk")
    assert any(e["type"] == "change" and e["id"] == "kchk" for e in kb_drain())
    kb.set_focus("ksw")
    kb.edit_key("insert", " ")
    assert kb_val("ksw") == "1"
    kb.set_focus("krd")
    kb.edit_key("space")
    assert kb_val("krd") == "1"
    kb.set_focus("klnk")
    assert kb.edit_key("enter") is True
    assert any(e["type"] == "click" and e["id"] == "klnk" for e in kb_drain())
    assert json.loads(kb.selection_state())["id"] == "klnk"
    kb.set_focus("ksld")
    kb.edit_key("right")
    assert kb_val("ksld") == "55", kb_val("ksld")
    kb.edit_key("left")
    assert kb_val("ksld") == "50"
    kb.edit_key("end")
    assert kb_val("ksld") == "100"
    kb.edit_key("home")
    assert kb_val("ksld") == "0"
    kb.set_focus("ktxt")
    kb.edit_key("space")
    assert kb_val("ktxt") == "ab ", "text inputs still insert a space"
    kb.set_focus("kbtn")
    kb.edit_key("escape")
    assert json.loads(kb.selection_state())["id"] is None
    print("[PASS] keyboard operation of focused controls: Enter/Space/arrows/Home/End/Escape")

    # 5.9c shape cache beyond its 1024-entry cap: eviction stays correct (same pixels)
    ch = hinoki.App()
    ch.set_tree(col("root", padding=8, gap=0)
                .child(*[text(f"t{i:04d}", f"项{i}号 标签{i % 7}") for i in range(1150)]).to_json())
    ch.render_png("cache_lru_a.png", 640, 480)
    ch.render_png("cache_lru_b.png", 640, 480)
    with open("cache_lru_a.png", "rb") as fa, open("cache_lru_b.png", "rb") as fb:
        assert fa.read() == fb.read(), "evicted/re-shaped labels must render identically"
    for p in ("cache_lru_a.png", "cache_lru_b.png"):
        os.remove(p)
    print("[PASS] shape cache LRU: 1150 distinct labels (>1024 cap) render identically after eviction")

    # 6. headless PNG
    app.render_png("screenshot.png", 960, 640)
    assert os.path.getsize("screenshot.png") > 5000
    print("[PASS] headless PNG (same frame source)")

    # 7. IME composition: preedit isolation, UTF-8 selection, commit, focus gating
    app.apply_patch(patch("t5", {"op": "set_value", "id": "username", "value": "洛橙"}))
    app.set_focus("username")
    app.simulate_ime("enabled")
    app.simulate_ime("preedit", "nan", (0, 3))
    im = json.loads(app.ime_state())
    assert im["active"] is True and im["preedit"] == "nan" and im["selection"] == [0, 3], im
    by_id = {n["id"]: n for n in json.loads(app.dump_tree(True))["children"][2]["children"]}
    assert by_id["username"]["value"] == "洛橙", "preedit must not mutate value"
    assert by_id["username"]["preedit"] == "nan"
    app.render_png("ime_preedit.png", 960, 640)
    assert os.path.getsize("ime_preedit.png") > 5000
    # byte offset 1 falls inside the 3-byte UTF-8 char '南'; must clamp to a char boundary
    app.simulate_ime("preedit", "南京", (1, 4))
    assert json.loads(app.ime_state())["selection"] == [0, 3], app.ime_state()
    app.simulate_ime("commit", "南京")
    im = json.loads(app.ime_state())
    assert im["preedit"] == "" and im["selection"] is None, im
    by_id = {n["id"]: n for n in json.loads(app.dump_tree(True))["children"][2]["children"]}
    assert by_id["username"]["value"] == "洛橙南京", by_id["username"]
    evs = json.loads(app.events())
    assert any(e["type"] == "ime_preedit" for e in evs) and any(e["type"] == "ime_commit" for e in evs), evs
    app.set_focus(None)
    app.simulate_ime("disabled")
    assert json.loads(app.ime_state())["active"] is False
    print("[PASS] IME preedit/commit + UTF-8 selection clamp + focus gating")

    # 8. AccessKit projection: same ids, bounds, values, focus as the AI semantic tree
    ax = {n["id"]: n for n in json.loads(app.ax_tree())}
    sem = {n["id"]: n for n in _flatten(json.loads(app.dump_tree(True)))}
    assert set(ax) == set(sem), (set(ax) ^ set(sem))
    for k in sem:
        assert [round(v, 1) for v in ax[k]["bounds"]] == [round(v, 1) for v in sem[k]["bounds"]], (k, ax[k]["bounds"], sem[k]["bounds"])
    assert ax["username"]["role"] == "TextInput" and ax["username"]["value"] == "洛橙南京"
    assert ax["agree"]["role"] == "CheckBox" and ax["agree"]["toggled"] == "False"
    assert ax["volume"]["role"] == "Slider" and ax["volume"]["numeric_value"] == 88.0
    assert "SetValue" in ax["username"]["actions"]
    assert "Increment" in ax["volume"]["actions"] and "Decrement" in ax["volume"]["actions"]
    assert ax["btn_cancel"]["disabled"] is True and "Click" not in ax["btn_cancel"]["actions"]
    assert ax["root"]["focused"] is True
    print(f"[PASS] AccessKit UIA projection == semantic tree ({len(ax)} nodes, bounds/roles/actions)")

    # 9. AccessKit ActionRequested -> unified input path (patch + events + trace)
    app.events()  # drain
    app.simulate_ax_action("focus", "username")
    assert {n["id"]: n for n in json.loads(app.ax_tree())}["username"]["focused"] is True
    app.simulate_ax_action("set_value", "username", "AX 直接写入")
    app.simulate_ax_action("click", "agree")
    app.simulate_ax_action("increment", "volume")
    app.simulate_ax_action("decrement", "volume")
    app.simulate_ax_action("click", "btn_primary")
    app.simulate_ax_action("click", "btn_cancel")  # disabled -> no-op
    ax = {n["id"]: n for n in json.loads(app.ax_tree())}
    assert ax["username"]["value"] == "AX 直接写入", ax["username"]
    assert ax["agree"]["toggled"] == "True", ax["agree"]
    assert ax["volume"]["numeric_value"] == 88.0, ax["volume"]
    evs = json.loads(app.events())
    assert any(e["type"] == "change" and e["id"] == "username" for e in evs), evs
    assert any(e["type"] == "change" and e["id"] == "agree" for e in evs), evs
    assert any(e["type"] == "click" and e["id"] == "btn_primary" for e in evs), evs
    assert not any(e.get("id") == "btn_cancel" for e in evs), evs
    trace_text = open("trace.jsonl", encoding="utf-8").read()
    assert '"tx":"ax-set_value"' in trace_text or '"tx": "ax-set_value"' in trace_text
    print("[PASS] AccessKit actions -> unified patch/event/trace path")

    # 9.5 selection, multi-line text editing, clipboard, IME replace-selection, AX text actions
    ed = hinoki.App()
    ed.start_trace("trace_edit.jsonl")
    edit_ui = (
        col("root", padding=20, gap=12, bg=hex_color("#F4F6FA"))
        .child(inp("name", "Hello世界", width=300, fg=hex_color("#141E33")))
        .child(textarea("notes", "第一行 alpha\n第二行 beta\n第三行 gamma", width=340, height=92, fg=hex_color("#141E33")))
    )
    ed.set_tree(edit_ui.to_json())
    ed.set_selection("name", 5, 7)  # '世界' is chars 5..7 in "Hello世界"
    assert json.loads(ed.selection_state("name"))["selected"] == "世界"
    ed.edit_key("insert", "Rust")  # replaces selected '世界'
    assert json.loads(ed.dump_tree(False))["children"][0]["value"] == "HelloRust"
    assert json.loads(ed.selection_state("name"))["focus"] == 9

    # Shift+Right extends selection, plain Left collapses to min
    ed.edit_key("home")
    ed.edit_key("right", shift=True)
    ed.edit_key("right", shift=True)
    assert json.loads(ed.selection_state("name"))["selected"] == "He"
    ed.edit_key("left")
    assert json.loads(ed.selection_state("name"))["selected"] == ""
    assert json.loads(ed.selection_state("name"))["focus"] == 0

    # Ctrl+A / Ctrl+C / Ctrl+V roundtrip through the system clipboard (with fallback)
    ed.edit_key("a", ctrl=True)
    assert json.loads(ed.selection_state("name"))["selected"] == "HelloRust"
    ed.edit_key("c", ctrl=True)
    ed.set_selection("name", 5, 5)
    ed.edit_key("v", ctrl=True)
    assert json.loads(ed.dump_tree(False))["children"][0]["value"] == "HelloHelloRustRust"
    # Backspace removes one whole UTF-8 char, never half a codepoint
    ed.set_selection("name", 6, 6)
    ed.edit_key("backspace")
    assert json.loads(ed.dump_tree(False))["children"][0]["value"] == "HelloelloRustRust"

    # Grapheme clusters: emoji ZWJ sequences and combining marks move/delete as one unit
    ed.apply_patch(patch("gr1", {"op": "set_text", "id": "name", "value": "x👨‍👩‍👧y", "selection": [6, 6]}))
    ed.edit_key("backspace")
    assert json.loads(ed.dump_tree(False))["children"][0]["value"] == "xy"
    ed.apply_patch(patch("gr2", {"op": "set_text", "id": "name", "value": "e\u0301z", "selection": [2, 2]}))
    ed.edit_key("left")
    assert json.loads(ed.selection_state("name"))["focus"] == 0, "left must skip the whole é cluster"
    ed.set_selection("name", 2, 2)
    ed.edit_key("backspace")
    assert json.loads(ed.dump_tree(False))["children"][0]["value"] == "z"

    # Undo/redo: Ctrl+Z restores pre-edit value+selection, Ctrl+Y replays it
    ed.apply_patch(patch("u0", {"op": "set_text", "id": "name", "value": "", "selection": [0, 0]}))
    ed.edit_key("insert", "abc")
    ed.edit_key("insert", "d")
    assert json.loads(ed.dump_tree(False))["children"][0]["value"] == "abcd"
    ed.edit_key("z", ctrl=True)
    assert json.loads(ed.dump_tree(False))["children"][0]["value"] == "abc"
    ed.edit_key("z", ctrl=True)
    assert json.loads(ed.dump_tree(False))["children"][0]["value"] == ""
    ed.edit_key("y", ctrl=True)
    assert json.loads(ed.dump_tree(False))["children"][0]["value"] == "abc"
    ed.edit_key("y", ctrl=True)
    assert json.loads(ed.dump_tree(False))["children"][0]["value"] == "abcd"
    # IME composition replaces an active selection
    ed.apply_patch(patch("sel-rep", {"op": "set_text", "id": "name", "value": "HelloWorld", "selection": [5, 10]}))
    ed.simulate_ime("enabled")
    ed.simulate_ime("preedit", "ni", (0, 2))
    ed.simulate_ime("commit", "你")
    assert json.loads(ed.dump_tree(False))["children"][0]["value"] == "Hello你"
    assert json.loads(ed.selection_state("name"))["focus"] == 6
    ed.simulate_ime("disabled")

    # Multiline textarea: Enter inserts newline, Up/Down move lines, single-line Enter submits
    ed.set_focus("notes")
    ed.edit_key("end")
    ed.edit_key("enter")
    ed.edit_key("insert", "新行")
    val_notes = json.loads(ed.dump_tree(False))["children"][1]["value"]
    assert val_notes.endswith("\n新行"), repr(val_notes)
    ed.edit_key("up")
    ed.edit_key("home")
    assert json.loads(ed.selection_state("notes"))["focus"] < len(val_notes)
    ed.set_focus("name")
    ed.events()  # drain
    ed.edit_key("enter")
    assert any(e["type"] == "submit" and e["id"] == "name" for e in json.loads(ed.events()))

    # AccessKit TextPattern: SetTextSelection + ReplaceSelectedText via unified path
    ed.set_selection("name", 0, 5)
    ax_name = {n["id"]: n for n in json.loads(ed.ax_tree())}["name"]
    assert ax_name["selection"] == [0, 5] and "SetTextSelection" in ax_name["actions"]
    ed.apply_patch(patch("ax-prep", {"op": "set_text", "id": "name", "value": "abcdef", "selection": [1, 4]}))
    ed.simulate_ax_action("set_text_selection", "name", "2:5")
    assert json.loads(ed.selection_state("name"))["selected"] == "cde"
    ed.simulate_ax_action("replace_selected_text", "name", "XY")
    assert json.loads(ed.dump_tree(False))["children"][0]["value"] == "abXYf"
    ed.stop_trace()
    ed_expected = ed.dump_tree(True)
    ed2 = hinoki.App()
    ed2.replay("trace_edit.jsonl")
    assert ed2.dump_tree(True) == ed_expected, "edit/selection trace replay diverged"
    ed.set_focus("name")
    ed.set_selection("name", 2, 5)
    ed.render_png("selection_initial.png", 960, 640)
    print("[PASS] char-index selection + multi-line editing + clipboard + IME/AX replace selection + replay")

    # 9.6 scroll container: layout offset, clamp, wheel/patch/AX scroll, ensure_visible, clip culling
    sc = hinoki.App()
    rows = [button(f"item_{i}", f"Row {i}", height=32, radius=4,
                   bg=hex_color("#FF3B30") if i == 19 else hex_color("#216EEA"), fg=hex_color("#FFFFFF"))
            for i in range(20)]
    body = (
        col("root", padding=20, gap=12, bg=hex_color("#F4F6FA"))
        .child(scroll("list", height=180, width=320, padding=8, gap=8, bg=hex_color("#FFFFFF"), radius=8, children=[])
               .child(*rows))
        .child(button("after_scroll", "外部参照按钮", width=200, bg=hex_color("#22C55E"), fg=hex_color("#FFFFFF")))
    )
    sc.set_tree(body.to_json())
    t0 = json.loads(sc.dump_tree(True))
    sl = t0["children"][0]
    assert sl["role"] == "scroll" and sl["scroll_y"] == 0.0 and sl["scroll_max"] > 400, sl
    # content = 20*32 + 19*8 = 792; inner_h = 180 - 16 = 164 -> max = 628
    assert abs(sl["content_height"] - 792.0) < 0.1 and abs(sl["scroll_max"] - 628.0) < 0.1, sl

    def item_y(app, i):
        t = json.loads(app.dump_tree(True))
        for n in _flatten(t):
            if n["id"] == f"item_{i}":
                return n["bounds"][1], n["bounds"]
        raise AssertionError(f"item_{i} missing from semantic tree")

    y0_first, _ = item_y(sc, 0)
    y0_last, b_last = item_y(sc, 19)
    sc.scroll_to("list", 300)
    y1_first, _ = item_y(sc, 0)
    assert abs((y0_first - y1_first) - 300.0) < 0.01, (y0_first, y1_first)
    assert abs(json.loads(sc.dump_tree(True))["children"][0]["scroll_y"] - 300.0) < 0.01
    sc.scroll_to("list", 99999)
    sl_top = json.loads(sc.dump_tree(True))["children"][0]
    assert sl_top["scroll_y"] == sl_top["scroll_max"], sl_top["scroll_y"]
    sc.scroll_by("list", -1000)
    assert json.loads(sc.dump_tree(True))["children"][0]["scroll_y"] == 0.0

    sc.ensure_visible("item_19")
    _, b19_vis = item_y(sc, 19)
    sl_now = json.loads(sc.dump_tree(True))["children"][0]
    assert b19_vis[1] >= sl_now["bounds"][1] and b19_vis[1] + b19_vis[3] <= sl_now["bounds"][1] + sl_now["bounds"][3] + 0.5
    sc.ensure_visible("item_0")
    assert json.loads(sc.dump_tree(True))["children"][0]["scroll_y"] == 0.0

    # Clip verification: at scroll_y=0 item_19 is culled, its red pixels never leak below container
    sc.render_png("scroll_top.png", 960, 640)
    sc.apply_patch(patch("sc-patch", {"op": "set_scroll", "id": "list", "offset": 628}))
    sc.render_png("scroll_bottom.png", 960, 640)
    from PIL import Image
    im_top = Image.open("scroll_top.png").convert("RGB")
    im_bot = Image.open("scroll_bottom.png").convert("RGB")
    px_top = im_top.load()
    px_bot = im_bot.load()
    # Below the scroll viewport (y=200..220) the root background (#F4F6FA) must be untouched by red item_19
    for yy in range(202, 218):
        r, g, b = px_top[280, yy]
        assert r > 230 and g > 230, (yy, (r, g, b))
    # Bottom of scroll container shows red item_19 after scrolling to bottom
    found_red = any(px_bot[xx, yy][0] > 200 and px_bot[xx, yy][1] < 110 for yy in range(150, 200) for xx in range(40, 300, 8))
    assert found_red, "scrolled content item_19 not painted inside viewport"

    # AccessKit ScrollView projection + ScrollUp/ScrollDown/SetScrollOffset/ScrollIntoView
    sc.scroll_to("list", 0)
    ax_sc = {n["id"]: n for n in json.loads(sc.ax_tree())}
    assert ax_sc["list"]["role"] == "ScrollView" and ax_sc["list"]["scroll_y_max"] == 628.0
    assert "ScrollDown" in ax_sc["list"]["actions"] and "SetScrollOffset" in ax_sc["list"]["actions"]
    assert "ScrollIntoView" in ax_sc["item_19"]["actions"]
    sc.simulate_ax_action("scroll_down", "list")
    assert json.loads(sc.dump_tree(True))["children"][0]["scroll_y"] == 48.0
    sc.simulate_ax_action("set_scroll_offset", "list", "200")
    assert json.loads(sc.dump_tree(True))["children"][0]["scroll_y"] == 200.0
    sc.simulate_ax_action("scroll_into_view", "item_19")
    assert json.loads(sc.dump_tree(True))["children"][0]["scroll_y"] > 500.0
    print("[PASS] scroll container layout/clamp/culling/ensure_visible + patch/AX scroll actions")

    # 9.7 node-level virtualization: off-viewport subtrees are kept but not laid out
    vz = hinoki.App()
    rows_ui = [col(f"row_{i}", height=20).child(text(f"t_{i}", f"Item {i}")) for i in range(50)]
    vz.set_tree(col("root", padding=10)
                .child(scroll("list", height=100, width=300, cull=True).child(*rows_ui)).to_json())

    def rows_of(sem):
        return {c["id"]: c for c in sem["children"][0]["children"]}

    sem = json.loads(vz.dump_tree(False))
    rows = rows_of(sem)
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
    ax_v = {n["id"]: n for n in json.loads(vz.ax_tree())}
    sem_v = {n["id"]: n for n in _flatten(json.loads(vz.dump_tree(False)))}
    assert set(ax_v) == set(sem_v), (set(ax_v) ^ set(sem_v))
    print("[PASS] node-level virtualization: culled subtrees pruned from semantic/AX + ensure_visible")

    # 9.8 overlay layer: zero layout cost, centered/anchored placement, hit priority
    ov = hinoki.App()
    ov.set_tree(col("root", padding=10, gap=6)
                .child(button("base", "底层按钮", width=200, height=32))
                .child(*modal("dlg", text("dlg_title", "确认操作"), button("ok", "确定"),
                              button("cancel", "取消"), width=300)).to_json())
    sem = {n["id"]: n for n in _flatten(json.loads(ov.dump_tree(False)))}
    assert sem["base"]["bounds"][1] == 10.0, sem["base"]["bounds"]
    assert abs(sem["dlg"]["bounds"][0] - (960 - 300) / 2) < 0.6, sem["dlg"]["bounds"]
    assert abs(sem["dlg"]["bounds"][1] - (640 - sem["dlg"]["bounds"][3]) / 2) < 0.6, sem["dlg"]["bounds"]
    top = ov.hit_test(480, 320)
    assert top not in (None, "base", "dlg_backdrop"), top
    # The backdrop is a modal barrier: it intercepts everything behind the dialog.
    assert ov.hit_test(100, 20) == "dlg_backdrop", ov.hit_test(100, 20)
    assert ov.hit_test(900, 600) == "dlg_backdrop", ov.hit_test(900, 600)
    nob = hinoki.App()
    nob.set_tree(col("root", padding=10, gap=6)
                 .child(button("base", "底层按钮", width=200, height=32))
                 .child(*modal("dlg2", button("ok2", "确定"), width=300, backdrop=False)).to_json())
    assert nob.hit_test(100, 20) == "base", nob.hit_test(100, 20)
    ov2 = hinoki.App()
    ov2.set_tree(col("root", padding=10)
                 .child(menu("mnu", button("m1", "一"), button("m2", "二"),
                             x=50, y=60, width=120)).to_json())
    mn = {n["id"]: n for n in _flatten(json.loads(ov2.dump_tree(False)))}
    assert mn["mnu"]["bounds"] == [50.0, 60.0, 120.0, 80.0], mn["mnu"]["bounds"]
    assert ov2.hit_test(100, 70) == "m1", ov2.hit_test(100, 70)
    print("[PASS] overlay layer: zero layout cost, centered/anchor placement, hit-test priority")

    # 9.10 color emoji: RGBA glyph path renders actual colored pixels
    em = hinoki.App()
    em.set_tree(col("root", bg=hex_color("#FFFFFF"), padding=0)
                .child(text("e", "😀 彩色", font_size=32, height=40)).to_json())
    em.render_png("emoji_check.png", 220, 80)
    from PIL import Image as _Img
    _im = _Img.open("emoji_check.png").convert("RGB")
    _px = _im.load()
    colored = sum(1 for yy in range(80) for xx in range(220)
                  if _px[xx, yy][0] != _px[xx, yy][1] or _px[xx, yy][1] != _px[xx, yy][2])
    os.remove("emoji_check.png")
    assert colored > 20, f"color glyph path produced too few colored pixels: {colored}"
    print(f"[PASS] color emoji glyphs (RGBA atlas): {colored} colored pixels")

    # 9.11 image primitive: render a source PNG, display it, verify pixels
    src = hinoki.App()
    src.set_tree(col("root", bg=hex_color("#FF0000"), padding=0)
                 .child(text("t", "", height=40)).to_json())
    src.render_png("img_src.png", 40, 40)
    im_app = hinoki.App()
    im_app.set_tree(col("root", bg=hex_color("#FFFFFF"))
                    .child(img("pic", "img_src.png", width=40, height=40)).to_json())
    im_app.render_png("img_dst.png", 80, 80)
    _im = _Img.open("img_dst.png").convert("RGB")
    _px = _im.load()
    assert _px[10, 10][0] > 200 and _px[10, 10][1] < 60, _px[10, 10]
    os.remove("img_src.png")
    os.remove("img_dst.png")
    print("[PASS] image primitive (PNG decode -> RGBA atlas -> quad)")

    # 9.12 sparkline: polyline prims inside the node
    sp = hinoki.App()
    sp.set_tree(col("root", bg=hex_color("#FFFFFF"))
                .child(sparkline("sp", [1, 5, 2, 8, 3], width=100, height=40,
                                 fg=hex_color("#0000FF"))).to_json())
    sp.render_png("spark_check.png", 120, 60)
    _im = _Img.open("spark_check.png").convert("RGB")
    _px = _im.load()
    blue = sum(1 for yy in range(60) for xx in range(120)
               if _px[xx, yy][2] > 200 and _px[xx, yy][0] < 60)
    os.remove("spark_check.png")
    assert blue > 20, blue
    print(f"[PASS] sparkline: {blue} line pixels")

    # 9.13 RTL text: selection, editing and caret rendering do not panic
    rt = hinoki.App()
    rt.set_tree(col("root").child(inp("rtl", "שלום abc 世界", width=300)).to_json())
    rt.set_focus("rtl")
    rt.set_selection("rtl", 2, 4)
    assert json.loads(rt.selection_state("rtl"))["selected"] == "ום"
    before = json.loads(rt.dump_tree(False))["children"][0]["value"]
    rt.edit_key("backspace")
    after = json.loads(rt.dump_tree(False))["children"][0]["value"]
    assert len(after) < len(before)
    rt.edit_key("left")
    rt.edit_key("left")
    rt.edit_key("right")
    rt.render_png("rtl_check.png", 320, 120)
    os.remove("rtl_check.png")
    print("[PASS] RTL text: selection, editing and caret rendering do not panic")

    # 9.14 table helper composes header + rows into a column
    tb2 = hinoki.App()
    tb2.set_tree(col("root").child(
        table("tbl", ["名称", "状态"], [["a", "完成"], ["b", "进行中"]], widths=[120, 80])
    ).to_json())
    tnodes = {n["id"]: n for n in _flatten(json.loads(tb2.dump_tree(False)))}
    assert tnodes["tbl_r0"]["bounds"][1] > tnodes["tbl_head"]["bounds"][1]
    assert tnodes["tbl_r1"]["bounds"][1] > tnodes["tbl_r0"]["bounds"][1]
    assert tnodes["tbl_c0_1"]["bounds"][0] > tnodes["tbl_c0_0"]["bounds"][0]
    print("[PASS] table helper: header + rows layout")

    # 9.15 rich text: per-span color and bold inside one shaped buffer
    rtx = hinoki.App()
    rtx.set_tree(col("root", bg=hex_color("#FFFFFF"), padding=4)
                 .child(text("rt", "红色文字 RED", font_size=20,
                             spans=[span(0, 4, "#FF0000")])).to_json())
    sem_rt = {n["id"]: n for n in _flatten(json.loads(rtx.dump_tree(False)))}
    assert sem_rt["rt"]["spans"][0]["fg"] is not None
    rtx.render_png("rich_check.png", 300, 60)
    _im = _Img.open("rich_check.png").convert("RGB")
    _px = _im.load()
    red = sum(1 for yy in range(60) for xx in range(300)
              if _px[xx, yy][0] > 150 and _px[xx, yy][1] < 90)
    dark = sum(1 for yy in range(60) for xx in range(300) if max(_px[xx, yy]) < 120)
    os.remove("rich_check.png")
    assert red > 20 and dark > 20, (red, dark)
    print(f"[PASS] rich text spans: {red} red px, {dark} dark px")

    # 9.16 password input: masked in rendering, AI tree and AX; real value edits
    pw = hinoki.App()
    pw.set_tree(col("root").child(password("pin", "1234", width=200)).to_json())
    psem = {n["id"]: n for n in _flatten(json.loads(pw.dump_tree(False)))}
    assert psem["pin"]["value"] == "••••" and psem["pin"]["password"] is True, psem["pin"]
    pax = {n["id"]: n for n in json.loads(pw.ax_tree())}
    assert pax["pin"]["role"] == "PasswordInput", pax["pin"]["role"]
    assert pax["pin"]["value"] == "••••", pax["pin"]["value"]
    pw.set_focus("pin")
    pw.edit_key("insert", "5")
    assert {n["id"]: n for n in _flatten(json.loads(pw.dump_tree(False)))}["pin"]["value"] == "•••••"
    pw.edit_key("backspace")
    assert {n["id"]: n for n in _flatten(json.loads(pw.dump_tree(False)))}["pin"]["value"] == "••••"
    pw.render_png("pw_check.png", 240, 60)
    _im = _Img.open("pw_check.png").convert("RGB")
    _px = _im.load()
    dark = sum(1 for yy in range(60) for xx in range(240) if max(_px[xx, yy]) < 120)
    os.remove("pw_check.png")
    assert dark > 20, dark
    print("[PASS] password input: masked render/AI/AX, real value still edits")

    # 9.16b secret hygiene: raw password values never reach events / trace /
    # diff / IME / selection / submit, while the real value still edits.
    sec = hinoki.App()
    sec.set_tree(col("root")
                 .child(password("pin", "1234", width=200))
                 .child(inp("name", "ab", width=200)).to_json())
    sec.set_focus("pin")
    # events produced by a patch stay masked, non-secret inputs keep their value
    sec.apply_patch(patch("pw-set", {"op": "set_value", "id": "pin", "value": "998877"}))
    evs = json.loads(sec.events())
    assert evs and any(e.get("value") == "••••••" for e in evs), evs
    assert "998877" not in json.dumps(evs), evs
    sec.apply_patch(patch("name-set", {"op": "set_value", "id": "name", "value": "xy"}))
    evs = json.loads(sec.events())
    assert any(e.get("id") == "name" and e.get("value") == "xy" for e in evs), evs
    # typed edits are masked in events; secret_value is the only raw accessor
    sec.set_focus("pin")
    sec.edit_key("insert", "0")
    sec.events()
    assert sec.secret_value("pin") == "9988770", sec.secret_value("pin")
    assert sec.secret_value("name") is None
    # IME preedit / commit / ime_state / dump_tree mask while a password is focused
    sec.simulate_ime("preedit", "abc", None)
    assert json.loads(sec.ime_state())["preedit"] == "•••", sec.ime_state()
    assert "abc" not in sec.dump_tree(False)
    sec.simulate_ime("commit", "隐", None)
    evs = json.loads(sec.events())
    assert "隐" not in json.dumps(evs, ensure_ascii=False), evs
    assert find_node(sec, "pin")["value"] == "••••••••", find_node(sec, "pin")["value"]
    # selection_state and submit keep the value private too
    sec.set_selection("pin", 0, 2)
    assert json.loads(sec.selection_state("pin"))["selected"] == "••"
    sec.set_selection("pin", 0, 0)
    sec.edit_key("enter")
    evs = json.loads(sec.events())
    assert any(e.get("type") == "submit" and e.get("value") == "••••••••" for e in evs), evs
    assert "9988770" not in json.dumps(evs), evs
    # token-budgeted inspect view is masked as well
    assert "9988770" not in sec.inspect()
    # diff_tree masks password changes and reports the redacted id list
    pinned = col("root").child(password("pin", "1234", width=200)).to_json()
    sec.set_tree(pinned)
    assert json.loads(sec.diff_tree()).get("initial") is True
    sec.apply_patch(patch("pw2", {"op": "set_value", "id": "pin", "value": "555555"}))
    d2 = json.loads(sec.diff_tree())
    raw = json.dumps(d2, ensure_ascii=False)
    assert "555555" not in raw and "pin" in d2.get("redacted", []), d2
    assert "••••••" in [op.get("value") for op in d2["ops"] if op["op"] == "set_value"], d2
    # trace never stores the raw secret and replaying it reproduces the same view
    sec.set_focus(None)  # focus is not part of the trace below; avoid preedit keys in dump
    sec.start_trace("pw_trace.jsonl")
    sec.set_tree(pinned)
    sec.apply_patch(patch("pw3", {"op": "set_value", "id": "pin", "value": "s3cret!"}))
    sec.stop_trace()
    with open("pw_trace.jsonl", encoding="utf-8") as f:
        trace_text = f.read()
    assert "s3cret" not in trace_text and "555555" not in trace_text, trace_text
    expected_pw = sec.dump_tree(True)
    rep = hinoki.App()
    rep.replay("pw_trace.jsonl")
    os.remove("pw_trace.jsonl")
    assert rep.dump_tree(True) == expected_pw, "replayed password view diverged"
    # tree / patch validation: duplicate ids rejected, atomic rollback intact
    bad = hinoki.App()
    try:
        bad.set_tree(json.dumps({"id": "root", "role": "column", "children": [
            {"id": "dup", "role": "text", "label": "a"},
            {"id": "dup", "role": "text", "label": "b"}]}))
        raise AssertionError("duplicate id tree accepted")
    except ValueError:
        pass
    bad.set_tree(col("root").child(text("a", "A")).to_json())
    try:
        bad.apply_patch(patch("dup-ins",
                              {"op": "set_label", "id": "a", "label": "changed"},
                              {"op": "insert", "parent": "root", "index": 0,
                               "node": {"id": "a", "role": "text", "label": "dup"}}))
        raise AssertionError("duplicate insert accepted")
    except ValueError:
        pass
    assert find_node(bad, "a")["label"] == "A", "failed patch must roll back"
    assert len(list(_flatten(json.loads(bad.dump_tree(False))))) == 2
    big = json.dumps({"tx": "big", "ops": [{"op": "set_label", "id": "a", "label": "x"}] * 5000})
    try:
        bad.apply_patch(big)
        raise AssertionError("oversized patch accepted")
    except ValueError:
        pass
    print("[PASS] secret hygiene + tree/patch validation (dup ids, op cap, trace mask)")

    # 9.17 collapsing section + toast overlays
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
    print("[PASS] collapsing section + toast helpers")

    # 9.18 RTL mixed text: selection/editing stay logical (bidi is display-only)
    rb = hinoki.App()
    rb.set_tree(col("root")
                .child(inp("mix", "שלום abc 世界", width=300))
                .child(textarea("ml", "abc שלום\nשלום abc", height=80)).to_json())
    rb.set_focus("mix")
    rb.set_selection("mix", 0, 3)
    assert json.loads(rb.selection_state("mix"))["selected"] == "שלו"
    rb.edit_key("insert", "X")
    assert json.loads(rb.dump_tree(False))["children"][0]["value"] == "Xם abc 世界"
    rb.set_focus("ml")
    rb.set_selection("ml", 5, 5)
    rb.edit_key("down")
    assert json.loads(rb.selection_state("ml"))["focus"] > 8, "down must leave line 0"
    rb.render_png("rtl_mix.png", 360, 160)
    os.remove("rtl_mix.png")
    print("[PASS] RTL mixed text: logical selection/edit + bidi render")

    # 9.19 crisp text: subpixel (RGB) antialiasing produces channel fringes at glyph edges
    cr = hinoki.App()
    cr.set_tree(col("root", bg=hex_color("#FFFFFF"), padding=8)
                .child(text("cr", "Crisp 清晰文字 lI1", font_size=16, height=28,
                            fg=hex_color("#000000"))).to_json())
    cr.render_png("crisp_check.png", 320, 56)
    _im = _Img.open("crisp_check.png").convert("RGB")
    _px = _im.load()
    dark = fringe = 0
    for yy in range(56):
        for xx in range(320):
            r, g, b = _px[xx, yy]
            if max(r, g, b) < 80:
                dark += 1
            elif min(r, g, b) < 250 and (abs(r - g) + abs(g - b) + abs(r - b)) >= 8:
                fringe += 1
    os.remove("crisp_check.png")
    assert dark > 100, f"glyph cores missing: dark={dark}"
    assert fringe > 30, f"no subpixel channel fringes found: {fringe}"
    print(f"[PASS] crisp text: RGB subpixel AA ({dark} core px, {fringe} fringe px)")

    # 9.20 layout stamp: unchanged trees reuse the completed layout; mutations re-run it
    lc = hinoki.App()
    lc.set_tree(col("root", padding=8, gap=6)
                .child(text("lt", "layout stamp"))
                .child(button("lb", "按钮", width=80)).to_json())
    _, h0 = lc.viewport()
    n0 = lc.layout_count()
    lc.dump_tree(False)
    n1 = lc.layout_count()
    lc.dump_tree(False)
    lc.hit_test(5, 5)
    lc.inspect(200, 4)
    assert lc.layout_count() == n1, "unchanged tree must not re-layout"
    lc.apply_patch(patch("l1", {"op": "set_label", "id": "lt", "label": "changed"}))
    assert lc.layout_count() == n1 + 1, "mutation must re-layout exactly once"
    print(f"[PASS] layout stamp: inspect/hit/dump reuse layout (count {n0}->{n1}->{lc.layout_count()})")

    # 9.21 wrapped text auto-grow + multiline input soft-wrap height
    wh = hinoki.App()
    long_para = "自动换行的文本节点会按照实际宽度计算视觉行数并自动增高，" * 2
    wh.set_tree(col("root", padding=8, gap=6)
                .child(text("para", long_para, wrap=True, width=160, font_size=14)).to_json())
    narrow_para = {n["id"]: n for n in _flatten(json.loads(wh.dump_tree(False)))}["para"]["bounds"][3]
    wh.set_tree(col("root", padding=8, gap=6)
                .child(text("para", long_para, wrap=True, width=900, font_size=14)).to_json())
    wide_para = {n["id"]: n for n in _flatten(json.loads(wh.dump_tree(False)))}["para"]["bounds"][3]
    assert narrow_para > wide_para + 20, (narrow_para, wide_para)
    # A plain (non-wrap) text node stays single-line regardless of width.
    wh.set_tree(col("root", padding=8, gap=6)
                .child(text("plain", long_para, width=160, font_size=14)).to_json())
    plain_h = {n["id"]: n for n in _flatten(json.loads(wh.dump_tree(False)))}["plain"]["bounds"][3]
    assert plain_h < narrow_para, (plain_h, narrow_para)
    # Multiline input: one logical line long enough to soft-wrap grows with line count.
    ml = hinoki.App()
    ml.set_tree(col("root", padding=8, width=160)
                .child(inp("ta", "很长的单行输入内容" * 8, multiline=True, width=140)).to_json())
    h_wrap = {n["id"]: n for n in _flatten(json.loads(ml.dump_tree(False)))}["ta"]["bounds"][3]
    ml.set_tree(col("root", padding=8, width=1400)
                .child(inp("ta", "很长的单行输入内容" * 8, multiline=True, width=1400)).to_json())
    h_one = {n["id"]: n for n in _flatten(json.loads(ml.dump_tree(False)))}["ta"]["bounds"][3]
    assert h_wrap > h_one, (h_wrap, h_one)
    ml.set_tree(col("root", padding=8, width=160)
                .child(inp("ta", "第一行\n第二行", multiline=True, width=140)).to_json())
    h_two = {n["id"]: n for n in _flatten(json.loads(ml.dump_tree(False)))}["ta"]["bounds"][3]
    assert abs(h_two - (2 * round(14 * 1.35) + 12)) < 0.01, h_two
    print(f"[PASS] auto height: wrap text {wide_para}->{narrow_para}px, multiline input {h_one}->{h_wrap}px, 2 lines {h_two}px")

    # 9.22 RTL visual-order navigation: arrows/caret follow visual (bidi) order
    rn = hinoki.App()
    rn.set_tree(col("root")
                .child(inp("heb", "אבגד", width=300))
                .child(inp("mix", "abc אבג", width=300))
                .child(inp("ml", "abcdefgh\n12345678", multiline=True, width=300, height=90)).to_json())
    rn.set_focus("heb")
    rn.set_selection("heb", 4, 4)
    rn.edit_key("right")
    assert json.loads(rn.selection_state("heb"))["focus"] == 3, "visual right in RTL = logical -1"
    rn.edit_key("left")
    assert json.loads(rn.selection_state("heb"))["focus"] == 4, "visual left in RTL = logical +1"
    rn.set_selection("heb", 0, 0)
    rn.edit_key("left")
    assert json.loads(rn.selection_state("heb"))["focus"] == 1
    rn.edit_key("right")
    assert json.loads(rn.selection_state("heb"))["focus"] == 0
    # Mixed LTR(base)+RTL: moving visually right from after "abc " enters the RTL run at its logical end.
    rn.set_focus("mix")
    rn.set_selection("mix", 4, 4)
    rn.edit_key("right")
    assert json.loads(rn.selection_state("mix"))["focus"] == 7, rn.selection_state("mix")
    rn.edit_key("left")
    assert json.loads(rn.selection_state("mix"))["focus"] == 4
    # Visual-column up/down across lines.
    rn.set_focus("ml")
    rn.set_selection("ml", 12, 12)
    rn.edit_key("up")
    assert json.loads(rn.selection_state("ml"))["focus"] == 3
    rn.edit_key("down")
    assert json.loads(rn.selection_state("ml"))["focus"] == 12
    rn.set_selection("ml", 12, 12)
    rn.edit_key("home")
    assert json.loads(rn.selection_state("ml"))["focus"] == 9
    rn.edit_key("end")
    assert json.loads(rn.selection_state("ml"))["focus"] == 17
    rn.render_png("rtl_nav.png", 340, 160)
    os.remove("rtl_nav.png")
    print("[PASS] RTL visual-order navigation: arrows in bidi order, visual column up/down, visual home/end")

    # 9.23 widget kit: alert / tag / avatar / toolbar / breadcrumb / TabList / Stepper
    wk = hinoki.App()
    tabs = TabList("wt", ["概览", "设置"], active=0, width=90)
    stepper = Stepper("qty", value=2, lo=0, hi=3, step=1)
    wk.set_tree(col("root", padding=10, gap=8)
                .child(alert("al", "保存成功", kind="success"))
                .child(row("who", gap=8)
                       .child(avatar("av", "洛", size=36))
                       .child(tag("tg", "在线", tone="success", width=64, height=22)))
                .child(toolbar("tb", button("tb1", "新建", width=70),
                               button("tb2", "删除", width=70)))
                .child(breadcrumb("bc", ["首页", "项目", "详情"]))
                .child(tabs.el())
                .child(stepper.el())
                .to_json())
    wsem = {n["id"]: n for n in _flatten(json.loads(wk.dump_tree(False)))}
    wax = {n["id"]: n for n in json.loads(wk.ax_tree())}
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
    wax = {n["id"]: n for n in json.loads(wk.ax_tree())}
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
    assert stepper.value == 3 and {n["id"]: n for n in _flatten(json.loads(wk.dump_tree(False)))}["qty_val"]["label"] == "3"
    wk.apply_patch(patch("s2", {"op": "click", "id": "qty_inc"}))
    for ev in json.loads(wk.events()):
        stepper.handle(wk, ev)
    assert stepper.value == 3, "clamped at hi"
    wk.apply_patch(patch("s3", {"op": "click", "id": "qty_dec"}))
    for ev in json.loads(wk.events()):
        stepper.handle(wk, ev)
    assert stepper.value == 2
    wk.render_png("widgets_check.png", 460, 360)
    assert os.path.getsize("widgets_check.png") > 3000
    os.remove("widgets_check.png")
    print("[PASS] widget kit: alert/tag/avatar/toolbar/breadcrumb/TabList/Stepper (roles, layout, events)")

    # 10. trace replay determinism (includes ime_commit + AX-driven patches)
    app.stop_trace()
    expected = app.dump_tree(True)
    app2 = hinoki.App()
    stats = json.loads(app2.replay("trace.jsonl"))
    assert stats["applied"] >= 4, stats
    assert app2.dump_tree(True) == expected, "replay diverged"
    print(f"[PASS] trace replay determinism: applied={stats['applied']}, events={stats['events']}")

    # 11. MCP stdio server: initialize / tools/list / tools/call roundtrip (headless)
    proc = subprocess.Popen(
        [sys.executable, "-u", "mcp_server.py"],
        stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL,
        text=True, encoding="utf-8",
    )

    def rpc(obj):
        proc.stdin.write(json.dumps(obj, ensure_ascii=False) + "\n")
        proc.stdin.flush()
        return json.loads(proc.stdout.readline())

    init = rpc({"jsonrpc": "2.0", "id": 1, "method": "initialize",
                "params": {"protocolVersion": "2024-11-05", "capabilities": {},
                           "clientInfo": {"name": "selftest", "version": "0"}}})
    assert init["result"]["serverInfo"]["name"] == "hinoki", init
    proc.stdin.write(json.dumps({"jsonrpc": "2.0", "method": "notifications/initialized"}) + "\n")
    proc.stdin.flush()
    tl = rpc({"jsonrpc": "2.0", "id": 2, "method": "tools/list"})
    names = {t["name"] for t in tl["result"]["tools"]}
    assert {"set_tree", "patch", "inspect", "screenshot"} <= names, names
    tree = json.dumps({"id": "root", "role": "column",
                       "children": [{"id": "hi", "role": "text", "label": "来自 MCP"}]},
                      ensure_ascii=False)
    call = rpc({"jsonrpc": "2.0", "id": 3, "method": "tools/call",
                "params": {"name": "set_tree", "arguments": {"tree": tree}}})
    assert call["result"]["isError"] is False, call
    call = rpc({"jsonrpc": "2.0", "id": 4, "method": "tools/call",
                "params": {"name": "inspect", "arguments": {"max_tokens": 200, "max_depth": 3}}})
    assert "hi" in call["result"]["content"][0]["text"]
    bad = rpc({"jsonrpc": "2.0", "id": 5, "method": "tools/call",
               "params": {"name": "patch",
                          "arguments": {"patch": json.dumps({"tx": "x", "ops": [
                              {"op": "set_label", "id": "ghost", "label": "x"}]})}}})
    assert bad["result"]["isError"] is True, bad
    proc.stdin.close()
    proc.wait(timeout=10)
    print("[PASS] MCP stdio server: initialize / tools/list / tools/call roundtrip")

    # 11b. MCP hardening: --read-only blocks mutating tools, --screenshot-dir confines paths
    proc2 = subprocess.Popen(
        [sys.executable, "-u", "mcp_server.py", "--read-only", "--screenshot-dir", "mcp_shots"],
        stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL,
        text=True, encoding="utf-8",
    )

    def rpc2(obj):
        proc2.stdin.write(json.dumps(obj, ensure_ascii=False) + "\n")
        proc2.stdin.flush()
        return json.loads(proc2.stdout.readline())

    rpc2({"jsonrpc": "2.0", "id": 1, "method": "initialize",
          "params": {"protocolVersion": "2024-11-05", "capabilities": {},
                     "clientInfo": {"name": "selftest", "version": "0"}}})
    r = rpc2({"jsonrpc": "2.0", "id": 2, "method": "tools/call",
              "params": {"name": "patch",
                         "arguments": {"patch": json.dumps({"tx": "ro", "ops": [
                             {"op": "click", "id": "x"}]})}}})
    assert r["result"]["isError"] is True and "read-only" in r["result"]["content"][0]["text"], r
    r = rpc2({"jsonrpc": "2.0", "id": 3, "method": "tools/call",
              "params": {"name": "screenshot",
                         "arguments": {"path": "../escape.png", "width": 120, "height": 60}}})
    assert r["result"]["isError"] is False, r
    saved = json.loads(r["result"]["content"][0]["text"])["saved"]
    assert os.path.realpath(saved).startswith(os.path.realpath("mcp_shots") + os.sep), saved
    assert os.path.exists(saved)
    os.remove(saved)
    try:
        os.rmdir("mcp_shots")
    except OSError:
        pass
    proc2.stdin.close()
    proc2.wait(timeout=10)
    print("[PASS] MCP hardening: read-only mode + confined screenshot dir")

    if os.environ.get("HINOKI_HEADLESS_ONLY"):
        print("\nALL PASS (headless groups; window/IME/UIA tests skipped)")
        return

    # 12. dirty-frame gating on live window
    app.start()
    for _ in range(40):  # wait for first GPU frame (WARP init can take ~1s)
        if app.draw_count() > 0:
            break
        time.sleep(0.1)
    c0 = app.draw_count()
    assert c0 >= 1, "window never drew a frame"
    prims = app.prim_count()
    assert prims > 20, f"GPU SDF instanced pass not active: {prims} prims"
    time.sleep(1.0)
    c1 = app.draw_count()
    assert c1 == c0, f"idle redraw: {c0} -> {c1}"
    app.apply_patch(patch("t4", {"op": "set_label", "id": "title", "label": "按需重绘生效"}))
    time.sleep(0.5)
    c2 = app.draw_count()
    assert c2 == c1 + 1, f"expected exactly 1 redraw: {c1} -> {c2}"
    print(f"[PASS] GPU SDF instanced pass ({prims} prims) + dirty-frame gating: idle {c0}->{c1}, after patch {c1}->{c2}")

    # 12.5 multiple windows share one event loop (winit allows one loop per process)
    app2 = hinoki.App()
    app2.set_tree(col("root2", padding=10, bg=hex_color("#E8F0E8"))
                  .child(text("t2", "第二个窗口", font_size=20)).to_json())
    app2.start()
    for _ in range(40):
        if app2.draw_count() > 0:
            break
        time.sleep(0.1)
    assert app2.draw_count() > 0, "second window never drew"
    app2.apply_patch(patch("t-2", {"op": "set_label", "id": "t2", "label": "第二窗口已更新"}))
    time.sleep(0.5)
    assert app2.draw_count() > 1, "second window did not redraw after patch"
    app2.stop()
    for _ in range(40):
        if not app2.is_running():
            break
        time.sleep(0.05)
    time.sleep(0.3)
    assert app.is_running(), "first window must survive the second one closing"
    print("[PASS] multi-window: 2 windows on one event loop, second closed cleanly")

    # 13. real Win32 IME enable/disable gating on the live window
    import ctypes
    from ctypes import wintypes
    u32 = ctypes.windll.user32
    u32.FindWindowW.restype = wintypes.HWND
    u32.FindWindowW.argtypes = [wintypes.LPCWSTR, wintypes.LPCWSTR]
    u32.SendMessageW.restype = ctypes.c_ssize_t
    u32.SendMessageW.argtypes = [wintypes.HWND, wintypes.UINT, wintypes.WPARAM, wintypes.LPARAM]
    hwnd = 0
    for _ in range(30):
        hwnd = u32.FindWindowW(None, "Hinoki · Rust wgpu + Python")
        if hwnd:
            break
        time.sleep(0.05)
    assert hwnd, "window not found for IME check"
    app.set_focus("username")
    time.sleep(0.2)
    u32.SendMessageW(hwnd, 0x010D, 0, 0)  # WM_IME_STARTCOMPOSITION
    for _ in range(30):
        if json.loads(app.ime_state())["active"]:
            break
        time.sleep(0.05)
    assert json.loads(app.ime_state())["active"] is True, "IME was not enabled on focused input"
    app.set_focus(None)
    time.sleep(0.2)
    assert json.loads(app.ime_state())["active"] is False, "IME was not disabled on focus loss"
    print("[PASS] real Win32 IME enable/disable gating")

    # 14. real Windows UIA provider registration + AccessKit activation
    uia = ctypes.windll.uiautomationcore
    uia.UiaHasServerSideProvider.restype = wintypes.BOOL
    uia.UiaHasServerSideProvider.argtypes = [wintypes.HWND]
    assert bool(uia.UiaHasServerSideProvider(hwnd)) is True, "no UIA server-side provider"
    for _ in range(30):
        if app.ax_active():
            break
        time.sleep(0.05)
    assert app.ax_active() is True, "AccessKit tree was not activated by UIA"
    assert len(json.loads(app.ax_tree())) >= 10
    print("[PASS] real Windows UIA provider + AccessKit activated")

    # 15. incremental AX push: one small patch sends a fraction of the tree
    before = json.loads(app.ax_update_stats())
    app.apply_patch(patch("ax-inc", {"op": "set_label", "id": "title", "label": "增量 AX 推送"}))
    after = before
    for _ in range(40):
        after = json.loads(app.ax_update_stats())
        if 1 <= after["sent_last"] < after["nodes"]:
            break
        time.sleep(0.05)
    assert after["sent_total"] > before["sent_total"], (before, after)
    assert 1 <= after["sent_last"] < after["nodes"], after
    print(f"[PASS] incremental AX push: {after['sent_last']}/{after['nodes']} nodes after one patch")

    app.stop()
    print("\nALL PASS")


if __name__ == "__main__":
    main()
