//! Interactive pure-Rust counter app built with the high-level [`hinoki::App`] API.
//!
//! Run: `cargo run --release --example counter`
//!
//! No Python involved: the crate's default feature set is pure Rust.

use std::time::Duration;

use hinoki::prelude::*;

fn view(count: u32) -> Node {
    Node::column("root")
        .padding(24.0)
        .gap(12.0)
        .bg(hex_color(0xF4F6FB))
        .child(
            Node::text("title", "Hinoki Counter")
                .font_size(24.0)
                .fg(hex_color(0x141E33)),
        )
        .child(Node::text("count", format!("{count} clicks")).font_size(18.0))
        .child(
            Node::row("actions")
                .gap(8.0)
                .child(
                    Node::button("inc", "+1")
                        .bg(hex_color(0x216EEA))
                        .fg(hex_color(0xFFFFFF))
                        .radius(8.0)
                        .padding(8.0),
                )
                .child(
                    Node::button("reset", "Reset")
                        .bg(hex_color(0xE5E9F2))
                        .fg(hex_color(0x33415C))
                        .radius(8.0)
                        .padding(8.0),
                ),
        )
}

fn main() {
    let app = App::new();
    app.set_window_title("Hinoki Counter");
    app.set_window_size(420, 240).expect("positive window size");
    app.set_tree(view(0));

    // Non-blocking start: the winit loop runs on its own thread, so the main
    // thread can poll events and rebuild the tree when state changes.
    app.start();
    let mut count = 0u32;
    while app.is_running() {
        for ev in app.events() {
            match (ev["type"].as_str(), ev["id"].as_str()) {
                (Some("click"), Some("inc")) => {
                    count += 1;
                    app.update(|tree| *tree = view(count));
                }
                (Some("click"), Some("reset")) => {
                    count = 0;
                    app.update(|tree| *tree = view(count));
                }
                _ => {}
            }
        }
        std::thread::sleep(Duration::from_millis(16));
    }
}
