//! PyO3 bindings: the entire Python-facing `App` API.
//! Compiled only with the `python` feature; the core is pure Rust.

use std::sync::atomic::Ordering;

use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use serde_json::{json, Value};

use crate::model::{
    apply_ops, budget_tree, diff_nodes_checked, effective_sel, find, is_secret, layout, mask_text,
    redacted_tree, semantic_tree, validate_tree, PatchEnvelope, PatchOp, PatchRequest,
};
use crate::renderer::{
    commit_envelope, commit_ime_text, commit_patch, handle_edit_key, handle_ime, render_png,
    set_focus_inner, AppState,
};

#[pyclass]
struct App {
    state: std::sync::Arc<AppState>,
}

#[pymethods]
impl App {
    #[new]
    fn new() -> Self {
        Self {
            state: std::sync::Arc::new(AppState::new()),
        }
    }

    /// Atomically replace the whole UI tree from a JSON string.
    /// Every node id must be non-empty and unique.
    fn set_tree(&self, tree_json: &str) -> PyResult<()> {
        let node: crate::model::Node = serde_json::from_str(tree_json)
            .map_err(|e| PyValueError::new_err(format!("invalid tree JSON: {e}")))?;
        validate_tree(&node).map_err(|e| PyValueError::new_err(format!("invalid tree: {e}")))?;
        // Trace stores a masked copy: password values never hit disk.
        self.state.record_trace("tree", &redacted_tree(&node));
        // Same commit lock as commit_patch so a concurrent patch cannot be lost.
        let _commit = self.state.patch_lock.lock().unwrap();
        *self.state.tree.write().unwrap() = node;
        self.state.touch();
        self.state.notify();
        Ok(())
    }

    /// The single source of truth for accessibility, AI inspection and automation.
    #[pyo3(signature = (compact = true))]
    fn dump_tree(&self, compact: bool) -> String {
        serde_json::to_string_pretty(&self.state.dump_tree(compact)).unwrap()
    }

    /// Token-budgeted view: interactive nodes are prioritized for AI context windows.
    #[pyo3(signature = (max_tokens = 600, max_depth = 6))]
    fn inspect(&self, max_tokens: usize, max_depth: usize) -> String {
        let (w, h) = *self.state.viewport.read().unwrap();
        let mut tree = self.state.tree.write().unwrap();
        self.state.ensure_layout(&mut tree, w, h, 1.0);
        let (view, est, truncated) = budget_tree(&tree, max_tokens, max_depth);
        serde_json::to_string_pretty(&json!({
            "est_tokens": est, "truncated": truncated, "tree": view
        }))
        .unwrap()
    }

    /// Semantic diff since the last diff_tree/set_tree. Output is a valid
    /// apply_patch payload. Password changes are reported via a length-preserving
    /// mask plus a top-level "redacted": [ids] list (never the raw value).
    fn diff_tree(&self) -> String {
        let (w, h) = *self.state.viewport.read().unwrap();
        let mut tree = self.state.tree.write().unwrap();
        self.state.ensure_layout(&mut tree, w, h, 1.0);
        let mut snap = self.state.snapshot.lock().unwrap();
        let out = match snap.as_ref() {
            Some(old) => {
                let (ops, redacted) = diff_nodes_checked(old, &tree);
                let mut v = json!({"ok": true, "tx": "diff", "ops": ops});
                if !redacted.is_empty() {
                    v["redacted"] = json!(redacted);
                }
                v
            }
            None => {
                json!({"ok": true, "tx": "diff", "initial": true, "tree": semantic_tree(&tree, true)})
            }
        };
        *snap = Some(tree.clone());
        out.to_string()
    }

    /// Transactional patch: all ops succeed or the tree stays unchanged.
    /// Accepts the optional wire metadata `version` (schema version, default 1;
    /// unknown versions are rejected) and `idempotency_key` (a request whose key
    /// already succeeded returns `applied: false` without re-running its ops).
    fn apply_patch(&self, patch_json: &str) -> PyResult<String> {
        let env: PatchEnvelope = serde_json::from_str(patch_json)
            .map_err(|e| PyValueError::new_err(format!("invalid patch JSON: {e}")))?;
        let (events, applied) = match commit_envelope(&self.state, &env) {
            Ok(v) => v,
            Err(e) => {
                return Err(PyValueError::new_err(format!(
                    "patch rejected (rolled back): {e}"
                )))
            }
        };
        Ok(json!({
            "ok": true,
            "tx": env.request.tx,
            "ops": env.request.ops.len(),
            "applied": applied,
            "duplicate": !applied,
            "events": events.len(),
        })
        .to_string())
    }

    /// Headless render: same frame source as the live window.
    fn render_png(&self, path: &str, width: u32, height: u32) -> PyResult<()> {
        render_png(&self.state, path, width, height).map_err(PyValueError::new_err)
    }

    /// Register a font file (TTF/OTF) for all text rendering, on top of the
    /// system fonts (or as the only fonts when `set_system_fonts(False)`).
    /// Call before `start()` or the first `render_png()`; every FontSystem
    /// created afterwards loads it (bundled UI typefaces).
    fn load_font(&self, path: &str) -> PyResult<()> {
        let data = std::fs::read(path)
            .map_err(|e| PyValueError::new_err(format!("cannot read font {path}: {e}")))?;
        self.state
            .fonts
            .lock()
            .unwrap()
            .push(std::sync::Arc::new(data));
        Ok(())
    }

    /// Override the generic sans-serif family used by UI text (e.g. a bundled
    /// typeface's family name). Call before `start()` / the first `render_png()`.
    fn set_sans_font(&self, family: &str) {
        *self.state.sans_family.lock().unwrap() = Some(family.to_owned());
    }

    /// Whether FontSystems scan the OS font directories (default true). Pass
    /// false before `start()` / the first `render_png()` when every face the
    /// UI needs is registered with `load_font`: avoids loading the whole
    /// system font database into memory.
    fn set_system_fonts(&self, enabled: bool) {
        self.state.system_fonts.store(enabled, Ordering::SeqCst);
    }

    /// Adapter string of the live window (name · backend · device type ·
    /// dual-source-blending note). Empty until `start()` created the GPU.
    fn adapter_info(&self) -> String {
        self.state.gpu_info.lock().unwrap().clone()
    }

    // ---- Framework-owned OS window (no native calls needed by apps) ----

    /// Set the OS window title (before or after `start()`).
    fn set_window_title(&self, title: &str) {
        crate::renderer::set_window_title(&self.state, title.to_owned());
    }

    /// Set the client (logical) size. Applied at window creation or, once the
    /// live window exists, immediately resizes it.
    fn set_window_size(&self, width: u32, height: u32) -> PyResult<()> {
        if width == 0 || height == 0 {
            return Err(PyValueError::new_err("window size must be positive"));
        }
        crate::renderer::set_window_size(&self.state, width, height);
        Ok(())
    }

    /// Minimum client size honoured while resizing (0 clears the constraint).
    fn set_min_size(&self, width: u32, height: u32) {
        crate::renderer::set_window_min_size(
            &self.state,
            (width > 0).then_some(width),
            (height > 0).then_some(height),
        );
    }

    /// Show or hide the OS title bar / frame. Pass false for frameless windows:
    /// draw your own title bar with node `drag="window"` (and optional
    /// `drag="resize:e|w|n|s|ne|nw|se|sw"` handles); the framework adds an
    /// implicit resize band around undecorated resizable windows and handles
    /// dragging, edge resizing and title-bar double-click maximize itself.
    fn set_window_decorations(&self, enabled: bool) {
        crate::renderer::set_window_decorations(&self.state, enabled);
    }

    /// Allow or forbid user resizing (also disables the implicit frameless edge band).
    fn set_window_resizable(&self, enabled: bool) {
        crate::renderer::set_window_resizable(&self.state, enabled);
    }

    /// Keep the window above normal windows (always-on-top).
    fn set_window_topmost(&self, enabled: bool) {
        crate::renderer::set_window_topmost(&self.state, enabled);
    }

    /// Center the window on its current monitor (before or after `start()`).
    fn center_window(&self) {
        crate::renderer::center_window_now(&self.state);
    }

    /// Set the window/taskbar icon from a PNG file (decoded once into RGBA).
    fn set_window_icon(&self, path: &str) -> PyResult<()> {
        crate::renderer::set_window_icon(&self.state, path).map_err(PyValueError::new_err)
    }

    /// Queue a window command: minimize / maximize / restore / toggle_maximize / close.
    fn window_action(&self, action: &str) -> PyResult<()> {
        crate::renderer::queue_window_action(&self.state, action).map_err(PyValueError::new_err)
    }

    /// Last observed window state: "normal" | "maximized" | "minimized".
    fn window_state(&self) -> String {
        self.state.win_state.lock().unwrap().clone()
    }

    /// The declarative window configuration (what the next/current window uses).
    fn window_config(&self) -> String {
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
        .to_string()
    }

    /// Drain user interaction events (click / hover / focus / change / key /
    /// drag-and-drop: `{"type":"drop","paths":[...]}` per drop batch and
    /// `{"type":"drop_hover","active":bool}` while files are dragged over).
    fn events(&self) -> String {
        serde_json::to_string(&self.state.take_events()).unwrap()
    }

    /// Programmatically set keyboard focus (also usable in headless mode).
    fn set_focus(&self, id: Option<String>) {
        set_focus_inner(&self.state, id);
    }

    /// Current viewport size in logical pixels.
    fn viewport(&self) -> (u32, u32) {
        *self.state.viewport.read().unwrap()
    }

    /// What is under a point right now (overlays win): node id or None.
    fn hit_test(&self, x: f32, y: f32) -> Option<String> {
        let (w, h) = *self.state.viewport.read().unwrap();
        let mut tree = self.state.tree.write().unwrap();
        self.state.ensure_layout(&mut tree, w, h, 1.0);
        crate::model::hit_test(&tree, x, y)
    }

    /// Set UTF-8-safe [anchor, focus] selection in char indices on an input and focus it.
    fn set_selection(&self, id: &str, anchor: usize, focus: usize) -> PyResult<()> {
        let is_input = find(&self.state.tree.read().unwrap(), id)
            .map(|n| n.role == "input")
            .unwrap_or(false);
        if !is_input {
            return Err(PyValueError::new_err(format!("not an input: {id}")));
        }
        set_focus_inner(&self.state, Some(id.to_owned()));
        let req = PatchRequest {
            tx: Some("set_selection".into()),
            ops: vec![PatchOp::SetSelection {
                id: id.to_owned(),
                anchor,
                focus,
            }],
        };
        commit_patch(&self.state, &req).map_err(PyValueError::new_err)?;
        Ok(())
    }

    /// Selection state of `id` (or the focused node): {id, anchor, focus, selected}.
    /// The selected text of a password input is masked (length preserved).
    #[pyo3(signature = (id = None))]
    fn selection_state(&self, id: Option<String>) -> String {
        let id = id.or_else(|| self.state.focus.lock().unwrap().clone());
        let mut out = json!({"id": id, "anchor": 0, "focus": 0, "selected": ""});
        if let Some(k) = id {
            if let Some(n) = find(&self.state.tree.read().unwrap(), &k) {
                let [a, f] = effective_sel(n);
                let (lo, hi) = (a.min(f), a.max(f));
                let sel: String = n.value.chars().skip(lo).take(hi - lo).collect();
                let sel = if is_secret(n) { mask_text(&sel) } else { sel };
                out = json!({"id": k, "anchor": a, "focus": f, "selected": sel});
            }
        }
        out.to_string()
    }

    /// Raw value of a password input for trusted host code only (e.g. handling
    /// a masked `submit` event). Never exposed through dump_tree / inspect /
    /// events / AX / MCP; returns None for non-password or missing nodes.
    fn secret_value(&self, id: &str) -> Option<String> {
        find(&self.state.tree.read().unwrap(), id)
            .filter(|n| is_secret(n))
            .map(|n| n.value.clone())
    }

    /// Drive the exact keyboard editing path used by the OS window, headlessly.
    /// `key` examples: insert, backspace, delete, left, right, up, down, home, end,
    /// enter, escape, a/c/x/v (with ctrl=true).
    #[pyo3(signature = (key, text = None, shift = false, ctrl = false))]
    fn edit_key(&self, key: &str, text: Option<String>, shift: bool, ctrl: bool) -> bool {
        handle_edit_key(&self.state, key, text.as_deref(), shift, ctrl, None)
    }

    fn scroll_to(&self, id: &str, offset: f32) -> PyResult<()> {
        let req = PatchRequest {
            tx: Some("scroll_to".into()),
            ops: vec![PatchOp::SetScroll {
                id: id.to_owned(),
                offset,
            }],
        };
        commit_patch(&self.state, &req)
            .map(|_| ())
            .map_err(PyValueError::new_err)
    }

    fn scroll_by(&self, id: &str, delta: f32) -> PyResult<()> {
        let req = PatchRequest {
            tx: Some("scroll_by".into()),
            ops: vec![PatchOp::ScrollBy {
                id: id.to_owned(),
                delta,
            }],
        };
        commit_patch(&self.state, &req)
            .map(|_| ())
            .map_err(PyValueError::new_err)
    }

    fn ensure_visible(&self, id: &str) -> PyResult<()> {
        let req = PatchRequest {
            tx: Some("ensure_visible".into()),
            ops: vec![PatchOp::EnsureVisible { id: id.to_owned() }],
        };
        commit_patch(&self.state, &req)
            .map(|_| ())
            .map_err(PyValueError::new_err)
    }

    /// The AccessKit (UIA) projection of the same semantic tree.
    fn ax_tree(&self) -> String {
        serde_json::to_string_pretty(&crate::access::ax_tree_json(&self.state)).unwrap()
    }

    /// Drive the exact same `ActionRequest` path as a Windows UIA / screen-reader client.
    #[pyo3(signature = (action, id, value = None))]
    fn simulate_ax_action(&self, action: &str, id: &str, value: Option<String>) -> PyResult<()> {
        crate::access::simulate_action(&self.state, action, id, value)
            .map_err(PyValueError::new_err)
    }

    /// Current IME composition state (headless-testable and observable by AI).
    /// Preedit text is masked while a password input is focused.
    fn ime_state(&self) -> String {
        let secret = {
            let focus = self.state.focus.lock().unwrap().clone();
            focus
                .and_then(|id| find(&self.state.tree.read().unwrap(), &id).map(is_secret))
                .unwrap_or(false)
        };
        let ime = self.state.ime.lock().unwrap();
        let preedit = if secret {
            mask_text(&ime.preedit)
        } else {
            ime.preedit.clone()
        };
        serde_json::to_string(&json!({
            "active": ime.active,
            "preedit": preedit,
            "selection": ime.selection,
        }))
        .unwrap()
    }

    /// Drive the exact same IME event path as the OS, for headless scripts and self-tests.
    #[pyo3(signature = (kind, text = "", sel = None))]
    fn simulate_ime(&self, kind: &str, text: &str, sel: Option<(usize, usize)>) -> PyResult<()> {
        let ime = match kind {
            "enabled" => winit::event::Ime::Enabled,
            "preedit" => winit::event::Ime::Preedit(text.to_owned(), sel),
            "commit" => winit::event::Ime::Commit(text.to_owned()),
            "disabled" => winit::event::Ime::Disabled,
            _ => {
                return Err(PyValueError::new_err(
                    "kind must be enabled/preedit/commit/disabled",
                ))
            }
        };
        handle_ime(&self.state, ime, None);
        Ok(())
    }

    /// Number of actual GPU instanced frames since start.
    fn draw_count(&self) -> u64 {
        self.state.draw_count.load(Ordering::SeqCst)
    }

    /// Number of SDF / glyph instances submitted in the last GPU frame.
    fn prim_count(&self) -> usize {
        self.state.prim_count.load(Ordering::SeqCst)
    }

    /// Full layout passes actually executed (hover-only frames must not add any).
    fn layout_count(&self) -> u64 {
        self.state.layout_count.load(Ordering::SeqCst)
    }

    /// Whether a screen reader / UIA client has activated the AccessKit tree.
    fn ax_active(&self) -> bool {
        self.state.ax_active.load(Ordering::SeqCst)
    }

    /// Incremental AX push stats: {"sent_total", "sent_last", "nodes"}.
    fn ax_update_stats(&self) -> String {
        json!({
            "sent_total": self.state.ax_sent_total.load(Ordering::SeqCst),
            "sent_last": self.state.ax_sent_last.load(Ordering::SeqCst),
            "nodes": self.state.ax_last.lock().unwrap().len(),
        })
        .to_string()
    }

    /// Start/retarget a spring animation on a node property
    /// (width/height/padding/gap/radius/font_size/scroll_y).
    /// The window loop advances springs on the frame clock while they are active.
    #[pyo3(signature = (id, prop, to, stiffness = 170.0, damping = 26.0))]
    fn animate(&self, id: &str, prop: &str, to: f32, stiffness: f32, damping: f32) -> PyResult<()> {
        crate::renderer::animate_prop(&self.state, id, prop, to, stiffness, damping)
            .map_err(PyValueError::new_err)
    }

    /// Advance spring animations by `dt` seconds deterministically (the window loop
    /// does this automatically; this entry is for headless tests and scripts).
    /// Returns the number of springs still active.
    fn tick_animations(&self, dt: f32) -> usize {
        crate::renderer::tick_animations(&self.state, dt)
    }

    /// Mean milliseconds per display-list build (layout + cached shaping + prim
    /// emission; no rasterization or GPU). Warm cache, for framework comparisons.
    #[pyo3(signature = (width = 960, height = 640, iters = 50))]
    fn bench_build(&self, width: u32, height: u32, iters: usize) -> f64 {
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

    /// Start JSONL trace recording (tree / patch / event).
    fn start_trace(&self, path: &str) -> PyResult<()> {
        let f = std::fs::File::create(path).map_err(|e| PyValueError::new_err(e.to_string()))?;
        *self.state.trace.lock().unwrap() = Some(f);
        Ok(())
    }

    fn stop_trace(&self) {
        *self.state.trace.lock().unwrap() = None;
    }

    /// Deterministically replay a JSONL trace of set_tree / apply_patch records.
    fn replay(&self, path: &str) -> PyResult<String> {
        let text =
            std::fs::read_to_string(path).map_err(|e| PyValueError::new_err(e.to_string()))?;
        let mut applied = 0usize;
        let mut events = 0usize;
        for line in text.lines() {
            if line.trim().is_empty() {
                continue;
            }
            let v: Value = serde_json::from_str(line)
                .map_err(|e| PyValueError::new_err(format!("bad trace line: {e}")))?;
            match v.get("kind").and_then(|k| k.as_str()) {
                Some("tree") => {
                    let node: crate::model::Node = serde_json::from_value(v["data"].clone())
                        .map_err(|e| PyValueError::new_err(format!("bad tree in trace: {e}")))?;
                    validate_tree(&node)
                        .map_err(|e| PyValueError::new_err(format!("bad tree in trace: {e}")))?;
                    *self.state.tree.write().unwrap() = node;
                    self.state.touch();
                    applied += 1;
                }
                Some("patch") => {
                    let req: PatchRequest = serde_json::from_value(v["data"].clone())
                        .map_err(|e| PyValueError::new_err(format!("bad patch in trace: {e}")))?;
                    let (w, h) = *self.state.viewport.read().unwrap();
                    let mut candidate = self.state.tree.read().unwrap().clone();
                    layout(&mut candidate, 0.0, 0.0, w as f32, h as f32, 1.0);
                    let mut evs = Vec::new();
                    apply_ops(&mut candidate, &req.ops, &mut evs)
                        .map_err(|e| PyValueError::new_err(format!("replay failed: {e}")))?;
                    layout(&mut candidate, 0.0, 0.0, w as f32, h as f32, 1.0);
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
                    commit_ime_text(&self.state, text);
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
        Ok(json!({"applied": applied, "events": events}).to_string())
    }

    /// Spawn the wgpu window on a dedicated thread, releasing the GIL.
    fn start(&self, py: Python<'_>) {
        // Mark running before spawning: `is_running()` must be true as soon as
        // `start()` returns, otherwise callers race the event-loop thread.
        self.state.running.store(true, Ordering::SeqCst);
        let state = self.state.clone();
        py.detach(move || crate::renderer::start_window(state));
    }

    fn stop(&self) {
        self.state.running.store(false, Ordering::SeqCst);
        self.state.notify();
    }

    fn is_running(&self) -> bool {
        self.state.running.load(Ordering::SeqCst)
    }
}

#[pymodule]
fn hinoki(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<App>()?;
    Ok(())
}
