//! High-level Rust API for building and driving a Hinoki application.
//!
//! [`App`] is a thin handle around an `Arc<AppState>`: it owns the UI tree,
//! the event queue and (once started) the window. It mirrors the Python `App`
//! bindings, so the same semantics are available to pure-Rust programs without
//! the `python` feature.
//!
//! Fallible methods return [`Error`](crate::Error); the low-level host hooks
//! (`AppState`, `run_loop`, `default_tree`) are re-exported at the crate root.
//!
//! # Headless example
//!
//! ```
//! use hinoki::prelude::*;
//!
//! let app = App::new();
//! app.set_tree(
//!     Node::column("root")
//!         .padding(16.0)
//!         .gap(8.0)
//!         .child(Node::text("title", "Counter"))
//!         .child(Node::button("inc", "+1")),
//! );
//!
//! // Drive the exact same action path as a mouse click or an AI patch.
//! assert!(app.click("inc"));
//! let events = app.events();
//! assert_eq!(events[0]["type"], "click");
//! assert_eq!(events[0]["id"], "inc");
//!
//! // The AI semantic tree is the same tree that renders and feeds AccessKit.
//! let semantic = app.dump_tree(true);
//! assert_eq!(semantic["id"], "root");
//! ```
//!
//! # Windowed example
//!
//! ```no_run
//! use std::time::Duration;
//! use hinoki::prelude::*;
//!
//! let app = App::new();
//! app.set_window_title("Counter");
//! app.set_window_size(420, 220).unwrap();
//! app.set_tree(
//!     Node::column("root")
//!         .padding(16.0)
//!         .gap(8.0)
//!         .child(Node::text("count", "0 clicks").font_size(22.0))
//!         .child(Node::button("inc", "+1")),
//! );
//!
//! app.start(); // non-blocking: the event loop runs on its own thread
//! while app.is_running() {
//!     for ev in app.events() {
//!         if ev["type"] == "click" && ev["id"] == "inc" {
//!             app.update(|tree| tree.label = "1 click".to_owned());
//!         }
//!     }
//!     std::thread::sleep(Duration::from_millis(16));
//! }
//! ```

use std::path::Path;
use std::sync::atomic::Ordering;
use std::sync::Arc;

use serde_json::{json, Value};

use crate::error::Error;
use crate::model::{self, Node, PatchRequest};
use crate::renderer::{self, AppState};

/// Shareable handle to a Hinoki application (tree + runtime state).
///
/// Cloning an `App` clones the `Arc`, so the same UI can be driven from the
/// UI thread, an automation thread or an AI agent at the same time.
#[derive(Clone)]
pub struct App {
    state: Arc<AppState>,
}

impl Default for App {
    fn default() -> Self {
        Self::new()
    }
}

impl App {
    /// Create a new application with the built-in demo tree.
    pub fn new() -> Self {
        Self {
            state: Arc::new(AppState::new()),
        }
    }

    /// Wrap an existing [`AppState`] (for example one shared with low-level code).
    pub fn from_state(state: Arc<AppState>) -> Self {
        Self { state }
    }

    /// Borrow the underlying state for low-level access.
    pub fn state(&self) -> &Arc<AppState> {
        &self.state
    }

    /// Consume the handle and return the underlying state.
    pub fn into_state(self) -> Arc<AppState> {
        self.state
    }

    // ---- tree ----------------------------------------------------------------

    /// Replace the whole UI tree atomically and request a redraw.
    pub fn set_tree(&self, tree: Node) {
        if self.state.trace.lock().unwrap().is_some() {
            if let Ok(v) = serde_json::to_value(&tree) {
                self.state.record_trace("tree", &v);
            }
        }
        let _commit = self.state.patch_lock.lock().unwrap();
        *self.state.tree.write().unwrap() = tree;
        self.state.touch();
        self.state.notify();
    }

    /// Clone the current UI tree.
    pub fn tree(&self) -> Node {
        self.state.tree.read().unwrap().clone()
    }

    /// Mutate the UI tree in place, mark layout dirty and request a redraw.
    ///
    /// The closure runs while the tree write lock and the commit lock are
    /// held, so the tree cannot be observed half-updated.
    pub fn update<R>(&self, f: impl FnOnce(&mut Node) -> R) -> R {
        let _commit = self.state.patch_lock.lock().unwrap();
        let out = {
            let mut tree = self.state.tree.write().unwrap();
            f(&mut tree)
        };
        self.state.touch();
        self.state.notify();
        out
    }

    /// Current logical viewport `(width, height)`.
    pub fn viewport(&self) -> (u32, u32) {
        *self.state.viewport.read().unwrap()
    }

    /// Set the logical viewport size used by layout and headless rendering.
    pub fn set_viewport(&self, width: u32, height: u32) {
        *self.state.viewport.write().unwrap() = (width.max(1), height.max(1));
        self.state.touch();
        self.state.notify();
    }

    // ---- semantic / AI interface --------------------------------------------

    /// Semantic tree as JSON (the projection AI consumers and tests inspect).
    pub fn dump_tree(&self, compact: bool) -> Value {
        self.state.dump_tree(compact)
    }

    /// Semantic tree as a pretty-printed JSON string.
    pub fn dump_tree_json(&self, compact: bool) -> String {
        serde_json::to_string_pretty(&self.state.dump_tree(compact)).unwrap_or_default()
    }

    /// Token-budgeted semantic view for AI context windows (interactive nodes
    /// are prioritized). Returns `{"est_tokens", "truncated", "tree"}` as JSON.
    pub fn inspect_json(&self, max_tokens: usize, max_depth: usize) -> String {
        let (w, h) = *self.state.viewport.read().unwrap();
        let mut tree = self.state.tree.write().unwrap();
        self.state.ensure_layout(&mut tree, w, h, 1.0);
        let (view, est, truncated) = model::budget_tree(&tree, max_tokens, max_depth);
        serde_json::to_string_pretty(&json!({
            "est_tokens": est, "truncated": truncated, "tree": view
        }))
        .unwrap_or_default()
    }

    /// AccessKit tree projection as pretty-printed JSON.
    pub fn ax_tree_json(&self) -> String {
        serde_json::to_string_pretty(&crate::access::ax_tree_json(&self.state)).unwrap_or_default()
    }

    /// Apply a transactional patch: all ops succeed or the tree stays unchanged.
    /// Returns the events produced by the patch.
    pub fn apply_patch(&self, req: &PatchRequest) -> Result<Vec<Value>, Error> {
        renderer::commit_patch(&self.state, req).map_err(Error::Patch)
    }

    /// Parse and apply a transactional patch from JSON.
    pub fn apply_patch_json(&self, patch_json: &str) -> Result<Vec<Value>, Error> {
        let req: PatchRequest = serde_json::from_str(patch_json).map_err(|source| Error::Json {
            context: "invalid patch JSON",
            source,
        })?;
        renderer::commit_patch(&self.state, &req).map_err(Error::Patch)
    }

    // ---- unified input path --------------------------------------------------

    /// Dispatch a semantic action (`click`, `activate`, `focus`, `set_value`,
    /// `set_selection`, `replace_selected_text`, `scroll_up`, `scroll_down`,
    /// `set_scroll_offset`, `scroll_into_view`, `increment`, `decrement`).
    ///
    /// Returns `false` when the node does not exist, is disabled or the action
    /// is not supported for its role.
    pub fn dispatch(&self, action: &str, id: &str, value: Option<&str>) -> bool {
        renderer::dispatch_action(&self.state, action, id, value, None, None, 1)
    }

    /// Dispatch `click` on a node (toggles checkboxes/switches, clicks buttons
    /// and links, focuses inputs).
    pub fn click(&self, id: &str) -> bool {
        self.dispatch("click", id, None)
    }

    /// Drive the editor keyboard path (`insert`, `backspace`, `left`, `right`,
    /// `enter`, `escape`, …) exactly like the window does.
    pub fn edit_key(&self, key: &str, text: Option<&str>, shift: bool, ctrl: bool) -> bool {
        renderer::handle_edit_key(&self.state, key, text, shift, ctrl, None)
    }

    /// Drive the same IME event path as the OS (`enabled`, `preedit`, `commit`,
    /// `disabled`) for headless automation and tests.
    pub fn simulate_ime(
        &self,
        kind: &str,
        text: &str,
        selection: Option<(usize, usize)>,
    ) -> Result<(), Error> {
        use winit::event::Ime;
        let ime = match kind {
            "enabled" => Ime::Enabled,
            "preedit" => Ime::Preedit(text.to_owned(), selection),
            "commit" => Ime::Commit(text.to_owned()),
            "disabled" => Ime::Disabled,
            _ => {
                return Err(Error::InvalidInput(
                    "kind must be enabled/preedit/commit/disabled".into(),
                ))
            }
        };
        renderer::handle_ime(&self.state, ime, None);
        Ok(())
    }

    /// Current IME composition state: `{"active", "preedit", "selection"}`.
    pub fn ime_state(&self) -> Value {
        let ime = self.state.ime.lock().unwrap();
        json!({
            "active": ime.active,
            "preedit": ime.preedit,
            "selection": ime.selection,
        })
    }

    /// Drive the same `ActionRequest` path an assistive-technology client
    /// (UIA / AT-SPI / NSAccessibility) uses (`click`, `focus`, `set_value`,
    /// `set_text_selection`, …).
    pub fn simulate_ax_action(
        &self,
        action: &str,
        id: &str,
        value: Option<&str>,
    ) -> Result<(), Error> {
        crate::access::simulate_action(&self.state, action, id, value.map(str::to_owned))
            .map_err(Error::InvalidInput)
    }

    /// Drain queued UI events (clicks, changes, hover, keys, drag-and-drop…).
    pub fn events(&self) -> Vec<Value> {
        self.state.take_events()
    }

    /// Programmatically set or clear keyboard focus (headless-safe).
    pub fn set_focus(&self, id: Option<&str>) {
        renderer::set_focus_inner(&self.state, id.map(str::to_owned));
    }

    /// Set a UTF-8-safe `[anchor, focus]` char selection on an `input` and
    /// focus it. Returns `Err` when `id` is not an input node.
    pub fn set_selection(&self, id: &str, anchor: usize, focus: usize) -> Result<(), Error> {
        let is_input = model::find(&self.state.tree.read().unwrap(), id)
            .map(|n| n.role == "input")
            .unwrap_or(false);
        if !is_input {
            return Err(Error::InvalidInput(format!("not an input: {id}")));
        }
        renderer::set_focus_inner(&self.state, Some(id.to_owned()));
        let req = PatchRequest {
            tx: Some("set_selection".into()),
            ops: vec![model::PatchOp::SetSelection {
                id: id.to_owned(),
                anchor,
                focus,
            }],
        };
        renderer::commit_patch(&self.state, &req)
            .map(|_| ())
            .map_err(Error::Patch)
    }

    /// Selection state of `id` (or the focused node):
    /// `{"id", "anchor", "focus", "selected"}`.
    pub fn selection_state(&self, id: Option<&str>) -> Value {
        let id = id
            .map(str::to_owned)
            .or_else(|| self.state.focus.lock().unwrap().clone());
        let mut out = json!({"id": id, "anchor": 0, "focus": 0, "selected": ""});
        if let Some(k) = id {
            if let Some(n) = model::find(&self.state.tree.read().unwrap(), &k) {
                let [a, f] = model::effective_sel(n);
                let (lo, hi) = (a.min(f), a.max(f));
                let selected: String = n.value.chars().skip(lo).take(hi - lo).collect();
                out = json!({"id": k, "anchor": a, "focus": f, "selected": selected});
            }
        }
        out
    }

    /// Set the scroll offset of a `scroll` container through the patch path.
    pub fn scroll_to(&self, id: &str, offset: f32) -> Result<(), Error> {
        let req = PatchRequest {
            tx: Some("scroll_to".into()),
            ops: vec![model::PatchOp::SetScroll {
                id: id.to_owned(),
                offset,
            }],
        };
        renderer::commit_patch(&self.state, &req)
            .map(|_| ())
            .map_err(Error::Patch)
    }

    /// Scroll a `scroll` container by `delta` logical pixels.
    pub fn scroll_by(&self, id: &str, delta: f32) -> Result<(), Error> {
        let req = PatchRequest {
            tx: Some("scroll_by".into()),
            ops: vec![model::PatchOp::ScrollBy {
                id: id.to_owned(),
                delta,
            }],
        };
        renderer::commit_patch(&self.state, &req)
            .map(|_| ())
            .map_err(Error::Patch)
    }

    /// Scroll ancestors so the node `id` becomes visible.
    pub fn ensure_visible(&self, id: &str) -> Result<(), Error> {
        let req = PatchRequest {
            tx: Some("ensure_visible".into()),
            ops: vec![model::PatchOp::EnsureVisible { id: id.to_owned() }],
        };
        renderer::commit_patch(&self.state, &req)
            .map(|_| ())
            .map_err(Error::Patch)
    }

    /// Node id under a viewport point (overlays win).
    pub fn hit_test(&self, x: f32, y: f32) -> Option<String> {
        let (w, h) = *self.state.viewport.read().unwrap();
        let mut tree = self.state.tree.write().unwrap();
        self.state.ensure_layout(&mut tree, w, h, 1.0);
        model::hit_test(&tree, x, y)
    }

    // ---- rendering -----------------------------------------------------------

    /// Render the current tree to a PNG with the CPU rasterizer (same
    /// DisplayList as the GPU path); works without opening a window.
    pub fn render_png(&self, path: impl AsRef<Path>, width: u32, height: u32) -> Result<(), Error> {
        renderer::render_png(&self.state, &path.as_ref().to_string_lossy(), width, height)
            .map_err(Error::Resource)
    }

    /// Register a TTF/OTF font for every text path created afterwards (live
    /// window and headless renderer). Call before [`App::start`] or the first
    /// [`App::render_png`].
    pub fn load_font(&self, path: impl AsRef<Path>) -> Result<(), Error> {
        let path = path.as_ref();
        let data = std::fs::read(path).map_err(|source| Error::Io {
            path: Some(path.to_path_buf()),
            source,
        })?;
        self.state.fonts.lock().unwrap().push(Arc::new(data));
        Ok(())
    }

    /// Override the generic sans-serif family used for UI text.
    pub fn set_sans_font(&self, family: &str) {
        *self.state.sans_family.lock().unwrap() = Some(family.to_owned());
    }

    /// Whether FontSystems scan OS font directories (default `true`). Pass
    /// `false` before the first render when every needed face is registered
    /// with [`App::load_font`].
    pub fn set_system_fonts(&self, enabled: bool) {
        self.state.system_fonts.store(enabled, Ordering::SeqCst);
    }

    // ---- animation -----------------------------------------------------------

    /// Start or retarget a spring animation on a node property
    /// (`width`, `height`, `padding`, `gap`, `radius`, `font_size`, `scroll_y`)
    /// with the default stiffness 170.0 / damping 26.0.
    pub fn animate(&self, id: &str, prop: &str, to: f32) -> Result<(), Error> {
        self.animate_with(id, prop, to, 170.0, 26.0)
    }

    /// Like [`App::animate`] with explicit spring stiffness and damping.
    pub fn animate_with(
        &self,
        id: &str,
        prop: &str,
        to: f32,
        stiffness: f32,
        damping: f32,
    ) -> Result<(), Error> {
        renderer::animate_prop(&self.state, id, prop, to, stiffness, damping)
            .map_err(Error::InvalidInput)
    }

    /// Advance spring animations deterministically by `dt` seconds (the window
    /// loop does this on its own); returns the number of active springs.
    pub fn tick_animations(&self, dt: f32) -> usize {
        renderer::tick_animations(&self.state, dt)
    }

    // ---- window --------------------------------------------------------------

    /// Set the OS window title (before or after [`App::start`]).
    pub fn set_window_title(&self, title: impl Into<String>) {
        renderer::set_window_title(&self.state, title.into());
    }

    /// Set the logical client size; must be positive.
    pub fn set_window_size(&self, width: u32, height: u32) -> Result<(), Error> {
        if width == 0 || height == 0 {
            return Err(Error::InvalidInput("window size must be positive".into()));
        }
        renderer::set_window_size(&self.state, width, height);
        Ok(())
    }

    /// Minimum client size honoured while resizing (0 clears a constraint).
    pub fn set_window_min_size(&self, width: u32, height: u32) {
        renderer::set_window_min_size(
            &self.state,
            (width > 0).then_some(width),
            (height > 0).then_some(height),
        );
    }

    /// Show or hide the OS title bar / frame. Pass `false` for frameless
    /// windows and draw your own title bar with node `drag="window"`.
    pub fn set_window_decorations(&self, enabled: bool) {
        renderer::set_window_decorations(&self.state, enabled);
    }

    /// Allow or forbid user resizing (also disables the frameless edge band).
    pub fn set_window_resizable(&self, enabled: bool) {
        renderer::set_window_resizable(&self.state, enabled);
    }

    /// Keep the window above normal windows.
    pub fn set_window_topmost(&self, enabled: bool) {
        renderer::set_window_topmost(&self.state, enabled);
    }

    /// Center the window on its current monitor (before or after `start`).
    pub fn center_window(&self) {
        renderer::center_window_now(&self.state);
    }

    /// Set the window/taskbar icon from a PNG file.
    pub fn set_window_icon(&self, path: impl AsRef<Path>) -> Result<(), Error> {
        renderer::set_window_icon(&self.state, &path.as_ref().to_string_lossy())
            .map_err(Error::Resource)
    }

    /// Queue a window command: `minimize`, `maximize`, `restore`,
    /// `toggle_maximize` or `close`.
    pub fn window_action(&self, action: &str) -> Result<(), Error> {
        renderer::queue_window_action(&self.state, action).map_err(Error::Window)
    }

    /// Last observed window state: `"normal"`, `"maximized"` or `"minimized"`.
    pub fn window_state(&self) -> String {
        self.state.win_state.lock().unwrap().clone()
    }

    /// Declarative window configuration snapshot (what the next/current window
    /// uses): title, size, minimum size, resizable, decorations, topmost,
    /// centered and has_icon.
    pub fn window_config(&self) -> Value {
        let cfg = self.state.win_cfg.lock().unwrap();
        json!({
            "title": cfg.title,
            "width": cfg.width,
            "height": cfg.height,
            "min_width": cfg.min_width,
            "min_height": cfg.min_height,
            "resizable": cfg.resizable,
            "decorations": cfg.decorations,
            "topmost": cfg.topmost,
            "centered": cfg.center_gen > 0,
            "has_icon": cfg.icon.is_some(),
        })
    }

    // ---- lifecycle -----------------------------------------------------------

    /// Open the window and return immediately (the event loop runs on its own
    /// thread). Multiple `App`s in one process share the winit event loop.
    ///
    /// Not supported on macOS: AppKit only allows the winit event loop on the
    /// process main thread, so call [`App::run`] from `main` there instead (see
    /// `examples/window_smoke.rs`).
    pub fn start(&self) {
        self.state.running.store(true, Ordering::SeqCst);
        renderer::start_window(self.state.clone());
    }

    /// Open the window and block until it closes.
    pub fn run(&self) {
        renderer::run_loop(self.state.clone());
    }

    /// Ask the window to stop; the event loop exits once no windows remain.
    pub fn stop(&self) {
        self.state.running.store(false, Ordering::SeqCst);
        self.state.notify();
    }

    /// Whether the application is still running (started and not yet closed).
    pub fn is_running(&self) -> bool {
        self.state.running.load(Ordering::SeqCst)
    }

    // ---- diagnostics: trace, replay, benchmarks ------------------------------

    /// Start recording a JSONL trace of tree / patch / event / focus entries
    /// into `path` (replayable with [`App::replay`]).
    pub fn start_trace(&self, path: impl AsRef<Path>) -> Result<(), Error> {
        let path = path.as_ref();
        let f = std::fs::File::create(path).map_err(|source| Error::Io {
            path: Some(path.to_path_buf()),
            source,
        })?;
        *self.state.trace.lock().unwrap() = Some(f);
        Ok(())
    }

    /// Stop recording the JSONL trace.
    pub fn stop_trace(&self) {
        *self.state.trace.lock().unwrap() = None;
    }

    /// Deterministically replay a JSONL trace written by this or another
    /// [`App`]; returns `{"applied": N, "events": M}`.
    pub fn replay(&self, path: impl AsRef<Path>) -> Result<Value, Error> {
        let path = path.as_ref();
        let text = std::fs::read_to_string(path).map_err(|source| Error::Io {
            path: Some(path.to_path_buf()),
            source,
        })?;
        let mut applied = 0usize;
        let mut events = 0usize;
        for line in text.lines() {
            if line.trim().is_empty() {
                continue;
            }
            let v: Value = serde_json::from_str(line).map_err(|source| Error::Json {
                context: "bad trace line",
                source,
            })?;
            match v.get("kind").and_then(|k| k.as_str()) {
                Some("tree") => {
                    let node = serde_json::from_value(v["data"].clone()).map_err(|source| {
                        Error::Json {
                            context: "bad tree in trace",
                            source,
                        }
                    })?;
                    *self.state.tree.write().unwrap() = node;
                    self.state.touch();
                    applied += 1;
                }
                Some("patch") => {
                    let req: PatchRequest =
                        serde_json::from_value(v["data"].clone()).map_err(|source| {
                            Error::Json {
                                context: "bad patch in trace",
                                source,
                            }
                        })?;
                    let (w, h) = *self.state.viewport.read().unwrap();
                    let mut candidate = self.state.tree.read().unwrap().clone();
                    model::layout(&mut candidate, 0.0, 0.0, w as f32, h as f32, 1.0);
                    let mut evs = Vec::new();
                    model::apply_ops(&mut candidate, &req.ops, &mut evs)
                        .map_err(|e| Error::Patch(format!("replay failed: {e}")))?;
                    model::layout(&mut candidate, 0.0, 0.0, w as f32, h as f32, 1.0);
                    *self.state.tree.write().unwrap() = candidate;
                    self.state.touch();
                    events += evs.len();
                    for e in evs {
                        self.state.push_event(e);
                    }
                    applied += 1;
                }
                Some("focus") => {
                    *self.state.focus.lock().unwrap() = v["data"]["id"].as_str().map(str::to_owned);
                    applied += 1;
                }
                Some("ime_commit") => {
                    let text = v["data"]["text"].as_str().unwrap_or("");
                    renderer::commit_ime_text(&self.state, text);
                    applied += 1;
                }
                Some("event") => {
                    if v["data"]["type"] == "focus" {
                        *self.state.focus.lock().unwrap() =
                            v["data"]["id"].as_str().map(str::to_owned);
                    }
                    events += 1;
                }
                _ => {}
            }
        }
        self.state.notify();
        Ok(json!({"applied": applied, "events": events}))
    }

    /// Mean milliseconds per display-list build (layout + cached shaping +
    /// prim count, no rasterization or GPU). Warm cache, for comparisons.
    pub fn bench_build(&self, width: u32, height: u32, iters: usize) -> f64 {
        let mut tree = self.state.tree.read().unwrap().clone();
        let mut fs = cosmic_text::FontSystem::new();
        let mut sc = crate::display::GlyphRasterizer::new();
        let mut atlas = crate::display::Atlas::new();
        let mut color_atlas = crate::display::Atlas::new_rgba();
        let mut cache = crate::display::ShapeCache::new();
        let mut run = |tree: &mut crate::model::Node| {
            crate::display::build_display_list(
                tree,
                width,
                height,
                1.0,
                &mut fs,
                &mut sc,
                &mut atlas,
                &mut color_atlas,
                &mut cache,
                None,
                None,
                None,
                None,
            );
        };
        for _ in 0..3 {
            run(&mut tree);
        }
        let t0 = std::time::Instant::now();
        let n = iters.max(1);
        for _ in 0..n {
            run(&mut tree);
        }
        t0.elapsed().as_secs_f64() * 1000.0 / n as f64
    }

    // ---- observability -------------------------------------------------------

    /// Adapter description of the live window (empty before `start`).
    pub fn adapter_info(&self) -> String {
        self.state.gpu_info.lock().unwrap().clone()
    }

    /// Whether an assistive-technology client has activated the AccessKit tree.
    pub fn ax_active(&self) -> bool {
        self.state.ax_active.load(Ordering::SeqCst)
    }

    /// Incremental AccessKit push stats: `{"sent_total", "sent_last", "nodes"}`.
    pub fn ax_update_stats(&self) -> Value {
        json!({
            "sent_total": self.state.ax_sent_total.load(Ordering::SeqCst),
            "sent_last": self.state.ax_sent_last.load(Ordering::SeqCst),
            "nodes": self.state.ax_last.lock().unwrap().len(),
        })
    }

    /// Number of actual GPU frames drawn since `start`.
    pub fn draw_count(&self) -> u64 {
        self.state.draw_count.load(Ordering::SeqCst)
    }

    /// Number of SDF / glyph instances submitted in the last GPU frame.
    pub fn prim_count(&self) -> usize {
        self.state.prim_count.load(Ordering::SeqCst)
    }

    /// Number of full layout passes executed (hover-only frames add none).
    pub fn layout_count(&self) -> u64 {
        self.state.layout_count.load(Ordering::SeqCst)
    }
}
