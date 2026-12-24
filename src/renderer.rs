use std::{
    collections::{HashMap, HashSet, VecDeque},
    fs::File,
    io::Write,
    sync::{
        atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering},
        Arc, Mutex, OnceLock, RwLock,
    },
    time::{SystemTime, UNIX_EPOCH},
};

use accesskit::{Action, ActionData};
use accesskit_winit::{Event as AxEvent, WindowEvent as AxWindowEvent};
use cosmic_text::FontSystem;
use serde_json::{json, Value};
use unicode_segmentation::UnicodeSegmentation;
use winit::{
    application::ApplicationHandler,
    dpi::{LogicalPosition, LogicalSize, PhysicalPosition},
    event::{ElementState, Ime, KeyEvent, MouseButton, MouseScrollDelta, WindowEvent},
    event_loop::{ActiveEventLoop, EventLoop, EventLoopProxy},
    keyboard::{Key, ModifiersState, NamedKey},
    window::{CursorIcon, Icon, ResizeDirection, Window, WindowId, WindowLevel},
};

use crate::display::{
    build_display_list, build_prims, hit_input_char_index, rasterize_display_list, Atlas, Prim,
    ShapeCache, ATLAS_SIZE,
};
use crate::model::{
    apply_ops, byte_to_char, char_len, char_to_byte, default_tree, effective_sel, find, find_mut,
    get_prop, hit_test, layout, line_starts, max_input_chars, scroll_ancestor_of,
    scrollbar_geometry, semantic_tree, set_prop, ImeState, Node, PatchEnvelope, PatchOp,
    PatchRequest,
};

mod clipboard;
mod editkeys;
mod gpu;
mod ime;
mod textedit;
mod wndcfg;

use clipboard::*;
use editkeys::*;
use gpu::*;
use ime::*;
use textedit::*;
use wndcfg::*;

pub use editkeys::handle_edit_key;
pub use editkeys::EditSnapshot;
pub use ime::{commit_ime_text, handle_ime, sync_ime};
pub use wndcfg::{
    center_window_now, decode_png_rgba, queue_window_action, set_window_decorations,
    set_window_icon, set_window_min_size, set_window_resizable, set_window_size, set_window_title,
    set_window_topmost, vdbg, WindowConfig, WindowIcon, WINDOW_ACTIONS,
};

// Browser GPU init is asynchronous (adapter/device requests return promises);
// completed `Gpu`s land here and the event loop drains them on wake.
#[cfg(target_arch = "wasm32")]
thread_local! {
    /// Finished async GPU initializations waiting to be attached to windows.
    static PENDING_GPUS: std::cell::RefCell<Vec<(Arc<AppState>, Gpu)>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

#[cfg(target_arch = "wasm32")]
fn take_pending_gpus() -> Vec<(Arc<AppState>, Gpu)> {
    PENDING_GPUS.with(|q| std::mem::take(&mut *q.borrow_mut()))
}

#[cfg(not(target_arch = "wasm32"))]
fn take_pending_gpus() -> Vec<(Arc<AppState>, Gpu)> {
    Vec::new()
}

/// User events multiplexed onto the winit event loop: wakeups and AccessKit requests.
#[derive(Debug)]
pub enum AppEvent {
    Wake,
    Ax(AxEvent),
}

impl From<AxEvent> for AppEvent {
    fn from(e: AxEvent) -> Self {
        Self::Ax(e)
    }
}

/// Cap on queued UI events so an unconsumed stream cannot grow without bound.
const EVENT_CAP: usize = 1024;

/// How many successful patch idempotency keys are remembered (FIFO window).
pub const IDEM_CAP: usize = 256;

pub struct AppState {
    pub tree: RwLock<Node>,
    pub events: Mutex<Vec<Value>>,
    /// Serializes whole-tree commits (clone -> apply -> swap) across threads.
    pub patch_lock: Mutex<()>,
    pub proxy: Mutex<Option<EventLoopProxy<AppEvent>>>,
    pub running: AtomicBool,
    pub viewport: RwLock<(u32, u32)>,
    pub dirty: AtomicBool,
    pub focus: Mutex<Option<String>>,
    pub snapshot: Mutex<Option<Node>>,
    pub trace: Mutex<Option<File>>,
    pub draw_count: AtomicU64,
    pub prim_count: AtomicUsize,
    pub ime: Mutex<ImeState>,
    pub ime_allowed: AtomicBool,
    /// Stable string-id -> AccessKit numeric node id mappings.
    pub ax_ids: Mutex<HashMap<String, u64>>,
    pub ax_rev: Mutex<HashMap<u64, String>>,
    pub ax_scale: Mutex<f64>,
    pub ax_active: AtomicBool,
    /// Last AX projection pushed to the adapter, per raw node id (incremental diffing).
    pub ax_last: Mutex<HashMap<u64, Value>>,
    /// Observability for incremental AX pushes: (nodes sent total, nodes in last push).
    pub ax_sent_total: AtomicUsize,
    pub ax_sent_last: AtomicUsize,
    /// Active spring animations keyed by (node id, property name).
    pub anims: Mutex<HashMap<(String, String), Spring>>,
    /// Text-edit history for Ctrl+Z / Ctrl+Y.
    pub undo: Mutex<Vec<EditSnapshot>>,
    pub redo: Mutex<Vec<EditSnapshot>>,
    /// Bumped on every tree mutation; lets frames reuse a completed layout.
    pub tree_version: AtomicU64,
    /// (tree_version, width, height, scale bits) of the layout currently in the tree.
    pub laid_out: Mutex<Option<(u64, u32, u32, u32)>>,
    /// Number of full layout passes actually executed (observability / tests).
    pub layout_count: AtomicU64,
    /// Extra font files registered through `App.load_font`, applied to every
    /// FontSystem this app creates (live window and headless renderer). Shared
    /// by Arc so multiple FontSystems never duplicate the font bytes.
    pub fonts: Mutex<Vec<Arc<Vec<u8>>>>,
    /// Generic sans-serif family override (e.g. a bundled UI typeface).
    pub sans_family: Mutex<Option<String>>,
    /// When false, FontSystems are built from `fonts` only and the OS font
    /// directory is not scanned (saves the whole system font DB in memory).
    pub system_fonts: AtomicBool,
    /// Adapter description reported by `App.adapter_info` (empty before the
    /// live window is created).
    pub gpu_info: Mutex<String>,
    /// Declarative OS-window configuration (title/size/frame/stacking/icon).
    pub win_cfg: Mutex<WindowConfig>,
    /// Queued window commands applied by the event-loop thread.
    pub win_cmds: Mutex<Vec<String>>,
    /// Last observed window state: "normal" | "maximized" | "minimized".
    pub win_state: Mutex<String>,
    /// Recently applied patch idempotency keys: (set, FIFO insertion order).
    /// Bounded to `IDEM_CAP`; updated under `patch_lock` so concurrent commits
    /// cannot interleave check-and-record.
    pub idem_seen: Mutex<(HashSet<String>, VecDeque<String>)>,
}

/// Load `App`-registered fonts into a fresh FontSystem and apply the family
/// override. Must run right after `FontSystem::new()` so caches never hold
/// buffers shaped with the previous default face.
pub fn apply_app_fonts(fs: &mut FontSystem, state: &AppState) {
    let fonts = state.fonts.lock().unwrap().clone();
    let sans = state.sans_family.lock().unwrap().clone();
    if fonts.is_empty() && sans.is_none() {
        return;
    }
    let db = fs.db_mut();
    for data in fonts {
        db.load_font_source(cosmic_text::fontdb::Source::Binary(data));
    }
    if let Some(family) = sans {
        db.set_sans_serif_family(family);
    }
}

/// Build the FontSystem every renderer uses. With `setsystemfonts(false)` the
/// OS font directories are skipped entirely and only App-registered fonts are
/// loaded (bundled-typeface apps: cuts the system font DB out of memory and
/// startup). Locale only steers glyph variant fallback; the explicit sans
/// family override wins regardless.
pub fn new_font_system(state: &AppState) -> FontSystem {
    if state.system_fonts.load(Ordering::SeqCst) {
        let mut fs = FontSystem::new();
        apply_app_fonts(&mut fs, state);
        return fs;
    }
    let fonts = state.fonts.lock().unwrap().clone();
    let sans = state.sans_family.lock().unwrap().clone();
    let mut db = cosmic_text::fontdb::Database::new();
    for data in fonts {
        db.load_font_source(cosmic_text::fontdb::Source::Binary(data));
    }
    if let Some(family) = sans {
        db.set_sans_serif_family(family);
    }
    let locale = std::env::var("LC_ALL")
        .or_else(|_| std::env::var("LANG"))
        .ok()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "en-US".to_owned());
    FontSystem::new_with_locale_and_db(locale, db)
}

/// Damped spring state for one animated property.
#[derive(Clone, Copy)]
pub struct Spring {
    pub value: f32,
    pub velocity: f32,
    pub target: f32,
    pub stiffness: f32,
    pub damping: f32,
}

/// Start or retarget a spring animation from the property's current value.
pub fn animate_prop(
    state: &AppState,
    id: &str,
    prop: &str,
    to: f32,
    stiffness: f32,
    damping: f32,
) -> Result<(), String> {
    let current = {
        let tree = state.tree.read().unwrap();
        let n = find(&tree, id).ok_or_else(|| format!("missing node: {id}"))?;
        get_prop(n, prop).ok_or_else(|| format!("not an animatable property: {prop}"))?
    };
    let mut anims = state.anims.lock().unwrap();
    let s = anims
        .entry((id.to_owned(), prop.to_owned()))
        .or_insert(Spring {
            value: current,
            velocity: 0.0,
            target: to,
            stiffness,
            damping,
        });
    s.target = to;
    s.stiffness = stiffness;
    s.damping = damping;
    Ok(())
}

/// Advance active springs by `dt` seconds (substepped semi-implicit Euler) and
/// write the values into the tree. Returns the number of springs still active.
pub fn tick_animations(state: &AppState, dt: f32) -> usize {
    let dt = dt.clamp(0.0, 0.1);
    let mut anims = state.anims.lock().unwrap();
    if anims.is_empty() {
        return 0;
    }
    let mut updates: Vec<(String, String, f32)> = Vec::with_capacity(anims.len());
    anims.retain(|(id, prop), s| {
        let steps = ((dt / 0.008).ceil() as usize).clamp(1, 8);
        let h = dt / steps as f32;
        for _ in 0..steps {
            let accel = -s.stiffness * (s.value - s.target) - s.damping * s.velocity;
            s.velocity += accel * h;
            s.value += s.velocity * h;
        }
        let settled = (s.value - s.target).abs() < 0.01 && s.velocity.abs() < 0.01;
        if settled {
            s.value = s.target;
        }
        updates.push((id.clone(), prop.clone(), s.value));
        !settled
    });
    let active = anims.len();
    drop(anims);
    {
        let mut tree = state.tree.write().unwrap();
        for (id, prop, v) in updates {
            if let Some(n) = find_mut(&mut tree, &id) {
                set_prop(n, &prop, v);
            }
        }
    }
    state.touch();
    state.notify();
    active
}

impl AppState {
    pub fn new() -> Self {
        Self {
            tree: RwLock::new(default_tree()),
            events: Mutex::new(Vec::new()),
            patch_lock: Mutex::new(()),
            proxy: Mutex::new(None),
            running: AtomicBool::new(false),
            viewport: RwLock::new((960, 640)),
            dirty: AtomicBool::new(true),
            focus: Mutex::new(None),
            snapshot: Mutex::new(None),
            trace: Mutex::new(None),
            draw_count: AtomicU64::new(0),
            prim_count: AtomicUsize::new(0),
            ime: Mutex::new(ImeState::default()),
            ime_allowed: AtomicBool::new(false),
            ax_ids: Mutex::new(HashMap::new()),
            ax_rev: Mutex::new(HashMap::new()),
            ax_scale: Mutex::new(1.0),
            ax_active: AtomicBool::new(false),
            ax_last: Mutex::new(HashMap::new()),
            ax_sent_total: AtomicUsize::new(0),
            ax_sent_last: AtomicUsize::new(0),
            anims: Mutex::new(HashMap::new()),
            undo: Mutex::new(Vec::new()),
            redo: Mutex::new(Vec::new()),
            tree_version: AtomicU64::new(1),
            laid_out: Mutex::new(None),
            layout_count: AtomicU64::new(0),
            fonts: Mutex::new(Vec::new()),
            sans_family: Mutex::new(None),
            system_fonts: AtomicBool::new(true),
            gpu_info: Mutex::new(String::new()),
            win_cfg: Mutex::new(WindowConfig::default()),
            win_cmds: Mutex::new(Vec::new()),
            win_state: Mutex::new("normal".into()),
            idem_seen: Mutex::new((HashSet::new(), VecDeque::new())),
        }
    }

    /// Mark the tree as mutated so cached layout and frames are recomputed.
    pub fn touch(&self) {
        self.tree_version.fetch_add(1, Ordering::SeqCst);
    }

    /// Lay out the tree only if it changed or the viewport/scale changed since the
    /// last pass. Returns true when a layout pass actually ran. The caller must
    /// hold the tree write lock; layout is deterministic for a given version.
    pub fn ensure_layout(&self, tree: &mut Node, w: u32, h: u32, scale: f32) -> bool {
        let key = (
            self.tree_version.load(Ordering::SeqCst),
            w.max(1),
            h.max(1),
            scale.to_bits(),
        );
        let mut stamp = self.laid_out.lock().unwrap();
        if *stamp == Some(key) {
            return false;
        }
        crate::model::layout(tree, 0.0, 0.0, w.max(1) as f32, h.max(1) as f32, scale);
        *stamp = Some(key);
        self.layout_count.fetch_add(1, Ordering::SeqCst);
        true
    }

    pub fn notify(&self) {
        self.dirty.store(true, Ordering::SeqCst);
        if let Some(p) = self.proxy.lock().unwrap().as_ref() {
            let _ = p.send_event(AppEvent::Wake);
        }
    }

    pub fn record_trace(&self, kind: &str, data: &Value) {
        let guard = self.trace.lock().unwrap();
        let Some(file) = guard.as_ref() else { return };
        let mut f = file.try_clone().expect("clone trace file");
        let ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_millis();
        let line = json!({"t": ms, "kind": kind, "data": data});
        let _ = writeln!(f, "{}", line);
    }

    pub fn dump_tree(&self, compact: bool) -> Value {
        // Clone focus/ime before touching the tree: the draw path holds
        // focus/ime first and then the tree, so the reverse order can deadlock.
        let focus = self.focus.lock().unwrap().clone();
        let ime = self.ime.lock().unwrap().clone();
        let (w, h) = *self.viewport.read().unwrap();
        let mut tree = self.tree.write().unwrap();
        self.ensure_layout(&mut tree, w, h, 1.0);
        let secret = focus
            .as_deref()
            .is_some_and(|id| find(&tree, id).is_some_and(crate::model::is_secret));
        let mut out = semantic_tree(&tree, compact);
        if let Some(id) = focus {
            attach_ime(&mut out, &id, &ime, secret);
        }
        out
    }

    pub fn take_events(&self) -> Vec<Value> {
        std::mem::take(&mut *self.events.lock().unwrap())
    }

    /// Queue an event, dropping the oldest entries past `EVENT_CAP`.
    pub fn push_event(&self, ev: Value) {
        let mut q = self.events.lock().unwrap();
        if q.len() >= EVENT_CAP {
            let excess = q.len() - EVENT_CAP + 1;
            q.drain(..excess);
        }
        q.push(ev);
    }
}

impl Default for AppState {
    fn default() -> Self {
        Self::new()
    }
}

/// Single transactional commit path for AI patches, mouse/keyboard and AccessKit actions.
pub fn commit_patch(state: &AppState, req: &PatchRequest) -> Result<Vec<Value>, String> {
    commit_patch_keyed(state, req, None, true).map(|(events, _)| events)
}

/// Entry point for externally supplied patches (Python / MCP / wasm agents):
/// checks the schema version, deduplicates by `idempotency_key`, then commits
/// through the shared atomic path. Returns `(events, applied)`; `applied == false`
/// means the key had already succeeded and the ops were skipped (nothing was
/// changed, notified or traced).
pub fn commit_envelope(
    state: &AppState,
    env: &PatchEnvelope,
) -> Result<(Vec<Value>, bool), String> {
    env.validate_version()?;
    commit_patch_keyed(state, &env.request, env.idempotency_key.as_deref(), true)
}

/// Core commit. When `key` is given and was already applied successfully, the
/// request is acknowledged as a no-op. Keys are recorded only after a
/// successful apply (a rejected patch does not burn its key) and kept in a
/// bounded FIFO window.
fn commit_patch_keyed(
    state: &AppState,
    req: &PatchRequest,
    key: Option<&str>,
    record: bool,
) -> Result<(Vec<Value>, bool), String> {
    // Serialize commits: concurrent producers (AI thread, window thread)
    // must not interleave partial tree mutations.
    let _commit = state.patch_lock.lock().unwrap();
    if let Some(key) = key {
        let seen = state.idem_seen.lock().unwrap();
        if seen.0.contains(key) {
            return Ok((Vec::new(), false));
        }
    }
    let (w, h) = *state.viewport.read().unwrap();
    let mut events = Vec::new();
    let trace_data = {
        let mut tree = state.tree.write().unwrap();
        // Ops that need bounds (scroll/ensure_visible) lay out internally; giving
        // the root its viewport here avoids a full redundant pre-layout pass.
        tree.bounds = [0.0, 0.0, w as f32, h as f32];
        // apply_ops journals its mutations and rolls back on failure, so this is
        // atomic without cloning the whole tree first.
        apply_ops(&mut tree, &req.ops, &mut events)?;
        state.touch();
        state.ensure_layout(&mut tree, w, h, 1.0);
        // Secrets (password fields) must never reach the trace on disk.
        record.then(|| crate::model::redacted_patch(&tree, req))
    };
    if let Some(key) = key {
        let mut seen = state.idem_seen.lock().unwrap();
        if seen.0.insert(key.to_owned()) {
            seen.1.push_back(key.to_owned());
            while seen.0.len() > IDEM_CAP {
                if let Some(old) = seen.1.pop_front() {
                    seen.0.remove(&old);
                }
            }
        }
    }
    for e in &events {
        state.push_event(e.clone());
    }
    if let Some(data) = trace_data {
        state.record_trace("patch", &data);
    }
    state.notify();
    Ok((events, true))
}

/// Single focus path; clears any pending IME composition on focus change.
pub fn set_focus_inner(state: &AppState, id: Option<String>) {
    let is_input = {
        let tree = state.tree.read().unwrap();
        id.as_deref()
            .and_then(|k| crate::model::find(&tree, k))
            .map(|n| n.role == "input")
            .unwrap_or(false)
    };
    *state.focus.lock().unwrap() = id.clone();
    state.record_trace("focus", &json!({"id": id}));
    {
        let mut ime = state.ime.lock().unwrap();
        ime.clear_preedit();
        if !is_input {
            ime.active = false;
        }
    }
    state.notify();
}

/// Unified action dispatcher: mouse, keyboard, AccessKit and AI all converge here.
/// Produces the same `PatchRequest` + `focus`/`change` events + JSONL trace.
pub fn dispatch_action(
    state: &AppState,
    action: &str,
    id: &str,
    value: Option<&str>,
    px: Option<f32>,
    window: Option<&Window>,
) -> bool {
    let (role, enabled, bounds, old_value) = {
        let tree = state.tree.read().unwrap();
        match crate::model::find(&tree, id) {
            Some(n) => (n.role.clone(), n.enabled, n.bounds, n.value.clone()),
            None => return false,
        }
    };
    if !enabled {
        return false;
    }
    let mut focus_change: Option<Option<String>> = None;
    let mut ops = Vec::new();
    match action {
        "click" | "activate" => match role.as_str() {
            "input" => focus_change = Some(Some(id.to_owned())),
            "checkbox" | "switch" => {
                focus_change = Some(Some(id.to_owned()));
                ops.push(PatchOp::SetValue {
                    id: id.to_owned(),
                    value: if old_value == "1" { "0" } else { "1" }.into(),
                });
            }
            "radio" => {
                // Radios are set, never toggled off; exclusivity is the app's job.
                focus_change = Some(Some(id.to_owned()));
                ops.push(PatchOp::SetValue {
                    id: id.to_owned(),
                    value: "1".into(),
                });
            }
            "slider" => {
                focus_change = Some(Some(id.to_owned()));
                if let Some(x) = px {
                    let [bx, _, bw, _] = bounds;
                    let pct = (((x - bx - 8.0) / (bw - 16.0).max(1.0)) * 100.0)
                        .round()
                        .clamp(0.0, 100.0);
                    ops.push(PatchOp::SetValue {
                        id: id.to_owned(),
                        value: format!("{:.0}", pct),
                    });
                }
            }
            _ => {
                focus_change = Some(None);
                ops.push(PatchOp::Click { id: id.to_owned() });
            }
        },
        "focus" => focus_change = Some(Some(id.to_owned())),
        "set_value" => {
            if let Some(v) = value {
                let next = match role.as_str() {
                    "input" => {
                        let tree_ref = state.tree.read().unwrap();
                        let n = crate::model::find(&tree_ref, id).unwrap();
                        v.chars().take(max_input_chars(n)).collect::<String>()
                    }
                    "checkbox" => if matches!(v, "1" | "true" | "True") {
                        "1"
                    } else {
                        "0"
                    }
                    .into(),
                    "slider" => format!(
                        "{:.0}",
                        v.parse::<f64>().unwrap_or(0.0).clamp(0.0, 100.0).round()
                    ),
                    _ => return false,
                };
                if next != old_value {
                    ops.push(PatchOp::SetValue {
                        id: id.to_owned(),
                        value: next,
                    });
                }
            }
        }
        "set_selection" => {
            if let Some(v) = value {
                if let Some((a, b)) = v.split_once(':') {
                    if let (Ok(anchor), Ok(focus)) =
                        (a.trim().parse::<usize>(), b.trim().parse::<usize>())
                    {
                        focus_change = Some(Some(id.to_owned()));
                        ops.push(PatchOp::SetSelection {
                            id: id.to_owned(),
                            anchor,
                            focus,
                        });
                    }
                }
            }
        }
        "replace_selected_text" => {
            if role == "input" {
                if let Some(v) = value {
                    focus_change = Some(Some(id.to_owned()));
                    ops.push(PatchOp::ReplaceSelection {
                        id: id.to_owned(),
                        text: v.to_owned(),
                    });
                }
            }
        }
        "scroll_up" if role == "scroll" => {
            ops.push(PatchOp::ScrollBy {
                id: id.to_owned(),
                delta: -48.0,
            });
        }
        "scroll_down" if role == "scroll" => {
            ops.push(PatchOp::ScrollBy {
                id: id.to_owned(),
                delta: 48.0,
            });
        }
        "set_scroll_offset" if role == "scroll" => {
            if let Some(v) = value {
                if let Ok(offset) = v.parse::<f32>() {
                    ops.push(PatchOp::SetScroll {
                        id: id.to_owned(),
                        offset,
                    });
                }
            }
        }
        "scroll_into_view" => {
            ops.push(PatchOp::EnsureVisible { id: id.to_owned() });
        }
        "increment" | "decrement" if role == "slider" => {
            let step = if action == "increment" { 5.0 } else { -5.0 };
            let next = (old_value.parse::<f64>().unwrap_or(0.0) + step)
                .clamp(0.0, 100.0)
                .round();
            ops.push(PatchOp::SetValue {
                id: id.to_owned(),
                value: format!("{:.0}", next),
            });
        }
        _ => return false,
    }
    if let Some(f) = focus_change {
        set_focus_inner(state, f);
    }
    if !ops.is_empty() {
        let tx = if matches!(action, "scroll_into_view") {
            "ax-scroll_into_view".to_owned()
        } else {
            format!("ax-{action}")
        };
        let req = PatchRequest { tx: Some(tx), ops };
        let _ = commit_patch(state, &req);
    }
    sync_ime(state, window);
    true
}

/// Translate an AccessKit UIA action request into the unified action path.
pub fn handle_ax_action(state: &AppState, req: &accesskit::ActionRequest, window: Option<&Window>) {
    let key = state
        .ax_rev
        .lock()
        .unwrap()
        .get(&req.target_node.0)
        .cloned();
    let Some(key) = key else { return };
    // Requests targeting an internal TextRun belong to its parent input node.
    let id = key
        .split_once('\u{1f}')
        .map(|(p, _)| p.to_owned())
        .unwrap_or(key);
    let (action, value) = match (req.action, req.data.as_ref()) {
        (Action::SetValue, Some(ActionData::Value(v))) => ("set_value", Some(v.to_string())),
        (Action::SetValue, Some(ActionData::NumericValue(v))) => {
            ("set_value", Some(format!("{v}")))
        }
        (Action::SetValue, _) => ("set_value", None),
        (Action::ReplaceSelectedText, Some(ActionData::Value(v))) => {
            ("replace_selected_text", Some(v.to_string()))
        }
        (Action::SetTextSelection, Some(ActionData::SetTextSelection(ts))) => (
            "set_selection",
            Some(format!(
                "{}:{}",
                ts.anchor.character_index, ts.focus.character_index
            )),
        ),
        (Action::ScrollUp, _) => ("scroll_up", None),
        (Action::ScrollDown, _) => ("scroll_down", None),
        (Action::ScrollIntoView, _) => ("scroll_into_view", None),
        (Action::SetScrollOffset, Some(ActionData::SetScrollOffset(pt))) => {
            ("set_scroll_offset", Some(format!("{}", pt.y)))
        }
        (Action::SetScrollOffset, Some(ActionData::Value(v))) => {
            ("set_scroll_offset", Some(v.to_string()))
        }
        (Action::Increment, _) => ("increment", None),
        (Action::Decrement, _) => ("decrement", None),
        (Action::Focus, _) => ("focus", None),
        (Action::Click, _) | (Action::ShowContextMenu, _) => ("click", None),
        _ => return,
    };
    dispatch_action(state, action, &id, value.as_deref(), None, window);
}

/// Find the scrollbar of a scroll container under the pointer, if any.
fn hit_scrollbar(node: &Node, px: f32, py: f32) -> Option<String> {
    if let Some([tx, ty, tw, th, _, _]) = scrollbar_geometry(node) {
        if px >= tx - 2.0 && px <= tx + tw + 2.0 && py >= ty && py <= ty + th {
            return Some(node.id.clone());
        }
    }
    for c in node.children.iter().rev() {
        if let Some(id) = hit_scrollbar(c, px, py) {
            return Some(id);
        }
    }
    None
}

/// Compute scroll offset so the scrollbar thumb follows the pointer y.
fn scroll_offset_for_mouse(node: &Node, py: f32) -> f32 {
    let Some([_, ty, _, th, _, thh]) = scrollbar_geometry(node) else {
        return 0.0;
    };
    let travel = (th - thh).max(1.0);
    let frac = ((py - ty - thh * 0.5) / travel).clamp(0.0, 1.0);
    (frac * node.scroll_max).clamp(0.0, node.scroll_max)
}

thread_local! {
    /// FontSystem construction scans every system font and shaping is expensive;
    /// keep both across headless renders on this thread.
    static HEADLESS: std::cell::RefCell<(Option<FontSystem>, ShapeCache)> =
        std::cell::RefCell::new((None, ShapeCache::new()));
}

pub fn render_png(state: &AppState, path: &str, width: u32, height: u32) -> Result<(), String> {
    *state.viewport.write().unwrap() = (width, height);
    let mut sc = crate::display::GlyphRasterizer::new();
    let mut atlas = Atlas::new();
    let mut color_atlas = Atlas::new_rgba();
    let mut tree = state.tree.read().unwrap().clone();
    let focus = state.focus.lock().unwrap().clone();
    let ime = state.ime.lock().unwrap().clone();
    let dl = HEADLESS.with(|cell| {
        let mut guard = cell.borrow_mut();
        let (fs_slot, cache) = &mut *guard;
        let fs = fs_slot.get_or_insert_with(|| new_font_system(state));
        build_display_list(
            &mut tree,
            width,
            height,
            1.0,
            fs,
            &mut sc,
            &mut atlas,
            &mut color_atlas,
            cache,
            focus.as_deref(),
            Some(&ime),
            None,
            None,
        )
    });
    let rgba = rasterize_display_list(&dl, width, height, &atlas, &color_atlas);
    let file = std::fs::File::create(path).map_err(|e| e.to_string())?;
    let mut encoder = png::Encoder::new(file, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().map_err(|e| e.to_string())?;
    writer.write_image_data(&rgba).map_err(|e| e.to_string())?;
    Ok(())
}

/// One window: an app state plus its GPU surface and input state.
struct WindowUnit {
    state: Arc<AppState>,
    gpu: Option<Gpu>,
    window_id: Option<WindowId>,
    last_cursor: (f32, f32),
    last_cursor_icon: CursorIcon,
    last_hover: Option<String>,
    modifiers: ModifiersState,
    drag_select: Option<(String, usize)>,
    drag_scroll: Option<String>,
    last_tick: std::time::Instant,
    /// (time, x, y, click count) for double/triple click detection.
    last_click: Option<(std::time::Instant, f32, f32, u8)>,
    /// wasm: `Gpu::new` is still awaiting the browser adapter/device.
    gpu_pending: bool,
    /// Paths from a drop batch (winit emits one `DroppedFile` per path);
    /// flushed as one `{"type":"drop","paths":[...]}` event in `about_to_wait`.
    dropped: Vec<String>,
    /// A drag is hovering over the window (`drop_hover` active event sent).
    drop_hover: bool,
}

impl WindowUnit {
    fn new(state: Arc<AppState>) -> Self {
        Self {
            state,
            gpu: None,
            window_id: None,
            last_cursor: (0.0, 0.0),
            last_cursor_icon: CursorIcon::Default,
            last_hover: None,
            modifiers: ModifiersState::empty(),
            drag_select: None,
            drag_scroll: None,
            last_tick: std::time::Instant::now(),
            last_click: None,
            gpu_pending: false,
            dropped: Vec::new(),
            drop_hover: false,
        }
    }

    /// Emit one `drop` event for the whole batch plus a `drop_hover` off
    /// transition. Runs once per event-loop pass so multi-file drops arrive
    /// as a single list instead of one event per file. A hover-only pass
    /// (no `DroppedFile` yet) must NOT clear the hover state: winit keeps a
    /// drag hovered across many event-loop passes and only sends
    /// `HoveredFileCancelled`/`DroppedFile` when the drag leaves or drops.
    fn flush_dropped(&mut self) {
        let paths = std::mem::take(&mut self.dropped);
        if paths.is_empty() {
            return;
        }
        let was_hover = self.drop_hover;
        self.drop_hover = false;
        self.state
            .push_event(json!({"type": "drop", "paths": paths}));
        if was_hover {
            self.state
                .push_event(json!({"type": "drop_hover", "active": false}));
        }
        self.state.dirty.store(true, Ordering::SeqCst);
        if let Some(gpu) = self.gpu.as_ref() {
            gpu.window.request_redraw();
        }
    }

    /// Push an incremental AX update; only when AX is active.
    fn push_ax_update(&mut self) {
        let Some(gpu) = self.gpu.as_mut() else { return };
        if !self.state.ax_active.load(Ordering::SeqCst) {
            return;
        }
        let update = crate::access::build_incremental_tree_update(&self.state);
        gpu.ax.update_if_active(|| update);
    }

    fn wake(&mut self) {
        if let Some(gpu) = self.gpu.as_mut() {
            gpu.apply_window_config(&self.state);
            if gpu.apply_window_cmds(&self.state) {
                self.state.running.store(false, Ordering::SeqCst);
                *self.state.proxy.lock().unwrap() = None;
                return;
            }
            sync_ime(&self.state, Some(&gpu.window));
        }
        self.push_ax_update();
        if let Some(gpu) = self.gpu.as_ref() {
            gpu.window.request_redraw();
        }
    }

    /// Show a freshly created GPU window and bind it to this unit.
    fn attach_gpu(&mut self, mut gpu: Gpu) {
        gpu.finish_init(&self.state);
        *self.state.ax_scale.lock().unwrap() = gpu.window.scale_factor();
        self.window_id = Some(gpu.window.id());
        gpu.window.set_visible(true);
        sync_ime(&self.state, Some(&gpu.window));
        gpu.window.request_redraw();
        self.gpu = Some(gpu);
        self.gpu_pending = false;
    }

    fn close(&mut self) {
        if let Some(gpu) = self.gpu.take() {
            gpu.window.set_visible(false);
        }
        self.window_id = None;
        *self.state.proxy.lock().unwrap() = None;
    }

    fn handle_window_event(&mut self, _event_loop: &ActiveEventLoop, event: WindowEvent) {
        let Some(gpu) = self.gpu.as_mut() else { return };
        let mut need_sync = false;
        match event {
            WindowEvent::CloseRequested => {
                // Only this window closes; the shared loop exits when it is empty.
                self.state.running.store(false, Ordering::SeqCst);
                *self.state.proxy.lock().unwrap() = None;
            }
            WindowEvent::Resized(size) => {
                gpu.resize(size.width, size.height);
                if gpu.pending_center {
                    gpu.pending_center = false;
                    center_on_monitor(&gpu.window);
                }
                sync_win_state(&gpu.window, &self.state);
                self.state.dirty.store(true, Ordering::SeqCst);
                need_sync = true;
                gpu.window.request_redraw();
            }
            WindowEvent::RedrawRequested => {
                // Advance springs on the frame clock; keep requesting frames until settled.
                let dt = self.last_tick.elapsed().as_secs_f32();
                self.last_tick = std::time::Instant::now();
                if tick_animations(&self.state, dt) > 0 {
                    gpu.window.request_redraw();
                }
                gpu.draw(&self.state, self.last_hover.as_deref(), self.last_cursor);
            }
            WindowEvent::ModifiersChanged(m) => {
                self.modifiers = m.state();
            }
            WindowEvent::HoveredFile(_) => {
                // DragEnter lists every path at once: one hover-active event.
                if !self.drop_hover {
                    self.drop_hover = true;
                    self.state
                        .push_event(json!({"type": "drop_hover", "active": true}));
                    self.state.dirty.store(true, Ordering::SeqCst);
                    gpu.window.request_redraw();
                }
            }
            WindowEvent::HoveredFileCancelled => {
                if self.drop_hover {
                    self.drop_hover = false;
                    self.state
                        .push_event(json!({"type": "drop_hover", "active": false}));
                    self.state.dirty.store(true, Ordering::SeqCst);
                    gpu.window.request_redraw();
                }
            }
            WindowEvent::DroppedFile(path) => {
                self.dropped.push(path.to_string_lossy().into_owned());
                gpu.window.request_redraw();
            }
            WindowEvent::CursorMoved { position, .. } => {
                let px = position.x as f32;
                let py = position.y as f32;
                self.last_cursor = (px, py);
                let scale = gpu.window.scale_factor() as f32;
                if let Some(sid) = self.drag_scroll.clone() {
                    let pair = {
                        let tree = self.state.tree.read().unwrap();
                        find(&tree, &sid).map(|n| (n.scroll_y, scroll_offset_for_mouse(n, py)))
                    };
                    if let Some((cur, next)) = pair.filter(|(c, n)| (c - n).abs() > 0.05) {
                        let _ = cur;
                        let _ = commit_patch(
                            &self.state,
                            &PatchRequest {
                                tx: Some("scrollbar".into()),
                                ops: vec![PatchOp::SetScroll {
                                    id: sid,
                                    offset: next,
                                }],
                            },
                        );
                    }
                    return;
                }
                if let Some((id, anchor)) = self.drag_select.clone() {
                    let next = {
                        let mut tree = self.state.tree.write().unwrap();
                        layout(
                            &mut tree,
                            0.0,
                            0.0,
                            gpu.width as f32 / scale.max(0.01),
                            gpu.height as f32 / scale.max(0.01),
                            scale,
                        );
                        find(&tree, &id).map(|n| {
                            hit_input_char_index(
                                n,
                                px,
                                py,
                                scale,
                                &mut gpu.font_system,
                                &mut gpu.shape_cache,
                            )
                        })
                    };
                    if let Some(f) = next {
                        let cur_sel = {
                            let tree = self.state.tree.read().unwrap();
                            find(&tree, &id).map(effective_sel)
                        };
                        if cur_sel != Some([anchor, f]) {
                            let _ = commit_patch(
                                &self.state,
                                &PatchRequest {
                                    tx: Some("drag-select".into()),
                                    ops: vec![PatchOp::SetSelection {
                                        id,
                                        anchor,
                                        focus: f,
                                    }],
                                },
                            );
                        }
                    }
                    return;
                }
                let (hit, hover_role, has_tooltip, drag_hint) = {
                    let tree = self.state.tree.read().unwrap();
                    let hit = hit_test(&tree, px, py);
                    let (role, has_tooltip, drag) = hit
                        .as_deref()
                        .and_then(|id| find(&tree, id))
                        .map(|n| {
                            (
                                Some(n.role.clone()),
                                n.tooltip.is_some(),
                                hit.as_deref().and_then(|id| {
                                    crate::model::drag_of(&tree, id).map(str::to_owned)
                                }),
                            )
                        })
                        .unwrap_or((None, false, None));
                    (hit, role, has_tooltip, drag)
                };
                let (hit, hover_role, has_tooltip, drag_hint) =
                    (hit, hover_role, has_tooltip, drag_hint);
                let frameless = {
                    let c = self.state.win_cfg.lock().unwrap();
                    !c.decorations && c.resizable
                };
                let cursor = if let Some(d) = drag_hint.as_deref() {
                    match d.strip_prefix("resize:") {
                        Some(dir) => resize_cursor(dir),
                        None if d == "window" => CursorIcon::Default,
                        None => cursor_icon_for(hover_role.as_deref()),
                    }
                } else if frameless {
                    edge_resize_dir(px, py, gpu.width as f32, gpu.height as f32, 6.0 * scale)
                        .map(resize_cursor)
                        .unwrap_or_else(|| cursor_icon_for(hover_role.as_deref()))
                } else {
                    cursor_icon_for(hover_role.as_deref())
                };
                if hit != self.last_hover {
                    self.last_hover = hit.clone();
                    self.state.push_event(json!({
                        "type": "hover", "id": hit, "x": px.round(), "y": py.round()
                    }));
                    // Hover feedback / tooltip are part of the frame: repaint.
                    self.state.dirty.store(true, Ordering::SeqCst);
                    gpu.window.request_redraw();
                } else if has_tooltip {
                    // Tooltip follows the pointer: repaint even when the node is unchanged.
                    self.state.dirty.store(true, Ordering::SeqCst);
                    gpu.window.request_redraw();
                }
                if cursor != self.last_cursor_icon {
                    self.last_cursor_icon = cursor;
                    gpu.window.set_cursor(cursor);
                }
            }
            WindowEvent::MouseInput {
                state: btn_state,
                button: MouseButton::Right,
                ..
            } => {
                if btn_state == ElementState::Pressed {
                    // Context-menu workflow: apps react to this event by opening an overlay menu.
                    let (px, py) = self.last_cursor;
                    let hit = hit_test(&self.state.tree.read().unwrap(), px, py);
                    self.state.push_event(json!({
                        "type": "context", "id": hit, "x": px.round(), "y": py.round()
                    }));
                    self.state.dirty.store(true, Ordering::SeqCst);
                }
            }
            WindowEvent::MouseInput {
                state: btn_state,
                button: MouseButton::Left,
                ..
            } => {
                if btn_state == ElementState::Released {
                    self.drag_select = None;
                    self.drag_scroll = None;
                    return;
                }
                let (px, py) = self.last_cursor;
                let scale = gpu.window.scale_factor() as f32;
                // Double/triple click detection (500 ms, 4 px radius).
                let now = std::time::Instant::now();
                let click_count = match self.last_click {
                    Some((t, lx, ly, c))
                        if now.duration_since(t).as_millis() < 500
                            && (lx - px).abs() < 4.0
                            && (ly - py).abs() < 4.0 =>
                    {
                        (c + 1).min(3)
                    }
                    _ => 1,
                };
                self.last_click = Some((now, px, py, click_count));
                // 0. Framework-owned frameless chrome: a node-declared drag/resize
                //    region wins, then the implicit resize band along window edges.
                let drag_hint = {
                    let tree = self.state.tree.read().unwrap();
                    let hit = hit_test(&tree, px, py);
                    hit.as_deref()
                        .and_then(|id| crate::model::drag_of(&tree, id).map(str::to_owned))
                };
                let frameless = {
                    let c = self.state.win_cfg.lock().unwrap();
                    !c.decorations && c.resizable
                };
                let resize_dir = drag_hint
                    .as_deref()
                    .and_then(|d| d.strip_prefix("resize:").map(str::to_owned))
                    .or_else(|| {
                        if drag_hint.is_none() && frameless {
                            edge_resize_dir(
                                px,
                                py,
                                gpu.width as f32,
                                gpu.height as f32,
                                6.0 * scale,
                            )
                            .map(str::to_owned)
                        } else {
                            None
                        }
                    });
                if let Some(dir) = resize_dir {
                    if let Some(rd) = resize_direction(&dir) {
                        let _ = gpu.window.drag_resize_window(rd);
                        sync_win_state(&gpu.window, &self.state);
                    }
                    return;
                }
                if drag_hint.as_deref() == Some("window") {
                    if click_count >= 2 {
                        let max = gpu.window.is_maximized();
                        gpu.window.set_maximized(!max);
                    } else {
                        let _ = gpu.window.drag_window();
                    }
                    sync_win_state(&gpu.window, &self.state);
                    return;
                }
                // 1. Scrollbar track takes precedence over content.
                let sb_hit = {
                    let mut tree = self.state.tree.write().unwrap();
                    layout(
                        &mut tree,
                        0.0,
                        0.0,
                        gpu.width as f32 / scale.max(0.01),
                        gpu.height as f32 / scale.max(0.01),
                        scale,
                    );
                    hit_scrollbar(&tree, px, py)
                };
                if let Some(sid) = sb_hit {
                    let off = {
                        let tree = self.state.tree.read().unwrap();
                        find(&tree, &sid)
                            .map(|n| scroll_offset_for_mouse(n, py))
                            .unwrap_or(0.0)
                    };
                    self.drag_scroll = Some(sid.clone());
                    let _ = commit_patch(
                        &self.state,
                        &PatchRequest {
                            tx: Some("scrollbar".into()),
                            ops: vec![PatchOp::SetScroll {
                                id: sid,
                                offset: off,
                            }],
                        },
                    );
                    need_sync = true;
                } else {
                    let hit = { hit_test(&self.state.tree.read().unwrap(), px, py) };
                    let is_input = hit
                        .as_deref()
                        .and_then(|id| {
                            find(&self.state.tree.read().unwrap(), id).map(|n| n.role == "input")
                        })
                        .unwrap_or(false);
                    match hit {
                        Some(id) if is_input => {
                            let (c, anchor) = {
                                let mut tree = self.state.tree.write().unwrap();
                                let n = find_mut_in_tree(&mut tree, &id).unwrap();
                                let c = hit_input_char_index(
                                    n,
                                    px,
                                    py,
                                    scale,
                                    &mut gpu.font_system,
                                    &mut gpu.shape_cache,
                                );
                                if click_count >= 2 {
                                    // Double click selects the word, triple click the line.
                                    let (s, e) = if click_count == 2 {
                                        word_range(&n.value, c)
                                    } else {
                                        line_range(&n.value, c)
                                    };
                                    (e, s)
                                } else {
                                    let a = if self.modifiers.shift_key() {
                                        effective_sel(n)[0]
                                    } else {
                                        c
                                    };
                                    (c, a)
                                }
                            };
                            set_focus_inner(&self.state, Some(id.clone()));
                            let _ = commit_patch(
                                &self.state,
                                &PatchRequest {
                                    tx: Some("mouse-select".into()),
                                    ops: vec![PatchOp::SetSelection {
                                        id: id.clone(),
                                        anchor,
                                        focus: c,
                                    }],
                                },
                            );
                            self.drag_select = Some((id, anchor));
                            need_sync = true;
                        }
                        Some(id) => {
                            self.drag_select = None;
                            dispatch_action(
                                &self.state,
                                "click",
                                &id,
                                None,
                                Some(px),
                                Some(&gpu.window),
                            );
                            need_sync = true;
                        }
                        None => {
                            self.drag_select = None;
                            set_focus_inner(&self.state, None);
                            sync_ime(&self.state, Some(&gpu.window));
                            need_sync = true;
                        }
                    }
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let (px, py) = self.last_cursor;
                let dy = match delta {
                    MouseScrollDelta::LineDelta(_, y) => -y * 40.0,
                    MouseScrollDelta::PixelDelta(p) => -p.y as f32,
                };
                if dy.abs() > 0.01 {
                    let sid = {
                        let tree = self.state.tree.read().unwrap();
                        hit_test(&tree, px, py).and_then(|id| {
                            let role = find(&tree, &id).map(|n| n.role.clone());
                            if role.as_deref() == Some("scroll") {
                                Some(id)
                            } else {
                                scroll_ancestor_of(&tree, &id)
                            }
                        })
                    };
                    if let Some(sid) = sid {
                        let _ = commit_patch(
                            &self.state,
                            &PatchRequest {
                                tx: Some("wheel".into()),
                                ops: vec![PatchOp::ScrollBy { id: sid, delta: dy }],
                            },
                        );
                    }
                }
            }
            WindowEvent::KeyboardInput {
                event:
                    KeyEvent {
                        logical_key,
                        text,
                        state: ElementState::Pressed,
                        ..
                    },
                ..
            } => {
                // While an IME composition is active, let the IME own keys (Escape cancels).
                let preedit_active = !self.state.ime.lock().unwrap().preedit.is_empty();
                if preedit_active {
                    if logical_key == Key::Named(NamedKey::Escape) {
                        self.state.ime.lock().unwrap().clear_preedit();
                        self.state.notify();
                    }
                    return;
                }
                let ctrl = self.modifiers.control_key();
                let shift = self.modifiers.shift_key();
                let handled = match &logical_key {
                    Key::Named(NamedKey::Backspace) => handle_edit_key(
                        &self.state,
                        "backspace",
                        None,
                        shift,
                        ctrl,
                        Some(&gpu.window),
                    ),
                    Key::Named(NamedKey::Delete) => {
                        handle_edit_key(&self.state, "delete", None, shift, ctrl, Some(&gpu.window))
                    }
                    Key::Named(NamedKey::ArrowLeft) => {
                        handle_edit_key(&self.state, "left", None, shift, ctrl, Some(&gpu.window))
                    }
                    Key::Named(NamedKey::ArrowRight) => {
                        handle_edit_key(&self.state, "right", None, shift, ctrl, Some(&gpu.window))
                    }
                    Key::Named(NamedKey::ArrowUp) => {
                        handle_edit_key(&self.state, "up", None, shift, ctrl, Some(&gpu.window))
                    }
                    Key::Named(NamedKey::ArrowDown) => {
                        handle_edit_key(&self.state, "down", None, shift, ctrl, Some(&gpu.window))
                    }
                    Key::Named(NamedKey::Tab) => {
                        handle_edit_key(&self.state, "tab", None, shift, ctrl, Some(&gpu.window))
                    }
                    Key::Named(NamedKey::Home) => {
                        handle_edit_key(&self.state, "home", None, shift, ctrl, Some(&gpu.window))
                    }
                    Key::Named(NamedKey::End) => {
                        handle_edit_key(&self.state, "end", None, shift, ctrl, Some(&gpu.window))
                    }
                    Key::Named(NamedKey::Escape) => {
                        handle_edit_key(&self.state, "escape", None, shift, ctrl, Some(&gpu.window))
                    }
                    Key::Named(NamedKey::Enter) => {
                        handle_edit_key(&self.state, "enter", None, shift, ctrl, Some(&gpu.window))
                    }
                    Key::Named(NamedKey::Space) => {
                        handle_edit_key(&self.state, "space", None, shift, ctrl, Some(&gpu.window))
                    }
                    Key::Character(s) if ctrl => handle_edit_key(
                        &self.state,
                        &s.to_ascii_lowercase(),
                        None,
                        shift,
                        true,
                        Some(&gpu.window),
                    ),
                    _ if !ctrl => {
                        if let Some(t) = text.filter(|t| !t.chars().all(|c| c.is_control())) {
                            handle_edit_key(
                                &self.state,
                                "insert",
                                Some(t.as_str()),
                                shift,
                                false,
                                Some(&gpu.window),
                            )
                        } else {
                            false
                        }
                    }
                    _ => false,
                };
                if handled {
                    need_sync = true;
                }
            }
            WindowEvent::Ime(ime) => {
                handle_ime(&self.state, ime, Some(&gpu.window));
            }
            _ => {}
        }
        if need_sync {
            sync_ime(&self.state, Some(&gpu.window));
        }
    }
}

struct AppHandler {
    windows: Vec<WindowUnit>,
    proxy: EventLoopProxy<AppEvent>,
}

impl AppHandler {
    fn drain_pending(&mut self) {
        let pending: Vec<_> = pending_queue().lock().unwrap().drain(..).collect();
        for st in pending {
            *st.proxy.lock().unwrap() = Some(self.proxy.clone());
            self.windows.push(WindowUnit::new(st));
        }
    }

    /// Create windows (and GPU surfaces) for units that do not have one yet.
    /// AccessKit requires the adapter to be created before the window is visible.
    fn ensure_windows(&mut self, event_loop: &ActiveEventLoop) {
        // Attach asynchronously initialized browser GPUs to their windows.
        for (state, g) in take_pending_gpus() {
            if let Some(u) = self
                .windows
                .iter_mut()
                .find(|u| u.gpu.is_none() && Arc::ptr_eq(&u.state, &state))
            {
                u.attach_gpu(g);
            }
        }
        for u in &mut self.windows {
            if u.gpu.is_some() || u.gpu_pending {
                continue;
            }
            let wcfg = u.state.win_cfg.lock().unwrap().clone();
            let window = Arc::new(
                event_loop
                    .create_window(window_attributes(&wcfg))
                    .expect("create window"),
            );
            let proxy = u
                .state
                .proxy
                .lock()
                .unwrap()
                .clone()
                .expect("event loop proxy");
            let ax = accesskit_winit::Adapter::with_event_loop_proxy(event_loop, &window, proxy);
            #[cfg(target_arch = "wasm32")]
            {
                // pollster cannot block the browser thread: await the adapter/device
                // on the microtask queue and wake the event loop when ready.
                u.gpu_pending = true;
                let state = u.state.clone();
                let wake_state = state.clone();
                wasm_bindgen_futures::spawn_local(async move {
                    let gpu_state = state.clone();
                    match Gpu::new(window, ax, &gpu_state).await {
                        Ok(g) => {
                            PENDING_GPUS.with(|q| q.borrow_mut().push((state, g)));
                        }
                        Err(e) => {
                            web_sys::console::error_1(
                                &format!("[hinoki] GPU init failed: {e}").into(),
                            );
                            state.running.store(false, Ordering::SeqCst);
                        }
                    }
                    if let Some(p) = wake_state.proxy.lock().unwrap().as_ref() {
                        let _ = p.send_event(AppEvent::Wake);
                    }
                });
            }
            #[cfg(not(target_arch = "wasm32"))]
            match pollster::block_on(Gpu::new(window, ax, &u.state)) {
                Ok(g) => u.attach_gpu(g),
                Err(e) => {
                    eprintln!("[hinoki] GPU init failed: {e}");
                    u.state.running.store(false, Ordering::SeqCst);
                }
            }
        }
    }
}

impl ApplicationHandler<AppEvent> for AppHandler {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        self.drain_pending();
        self.ensure_windows(event_loop);
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: AppEvent) {
        self.drain_pending();
        // A finished async GPU init arrives as a Wake: attach it before waking.
        for (state, g) in take_pending_gpus() {
            if let Some(u) = self
                .windows
                .iter_mut()
                .find(|u| u.gpu.is_none() && Arc::ptr_eq(&u.state, &state))
            {
                u.attach_gpu(g);
            }
        }
        match event {
            AppEvent::Wake => {
                // Close windows whose app was stopped, wake the rest.
                let mut i = 0;
                while i < self.windows.len() {
                    if !self.windows[i].state.running.load(Ordering::SeqCst) {
                        self.windows[i].close();
                        self.windows.remove(i);
                    } else {
                        i += 1;
                    }
                }
                self.ensure_windows(event_loop);
                for u in &mut self.windows {
                    u.wake();
                }
                // Window commands (e.g. `window_action("close")`) applied in wake()
                // mark the app stopped: close its window before deciding to exit.
                let mut i = 0;
                while i < self.windows.len() {
                    if !self.windows[i].state.running.load(Ordering::SeqCst) {
                        self.windows[i].close();
                        self.windows.remove(i);
                    } else {
                        i += 1;
                    }
                }
                if self.windows.is_empty() {
                    event_loop.exit();
                }
            }
            AppEvent::Ax(ax) => {
                let Some(u) = self
                    .windows
                    .iter_mut()
                    .find(|u| u.window_id == Some(ax.window_id))
                else {
                    return;
                };
                match ax.window_event {
                    AxWindowEvent::InitialTreeRequested => {
                        u.state.ax_active.store(true, Ordering::SeqCst);
                        // (Re)activation: the client has no tree, push everything.
                        u.state.ax_last.lock().unwrap().clear();
                        u.push_ax_update();
                    }
                    AxWindowEvent::ActionRequested(req) => {
                        u.state.record_trace(
                            "ax_action",
                            &json!({
                                "action": format!("{:?}", req.action),
                                "target": req.target_node.0,
                            }),
                        );
                        let window = u.gpu.as_ref().map(|g| &*g.window);
                        handle_ax_action(&u.state, &req, window);
                        u.push_ax_update();
                        if let Some(g) = u.gpu.as_ref() {
                            g.window.request_redraw();
                        }
                    }
                    AxWindowEvent::AccessibilityDeactivated => {
                        u.state.ax_active.store(false, Ordering::SeqCst);
                    }
                }
            }
        }
    }

    fn about_to_wait(&mut self, _event_loop: &ActiveEventLoop) {
        // A whole batch of DroppedFile events has been delivered by now:
        // publish it as one `drop` event (and clear any hover highlight).
        for u in &mut self.windows {
            u.flush_dropped();
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        let Some(pos) = self.windows.iter().position(|u| u.window_id == Some(id)) else {
            return;
        };
        self.windows[pos].handle_window_event(event_loop, event);
        // A closed window leaves the loop; exit when the last one is gone.
        if !self.windows[pos].state.running.load(Ordering::SeqCst) {
            self.windows[pos].close();
            self.windows.remove(pos);
            if self.windows.is_empty() {
                event_loop.exit();
            }
        }
    }
}

fn find_mut_in_tree<'a>(tree: &'a mut Node, id: &str) -> Option<&'a mut Node> {
    crate::model::find_mut(tree, id)
}

fn pending_queue() -> &'static Mutex<Vec<Arc<AppState>>> {
    static PENDING: OnceLock<Mutex<Vec<Arc<AppState>>>> = OnceLock::new();
    PENDING.get_or_init(|| Mutex::new(Vec::new()))
}

fn loop_proxy() -> &'static Mutex<Option<EventLoopProxy<AppEvent>>> {
    static PROXY: OnceLock<Mutex<Option<EventLoopProxy<AppEvent>>>> = OnceLock::new();
    PROXY.get_or_init(|| Mutex::new(None))
}

/// 0 = not started, 1 = starting/running, 2 = exited (winit forbids recreation).
static LOOP_STATE: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

/// Open a window for `state`, sharing the process-wide event loop.
/// winit allows only one EventLoop per process, so every window shares one loop.
pub fn start_window(state: Arc<AppState>) {
    state.running.store(true, Ordering::SeqCst);
    #[cfg(target_arch = "wasm32")]
    {
        // Single-threaded: no event-loop thread; the browser drives the loop.
        pending_queue().lock().unwrap().push(state);
        if LOOP_STATE.swap(1, Ordering::SeqCst) == 0 {
            run_multi_loop();
        } else if let Some(p) = loop_proxy().lock().unwrap().as_ref() {
            let _ = p.send_event(AppEvent::Wake);
        }
        return;
    }
    #[cfg(not(target_arch = "wasm32"))]
    loop {
        match LOOP_STATE.load(Ordering::SeqCst) {
            2 => {
                eprintln!("[hinoki] event loop already exited; cannot open another window in this process");
                state.running.store(false, Ordering::SeqCst);
                return;
            }
            0 => {
                if LOOP_STATE
                    .compare_exchange(0, 1, Ordering::SeqCst, Ordering::SeqCst)
                    .is_ok()
                {
                    pending_queue().lock().unwrap().push(state);
                    std::thread::spawn(run_multi_loop);
                    return;
                }
            }
            _ => {
                pending_queue().lock().unwrap().push(state);
                if let Some(p) = loop_proxy().lock().unwrap().as_ref() {
                    let _ = p.send_event(AppEvent::Wake);
                }
                return;
            }
        }
    }
}

fn run_multi_loop() {
    // The loop runs on its own thread, so every platform must allow off-main-thread
    // event loops explicitly.
    #[cfg(target_os = "windows")]
    let event_loop = {
        use winit::platform::windows::EventLoopBuilderExtWindows;
        EventLoop::<AppEvent>::with_user_event()
            .with_any_thread(true)
            .build()
            .expect("event loop")
    };
    #[cfg(target_os = "linux")]
    let event_loop = {
        use winit::platform::{wayland::EventLoopBuilderExtWayland, x11::EventLoopBuilderExtX11};
        let mut b = EventLoop::<AppEvent>::with_user_event();
        let _ = EventLoopBuilderExtX11::with_any_thread(&mut b, true);
        let _ = EventLoopBuilderExtWayland::with_any_thread(&mut b, true);
        b.build().expect("event loop")
    };
    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    let event_loop = EventLoop::<AppEvent>::with_user_event()
        .build()
        .expect("event loop");
    let proxy = event_loop.create_proxy();
    *loop_proxy().lock().unwrap() = Some(proxy.clone());
    #[allow(unused_mut)]
    let mut handler = AppHandler {
        windows: Vec::new(),
        proxy,
    };
    #[cfg(target_arch = "wasm32")]
    {
        use winit::platform::web::EventLoopExtWebSys;
        // The browser owns the loop: spawn_app returns immediately and the app
        // keeps running through requestAnimationFrame callbacks.
        event_loop.spawn_app(handler);
        return;
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        if let Err(e) = event_loop.run_app(&mut handler) {
            eprintln!("[hinoki] event loop error: {e}");
        }
        // The loop is gone for good: winit cannot recreate it in this process.
        for u in &mut handler.windows {
            u.close();
            u.state.running.store(false, Ordering::SeqCst);
        }
        *loop_proxy().lock().unwrap() = None;
        LOOP_STATE.store(2, Ordering::SeqCst);
    }
}

/// Blocking convenience for pure-Rust apps: open a window and wait until it closes.
pub fn run_loop(state: Arc<AppState>) {
    start_window(state.clone());
    while state.running.load(Ordering::SeqCst) {
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_skipped_when_tree_unchanged() {
        let st = AppState::new();
        let mut tree = default_tree();
        assert!(st.ensure_layout(&mut tree, 960, 640, 1.0));
        assert!(
            !st.ensure_layout(&mut tree, 960, 640, 1.0),
            "unchanged frame reuses layout"
        );
        assert!(!st.ensure_layout(&mut tree, 960, 640, 1.0));
        st.touch();
        assert!(
            st.ensure_layout(&mut tree, 960, 640, 1.0),
            "mutation forces a new pass"
        );
        assert!(!st.ensure_layout(&mut tree, 960, 640, 1.0));
        assert!(
            st.ensure_layout(&mut tree, 800, 640, 1.0),
            "resize forces a new pass"
        );
        assert!(
            st.ensure_layout(&mut tree, 800, 640, 1.5),
            "scale change forces a new pass"
        );
        assert_eq!(st.layout_count.load(Ordering::SeqCst), 4);
    }

    #[test]
    fn cursor_icon_follows_role() {
        assert!(matches!(cursor_icon_for(Some("input")), CursorIcon::Text));
        for role in ["button", "link", "checkbox", "switch", "radio", "slider"] {
            assert!(
                matches!(cursor_icon_for(Some(role)), CursorIcon::Pointer),
                "{role}"
            );
        }
        assert!(matches!(cursor_icon_for(Some("text")), CursorIcon::Default));
        assert!(matches!(
            cursor_icon_for(Some("scroll")),
            CursorIcon::Default
        ));
        assert!(matches!(cursor_icon_for(None), CursorIcon::Default));
    }

    #[test]
    fn textured_prims_have_no_vertex_skirt() {
        // Only SDF shapes (rounded rect / line, kind < 1.5) expand their quad by
        // 2px for analytic AA. Textured prims must cover exactly their rect:
        // a skirt clamps sampling to the atlas cell edge and repeats the
        // outermost AA texel row/column, which reads as fuzzy glyph tops/bottoms.
        assert!(SHADER_HEAD.contains("let margin = select(0.0, 2.0, params.y < 1.5);"));
        assert!(!SHADER_HEAD.contains("let margin = 2.0;"));
    }

    #[test]
    fn app_fonts_apply_to_fresh_font_system() {
        let st = AppState::new();
        let src = FontSystem::new();
        let face = src.db().faces().next().expect("system font").clone();
        let family = face.families.first().expect("family name").0.clone();
        let mut bytes = Vec::new();
        let mut index = 0usize;
        src.db()
            .with_face_data(face.id, |data, i| {
                bytes = data.to_vec();
                index = i as usize;
            })
            .expect("face data");
        assert!(!bytes.is_empty(), "face index {index}");
        st.fonts.lock().unwrap().push(Arc::new(bytes));
        *st.sans_family.lock().unwrap() = Some(family.clone());

        let mut fs = FontSystem::new();
        apply_app_fonts(&mut fs, &st);
        let q = cosmic_text::fontdb::Query {
            families: &[cosmic_text::Family::SansSerif],
            ..Default::default()
        };
        let id = fs
            .db()
            .query(&q)
            .expect("sans-serif resolves after override");
        assert_eq!(fs.db().face(id).unwrap().families[0].0, family);
    }

    #[test]
    fn no_system_fonts_uses_only_registered_faces() {
        let st = AppState::new();
        let src = FontSystem::new();
        let face = src.db().faces().next().expect("system font").clone();
        let family = face.families.first().expect("family name").0.clone();
        let mut bytes = Vec::new();
        src.db()
            .with_face_data(face.id, |data, _| bytes = data.to_vec())
            .expect("face data");
        let sys_faces = src.db().faces().count();
        drop(src);
        st.fonts.lock().unwrap().push(Arc::new(bytes));
        *st.sans_family.lock().unwrap() = Some(family.clone());
        st.system_fonts.store(false, Ordering::SeqCst);

        let mut fs = new_font_system(&st);
        // Only the registered font's faces, not the OS database.
        assert!(
            fs.db().faces().count() <= 2,
            "faces={} sys={}",
            fs.db().faces().count(),
            sys_faces
        );
        let q = cosmic_text::fontdb::Query {
            families: &[cosmic_text::Family::SansSerif],
            ..Default::default()
        };
        let id = fs
            .db()
            .query(&q)
            .expect("sans-serif resolves from registered font");
        assert_eq!(fs.db().face(id).unwrap().families[0].0, family);
        // Shaping still produces a real non-empty glyph with the minimal DB.
        let mut buf = cosmic_text::Buffer::new(&mut fs, cosmic_text::Metrics::new(16.0, 22.0));
        buf.set_text(
            &mut fs,
            "Hinoki 12",
            cosmic_text::Attrs::new().family(cosmic_text::Family::SansSerif),
            cosmic_text::Shaping::Advanced,
        );
        buf.shape_until_scroll(&mut fs, false);
        let glyphs: usize = buf.layout_runs().map(|r| r.glyphs.len()).sum();
        assert!(glyphs > 0);
    }

    #[test]
    fn window_config_defaults_and_setters() {
        let st = AppState::new();
        let d = WindowConfig::default();
        assert_eq!((d.width, d.height), (960, 640));
        assert!(d.decorations && d.resizable && !d.topmost);
        assert!(d.min_width.is_none() && d.icon.is_none());
        assert_eq!(st.win_state.lock().unwrap().as_str(), "normal");

        set_window_title(&st, "招标文件快速解压工具".into());
        set_window_size(&st, 1150, 680);
        set_window_min_size(&st, Some(900), Some(560));
        set_window_decorations(&st, false);
        set_window_resizable(&st, false);
        set_window_topmost(&st, true);
        center_window_now(&st);
        let c = st.win_cfg.lock().unwrap().clone();
        assert_eq!(c.title, "招标文件快速解压工具");
        assert_eq!((c.width, c.height), (1150, 680));
        assert_eq!((c.min_width, c.min_height), (Some(900), Some(560)));
        assert!(!c.decorations && !c.resizable && c.topmost && c.center_gen == 1);
        set_window_min_size(&st, None, None);
        set_window_resizable(&st, true);
        assert!(st.win_cfg.lock().unwrap().min_width.is_none());
        assert!(st.win_cfg.lock().unwrap().resizable);
    }

    #[test]
    fn window_actions_validate_and_queue() {
        let st = AppState::new();
        for a in WINDOW_ACTIONS {
            queue_window_action(&st, a).unwrap();
        }
        assert!(queue_window_action(&st, "explode").is_err());
        assert_eq!(st.win_cmds.lock().unwrap().len(), WINDOW_ACTIONS.len());
        assert_eq!(st.win_cmds.lock().unwrap()[0], "minimize");
    }

    #[test]
    fn png_icon_decodes_to_rgba() {
        let mut buf = Vec::new();
        {
            let mut enc = png::Encoder::new(&mut buf, 2, 2);
            enc.set_color(png::ColorType::Rgba);
            enc.set_depth(png::BitDepth::Eight);
            let mut w = enc.write_header().unwrap();
            w.write_image_data(&[
                255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 128, 255, 255, 255, 0,
            ])
            .unwrap();
        }
        let (w, h, rgba) = decode_png_rgba(&buf).unwrap();
        assert_eq!((w, h), (2, 2));
        assert_eq!(rgba.len(), 16);
        assert_eq!(&rgba[..4], &[255, 0, 0, 255]);
        let st = AppState::new();
        let path = std::env::temp_dir().join("hinoki_icon_test.png");
        std::fs::write(&path, &buf).unwrap();
        set_window_icon(&st, path.to_str().unwrap()).unwrap();
        let _ = std::fs::remove_file(&path);
        let ic = st.win_cfg.lock().unwrap().icon.clone().expect("icon set");
        assert_eq!((ic.width, ic.height, ic.rgba.len()), (2, 2, 16));
        assert!(set_window_icon(&st, "Z:/definitely/missing.png").is_err());
    }

    #[test]
    fn flush_dropped_keeps_hover_and_batches_drop() {
        let st = Arc::new(AppState::new());
        let mut u = WindowUnit::new(st.clone());
        // Hover-only event-loop pass (no DroppedFile yet) must not clear hover.
        u.drop_hover = true;
        st.push_event(json!({"type": "drop_hover", "active": true}));
        u.flush_dropped();
        assert!(u.drop_hover, "hover must survive empty flush");
        let evs = st.take_events();
        assert_eq!(evs.len(), 1);
        assert_eq!(evs[0]["type"], "drop_hover");
        // Whole dropped batch is published once, then hover turns off.
        u.dropped.push("a.zf".into());
        u.dropped.push("b.zf".into());
        u.flush_dropped();
        assert!(!u.drop_hover);
        let evs = st.take_events();
        assert_eq!(evs.len(), 2);
        assert_eq!(evs[0], json!({"type": "drop", "paths": ["a.zf", "b.zf"]}));
        assert_eq!(evs[1], json!({"type": "drop_hover", "active": false}));
        // Nothing pending: no stray events.
        u.flush_dropped();
        assert!(st.take_events().is_empty());
    }

    #[test]
    fn drag_regions_inherit_only_through_non_interactive_nodes() {
        let mut bar = Node {
            id: "bar".into(),
            role: "row".into(),
            drag: Some("window".into()),
            ..Default::default()
        };
        let title = Node {
            id: "title".into(),
            role: "text".into(),
            ..Default::default()
        };
        let btn = Node {
            id: "btn".into(),
            role: "button".into(),
            ..Default::default()
        };
        let edge = Node {
            id: "edge".into(),
            role: "column".into(),
            drag: Some("resize:e".into()),
            ..Default::default()
        };
        bar.children = vec![title, btn, edge];
        let root = Node {
            id: "root".into(),
            role: "column".into(),
            children: vec![bar],
            ..Default::default()
        };
        assert_eq!(crate::model::drag_of(&root, "bar"), Some("window"));
        assert_eq!(crate::model::drag_of(&root, "title"), Some("window"));
        assert_eq!(
            crate::model::drag_of(&root, "btn"),
            None,
            "buttons stay clickable"
        );
        assert_eq!(crate::model::drag_of(&root, "edge"), Some("resize:e"));
        assert_eq!(crate::model::drag_of(&root, "root"), None);
    }

    #[test]
    fn frameless_edge_band_covers_edges_and_corners() {
        assert_eq!(edge_resize_dir(2.0, 50.0, 400.0, 300.0, 6.0), Some("w"));
        assert_eq!(edge_resize_dir(398.0, 50.0, 400.0, 300.0, 6.0), Some("e"));
        assert_eq!(edge_resize_dir(200.0, 1.0, 400.0, 300.0, 6.0), Some("n"));
        assert_eq!(edge_resize_dir(200.0, 299.0, 400.0, 300.0, 6.0), Some("s"));
        assert_eq!(edge_resize_dir(1.0, 1.0, 400.0, 300.0, 6.0), Some("nw"));
        assert_eq!(edge_resize_dir(399.0, 1.0, 400.0, 300.0, 6.0), Some("ne"));
        assert_eq!(edge_resize_dir(1.0, 299.0, 400.0, 300.0, 6.0), Some("sw"));
        assert_eq!(edge_resize_dir(399.0, 299.0, 400.0, 300.0, 6.0), Some("se"));
        assert_eq!(edge_resize_dir(200.0, 150.0, 400.0, 300.0, 6.0), None);
        for dir in ["e", "w", "n", "s", "ne", "nw", "se", "sw"] {
            assert!(resize_direction(dir).is_some(), "{dir}");
            let _ = resize_cursor(dir);
        }
        assert!(resize_direction("center").is_none());
    }

    #[test]
    fn patch_envelope_version_and_idempotency_key() {
        let st = AppState::new();
        let env: PatchEnvelope = serde_json::from_value(json!({
            "tx": "ins",
            "version": 1,
            "idempotency_key": "k1",
            "ops": [{"op": "insert", "parent": "root", "index": 0,
                     "node": {"id": "new_node", "role": "text", "label": "one"}}]
        }))
        .unwrap();
        let (evs, applied) = commit_envelope(&st, &env).unwrap();
        assert!(applied && evs.is_empty());
        assert_eq!(
            find(&st.tree.read().unwrap(), "new_node").unwrap().label,
            "one"
        );

        // Same key again: acknowledged as a no-op even though re-inserting would fail.
        let (evs, applied) = commit_envelope(&st, &env).unwrap();
        assert!(!applied && evs.is_empty());

        // Same ops with a fresh key hit the duplicate-id check (atomic, tree intact).
        let mut dup = env.clone();
        dup.idempotency_key = Some("k2".into());
        assert!(commit_envelope(&st, &dup)
            .unwrap_err()
            .contains("duplicate"));

        // A rejected request must not burn its key: retry with valid ops succeeds.
        let bad: PatchEnvelope = serde_json::from_value(json!({
            "idempotency_key": "k3",
            "ops": [{"op": "set_label", "id": "ghost", "label": "x"}]
        }))
        .unwrap();
        assert!(commit_envelope(&st, &bad).is_err());
        let good: PatchEnvelope = serde_json::from_value(json!({
            "idempotency_key": "k3",
            "ops": [{"op": "set_label", "id": "new_node", "label": "three"}]
        }))
        .unwrap();
        assert!(commit_envelope(&st, &good).unwrap().1);
        assert_eq!(
            find(&st.tree.read().unwrap(), "new_node").unwrap().label,
            "three"
        );

        // Unsupported schema versions are rejected before any op runs.
        for bad_version in [0, 2, 99] {
            let v: PatchEnvelope = serde_json::from_value(json!({
                "version": bad_version,
                "ops": [{"op": "set_label", "id": "new_node", "label": "nope"}]
            }))
            .unwrap();
            let err = commit_envelope(&st, &v).unwrap_err();
            assert!(err.contains("unsupported patch version"), "{err}");
        }
        assert_eq!(
            find(&st.tree.read().unwrap(), "new_node").unwrap().label,
            "three"
        );

        // Absent version means 1; keys past IDEM_CAP fall out of the FIFO window.
        for i in 0..IDEM_CAP + 2 {
            let e: PatchEnvelope = serde_json::from_value(json!({
                "idempotency_key": format!("bulk-{i}"),
                "ops": [{"op": "set_label", "id": "new_node", "label": format!("n{i}")}]
            }))
            .unwrap();
            assert!(commit_envelope(&st, &e).unwrap().1);
        }
        let oldest: PatchEnvelope = serde_json::from_value(json!({
            "idempotency_key": "bulk-0",
            "ops": [{"op": "set_label", "id": "new_node", "label": "replayed"}]
        }))
        .unwrap();
        assert!(
            commit_envelope(&st, &oldest).unwrap().1,
            "oldest key should be evicted"
        );
    }
}
