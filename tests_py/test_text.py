"""Keyboard operation, IME, editing/selection, RTL text and text rendering."""
import json

from PIL import Image

import hinoki
from hinoki_api import button, checkbox, col, hex_color, input as inp, link, patch, radio, slider, switch, text, textarea
from hinoki_helpers import (
    PATCH_T5, ax_nodes, build_ui, edit_ui, flatten, new_app, semantic, setup_after_t1_t2,
)


def test_tab_focus_traversal_forward_wrap_and_reverse():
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


def test_keyboard_operation_of_focused_controls():
    kb = hinoki.App()
    kb.set_tree(
        col("root", padding=10, gap=8)
        .child(button("kbtn", "执行"))
        .child(checkbox("kchk", "同意"))
        .child(switch("ksw", "开关"))
        .child(radio("krd", "单选"))
        .child(link("klnk", "链接"))
        .child(slider("ksld", 50, width=200))
        .child(inp("ktxt", "ab"))
        .to_json()
    )

    def kb_val(node_id):
        return semantic(kb)[node_id]["value"]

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


def test_ime_preedit_commit_utf8_clamp_and_focus_gating():
    app = new_app()
    app.apply_patch(PATCH_T5)
    app.set_focus("username")
    app.simulate_ime("enabled")
    app.simulate_ime("preedit", "nan", (0, 3))
    im = json.loads(app.ime_state())
    assert im["active"] is True and im["preedit"] == "nan" and im["selection"] == [0, 3], im
    by_id = {n["id"]: n for n in json.loads(app.dump_tree(True))["children"][2]["children"]}
    assert by_id["username"]["value"] == "洛橙", "preedit must not mutate value"
    assert by_id["username"]["preedit"] == "nan"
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


def test_selection_multiline_editing_clipboard_ime_ax_and_replay(tmp_path):
    ed = hinoki.App()
    trace = tmp_path / "trace_edit.jsonl"
    ed.start_trace(str(trace))
    ed.set_tree(edit_ui().to_json())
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
    ax_name = ax_nodes(ed)["name"]
    assert ax_name["selection"] == [0, 5] and "SetTextSelection" in ax_name["actions"]
    ed.apply_patch(patch("ax-prep", {"op": "set_text", "id": "name", "value": "abcdef", "selection": [1, 4]}))
    ed.simulate_ax_action("set_text_selection", "name", "2:5")
    assert json.loads(ed.selection_state("name"))["selected"] == "cde"
    ed.simulate_ax_action("replace_selected_text", "name", "XY")
    assert json.loads(ed.dump_tree(False))["children"][0]["value"] == "abXYf"
    ed.stop_trace()
    ed_expected = ed.dump_tree(True)
    ed2 = hinoki.App()
    ed2.replay(str(trace))
    assert ed2.dump_tree(True) == ed_expected, "edit/selection trace replay diverged"


def test_rtl_text_selection_editing_and_caret_survive(tmp_path):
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
    rt.render_png(str(tmp_path / "rtl_check.png"), 320, 120)


def test_rtl_mixed_text_keeps_logical_selection_and_editing(tmp_path):
    rb = hinoki.App()
    rb.set_tree(
        col("root")
        .child(inp("mix", "שלום abc 世界", width=300))
        .child(textarea("ml", "abc שלום\nשלום abc", height=80))
        .to_json()
    )
    rb.set_focus("mix")
    rb.set_selection("mix", 0, 3)
    assert json.loads(rb.selection_state("mix"))["selected"] == "שלו"
    rb.edit_key("insert", "X")
    assert json.loads(rb.dump_tree(False))["children"][0]["value"] == "Xם abc 世界"
    rb.set_focus("ml")
    rb.set_selection("ml", 5, 5)
    rb.edit_key("down")
    assert json.loads(rb.selection_state("ml"))["focus"] > 8, "down must leave line 0"
    rb.render_png(str(tmp_path / "rtl_mix.png"), 360, 160)


def test_crisp_text_renders_subpixel_fringes(tmp_path):
    cr = hinoki.App()
    cr.set_tree(
        col("root", bg=hex_color("#FFFFFF"), padding=8)
        .child(text("cr", "Crisp 清晰文字 lI1", font_size=16, height=28, fg=hex_color("#000000")))
        .to_json()
    )
    shot = tmp_path / "crisp_check.png"
    cr.render_png(str(shot), 320, 56)
    px = Image.open(shot).convert("RGB").load()
    dark = fringe = 0
    for yy in range(56):
        for xx in range(320):
            r, g, b = px[xx, yy]
            if max(r, g, b) < 80:
                dark += 1
            elif min(r, g, b) < 250 and (abs(r - g) + abs(g - b) + abs(r - b)) >= 8:
                fringe += 1
    assert dark > 100, f"glyph cores missing: dark={dark}"
    assert fringe > 30, f"no subpixel channel fringes found: {fringe}"


def test_wrapped_text_auto_height_and_multiline_input():
    wh = hinoki.App()
    long_para = "自动换行的文本节点会按照实际宽度计算视觉行数并自动增高，" * 2
    wh.set_tree(
        col("root", padding=8, gap=6)
        .child(text("para", long_para, wrap=True, width=160, font_size=14))
        .to_json()
    )
    narrow_para = semantic(wh)["para"]["bounds"][3]
    wh.set_tree(
        col("root", padding=8, gap=6)
        .child(text("para", long_para, wrap=True, width=900, font_size=14))
        .to_json()
    )
    wide_para = semantic(wh)["para"]["bounds"][3]
    assert narrow_para > wide_para + 20, (narrow_para, wide_para)
    # A plain (non-wrap) text node stays single-line regardless of width.
    wh.set_tree(
        col("root", padding=8, gap=6)
        .child(text("plain", long_para, width=160, font_size=14))
        .to_json()
    )
    plain_h = semantic(wh)["plain"]["bounds"][3]
    assert plain_h < narrow_para, (plain_h, narrow_para)
    # Multiline input: one logical line long enough to soft-wrap grows with line count.
    ml = hinoki.App()
    ml.set_tree(
        col("root", padding=8, width=160)
        .child(inp("ta", "很长的单行输入内容" * 8, multiline=True, width=140))
        .to_json()
    )
    h_wrap = semantic(ml)["ta"]["bounds"][3]
    ml.set_tree(
        col("root", padding=8, width=1400)
        .child(inp("ta", "很长的单行输入内容" * 8, multiline=True, width=1400))
        .to_json()
    )
    h_one = semantic(ml)["ta"]["bounds"][3]
    assert h_wrap > h_one, (h_wrap, h_one)
    ml.set_tree(
        col("root", padding=8, width=160)
        .child(inp("ta", "第一行\n第二行", multiline=True, width=140))
        .to_json()
    )
    h_two = semantic(ml)["ta"]["bounds"][3]
    assert abs(h_two - (2 * round(14 * 1.35) + 12)) < 0.01, h_two


def test_rtl_visual_order_navigation(tmp_path):
    rn = hinoki.App()
    rn.set_tree(
        col("root")
        .child(inp("heb", "אבגד", width=300))
        .child(inp("mix", "abc אבג", width=300))
        .child(inp("ml", "abcdefgh\n12345678", multiline=True, width=300, height=90))
        .to_json()
    )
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
    rn.render_png(str(tmp_path / "rtl_nav.png"), 340, 160)
