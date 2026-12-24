//! Pure-Rust Hinoki app: no Python involved.
//!
//! Run: cargo run --example native --no-default-features

use std::sync::Arc;

use hinoki::model::{default_tree, layout};
use hinoki::renderer::{run_loop, AppState};

fn main() {
    let state = Arc::new(AppState::new());
    {
        let mut tree = state.tree.write().unwrap();
        *tree = default_tree();
        layout(&mut tree, 0.0, 0.0, 960.0, 640.0, 1.0);
    }
    println!("[native] window starting - close it to exit");
    run_loop(state);
}
