//! Downstream-style integration tests: only the public `hinoki` API is used,
//! exactly as an external Rust crate would call it.

use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use hinoki::prelude::*;
use serde_json::{json, Value};

fn temp_path(name: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    std::env::temp_dir().join(format!(
        "hinoki_it_{}_{}_{}",
        std::process::id(),
        nanos,
        name
    ))
}

fn sample() -> Node {
    Node::column("root")
        .padding(12.0)
        .gap(6.0)
        .child(Node::text("title", "Todo"))
        .child(Node::input("name", "hi"))
        .child(Node::checkbox("done", "Done", false))
        .child(Node::button("go", "Go"))
}

fn find<'a>(node: &'a Node, id: &str) -> Option<&'a Node> {
    if node.id == id {
        return Some(node);
    }
    node.children.iter().find_map(|c| find(c, id))
}

#[test]
fn builders_and_semantic_projections() {
    let app = App::new();
    app.set_tree(sample());

    let tree = app.tree();
    assert_eq!(tree.id, "root");
    assert_eq!(tree.children.len(), 4);
    assert_eq!(find(&tree, "name").unwrap().value, "hi");
    assert_eq!(find(&tree, "done").unwrap().value, "0");
    assert_eq!(find(&tree, "go").unwrap().role, "button");

    let semantic = app.dump_tree(true);
    assert_eq!(semantic["id"], "root");
    assert!(app.dump_tree_json(false).contains("\"Go\""));
    assert!(app.inspect_json(200, 4).contains("est_tokens"));

    // AccessKit projection covers the same public ids (TextRun leaves stripped).
    let ax = app.ax_tree_json();
    let ax: Value = serde_json::from_str(&ax).unwrap();
    let ids: Vec<&str> = ax
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|n| n["id"].as_str())
        .collect();
    for id in ["root", "title", "name", "done", "go"] {
        assert!(ids.contains(&id), "AX tree missing {id}: {ids:?}");
    }
    assert_eq!(app.viewport(), (960, 640));
    assert!(!app.ax_active());
}

#[test]
fn actions_events_and_atomic_patch_rollback() {
    let app = App::new();
    app.set_tree(sample());

    // Checkbox click toggles value and emits a change event on the unified path.
    assert!(app.click("done"));
    let ev = app.events();
    assert_eq!(ev[0]["type"], "change");
    assert_eq!(ev[0]["id"], "done");
    assert_eq!(ev[0]["value"], "1");
    assert_eq!(find(&app.tree(), "done").unwrap().value, "1");

    // Button click emits a click event.
    assert!(app.click("go"));
    let ev = app.events();
    assert_eq!(
        ev[0],
        json!({"type": "click", "id": "go", "label": "Go", "count": 1})
    );

    // Disabled nodes reject actions.
    app.apply_patch_json(
        r#"{"tx":"disable","ops":[{"op":"set_enabled","id":"go","enabled":false}]}"#,
    )
    .unwrap();
    assert!(!app.click("go"));

    // A failing patch rolls back every earlier op in the batch.
    let before = app.dump_tree(true);
    let err = app
        .apply_patch_json(
            r#"{"tx":"bad","ops":[
                {"op":"set_label","id":"title","label":"CHANGED"},
                {"op":"set_label","id":"ghost","label":"x"}
            ]}"#,
        )
        .unwrap_err();
    match &err {
        hinoki::Error::Patch(msg) => assert!(msg.contains("ghost"), "{msg}"),
        other => panic!("expected Patch error, got {other}"),
    }
    assert_eq!(app.dump_tree(true), before);
}

#[test]
fn selection_keyboard_and_ime_paths() {
    let app = App::new();
    app.set_tree(sample());

    assert!(app.set_selection("go", 0, 0).is_err(), "not an input");
    app.set_selection("name", 0, 2).unwrap();
    assert_eq!(
        app.selection_state(Some("name"))["selected"],
        Value::from("hi")
    );
    assert_eq!(app.selection_state(None)["id"], "name");

    // Backspace deletes the selection, insert at the caret types text.
    assert!(app.edit_key("backspace", None, false, false));
    assert_eq!(app.tree().children[1].value, "");
    assert!(app.edit_key("insert", Some("ok"), false, false));
    assert_eq!(app.tree().children[1].value, "ok");
    app.set_selection("name", 2, 2).unwrap();

    // IME preedit is display-only; commit replaces the selection.
    app.simulate_ime("enabled", "", None).unwrap();
    app.simulate_ime("preedit", "ni", None).unwrap();
    assert_eq!(app.ime_state()["preedit"], "ni");
    assert_eq!(
        app.tree().children[1].value,
        "ok",
        "preedit must not edit value"
    );
    app.simulate_ime("commit", "你", None).unwrap();
    assert_eq!(app.tree().children[1].value, "ok你");
    assert_eq!(app.ime_state()["preedit"], "");
    app.simulate_ime("disabled", "", None).unwrap();
    assert_eq!(app.ime_state()["active"], false);
    assert!(app.simulate_ime("bogus", "", None).is_err());

    // The AccessKit action path funnels into the same dispatcher.
    app.simulate_ax_action("click", "done", None).unwrap();
    assert_eq!(find(&app.tree(), "done").unwrap().value, "1");
    app.simulate_ax_action("set_value", "name", Some("via-ax"))
        .unwrap();
    assert_eq!(find(&app.tree(), "name").unwrap().value, "via-ax");
    assert!(app.simulate_ax_action("bogus", "done", None).is_err());
}

#[test]
fn scroll_culling_and_hit_testing() {
    let rows: Vec<Node> = (0..30)
        .map(|i| Node::text(format!("row{i}"), format!("Row {i}")).height(24.0))
        .collect();
    let app = App::new();
    app.set_tree(
        Node::column("root").padding(8.0).child(
            Node::scroll("list")
                .height(100.0)
                .gap(0.0)
                .cull(true)
                .children(rows),
        ),
    );
    app.set_viewport(400, 300);
    app.set_tree(app.tree()); // re-commit so layout uses the new viewport

    app.scroll_to("list", 48.0).unwrap();
    assert_eq!(find(&app.tree(), "list").unwrap().scroll_y, 48.0);
    app.scroll_by("list", -12.0).unwrap();
    assert_eq!(find(&app.tree(), "list").unwrap().scroll_y, 36.0);

    app.ensure_visible("row29").unwrap();
    let after = app.tree();
    let scroll_y = find(&after, "list").unwrap().scroll_y;
    assert!(
        scroll_y > 500.0,
        "ensure_visible should scroll to the end: {scroll_y}"
    );

    // Overlays win hit-testing; points over the scroll container hit a row or scrollbar.
    let app2 = App::new();
    app2.set_tree(
        Node::column("root")
            .padding(10.0)
            .child(Node::button("behind", "Behind"))
            .child(
                Node::overlay_layer("dialog", "column")
                    .anchor([0.0, 0.0, 200.0, 80.0])
                    .bg(hex_color(0xFFFFFF)),
            ),
    );
    app2.set_viewport(300, 200);
    assert_eq!(app2.hit_test(50.0, 50.0).as_deref(), Some("dialog"));
}

#[test]
fn animations_settle_on_target() {
    let app = App::new();
    app.set_tree(sample());
    app.animate_with("go", "width", 200.0, 170.0, 26.0).unwrap();
    let mut active = app.tick_animations(0.016);
    assert!(active > 0, "spring should start");
    for _ in 0..2000 {
        active = app.tick_animations(0.016);
        if active == 0 {
            break;
        }
    }
    assert_eq!(active, 0, "spring should settle");
    let width = find(&app.tree(), "go").unwrap().width.unwrap();
    assert!((width - 200.0).abs() < 0.01, "width={width}");
    assert!(app.animate_with("go", "nope", 1.0, 170.0, 26.0).is_err());
    assert!(app
        .animate_with("ghost", "width", 1.0, 170.0, 26.0)
        .is_err());
}

#[test]
fn window_configuration_snapshot() {
    let app = App::new();
    assert!(app.set_window_size(0, 100).is_err());
    app.set_window_title("Counter");
    app.set_window_size(640, 480).unwrap();
    app.set_window_min_size(320, 0);
    app.set_window_decorations(false);
    app.set_window_resizable(false);
    app.set_window_topmost(true);
    app.center_window();

    let cfg = app.window_config();
    assert_eq!(cfg["title"], "Counter");
    assert_eq!(cfg["width"], 640);
    assert_eq!(cfg["height"], 480);
    assert_eq!(cfg["min_width"], 320);
    assert!(cfg["min_height"].is_null(), "0 clears the constraint");
    assert_eq!(cfg["decorations"], false);
    assert_eq!(cfg["resizable"], false);
    assert_eq!(cfg["topmost"], true);
    assert_eq!(cfg["centered"], true);
    assert_eq!(cfg["has_icon"], false);

    assert_eq!(app.window_state(), "normal");
    assert!(app.window_action("maximize").is_ok());
    assert!(app.window_action("bogus").is_err());
    // Window setters queue state and must not have started an event loop.
    assert!(!app.is_running());
}

#[test]
fn headless_render_writes_rgba_png() {
    let app = App::new();
    app.set_tree(sample().bg(hex_color(0xF4F6FB)));
    let path = temp_path("frame.png");
    app.render_png(&path, 240, 120).unwrap();

    let bytes = fs::read(&path).unwrap();
    assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n");
    let width = u32::from_be_bytes(bytes[16..20].try_into().unwrap());
    let height = u32::from_be_bytes(bytes[20..24].try_into().unwrap());
    assert_eq!((width, height), (240, 120));
    assert_eq!(bytes[25], 6, "PNG color type 6 = RGBA");
    assert!(bytes.len() > 200);
    let _ = fs::remove_file(&path);
}

#[test]
fn trace_replay_reproduces_the_tree() {
    let trace = temp_path("trace.jsonl");
    let a = App::new();
    a.start_trace(&trace).unwrap();
    a.set_tree(sample());
    a.click("done");
    a.set_focus(Some("name"));
    a.apply_patch_json(
        r#"{"tx":"title","ops":[{"op":"set_label","id":"title","label":"Replayed"}]}"#,
    )
    .unwrap();
    a.stop_trace();

    let expected = a.dump_tree(true);
    let b = App::new();
    let stats = b.replay(&trace).unwrap();
    assert!(stats["applied"].as_u64().unwrap() >= 3, "{stats}");
    assert!(stats["events"].as_u64().unwrap() >= 1, "{stats}");
    assert_eq!(b.dump_tree(true), expected);

    assert!(b.replay(temp_path("missing.jsonl")).is_err());
    let _ = fs::remove_file(&trace);
}

#[test]
fn bench_build_reports_milliseconds() {
    let app = App::new();
    app.set_tree(sample());
    let ms = app.bench_build(320, 200, 1);
    assert!(ms.is_finite() && ms >= 0.0, "bench_build returned {ms}");
}

#[test]
fn fallible_methods_return_structured_errors() {
    use hinoki::Error;

    let app = App::new();
    app.set_tree(sample());
    let before = app.dump_tree(true);

    // Rejected patch: Error::Patch, and the tree is rolled back.
    let err = app
        .apply_patch_json(r#"{"ops":[{"op":"set_label","id":"ghost","label":"x"}]}"#)
        .unwrap_err();
    assert!(matches!(err, Error::Patch(_)), "unexpected error: {err}");
    assert_eq!(
        app.dump_tree(true),
        before,
        "a rejected patch must not modify the tree"
    );

    // Malformed JSON: Error::Json keeps the parsing context.
    let err = app.apply_patch_json("{").unwrap_err();
    match err {
        Error::Json { context, .. } => assert_eq!(context, "invalid patch JSON"),
        other => panic!("expected Json error, got {other}"),
    }

    // Contract violations are InvalidInput.
    assert!(matches!(
        app.set_window_size(0, 100).unwrap_err(),
        Error::InvalidInput(_)
    ));
    assert!(matches!(
        app.simulate_ime("bogus", "", None).unwrap_err(),
        Error::InvalidInput(_)
    ));

    // File errors keep the path and expose the OS error through source().
    let missing = std::env::temp_dir()
        .join(format!("hinoki-missing-dir-{}", std::process::id()))
        .join("trace.jsonl");
    let err = app.start_trace(&missing).unwrap_err();
    match &err {
        Error::Io {
            path: Some(path), ..
        } => assert_eq!(path, &missing),
        other => panic!("expected Io error, got {other}"),
    }
    assert!(std::error::Error::source(&err).is_some());

    // Errors are standard std::error::Error values.
    let boxed: Box<dyn std::error::Error> = Box::new(err);
    assert!(boxed.to_string().starts_with("io error on "), "{boxed}");
}

#[test]
fn rollback_restores_subtree_when_inserted_node_reuses_an_id() {
    // Regression test found by proptest: inserting a node whose id equals an
    // existing node's id (here the parent itself) used to make the rollback of a
    // later failing op remove the *original* node instead of the inserted one.
    let app = App::new();
    app.set_tree(
        Node::column("root")
            .child(Node::text("dup", "keep me"))
            .child(Node::button("ok", "OK")),
    );
    let before = serde_json::to_value(app.tree()).unwrap();

    let req: PatchRequest = serde_json::from_value(json!({
        "tx": "reused-id",
        "ops": [
            {"op": "insert", "parent": "dup", "node": {"id": "dup", "role": "text", "label": "inserted"}},
            {"op": "set_value", "id": "ghost", "value": "x"}
        ]
    }))
    .unwrap();
    let err = app.apply_patch(&req).unwrap_err();
    assert!(
        matches!(err, hinoki::Error::Patch(_)),
        "unexpected error: {err}"
    );
    assert_eq!(
        serde_json::to_value(app.tree()).unwrap(),
        before,
        "the original 'dup' subtree must be restored"
    );

    // The same batch without the failing op must still apply normally.
    let ok: PatchRequest = serde_json::from_value(json!({
        "tx": "reused-id-ok",
        "ops": [
            {"op": "insert", "parent": "dup", "node": {"id": "dup", "role": "text", "label": "inserted"}}
        ]
    }))
    .unwrap();
    app.apply_patch(&ok).unwrap();
    let tree = app.tree();
    let dup = find(&tree, "dup").expect("original node exists");
    assert_eq!(dup.label, "keep me");
    assert_eq!(dup.children.len(), 1, "inserted child hangs under 'dup'");
    assert_eq!(dup.children[0].label, "inserted");
}
