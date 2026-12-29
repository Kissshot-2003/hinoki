//! Property-based tests for transactional patches and JSON round trips.
//!
//! Only the public API is used, so these tests exercise the same code paths as
//! downstream crates, the Python bindings and the MCP server.

use hinoki::prelude::*;
use hinoki::{Error, PatchOp, PatchRequest};
use proptest::prelude::*;

fn arb_id() -> impl Strategy<Value = String> {
    prop_oneof![Just("a"), Just("b"), Just("c"), Just("d"), Just("missing"),].prop_map(String::from)
}

fn arb_text() -> impl Strategy<Value = String> {
    "[ -~]{0,12}".prop_map(String::from)
}

/// A small tree (column with text and checkbox children). Ids are drawn from a
/// tiny pool so duplicate ids, missing ids and root/child collisions all occur.
fn arb_tree() -> impl Strategy<Value = Node> {
    (
        arb_id(),
        prop::collection::vec((arb_id(), arb_text()), 0..4),
        prop::collection::vec((arb_id(), arb_text(), any::<bool>()), 0..3),
    )
        .prop_map(|(root, texts, checks)| {
            let mut column = Node::column(root);
            for (id, label) in texts {
                column = column.child(Node::text(id, label));
            }
            for (id, label, checked) in checks {
                column = column.child(Node::checkbox(id, label, checked));
            }
            column
        })
}

/// One patch operation. Ids may or may not exist in the generated tree, which is
/// exactly what a transactional patch has to tolerate.
fn arb_op() -> impl Strategy<Value = PatchOp> {
    prop_oneof![
        (arb_id(), arb_text()).prop_map(|(id, label)| PatchOp::SetLabel { id, label }),
        (arb_id(), arb_text()).prop_map(|(id, value)| PatchOp::SetValue { id, value }),
        (
            arb_id(),
            arb_text(),
            prop::option::of((0usize..12, 0usize..12))
        )
            .prop_map(|(id, value, selection)| PatchOp::SetText {
                id,
                value,
                selection: selection.map(|(a, b)| [a, b]),
            }),
        (arb_id(), 0usize..12, 0usize..12).prop_map(|(id, anchor, focus)| PatchOp::SetSelection {
            id,
            anchor,
            focus
        }),
        (arb_id(), arb_text()).prop_map(|(id, text)| PatchOp::ReplaceSelection { id, text }),
        (arb_id(), any::<bool>()).prop_map(|(id, enabled)| PatchOp::SetEnabled { id, enabled }),
        (arb_id(), prop::option::of(1u32..4)).prop_map(|(id, count)| PatchOp::Click { id, count }),
        arb_id().prop_map(|id| PatchOp::Remove { id }),
        (arb_id(), arb_id(), arb_text()).prop_map(|(parent, id, label)| PatchOp::Insert {
            parent,
            index: None,
            node: Node::text(id, label),
        }),
        (arb_id(), 0.0f32..200.0).prop_map(|(id, offset)| PatchOp::SetScroll { id, offset }),
        (arb_id(), -50.0f32..50.0).prop_map(|(id, delta)| PatchOp::ScrollBy { id, delta }),
        arb_id().prop_map(|id| PatchOp::EnsureVisible { id }),
        (arb_id(), 0.0f32..1.0, 0.0f32..1.0, 0.0f32..1.0, 0.0f32..1.0).prop_map(
            |(id, r, g, b, a)| PatchOp::SetBg {
                id,
                bg: [r, g, b, a],
            }
        ),
    ]
}

fn arb_ops() -> impl Strategy<Value = Vec<PatchOp>> {
    prop::collection::vec(arb_op(), 0..6)
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(128))]

    // A rejected transactional patch must leave the tree byte-for-byte identical.
    #[test]
    fn rejected_patch_rolls_back_the_tree(tree in arb_tree(), ops in arb_ops()) {
        let app = App::new();
        app.set_tree(tree);
        let before = serde_json::to_value(app.tree()).unwrap();
        let req = PatchRequest { tx: None, ops };
        match app.apply_patch(&req) {
            Ok(_) => {
                // A successful patch must leave a tree that still serializes and dumps.
                let dumped = app.dump_tree(true);
                prop_assert!(dumped.get("id").is_some(), "dump_tree lost the root: {dumped}");
                prop_assert!(serde_json::to_value(app.tree()).is_ok());
            }
            Err(err) => {
                prop_assert!(matches!(&err, Error::Patch(_)), "unexpected error: {err}");
                let after = serde_json::to_value(app.tree()).unwrap();
                prop_assert_eq!(after, before);
            }
        }
    }

    // Applying a serialized PatchRequest through apply_patch_json must behave
    // exactly like applying the typed request directly.
    #[test]
    fn patch_json_matches_typed_patch(tree in arb_tree(), ops in arb_ops()) {
        let req = PatchRequest { tx: None, ops };
        let json = serde_json::to_string(&req).unwrap();

        let direct = App::new();
        direct.set_tree(tree.clone());
        let via_json = App::new();
        via_json.set_tree(tree);

        let r1 = direct.apply_patch(&req);
        let r2 = via_json.apply_patch_json(&json);

        prop_assert_eq!(r1.is_ok(), r2.is_ok());
        prop_assert_eq!(r1.is_err(), r2.is_err());
        prop_assert_eq!(
            serde_json::to_value(direct.tree()).unwrap(),
            serde_json::to_value(via_json.tree()).unwrap()
        );
    }

    // Arbitrary strings fed to the JSON entry point never panic and never corrupt
    // the tree when rejected.
    #[test]
    fn arbitrary_json_is_rejected_safely(input in any::<String>()) {
        let app = App::new();
        app.set_tree(
            Node::column("root")
                .child(Node::text("title", "Hello"))
                .child(Node::button("go", "Go")),
        );
        let before = serde_json::to_value(app.tree()).unwrap();
        match app.apply_patch_json(&input) {
            Ok(_) => {
                prop_assert!(serde_json::to_value(app.tree()).is_ok());
            }
            Err(err) => {
                prop_assert!(
                    matches!(&err, Error::Json { .. } | Error::Patch(_)),
                    "unexpected error: {err}"
                );
                prop_assert_eq!(serde_json::to_value(app.tree()).unwrap(), before);
            }
        }
    }

    // Node trees survive a JSON round trip unchanged (used by files, traces and MCP).
    #[test]
    fn node_json_roundtrip(tree in arb_tree()) {
        let text = serde_json::to_string(&tree).unwrap();
        let back: Node = serde_json::from_str(&text).unwrap();
        prop_assert_eq!(
            serde_json::to_value(&back).unwrap(),
            serde_json::to_value(&tree).unwrap()
        );
        let again: Node = serde_json::from_str(&serde_json::to_string(&back).unwrap()).unwrap();
        prop_assert_eq!(
            serde_json::to_value(&again).unwrap(),
            serde_json::to_value(&tree).unwrap()
        );
    }
}
