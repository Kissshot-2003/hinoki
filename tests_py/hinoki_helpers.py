"""Shared fixtures/helpers for the pytest suite, extracted from the old
``selftest.py`` script so individual tests stay small and order-independent.
"""
import json

import hinoki
from hinoki_api import (
    button, checkbox, col, hex_color, input as inp, patch, row, slider, text, textarea,
)

TRACE_TX = "t1"

PATCH_T1 = patch("t1", {"op": "set_label", "id": "title", "label": "AI 已接管"})
PATCH_T2 = patch(
    "t2",
    {"op": "set_value", "id": "username", "value": "WorkBuddy"},
    {"op": "set_value", "id": "agree", "value": "0"},
    {"op": "set_value", "id": "volume", "value": "88"},
    {"op": "set_enabled", "id": "btn_cancel", "enabled": False},
    {"op": "click", "id": "btn_primary"},
)
PATCH_T5 = patch("t5", {"op": "set_value", "id": "username", "value": "洛橙"})


def flatten(node):
    yield node
    for c in node.get("children", []):
        yield from flatten(c)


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


def edit_ui():
    return (
        col("root", padding=20, gap=12, bg=hex_color("#F4F6FA"))
        .child(inp("name", "Hello世界", width=300, fg=hex_color("#141E33")))
        .child(textarea("notes", "第一行 alpha\n第二行 beta\n第三行 gamma", width=340, height=92, fg=hex_color("#141E33")))
    )


def new_app(ui=None):
    """A fresh App holding ``ui`` (defaults to :func:`build_ui`)."""
    app = hinoki.App()
    app.set_tree((ui or build_ui()).to_json())
    return app


def semantic(app, compact=False):
    """Map of node id -> node for the current semantic tree."""
    return {n["id"]: n for n in flatten(json.loads(app.dump_tree(compact)))}


def ax_nodes(app):
    """Map of node id -> node for the current AccessKit projection."""
    return {n["id"]: n for n in json.loads(app.ax_tree())}


def apply_t1(app):
    app.apply_patch(PATCH_T1)


def apply_t2(app):
    app.apply_patch(PATCH_T2)


def apply_t5(app):
    app.apply_patch(PATCH_T5)


def setup_after_t1_t2(app):
    """State of the old selftest's shared app right after blocks 3-5."""
    apply_t1(app)
    apply_t2(app)


def setup_like_ax_block(app):
    """Reproduce the old selftest's shared-app state at its AccessKit blocks:
    t1/t2/t5 patches plus an IME preedit+commit of "南京" into ``username``."""
    setup_after_t1_t2(app)
    apply_t5(app)
    app.set_focus("username")
    app.simulate_ime("enabled")
    app.simulate_ime("preedit", "南京", (0, 3))
    app.simulate_ime("commit", "南京")
    app.set_focus(None)
    app.simulate_ime("disabled")


def edit_sequence(ed):
    """Run the full editing/selection/clipboard/IME/AX sequence from the old
    selftest. Used by the ``selection_initial.png`` screenshot test; the
    functional test in ``test_text.py`` repeats it with intermediate asserts.
    """
    ed.set_selection("name", 5, 7)
    ed.edit_key("insert", "Rust")
    ed.edit_key("home")
    ed.edit_key("right", shift=True)
    ed.edit_key("right", shift=True)
    ed.edit_key("left")
    ed.edit_key("a", ctrl=True)
    ed.edit_key("c", ctrl=True)
    ed.set_selection("name", 5, 5)
    ed.edit_key("v", ctrl=True)
    ed.set_selection("name", 6, 6)
    ed.edit_key("backspace")
    ed.apply_patch(patch("gr1", {"op": "set_text", "id": "name", "value": "x👨‍👩‍👧y", "selection": [6, 6]}))
    ed.edit_key("backspace")
    ed.apply_patch(patch("gr2", {"op": "set_text", "id": "name", "value": "e\u0301z", "selection": [2, 2]}))
    ed.edit_key("left")
    ed.set_selection("name", 2, 2)
    ed.edit_key("backspace")
    ed.apply_patch(patch("u0", {"op": "set_text", "id": "name", "value": "", "selection": [0, 0]}))
    ed.edit_key("insert", "abc")
    ed.edit_key("insert", "d")
    ed.edit_key("z", ctrl=True)
    ed.edit_key("z", ctrl=True)
    ed.edit_key("y", ctrl=True)
    ed.edit_key("y", ctrl=True)
    ed.apply_patch(patch("sel-rep", {"op": "set_text", "id": "name", "value": "HelloWorld", "selection": [5, 10]}))
    ed.simulate_ime("enabled")
    ed.simulate_ime("preedit", "ni", (0, 2))
    ed.simulate_ime("commit", "你")
    ed.simulate_ime("disabled")
    ed.set_focus("notes")
    ed.edit_key("end")
    ed.edit_key("enter")
    ed.edit_key("insert", "新行")
    ed.edit_key("up")
    ed.edit_key("home")
    ed.set_focus("name")
    ed.events()
    ed.edit_key("enter")
    ed.set_selection("name", 0, 5)
    ed.apply_patch(patch("ax-prep", {"op": "set_text", "id": "name", "value": "abcdef", "selection": [1, 4]}))
    ed.simulate_ax_action("set_text_selection", "name", "2:5")
    ed.simulate_ax_action("replace_selected_text", "name", "XY")
