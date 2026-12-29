//! Real-window smoke test that works on every desktop platform, including macOS
//! (where AppKit only allows the winit event loop on the process main thread).
//!
//! Opens a real window, waits for the GPU adapter and the first frame, applies
//! two tree patches and waits for a redraw after each, then closes itself.
//! Exits with a non-zero status on failure.
//!
//! Run: `cargo run --release --example window_smoke`

use std::thread;
use std::time::{Duration, Instant};

use hinoki::prelude::*;

fn wait_for(deadline: Instant, mut cond: impl FnMut() -> bool) -> bool {
    while Instant::now() < deadline {
        if cond() {
            return true;
        }
        thread::sleep(Duration::from_millis(20));
    }
    cond()
}

fn drive(app: &App) -> Result<(), String> {
    let deadline = Instant::now() + Duration::from_secs(30);
    let mut adapter = String::new();
    let _ = wait_for(deadline, || {
        adapter = app.adapter_info();
        !adapter.is_empty()
    });
    if adapter.is_empty() {
        return Err("window never initialized a GPU adapter".into());
    }

    if !wait_for(Instant::now() + Duration::from_secs(20), || {
        app.draw_count() >= 1
    }) {
        return Err(format!("window never drew a frame ({adapter})"));
    }
    let prims = app.prim_count();
    if prims <= 20 {
        return Err(format!(
            "GPU instanced pass produced too few prims: {prims} ({adapter})"
        ));
    }
    let first = app.draw_count();

    let patch_label = |tx: &str, id: &str, label: &str| PatchRequest {
        tx: Some(tx.to_owned()),
        ops: vec![PatchOp::SetLabel {
            id: id.to_owned(),
            label: label.to_owned(),
        }],
    };

    app.apply_patch(&patch_label("smoke-1", "title", "smoke ok"))
        .map_err(|e| format!("first patch failed: {e}"))?;
    if !wait_for(Instant::now() + Duration::from_secs(15), || {
        app.draw_count() > first
    }) {
        return Err("no redraw after first patch".into());
    }
    let second = app.draw_count();

    app.apply_patch(&patch_label("smoke-2", "subtitle", "second"))
        .map_err(|e| format!("second patch failed: {e}"))?;
    if !wait_for(Instant::now() + Duration::from_secs(15), || {
        app.draw_count() > second
    }) {
        return Err("no redraw after second patch".into());
    }
    let third = app.draw_count();

    println!("[window-smoke] adapter: {adapter} | prims: {prims} | draws: {first} -> {second} -> {third}");
    Ok(())
}

fn main() {
    let app = App::new();
    app.set_tree(
        Node::column("root")
            .padding(16.0)
            .gap(8.0)
            .child(Node::text("title", "Hinoki window smoke"))
            .child(Node::text("subtitle", "real GPU window"))
            .child(Node::button("ok", "OK")),
    );
    app.set_window_title("Hinoki window smoke");

    let driver = app.clone();
    let driver_thread = thread::spawn(move || {
        let result = drive(&driver);
        driver.stop();
        result
    });

    // Blocks on the calling thread until the driver calls `stop()`. On macOS
    // this must be the process main thread (AppKit requirement).
    app.run();

    match driver_thread.join() {
        Ok(Ok(())) => println!("PASS window smoke"),
        Ok(Err(e)) => {
            eprintln!("FAIL window smoke: {e}");
            std::process::exit(1);
        }
        Err(_) => {
            eprintln!("FAIL window smoke: driver thread panicked");
            std::process::exit(1);
        }
    }
}
