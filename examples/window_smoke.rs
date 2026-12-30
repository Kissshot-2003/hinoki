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

    // On macOS hosted runners the window is typically occluded / off-screen, so
    // AppKit may never deliver a further RedrawRequested after the first frame.
    // There the redraw wait is best-effort; Windows/Linux/Xvfb must redraw.
    let macos = cfg!(target_os = "macos");

    app.apply_patch(&patch_label("smoke-1", "title", "smoke ok"))
        .map_err(|e| format!("first patch failed: {e}"))?;
    let mut second = first;
    if wait_for(Instant::now() + Duration::from_secs(15), || {
        app.draw_count() > first
    }) {
        second = app.draw_count();
    } else if macos {
        println!(
            "[window-smoke] note: no RedrawRequested after first patch (occluded macOS window)"
        );
    } else {
        return Err("no redraw after first patch".into());
    }

    app.apply_patch(&patch_label("smoke-2", "subtitle", "second"))
        .map_err(|e| format!("second patch failed: {e}"))?;
    let mut third = second;
    if wait_for(Instant::now() + Duration::from_secs(10), || {
        app.draw_count() > second
    }) {
        third = app.draw_count();
    } else if !macos {
        return Err("no redraw after second patch".into());
    }

    println!("[window-smoke] adapter: {adapter} | prims: {prims} | draws: {first} -> {second} -> {third}");

    // Optional Linux AT-SPI check: with HINOKI_ATSPI_SMOKE=1 the caller must
    // have started a D-Bus session with the AT-SPI bridge enabled
    // (tools/linux_atspi_smoke.sh). AccessKit's Unix adapter activates when the
    // bridge comes up; our event loop answers InitialTreeRequested by pushing
    // the full tree, which flips `ax_active`.
    if std::env::var_os("HINOKI_ATSPI_SMOKE").is_some() {
        if !wait_for(Instant::now() + Duration::from_secs(15), || app.ax_active()) {
            return Err("AT-SPI accessibility did not activate (ax_active stayed false)".into());
        }
        // A patch while AT-SPI is active must keep the tree active and pushed.
        app.apply_patch(&patch_label("atspi-1", "title", "atspi ok"))
            .map_err(|e| format!("patch with AT-SPI active failed: {e}"))?;
        std::thread::sleep(Duration::from_millis(300));
        if !app.ax_active() {
            return Err("AT-SPI accessibility deactivated after a patch".into());
        }
        let stats = app.ax_update_stats();
        let nodes = stats["nodes"].as_u64().unwrap_or(0);
        let total = stats["sent_total"].as_u64().unwrap_or(0);
        // Activation pushes the full tree (>= 3 nodes for this example); the
        // patch above must have added at least one incremental update on top.
        if nodes < 3 || total <= nodes {
            return Err(format!(
                "AT-SPI activated but the tree was not pushed as expected (stats: {stats})"
            ));
        }
        println!("[window-smoke] AT-SPI active: ax_stats={stats}");
    }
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
