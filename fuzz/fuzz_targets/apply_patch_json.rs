//! Fuzz target for AI/agent-facing input: the JSON patch entry point.
//!
//! Run with: `cargo +nightly fuzz run apply_patch_json`
#![no_main]

use libfuzzer_sys::fuzz_target;

use hinoki::prelude::*;

fuzz_target!(|data: &[u8]| {
    let Ok(text) = std::str::from_utf8(data) else {
        return;
    };
    let app = App::new();
    app.set_tree(
        Node::column("root")
            .child(Node::text("title", "Fuzz"))
            .child(Node::input("name", "value"))
            .child(Node::checkbox("done", "Done", false)),
    );

    // Raw JSON goes through the same parser and transactional patch path as
    // AI/MCP input: rejected input must not panic, and whatever happened the
    // tree must still project cleanly to the semantic and accessibility views.
    let _ = app.apply_patch_json(text);
    let _ = app.dump_tree(true);
    let _ = app.ax_tree_json();
});
