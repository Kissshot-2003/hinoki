//! Vela: Rust-native wgpu GUI core with a single semantic tree that projects
//! to three consumers: the GPU display list, the AI semantic tree and the
//! AccessKit (UIA) accessibility tree.
//!
//! Pure Rust API: build an [`renderer::AppState`], fill its
//! [`model::Node`] tree and drive it with [`renderer::run_loop`]
//! (`cargo run --example native --no-default-features`).
//! Python bindings live behind the default `python` feature.

pub mod access;
pub mod display;
pub mod model;
pub mod renderer;

#[cfg(feature = "python")]
mod python;
