//! Pure-Rust Todo showcase built with the high-level `hinoki::App` API.
//!
//! Everything is plain Rust: declarative `Node` builders, the unified event
//! path (typing / Enter / click / checkbox / keyboard focus) and either the
//! live wgpu window or the headless CPU rasterizer.
//!
//! ```text
//! cargo run --release --example todo              # live window
//! HINOKI_HEADLESS=1 cargo run --example todo      # scripted headless check + PNG
//! ```

use std::time::Duration;

use hinoki::prelude::*;
use serde_json::Value;

const BG: u32 = 0xF4F6FB;
const CARD: u32 = 0xFFFFFF;
const INK: u32 = 0x141E33;
const MUTED: u32 = 0x5B6B82;
const ACCENT: u32 = 0x216EEA;
const SOFT: u32 = 0xE5E9F2;
const DANGER: u32 = 0xC93B3B;

#[derive(Default)]
struct Model {
    items: Vec<Item>,
    draft: String,
}

struct Item {
    text: String,
    done: bool,
}

impl Model {
    fn add_draft(&mut self) -> bool {
        let text = self.draft.trim().to_owned();
        self.draft.clear();
        if text.is_empty() {
            return false;
        }
        self.items.push(Item { text, done: false });
        true
    }

    fn active(&self) -> usize {
        self.items.iter().filter(|i| !i.done).count()
    }
}

fn view(model: &Model) -> Node {
    let rows: Vec<Node> = model
        .items
        .iter()
        .enumerate()
        .map(|(i, item)| {
            Node::row(format!("row_{i}"))
                .gap(8.0)
                .padding(6.0)
                .radius(8.0)
                .bg(hex_color(CARD))
                .child(
                    Node::checkbox(format!("chk_{i}"), item.text.clone(), item.done)
                        .font_size(15.0)
                        .fg(hex_color(if item.done { MUTED } else { INK })),
                )
                .child(
                    Node::button(format!("del_{i}"), "Delete")
                        .width(72.0)
                        .font_size(12.0)
                        .padding(5.0)
                        .radius(6.0)
                        .bg(hex_color(SOFT))
                        .fg(hex_color(DANGER)),
                )
        })
        .collect();

    let list = if rows.is_empty() {
        Node::column("empty")
            .padding(16.0)
            .radius(8.0)
            .bg(hex_color(CARD))
            .child(
                Node::text("empty_text", "No tasks yet — type above and press Enter.")
                    .font_size(14.0)
                    .fg(hex_color(MUTED)),
            )
    } else {
        Node::scroll("list")
            .height(300.0)
            .gap(6.0)
            .padding(4.0)
            .bg(hex_color(BG))
            .cull(true)
            .children(rows)
    };

    Node::column("root")
        .padding(20.0)
        .gap(12.0)
        .bg(hex_color(BG))
        .child(
            Node::row("header")
                .gap(10.0)
                .child(
                    Node::text("title", "Hinoki Todo")
                        .font_size(24.0)
                        .fg(hex_color(INK)),
                )
                .child(
                    Node::text("subtitle", "pure Rust · wgpu · AccessKit")
                        .font_size(12.0)
                        .fg(hex_color(MUTED)),
                ),
        )
        .child(
            Node::row("composer")
                .gap(8.0)
                .child(
                    Node::input("new", model.draft.clone())
                        .padding(9.0)
                        .radius(8.0)
                        .bg(hex_color(CARD))
                        .fg(hex_color(INK))
                        .tooltip("Type a task and press Enter"),
                )
                .child(
                    Node::button("add", "Add")
                        .width(84.0)
                        .padding(9.0)
                        .radius(8.0)
                        .bg(hex_color(ACCENT))
                        .fg(hex_color(0xFFFFFF)),
                ),
        )
        .child(list)
        .child(
            Node::row("footer")
                .gap(12.0)
                .child(
                    Node::text(
                        "status",
                        format!(
                            "{} active · {} done",
                            model.active(),
                            model.items.len() - model.active()
                        ),
                    )
                    .font_size(13.0)
                    .fg(hex_color(MUTED)),
                )
                .child(
                    Node::button("clear", "Clear done")
                        .width(116.0)
                        .font_size(13.0)
                        .padding(6.0)
                        .radius(6.0)
                        .bg(hex_color(SOFT))
                        .fg(hex_color(INK)),
                ),
        )
}

/// Apply one UI event to the model. Returns `true` when the tree must be rebuilt.
fn handle(model: &mut Model, ev: &Value) -> bool {
    let kind = ev["type"].as_str().unwrap_or_default();
    let id = ev["id"].as_str().unwrap_or_default();
    match (kind, id) {
        // Keep the draft in sync (the input node itself is already updated by the core).
        ("change", "new") => {
            model.draft = ev["value"].as_str().unwrap_or_default().to_owned();
            false
        }
        ("submit", "new") => {
            if let Some(text) = ev["value"].as_str() {
                model.draft = text.to_owned();
            }
            model.add_draft()
        }
        ("click", "add") => model.add_draft(),
        ("click", "clear") => {
            let before = model.items.len();
            model.items.retain(|i| !i.done);
            before != model.items.len()
        }
        ("change", id) if id.starts_with("chk_") => {
            let Some(i) = id[4..]
                .parse::<usize>()
                .ok()
                .filter(|i| *i < model.items.len())
            else {
                return false;
            };
            let done = ev["value"] == "1";
            if model.items[i].done == done {
                return false;
            }
            model.items[i].done = done;
            true
        }
        ("click", id) if id.starts_with("del_") => {
            let Some(i) = id[4..]
                .parse::<usize>()
                .ok()
                .filter(|i| *i < model.items.len())
            else {
                return false;
            };
            model.items.remove(i);
            true
        }
        _ => false,
    }
}

fn pump(app: &App, model: &mut Model) {
    let mut dirty = false;
    for ev in app.events() {
        if handle(model, &ev) {
            dirty = true;
        }
    }
    if dirty {
        app.set_tree(view(model));
    }
}

/// Scripted headless run: drives the exact window event path and renders a PNG.
fn headless(app: &App, model: &mut Model) {
    for task in ["Write the docs", "Ship 0.2.0"] {
        app.set_focus(Some("new"));
        app.edit_key("insert", Some(task), false, false);
        pump(app, model);
        app.edit_key("enter", None, false, false);
        pump(app, model);
    }
    assert_eq!(
        model.items.len(),
        2,
        "Enter on the input should add two tasks"
    );
    assert_eq!(model.draft, "", "the input is reset after adding");
    app.render_png("todo_headless_list.png", 560, 500)
        .expect("headless list PNG");

    app.click("chk_0");
    pump(app, model);
    assert!(
        model.items[0].done,
        "checkbox click should mark the first task done"
    );

    app.click("del_1");
    pump(app, model);
    assert_eq!(model.items.len(), 1, "Delete should remove the second task");

    app.click("clear");
    pump(app, model);
    assert!(
        model.items.is_empty(),
        "Clear done should remove the completed task"
    );

    let status = app.dump_tree(true);
    let status_text = serde_json::to_string(&status).unwrap();
    assert!(
        status_text.contains("No tasks yet"),
        "empty state should be visible"
    );
    app.render_png("todo_headless.png", 560, 500)
        .expect("headless PNG");
    println!("headless todo flow OK → todo_headless.png");
}

fn main() {
    let mut model = Model::default();
    let app = App::new();
    app.set_window_title("Hinoki Todo");
    app.set_window_size(560, 500).expect("positive size");
    app.set_tree(view(&model));

    if std::env::var_os("HINOKI_HEADLESS").is_some() {
        headless(&app, &mut model);
        return;
    }

    app.start();
    while app.is_running() {
        pump(&app, &mut model);
        std::thread::sleep(Duration::from_millis(16));
    }
}
