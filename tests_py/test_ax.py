"""AccessKit projection and action routing (headless, Windows UIA semantics)."""
import json

from hinoki_helpers import ax_nodes, new_app, semantic, setup_like_ax_block


def test_ax_projection_matches_semantic_tree():
    app = new_app()
    setup_like_ax_block(app)

    ax = ax_nodes(app)
    sem = semantic(app, compact=True)
    assert set(ax) == set(sem), (set(ax) ^ set(sem))
    for k in sem:
        assert [round(v, 1) for v in ax[k]["bounds"]] == [round(v, 1) for v in sem[k]["bounds"]], (
            k, ax[k]["bounds"], sem[k]["bounds"],
        )
    assert ax["username"]["role"] == "TextInput" and ax["username"]["value"] == "洛橙南京"
    assert ax["agree"]["role"] == "CheckBox" and ax["agree"]["toggled"] == "False"
    assert ax["volume"]["role"] == "Slider" and ax["volume"]["numeric_value"] == 88.0
    assert "SetValue" in ax["username"]["actions"]
    assert "Increment" in ax["volume"]["actions"] and "Decrement" in ax["volume"]["actions"]
    assert ax["btn_cancel"]["disabled"] is True and "Click" not in ax["btn_cancel"]["actions"]
    assert ax["root"]["focused"] is True


def test_ax_actions_route_through_unified_patch_event_trace_path(tmp_path):
    trace = tmp_path / "trace.jsonl"
    app = new_app()
    app.start_trace(str(trace))
    setup_like_ax_block(app)

    app.events()  # drain
    app.simulate_ax_action("focus", "username")
    assert ax_nodes(app)["username"]["focused"] is True
    app.simulate_ax_action("set_value", "username", "AX 直接写入")
    app.simulate_ax_action("click", "agree")
    app.simulate_ax_action("increment", "volume")
    app.simulate_ax_action("decrement", "volume")
    app.simulate_ax_action("click", "btn_primary")
    app.simulate_ax_action("click", "btn_cancel")  # disabled -> no-op
    app.stop_trace()

    ax = ax_nodes(app)
    assert ax["username"]["value"] == "AX 直接写入", ax["username"]
    assert ax["agree"]["toggled"] == "True", ax["agree"]
    assert ax["volume"]["numeric_value"] == 88.0, ax["volume"]
    evs = json.loads(app.events())
    assert any(e["type"] == "change" and e["id"] == "username" for e in evs), evs
    assert any(e["type"] == "change" and e["id"] == "agree" for e in evs), evs
    assert any(e["type"] == "click" and e["id"] == "btn_primary" for e in evs), evs
    assert not any(e.get("id") == "btn_cancel" for e in evs), evs
    trace_text = trace.read_text(encoding="utf-8")
    assert '"tx":"ax-set_value"' in trace_text or '"tx": "ax-set_value"' in trace_text
