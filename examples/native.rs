//! Pure-Rust Hinoki app: no Python involved.
//!
//! Uses the low-level host hooks re-exported at the crate root (`AppState`,
//! `default_tree`, `run_loop`).
//!
//! Run: cargo run --example native --no-default-features

use std::sync::Arc;

use hinoki::{default_tree, run_loop, AppState};

fn main() {
    let state = Arc::new(AppState::new());
    state.set_tree(default_tree());
    println!("[native] window starting - close it to exit");
    run_loop(state);
}
