"""Semantic tree, token-budget inspect, diff/apply_patch loop, atomic rollback,
controls/events, trace replay and the MCP stdio server (headless).

Migrated from the first sections of the old monolithic ``selftest.py``.
"""
import json
import subprocess
import sys
from pathlib import Path

import hinoki
from hinoki_api import col, patch
from hinoki_helpers import (
    PATCH_T1, PATCH_T2, PATCH_T5, apply_t1, apply_t2, build_ui, new_app,
)

ROOT = Path(__file__).resolve().parents[1]


def test_semantic_tree_bounds_and_control_values():
    app = new_app()
    tree = json.loads(app.dump_tree(True))
    assert tree["bounds"] == [0.0, 0.0, 960.0, 640.0], tree["bounds"]
    by_id = {n["id"]: n for n in tree["children"][2]["children"]}
    assert by_id["username"]["value"] == "洛橙"
    assert by_id["agree"]["value"] == "1"
    assert by_id["volume"]["value"] == "65"


def test_inspect_respects_token_budget_and_prefers_interactive_nodes():
    app = new_app()
    view = json.loads(app.inspect(320, 5))
    assert view["truncated"] is True
    assert view["est_tokens"] <= 320, view["est_tokens"]
    roots = {n["id"]: n for n in view["tree"]["children"]}
    assert "card" in roots, roots.keys()
    ids = [n["id"] for n in roots["card"]["children"]]
    assert ids and ids[0] in ("username", "agree", "volume", "btn_primary", "btn_cancel"), ids


def test_diff_tree_to_apply_patch_closed_loop():
    app = new_app()
    first = json.loads(app.diff_tree())
    assert first.get("initial") is True
    assert app.apply_patch(json.dumps(first))  # initial payload is a safe no-op
    app.apply_patch(patch("t1", {"op": "set_label", "id": "title", "label": "AI 已接管"}))
    d = json.loads(app.diff_tree())
    assert d["ops"] == [{"op": "set_label", "id": "title", "label": "AI 已接管"}], d["ops"]
    assert app.apply_patch(json.dumps(d))


def test_atomic_patch_rollback_leaves_tree_unchanged():
    app = new_app()
    apply_t1(app)
    try:
        app.apply_patch(
            patch(
                "bad",
                {"op": "set_label", "id": "title", "label": "不该生效"},
                {"op": "set_label", "id": "ghost", "label": "x"},
            )
        )
        raise AssertionError("should have failed")
    except ValueError as e:
        assert "rolled back" in str(e)
    assert json.loads(app.dump_tree(True))["children"][0]["label"] == "AI 已接管"


def test_controls_disabled_guard_scripted_events_and_queue_cap():
    app = new_app()
    apply_t2(app)
    evs = json.loads(app.events())
    assert any(e.get("id") == "btn_primary" for e in evs), evs
    try:
        app.apply_patch(patch("t3", {"op": "click", "id": "btn_cancel"}))
        raise AssertionError("disabled click should fail")
    except ValueError:
        pass

    # 5.5 event queue stays bounded when the consumer never drains it
    app.apply_patch(patch("cap", *[{"op": "click", "id": "btn_primary"}] * 1100))
    capped = json.loads(app.events())
    assert len(capped) == 1024, len(capped)


def test_trace_replay_is_deterministic(tmp_path):
    trace = tmp_path / "trace.jsonl"
    # Start the trace *before* the first set_tree so the log contains the initial
    # tree (replaying onto any fresh App must converge to the same tree).
    app = hinoki.App()
    app.start_trace(str(trace))
    app.set_tree(build_ui().to_json())
    app.apply_patch(PATCH_T1)
    app.apply_patch(PATCH_T2)
    app.apply_patch(PATCH_T5)
    app.set_focus("username")
    app.simulate_ime("enabled")
    app.simulate_ime("preedit", "南京", (0, 3))
    app.simulate_ime("commit", "南京")
    app.set_focus(None)
    app.simulate_ime("disabled")
    app.events()
    app.simulate_ax_action("focus", "username")
    app.simulate_ax_action("set_value", "username", "AX 直接写入")
    app.simulate_ax_action("click", "agree")
    app.stop_trace()

    expected = app.dump_tree(True)
    replay = new_app(col("root"))
    stats = json.loads(replay.replay(str(trace)))
    assert stats["applied"] >= 4, stats
    assert replay.dump_tree(True) == expected, "replay diverged"


def test_mcp_stdio_server_roundtrip():
    proc = subprocess.Popen(
        [sys.executable, "-u", str(ROOT / "mcp_server.py")],
        cwd=str(ROOT),
        stdin=subprocess.PIPE,
        stdout=subprocess.PIPE,
        stderr=subprocess.DEVNULL,
        text=True,
        encoding="utf-8",
    )

    def rpc(obj):
        proc.stdin.write(json.dumps(obj, ensure_ascii=False) + "\n")
        proc.stdin.flush()
        return json.loads(proc.stdout.readline())

    try:
        init = rpc({
            "jsonrpc": "2.0", "id": 1, "method": "initialize",
            "params": {"protocolVersion": "2024-11-05", "capabilities": {},
                       "clientInfo": {"name": "pytest", "version": "0"}},
        })
        assert init["result"]["serverInfo"]["name"] == "hinoki", init
        proc.stdin.write(json.dumps({"jsonrpc": "2.0", "method": "notifications/initialized"}) + "\n")
        proc.stdin.flush()
        tl = rpc({"jsonrpc": "2.0", "id": 2, "method": "tools/list"})
        names = {t["name"] for t in tl["result"]["tools"]}
        assert {"set_tree", "patch", "inspect", "screenshot"} <= names, names
        tree = json.dumps({
            "id": "root", "role": "column",
            "children": [{"id": "hi", "role": "text", "label": "来自 MCP"}],
        }, ensure_ascii=False)
        call = rpc({"jsonrpc": "2.0", "id": 3, "method": "tools/call",
                    "params": {"name": "set_tree", "arguments": {"tree": tree}}})
        assert call["result"]["isError"] is False, call
        call = rpc({"jsonrpc": "2.0", "id": 4, "method": "tools/call",
                    "params": {"name": "inspect", "arguments": {"max_tokens": 200, "max_depth": 3}}})
        assert "hi" in call["result"]["content"][0]["text"]
        bad = rpc({"jsonrpc": "2.0", "id": 5, "method": "tools/call",
                   "params": {"name": "patch", "arguments": {"patch": json.dumps({
                       "tx": "x",
                       "ops": [{"op": "set_label", "id": "ghost", "label": "x"}],
                   })}}})
        assert bad["result"]["isError"] is True, bad
    finally:
        proc.stdin.close()
        proc.wait(timeout=10)
