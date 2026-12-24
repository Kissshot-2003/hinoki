// clippy 1.100 false positive: the thread_local initializers below already use const blocks.
#![allow(clippy::missing_const_for_thread_local)]

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

/// IME composition state. `selection` is byte-wise into `preedit`, per winit's contract.
#[derive(Clone, Debug, Default)]
pub struct ImeState {
    pub active: bool,
    pub preedit: String,
    pub selection: Option<(usize, usize)>,
}

impl ImeState {
    /// Clamp byte offsets down to valid UTF-8 char boundaries so slicing never panics.
    pub fn sanitize(&mut self) {
        let len = self.preedit.len();
        self.selection = self.selection.map(|(s, e)| {
            let clamp = |i: usize| {
                let mut i = i.min(len);
                while i > 0 && !self.preedit.is_char_boundary(i) {
                    i -= 1;
                }
                i
            };
            (clamp(s), clamp(e))
        });
    }

    pub fn clear_preedit(&mut self) {
        self.preedit.clear();
        self.selection = None;
    }
}

/// A styled char range inside a text node's label. Indices are char-based
/// (same unit as selections) and clamped at render time.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
pub struct TextSpan {
    pub start: usize,
    pub end: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fg: Option<[f32; 4]>,
    #[serde(default)]
    pub bold: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Node {
    pub id: String,
    pub role: String,
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub value: String,
    /// Optional tooltip shown on hover (and exposed to AI/AX consumers).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tooltip: Option<String>,
    /// Optional PNG path drawn stretched into the node bounds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image: Option<String>,
    /// Rich-text styling of `label` (char ranges with color/bold).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub spans: Vec<TextSpan>,
    #[serde(default)]
    pub width: Option<f32>,
    #[serde(default)]
    pub height: Option<f32>,
    #[serde(default)]
    pub padding: f32,
    #[serde(default)]
    pub gap: f32,
    #[serde(default)]
    pub bg: Option<[f32; 4]>,
    #[serde(default)]
    pub fg: Option<[f32; 4]>,
    #[serde(default = "default_font_size")]
    pub font_size: f32,
    #[serde(default)]
    pub radius: f32,
    #[serde(default = "default_true")]
    pub enabled: bool,
    /// Char-index [anchor, focus] selection in `value`. None = caret at end.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub selection: Option<[usize; 2]>,
    #[serde(default)]
    pub multiline: bool,
    /// Mask the input's text (bullets) in rendering and the AI semantic tree.
    #[serde(default)]
    pub password: bool,
    #[serde(default)]
    pub scroll_y: f32,
    /// Scroll containers only: skip layout of off-viewport subtrees (node-level
    /// virtualization). Off-screen children stay in the tree with outer bounds,
    /// their subtree is pruned from semantic/AX/display/hit-test and marked `culled`.
    #[serde(default)]
    pub cull: bool,
    /// Row nodes only: wrap children onto new lines when the width is exceeded.
    #[serde(default)]
    pub wrap: bool,
    /// Floats above all normal content: takes no layout space, paints last and
    /// wins hit-testing. Positioned by `anchor` or centered by width/height.
    #[serde(default)]
    pub overlay: bool,
    /// Explicit [x, y, w, h] for overlay nodes (e.g. an anchored menu).
    #[serde(default)]
    pub anchor: Option<[f32; 4]>,
    /// Frameless-window interaction on left press, inherited by non-interactive
    /// descendants: `"window"` drags the window (double-click toggles maximize),
    /// `"resize:e|w|n|s|ne|nw|se|sw"` drags that resize edge.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub drag: Option<String>,
    /// Width constraints applied after flex/size resolution.
    #[serde(default)]
    pub min_width: Option<f32>,
    #[serde(default)]
    pub max_width: Option<f32>,
    /// Columns for grid layout on column nodes (>1 arranges children in rows of N).
    #[serde(default)]
    pub columns: Option<u32>,
    #[serde(default)]
    pub children: Vec<Node>,
    #[serde(skip)]
    pub bounds: [f32; 4],
    #[serde(skip)]
    pub content_height: f32,
    #[serde(skip)]
    pub scroll_max: f32,
    /// Cached natural height from the last measure pass (post-order, O(n)).
    #[serde(skip)]
    pub measured_h: f32,
    /// Set when an ancestor scroll container with `cull` skipped this subtree's layout.
    #[serde(skip)]
    pub culled: bool,
}

fn default_font_size() -> f32 {
    14.0
}
fn default_true() -> bool {
    true
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum PatchOp {
    SetLabel {
        id: String,
        label: String,
    },
    SetValue {
        id: String,
        value: String,
    },
    SetText {
        id: String,
        value: String,
        selection: Option<[usize; 2]>,
    },
    SetSelection {
        id: String,
        anchor: usize,
        focus: usize,
    },
    ReplaceSelection {
        id: String,
        text: String,
    },
    SetScroll {
        id: String,
        offset: f32,
    },
    ScrollBy {
        id: String,
        delta: f32,
    },
    EnsureVisible {
        id: String,
    },
    SetBg {
        id: String,
        bg: [f32; 4],
    },
    SetEnabled {
        id: String,
        enabled: bool,
    },
    Insert {
        parent: String,
        index: Option<usize>,
        /// Boxed: `Node` is far larger than the other op payloads.
        node: Box<Node>,
    },
    Remove {
        id: String,
    },
    Click {
        id: String,
    },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PatchRequest {
    #[serde(default)]
    pub tx: Option<String>,
    #[serde(default)]
    pub ops: Vec<PatchOp>,
}

/// Latest patch schema version understood by this build.
pub const PATCH_VERSION: u32 = 1;

/// Wire-level patch accepted from AI / MCP / wasm / Python callers: the core
/// [`PatchRequest`] plus protocol metadata. Serializes flat, so a payload is
/// still `{"tx": ..., "ops": [...]}` with two optional extra keys:
/// - `version`: schema version, absent means 1; unknown versions are rejected
///   before any op runs.
/// - `idempotency_key`: caller-chosen token; re-sending a request whose key
///   already succeeded is acknowledged as a no-op (see `commit_envelope`).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PatchEnvelope {
    #[serde(flatten)]
    pub request: PatchRequest,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub idempotency_key: Option<String>,
}

impl PatchEnvelope {
    /// Reject schema versions this build does not understand.
    pub fn validate_version(&self) -> Result<(), String> {
        let v = self.version.unwrap_or(PATCH_VERSION);
        if v == 0 || v > PATCH_VERSION {
            return Err(format!(
                "unsupported patch version: {v} (supported: 1..={PATCH_VERSION})"
            ));
        }
        Ok(())
    }
}

/// Upper bound on ops per patch so a malformed or agent-authored patch cannot
/// stall the UI thread. Keeps batch semantics predictable for rollback too.
pub const MAX_PATCH_OPS: usize = 4096;

/// Password inputs keep their raw value in the tree but never project it outward.
pub fn is_secret(node: &Node) -> bool {
    node.role == "input" && node.password
}

/// Length-preserving mask ("••••") so char indices, events and replay stay aligned.
pub fn mask_text(raw: &str) -> String {
    "•".repeat(char_len(raw))
}

/// Every node id must be non-empty and unique: ids are the handle for patches,
/// accessibility, diffs and test assertions, so ambiguity breaks all of them.
pub fn validate_tree(root: &Node) -> Result<(), String> {
    fn walk(node: &Node, seen: &mut HashSet<String>) -> Result<(), String> {
        if node.id.is_empty() {
            return Err("node id must not be empty".into());
        }
        if !seen.insert(node.id.clone()) {
            return Err(format!("duplicate node id: {}", node.id));
        }
        for c in &node.children {
            walk(c, seen)?;
        }
        Ok(())
    }
    walk(root, &mut HashSet::new())
}

fn subtree_ids(node: &Node) -> Result<Vec<String>, String> {
    fn walk(node: &Node, seen: &mut HashSet<String>, out: &mut Vec<String>) -> Result<(), String> {
        if node.id.is_empty() {
            return Err("node id must not be empty".into());
        }
        if !seen.insert(node.id.clone()) {
            return Err(format!(
                "duplicate node id in inserted subtree: {}",
                node.id
            ));
        }
        out.push(node.id.clone());
        for c in &node.children {
            walk(c, seen, out)?;
        }
        Ok(())
    }
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    walk(node, &mut seen, &mut out)?;
    Ok(out)
}

fn redacted_tree_value(node: &Node) -> Value {
    fn walk(node: &Node, v: &mut Value) {
        if is_secret(node) {
            if let Some(obj) = v.as_object_mut() {
                obj.insert("value".to_string(), json!(mask_text(&node.value)));
            }
        }
        if let Some(arr) = v.get_mut("children").and_then(|c| c.as_array_mut()) {
            for (c, cv) in node.children.iter().zip(arr.iter_mut()) {
                walk(c, cv);
            }
        }
    }
    let mut v = serde_json::to_value(node).unwrap_or(Value::Null);
    walk(node, &mut v);
    v
}

fn contains_secret(node: &Node) -> bool {
    is_secret(node) || node.children.iter().any(contains_secret)
}

fn collect_secret_ids(node: &Node, out: &mut Vec<String>) {
    if is_secret(node) {
        out.push(node.id.clone());
    }
    for c in &node.children {
        collect_secret_ids(c, out);
    }
}

/// JSON copy of a tree safe for trace storage / export: password values masked.
pub fn redacted_tree(root: &Node) -> Value {
    redacted_tree_value(root)
}

/// JSON copy of a patch safe for trace storage: values/text addressed to a
/// password input (or embedded in an inserted subtree) are masked. Masking is
/// length-preserving, so replaying a redacted trace keeps the same semantic view.
pub fn redacted_patch(root: &Node, req: &PatchRequest) -> Value {
    let mut v = serde_json::to_value(req).unwrap_or(Value::Null);
    if let Some(ops) = v.get_mut("ops").and_then(|o| o.as_array_mut()) {
        for (op_v, op) in ops.iter_mut().zip(req.ops.iter()) {
            let Some(obj) = op_v.as_object_mut() else {
                continue;
            };
            match op {
                PatchOp::SetValue { id, value } | PatchOp::SetText { id, value, .. } => {
                    if find(root, id).is_some_and(is_secret) {
                        obj.insert("value".into(), json!(mask_text(value)));
                    }
                }
                PatchOp::ReplaceSelection { id, text } => {
                    if find(root, id).is_some_and(is_secret) {
                        obj.insert("text".into(), json!(mask_text(text)));
                    }
                }
                PatchOp::Insert { node, .. } if contains_secret(node) => {
                    obj.insert("node".into(), redacted_tree_value(node));
                }
                _ => {}
            }
        }
    }
    v
}

pub fn find_mut<'a>(node: &'a mut Node, id: &str) -> Option<&'a mut Node> {
    if node.id == id {
        return Some(node);
    }
    for c in &mut node.children {
        if let Some(found) = find_mut(c, id) {
            return Some(found);
        }
    }
    None
}

pub fn find<'a>(node: &'a Node, id: &str) -> Option<&'a Node> {
    if node.id == id {
        return Some(node);
    }
    for c in &node.children {
        if let Some(found) = find(c, id) {
            return Some(found);
        }
    }
    None
}

pub fn remove_child(node: &mut Node, id: &str) -> bool {
    if let Some(pos) = node.children.iter().position(|c| c.id == id) {
        node.children.remove(pos);
        return true;
    }
    for c in &mut node.children {
        if remove_child(c, id) {
            return true;
        }
    }
    false
}

fn interactive(role: &str) -> bool {
    matches!(
        role,
        "button" | "input" | "checkbox" | "slider" | "radio" | "link" | "switch" | "tab"
    )
}

pub fn char_len(s: &str) -> usize {
    s.chars().count()
}

pub fn max_input_chars(n: &Node) -> usize {
    if n.multiline {
        2000
    } else {
        120
    }
}

/// Convert a char index into a UTF-8 byte offset, clamped to `s.len()`.
pub fn char_to_byte(s: &str, idx: usize) -> usize {
    s.char_indices().nth(idx).map(|(b, _)| b).unwrap_or(s.len())
}

/// Convert a byte offset into a char index, flooring to a UTF-8 char boundary.
pub fn byte_to_char(s: &str, byte: usize) -> usize {
    let mut b = byte.min(s.len());
    while b > 0 && !s.is_char_boundary(b) {
        b -= 1;
    }
    s[..b].chars().count()
}

/// Byte offset of the start of each logical line (`\n` separated).
pub fn line_starts(s: &str) -> Vec<usize> {
    let mut v = vec![0];
    for (i, b) in s.bytes().enumerate() {
        if b == b'\n' {
            v.push(i + 1);
        }
    }
    v
}

/// Char index -> (0-based line index, 0-based char column within line).
pub fn char_to_line_col(s: &str, char_idx: usize) -> (usize, usize) {
    let byte = char_to_byte(s, char_idx);
    let starts = line_starts(s);
    let line = starts.iter().rposition(|&st| st <= byte).unwrap_or(0);
    let col = s[starts[line]..byte].chars().count();
    (line, col)
}

/// (line index, char column) -> global char index in `s`.
pub fn line_col_to_char(s: &str, target_line: usize, target_col: usize) -> usize {
    let starts = line_starts(s);
    let line = target_line.min(starts.len().saturating_sub(1));
    let start = starts[line];
    let mut end = starts.get(line + 1).copied().unwrap_or(s.len());
    if end > start && s.as_bytes()[end - 1] == b'\n' {
        end -= 1;
    }
    let seg = &s[start..end];
    let local = seg
        .char_indices()
        .nth(target_col)
        .map(|(b, _)| b)
        .unwrap_or(seg.len());
    byte_to_char(s, start + local)
}

/// Text as displayed and hit-tested: password inputs are masked 1:1 per char
/// (bullet U+2022) so char indices stay valid for selection and editing.
pub fn shown_value(node: &Node) -> std::borrow::Cow<'_, str> {
    if node.password {
        std::borrow::Cow::Owned(node.value.chars().map(|_| '•').collect())
    } else {
        std::borrow::Cow::Borrowed(&node.value)
    }
}

/// Current [anchor, focus] in char indices (defaults to caret at end of value).
pub fn effective_sel(n: &Node) -> [usize; 2] {
    let len = char_len(&n.value);
    match n.selection {
        Some([a, f]) => [a.min(len), f.min(len)],
        None => [len, len],
    }
}

/// Selected byte range (start, end) in `value` (empty when anchor == focus).
pub fn selected_bytes(n: &Node) -> (usize, usize) {
    let [a, f] = effective_sel(n);
    (
        char_to_byte(&n.value, a.min(f)),
        char_to_byte(&n.value, a.max(f)),
    )
}

/// Nearest ancestor with role == "scroll" for `target_id` (excluding target itself).
pub fn scroll_ancestor_of(root: &Node, target_id: &str) -> Option<String> {
    fn walk(cur: &Node, target: &str, found_scroll: Option<&str>) -> Option<String> {
        let here = if cur.role == "scroll" {
            Some(cur.id.as_str())
        } else {
            found_scroll
        };
        if cur.id == target {
            return here.filter(|id| *id != target).map(str::to_owned);
        }
        cur.children.iter().find_map(|c| walk(c, target, here))
    }
    walk(root, target_id, None)
}

/// Window-drag property in effect over `target_id` (own `drag`, or inherited
/// from the nearest non-interactive ancestor carrying one; interactive controls
/// such as title-bar buttons stop the inheritance).
pub fn drag_of<'a>(root: &'a Node, target_id: &str) -> Option<&'a str> {
    fn walk<'a>(cur: &'a Node, target: &str, inherited: Option<&'a str>) -> Option<&'a str> {
        let here = match &cur.drag {
            Some(d) => Some(d.as_str()),
            None if interactive(&cur.role) => None,
            None => inherited,
        };
        if cur.id == target {
            return here;
        }
        cur.children.iter().find_map(|c| walk(c, target, here))
    }
    walk(root, target_id, None)
}

/// (text, width bits, font size bits) -> wrapped visual line count.
/// `None` until the first call: `HashMap::new()` is not const, so the map is
/// created lazily inside the const-initialized `RefCell`.
type WrapCache = std::cell::RefCell<Option<(HashMap<(String, u32, u32), usize>, usize)>>;

thread_local! {
    /// Lazy per-thread shaper used only for wrapped text/input height measurement.
    static WRAP_FONT: std::cell::RefCell<Option<cosmic_text::FontSystem>> =
        const { std::cell::RefCell::new(None) };
    static WRAP_CACHE: WrapCache = const { std::cell::RefCell::new(None) };
}

/// Number of visual lines `text` occupies at `width` pixels, measured with the
/// real shaper (word wrap, CJK breaks and explicit newlines), so auto height
/// matches what the display list actually draws. Cached (cap 512, cleared).
fn wrapped_line_count(text: &str, width: f32, size: f32) -> usize {
    if text.is_empty() {
        return 1;
    }
    let width = width.max(1.0);
    let key = (text.to_owned(), width.to_bits(), size.to_bits());
    WRAP_CACHE.with(|c| {
        let mut slot = c.borrow_mut();
        let c = slot.get_or_insert_with(|| (HashMap::new(), 0));
        if let Some(&n) = c.0.get(&key) {
            return n;
        }
        let line_h = (size * 1.35).round().max(1.0);
        let n = WRAP_FONT.with(|f| {
            let mut f = f.borrow_mut();
            let fs = f.get_or_insert_with(cosmic_text::FontSystem::new);
            let mut buf = cosmic_text::Buffer::new_empty(cosmic_text::Metrics::new(size, line_h));
            {
                let mut b = buf.borrow_with(fs);
                b.set_size(Some(width), None);
                b.set_text(
                    text,
                    cosmic_text::Attrs::new().family(cosmic_text::Family::SansSerif),
                    cosmic_text::Shaping::Advanced,
                );
            }
            buf.shape_until_scroll(fs, true);
            buf.layout_runs().count().max(1)
        });
        if c.0.len() >= 512 {
            c.0.clear();
        }
        c.0.insert(key, n);
        n
    })
}

fn leaf_height(node: &Node, scale: f32, avail_w: f32) -> f32 {
    match node.role.as_str() {
        "button" => 36.0 * scale,
        "input" if node.multiline => {
            let size = node.font_size * scale;
            let line_h = (size * 1.35).round();
            let text_w = (avail_w - 16.0 * scale).max(1.0);
            let lines = wrapped_line_count(&node.value, text_w, size) as f32;
            (lines * line_h + 12.0 * scale).max(34.0 * scale)
        }
        "input" => 34.0 * scale,
        "checkbox" => 26.0 * scale,
        "slider" => 26.0 * scale,
        "radio" => 26.0 * scale,
        "switch" => 26.0 * scale,
        "tag" => (node.font_size * 1.55 + 6.0).max(20.0 * scale),
        "avatar" => 36.0 * scale,
        "text" | "link" => {
            if node.role == "text" && node.wrap {
                // Auto-growing wrapped paragraph: height follows the soft-wrapped
                // line count at the width the node is actually laid out with.
                let size = node.font_size * scale;
                let line_h = (size * 1.35).round();
                let text = if !node.label.is_empty() {
                    &node.label
                } else {
                    &node.value
                };
                let text_w = (avail_w - 10.0 * scale).max(1.0);
                let lines = wrapped_line_count(text, text_w, size) as f32;
                (lines * line_h + 2.0 * scale).max(18.0 * scale)
            } else {
                (node.font_size * 1.55).max(18.0 * scale)
            }
        }
        "progress" => 16.0 * scale,
        "image" => 80.0 * scale,
        "spark" => 40.0 * scale,
        "divider" => 1.0,
        _ => 0.0,
    }
}

/// Roles laid out as a horizontal flex row (ARIA container roles included).
pub fn is_row_role(role: &str) -> bool {
    matches!(role, "row" | "toolbar" | "tablist" | "breadcrumb")
}

/// Clamp a resolved child width by min_width/max_width.
fn clamp_w(v: f32, min: Option<f32>, max: Option<f32>, scale: f32) -> f32 {
    let lo = min.map(|m| m * scale).unwrap_or(0.0);
    let hi = max.map(|m| m * scale).unwrap_or(f32::INFINITY);
    v.clamp(lo, hi)
}

/// Width a child gets at layout time (used by measure so both passes agree).
fn child_width(c: &Node, fallback: f32, scale: f32) -> f32 {
    clamp_w(
        c.width.map(|v| v * scale).unwrap_or(fallback),
        c.min_width,
        c.max_width,
        scale,
    )
}

/// Natural height of a subtree in one post-order pass, cached in `node.measured_h`
/// so layout never re-measures the same subtree (was O(n·depth), now O(n)).
/// `avail_w` is the width the node will be laid out with (needed by wrapping rows).
fn measure(node: &mut Node, scale: f32, avail_w: f32) -> f32 {
    let pad = node.padding * scale;
    let inner_w = (avail_w - pad * 2.0).max(0.0);
    // Always measure the subtree first: descendants of a fixed-height parent
    // still need their own measured_h for layout.
    let mut kids_sum = 0.0;
    let mut kids_max = 0.0f32;
    for c in &mut node.children {
        if c.overlay {
            continue;
        } // overlays take no flow space
        let cw = child_width(c, inner_w, scale);
        let ch = measure(c, scale, cw);
        kids_sum += ch;
        kids_max = kids_max.max(ch);
    }
    let h = if let Some(h) = node.height {
        h * scale
    } else if node.children.is_empty() {
        leaf_height(node, scale, avail_w)
    } else if is_row_role(&node.role) && node.wrap {
        // Pack children into lines exactly like layout_inner does.
        let gap = node.gap * scale;
        let (mut cur, mut line_h, mut total, mut started) = (0.0f32, 0.0f32, 0.0f32, false);
        for c in &node.children {
            let cw = child_width(c, inner_w, scale);
            if started && cur + cw > inner_w {
                total += line_h + gap;
                cur = 0.0;
                line_h = 0.0;
            }
            cur += cw + gap;
            line_h = line_h.max(c.measured_h);
            started = true;
        }
        total + line_h + pad * 2.0
    } else if is_row_role(&node.role) {
        kids_max
    } else if let Some(cols) = node.columns.filter(|&c| c > 1) {
        // Grid: rows of `cols`, height = sum of row maxima.
        let cols = cols as usize;
        let rows = node.children.len().div_ceil(cols);
        let body: f32 = node
            .children
            .chunks(cols)
            .map(|row| row.iter().map(|c| c.measured_h).fold(0.0, f32::max))
            .sum();
        body + pad * 2.0 + node.gap * scale * rows.saturating_sub(1) as f32
    } else {
        let gap = node.gap * scale * node.children.len().saturating_sub(1) as f32;
        kids_sum + pad * 2.0 + gap
    };
    node.measured_h = h;
    h
}

pub fn layout(node: &mut Node, x: f32, y: f32, w: f32, h: f32, scale: f32) {
    measure(node, scale, w);
    layout_inner(node, x, y, w, h, scale, false);
    layout_overlays(node, w, h, scale);
}

/// Layout every subtree, ignoring scroll `cull` flags (used by ensure_visible,
/// which needs real bounds of a possibly off-screen target).
pub fn layout_all(node: &mut Node, x: f32, y: f32, w: f32, h: f32, scale: f32) {
    measure(node, scale, w);
    layout_inner(node, x, y, w, h, scale, true);
    layout_overlays(node, w, h, scale);
}

/// Overlay children take no space in the flow: anchor them explicitly, center
/// them by width/height, or stretch them over the whole viewport.
fn layout_overlays(node: &mut Node, vw: f32, vh: f32, scale: f32) {
    for c in &mut node.children {
        if !c.overlay {
            layout_overlays(c, vw, vh, scale);
            continue;
        }
        if let Some([ax, ay, aw, ah]) = c.anchor {
            measure(c, scale, aw);
            layout_inner(c, ax, ay, aw, ah, scale, true);
        } else if c.width.is_none() && c.height.is_none() {
            measure(c, scale, vw);
            layout_inner(c, 0.0, 0.0, vw, vh, scale, true);
        } else {
            let w = c.width.map(|v| v * scale).unwrap_or(vw);
            measure(c, scale, w);
            let h = c.height.map(|v| v * scale).unwrap_or(c.measured_h.max(1.0));
            layout_inner(c, (vw - w) * 0.5, (vh - h) * 0.5, w, h, scale, true);
        }
        layout_overlays(c, vw, vh, scale);
    }
}

fn layout_inner(node: &mut Node, x: f32, y: f32, w: f32, h: f32, scale: f32, force_all: bool) {
    node.bounds = [x, y, w, h];
    node.culled = false;
    let pad = node.padding * scale;
    let gap = node.gap * scale;
    let cx = x + pad;
    let cy = y + pad;
    let cw = (w - pad * 2.0).max(0.0);

    if node.children.is_empty() {
        return;
    }

    let count = node.children.len();
    let grid_cols = if node.role == "scroll" {
        None
    } else {
        node.columns.filter(|&c| c > 1).map(|c| c as usize)
    };
    if node.role == "scroll" {
        let kids: f32 = node.children.iter().map(|c| c.measured_h).sum();
        let gaps = gap * count.saturating_sub(1) as f32;
        node.content_height = kids + gaps;
        node.scroll_max = (node.content_height - (h - pad * 2.0).max(0.0)).max(0.0);
        node.scroll_y = node.scroll_y.clamp(0.0, node.scroll_max);
    } else {
        node.content_height = 0.0;
        node.scroll_max = 0.0;
    }
    if is_row_role(&node.role) {
        let wrap = node.wrap;
        let fixed: f32 = node
            .children
            .iter()
            .filter(|c| !c.overlay)
            .filter_map(|c| c.width.map(|v| v * scale))
            .sum();
        // Wrapping rows do not flex: an unspecified width takes the full line.
        let flex_count = if wrap {
            0
        } else {
            node.children
                .iter()
                .filter(|c| !c.overlay && c.width.is_none())
                .count()
        };
        let mut cur_x = cx;
        let mut cur_y = cy;
        let mut line_h = 0.0f32;
        for c in &mut node.children {
            if c.overlay {
                continue;
            }
            let cw_i = clamp_w(
                match c.width {
                    Some(v) => v * scale,
                    None if flex_count > 0 => {
                        ((cw - fixed - gap * (count - 1) as f32) / flex_count as f32).max(0.0)
                    }
                    None => cw,
                },
                c.min_width,
                c.max_width,
                scale,
            );
            let ch_i = c.measured_h;
            if wrap && cur_x > cx && cur_x + cw_i > cx + cw {
                cur_y += line_h + gap;
                cur_x = cx;
                line_h = 0.0;
            }
            layout_inner(c, cur_x, cur_y, cw_i, ch_i, scale, force_all);
            cur_x += cw_i + gap;
            line_h = line_h.max(ch_i);
        }
    } else if let Some(cols) = grid_cols {
        let cell_w = ((cw - gap * (cols - 1) as f32) / cols as f32).max(0.0);
        let mut cur_y = cy;
        for start in (0..node.children.len()).step_by(cols) {
            let end = (start + cols).min(node.children.len());
            let row_h = node.children[start..end]
                .iter()
                .map(|c| c.measured_h)
                .fold(0.0, f32::max);
            for (j, c) in node.children[start..end].iter_mut().enumerate() {
                if c.overlay {
                    continue;
                }
                let cw_i = child_width(c, cell_w, scale);
                layout_inner(
                    c,
                    cx + j as f32 * (cell_w + gap),
                    cur_y,
                    cw_i,
                    row_h,
                    scale,
                    force_all,
                );
            }
            cur_y += row_h + gap;
        }
    } else {
        let mut cur_y = if node.role == "scroll" {
            cy - node.scroll_y
        } else {
            cy
        };
        let cull_here = node.role == "scroll" && node.cull && !force_all;
        let iy1 = cy + (h - pad * 2.0).max(0.0);
        for c in &mut node.children {
            if c.overlay {
                continue;
            }
            let cw_i = child_width(c, cw, scale);
            let ch_i = c.measured_h;
            if cull_here && (cur_y + ch_i <= cy || cur_y >= iy1) {
                // Off-viewport: keep the node + outer bounds, skip its subtree.
                c.bounds = [cx, cur_y, cw_i, ch_i];
                c.culled = true;
            } else {
                layout_inner(c, cx, cur_y, cw_i, ch_i, scale, force_all);
            }
            cur_y += ch_i + gap;
        }
    }
}

/// Read an animatable numeric property (width/height fall back to laid-out bounds).
pub fn get_prop(node: &Node, prop: &str) -> Option<f32> {
    match prop {
        "width" => Some(node.width.unwrap_or(node.bounds[2])),
        "height" => Some(node.height.unwrap_or(node.bounds[3])),
        "padding" => Some(node.padding),
        "gap" => Some(node.gap),
        "radius" => Some(node.radius),
        "font_size" => Some(node.font_size),
        "scroll_y" => Some(node.scroll_y),
        _ => None,
    }
}

/// Write an animatable numeric property. Returns false for unknown names.
pub fn set_prop(node: &mut Node, prop: &str, v: f32) -> bool {
    match prop {
        "width" => node.width = Some(v),
        "height" => node.height = Some(v),
        "padding" => node.padding = v,
        "gap" => node.gap = v,
        "radius" => node.radius = v,
        "font_size" => node.font_size = v,
        "scroll_y" => node.scroll_y = v,
        _ => return false,
    }
    true
}

pub fn hit_test(node: &Node, x: f32, y: f32) -> Option<String> {
    // Overlays paint last, so they are hit first; the topmost (last) wins.
    let mut overlay_hit = None;
    collect_overlay_hits(node, x, y, &mut overlay_hit);
    overlay_hit.or_else(|| hit_test_base(node, x, y))
}

fn collect_overlay_hits(node: &Node, x: f32, y: f32, out: &mut Option<String>) {
    for c in &node.children {
        if c.overlay {
            if let Some(h) = hit_test_base(c, x, y) {
                *out = Some(h);
            }
            collect_overlay_hits(c, x, y, out); // nested overlays sit above
        } else {
            collect_overlay_hits(c, x, y, out);
        }
    }
}

pub fn hit_test_base(node: &Node, x: f32, y: f32) -> Option<String> {
    let [nx, ny, nw, nh] = node.bounds;
    if x < nx || y < ny || x > nx + nw || y > ny + nh {
        return None;
    }
    // A culled subtree has stale descendant bounds: never descend into it.
    if node.culled {
        return Some(node.id.clone());
    }
    // Scroll containers clip child hit-testing to their inner viewport.
    let child_test_ok = node.role != "scroll" || {
        let p = node.padding;
        x >= nx + p && x <= nx + nw - p && y >= ny + p && y <= ny + nh - p
    };
    if child_test_ok {
        for c in node.children.iter().rev() {
            if c.overlay {
                continue;
            } // handled by collect_overlay_hits
            if let Some(hit) = hit_test_base(c, x, y) {
                return Some(hit);
            }
        }
    }
    Some(node.id.clone())
}

/// Inner viewport rect of a scroll node: [x, y, w, h] excluding padding.
pub fn inner_bounds(node: &Node) -> [f32; 4] {
    let p = node.padding;
    let [x, y, w, h] = node.bounds;
    [x + p, y + p, (w - p * 2.0).max(0.0), (h - p * 2.0).max(0.0)]
}

/// Returns (track_x, track_y, track_w, track_h, thumb_y, thumb_h) if scrollbar is scrollable.
pub fn scrollbar_geometry(node: &Node) -> Option<[f32; 6]> {
    if node.role != "scroll" || node.scroll_max <= 0.0 {
        return None;
    }
    let [x, y, w, h] = node.bounds;
    let tw = 10.0;
    let track_x = x + w - tw - 2.0;
    let track_y = y + 3.0;
    let track_h = (h - 6.0).max(1.0);
    let content = node.content_height.max(1.0);
    let thumb_h = (track_h * track_h / (content + track_h))
        .max(20.0)
        .min(track_h);
    let frac = (node.scroll_y / node.scroll_max).clamp(0.0, 1.0);
    let thumb_y = track_y + (track_h - thumb_h) * frac;
    Some([track_x, track_y, tw, track_h, thumb_y, thumb_h])
}

pub fn semantic_tree(node: &Node, compact: bool) -> Value {
    let [x, y, w, h] = node.bounds;
    let mut out = json!({
        "id": node.id,
        "role": node.role,
        "label": node.label,
        "value": node.value,
        "enabled": node.enabled,
        "bounds": [round1(x), round1(y), round1(w), round1(h)],
    });
    if let Some(t) = &node.tooltip {
        out["tooltip"] = json!(t);
    }
    if let Some(p) = &node.image {
        out["image"] = json!(p);
    }
    if let Some(d) = &node.drag {
        out["drag"] = json!(d);
    }
    if !node.spans.is_empty() {
        out["spans"] = json!(node.spans);
    }
    if node.role == "input" {
        out["selection"] = json!(effective_sel(node));
        if node.multiline {
            out["multiline"] = json!(true);
        }
        if node.password {
            // Never leak the secret to AI consumers; keep the length readable.
            out["password"] = json!(true);
            out["value"] = json!("•".repeat(char_len(&node.value)));
        }
    }
    if node.role == "scroll" {
        out["scroll_y"] = json!(round1(node.scroll_y));
        out["scroll_max"] = json!(round1(node.scroll_max));
        out["content_height"] = json!(round1(node.content_height));
    }
    if node.culled {
        // Subtree was not laid out (off-viewport under a culling scroll).
        // Outer bounds are valid; descendants are intentionally omitted.
        out["culled"] = json!(true);
        return out;
    }
    let kids: Vec<Value> = node
        .children
        .iter()
        .filter(|c| {
            !compact
                || interactive(&c.role)
                || !c.label.is_empty()
                || !c.value.is_empty()
                || !c.children.is_empty()
        })
        .map(|c| semantic_tree(c, compact))
        .collect();
    if !kids.is_empty() {
        out["children"] = Value::Array(kids);
    }
    out
}

fn round1(v: f32) -> f32 {
    (v * 10.0).round() / 10.0
}

/// Inverse of one mutating op, replayed in reverse order on failure so a
/// rejected patch leaves the tree exactly as it was (no whole-tree clone).
enum Undo {
    Label {
        id: String,
        old: String,
    },
    Value {
        id: String,
        old_value: String,
        old_sel: Option<[usize; 2]>,
    },
    Selection {
        id: String,
        old: Option<[usize; 2]>,
    },
    Bg {
        id: String,
        old: Option<[f32; 4]>,
    },
    Enabled {
        id: String,
        old: bool,
    },
    Scroll {
        id: String,
        old: f32,
    },
    Inserted {
        id: String,
    },
    Removed {
        parent: String,
        index: usize,
        /// Boxed to keep `Undo` small (one journal entry per patch op).
        node: Box<Node>,
    },
}

fn parent_id_of(node: &Node, id: &str) -> Option<String> {
    if node.children.iter().any(|c| c.id == id) {
        return Some(node.id.clone());
    }
    node.children.iter().find_map(|c| parent_id_of(c, id))
}

fn remove_child_at(node: &mut Node, id: &str) -> Option<(usize, Node)> {
    if let Some(pos) = node.children.iter().position(|c| c.id == id) {
        return Some((pos, node.children.remove(pos)));
    }
    for c in &mut node.children {
        if let Some(found) = remove_child_at(c, id) {
            return Some(found);
        }
    }
    None
}

fn rollback(root: &mut Node, undo: Vec<Undo>) {
    for u in undo.into_iter().rev() {
        match u {
            Undo::Label { id, old } => {
                if let Some(n) = find_mut(root, &id) {
                    n.label = old;
                }
            }
            Undo::Value {
                id,
                old_value,
                old_sel,
            } => {
                if let Some(n) = find_mut(root, &id) {
                    n.value = old_value;
                    n.selection = old_sel;
                }
            }
            Undo::Selection { id, old } => {
                if let Some(n) = find_mut(root, &id) {
                    n.selection = old;
                }
            }
            Undo::Bg { id, old } => {
                if let Some(n) = find_mut(root, &id) {
                    n.bg = old;
                }
            }
            Undo::Enabled { id, old } => {
                if let Some(n) = find_mut(root, &id) {
                    n.enabled = old;
                }
            }
            Undo::Scroll { id, old } => {
                if let Some(n) = find_mut(root, &id) {
                    n.scroll_y = old;
                }
            }
            Undo::Inserted { id } => {
                remove_child(root, &id);
            }
            Undo::Removed {
                parent,
                index,
                node,
            } => {
                if let Some(p) = find_mut(root, &parent) {
                    let idx = index.min(p.children.len());
                    p.children.insert(idx, *node);
                }
            }
        }
    }
}

pub fn apply_ops(root: &mut Node, ops: &[PatchOp], events: &mut Vec<Value>) -> Result<(), String> {
    if ops.len() > MAX_PATCH_OPS {
        return Err(format!(
            "too many patch ops: {} (max {MAX_PATCH_OPS})",
            ops.len()
        ));
    }
    let mut undo: Vec<Undo> = Vec::with_capacity(ops.len());
    let ev_mark = events.len();
    let out = apply_ops_inner(root, ops, events, &mut undo);
    if out.is_err() {
        rollback(root, undo);
        events.truncate(ev_mark);
    }
    out
}

fn apply_ops_inner(
    root: &mut Node,
    ops: &[PatchOp],
    events: &mut Vec<Value>,
    undo: &mut Vec<Undo>,
) -> Result<(), String> {
    for op in ops {
        match op {
            PatchOp::SetLabel { id, label } => {
                let n = find_mut(root, id).ok_or_else(|| format!("missing node: {id}"))?;
                undo.push(Undo::Label {
                    id: id.clone(),
                    old: n.label.clone(),
                });
                n.label = label.clone();
            }
            PatchOp::SetValue { id, value } => {
                let n = find_mut(root, id).ok_or_else(|| format!("missing node: {id}"))?;
                undo.push(Undo::Value {
                    id: id.clone(),
                    old_value: n.value.clone(),
                    old_sel: n.selection,
                });
                let cap = max_input_chars(n);
                // Truncate only when over the cap: avoids reallocating every keystroke.
                n.value = if n.role == "input" && char_len(value) > cap {
                    value.chars().take(cap).collect()
                } else {
                    value.clone()
                };
                let end = char_len(&n.value);
                n.selection = Some([end, end]);
                // Password values must not leak into events (AI/MCP reads them).
                let shown = if is_secret(n) {
                    mask_text(&n.value)
                } else {
                    n.value.clone()
                };
                if n.role == "input" {
                    events.push(json!({"type": "change", "id": id, "value": shown, "selection": [end, end]}));
                } else {
                    events.push(json!({"type": "change", "id": id, "value": shown}));
                }
            }
            PatchOp::SetText {
                id,
                value,
                selection,
            } => {
                let n = find_mut(root, id).ok_or_else(|| format!("missing node: {id}"))?;
                if n.role != "input" {
                    return Err(format!("not an input: {id}"));
                }
                undo.push(Undo::Value {
                    id: id.clone(),
                    old_value: n.value.clone(),
                    old_sel: n.selection,
                });
                let cap = max_input_chars(n);
                n.value = if char_len(value) > cap {
                    value.chars().take(cap).collect()
                } else {
                    value.clone()
                };
                let len = char_len(&n.value);
                let sel = match selection {
                    Some([a, f]) => [(*a).min(len), (*f).min(len)],
                    None => [len, len],
                };
                n.selection = Some(sel);
                let shown = if is_secret(n) {
                    mask_text(&n.value)
                } else {
                    n.value.clone()
                };
                events.push(json!({"type": "change", "id": id, "value": shown, "selection": sel}));
            }
            PatchOp::SetSelection { id, anchor, focus } => {
                let n = find_mut(root, id).ok_or_else(|| format!("missing node: {id}"))?;
                if n.role != "input" {
                    return Err(format!("not an input: {id}"));
                }
                undo.push(Undo::Selection {
                    id: id.clone(),
                    old: n.selection,
                });
                let len = char_len(&n.value);
                let sel = [(*anchor).min(len), (*focus).min(len)];
                n.selection = Some(sel);
                events.push(json!({"type": "select", "id": id, "selection": sel}));
            }
            PatchOp::ReplaceSelection { id, text } => {
                let n = find_mut(root, id).ok_or_else(|| format!("missing node: {id}"))?;
                if n.role != "input" {
                    return Err(format!("not an input: {id}"));
                }
                undo.push(Undo::Value {
                    id: id.clone(),
                    old_value: n.value.clone(),
                    old_sel: n.selection,
                });
                let (b0, b1) = selected_bytes(n);
                let mut insert = String::new();
                for c in text.chars() {
                    if c == '\r' {
                        continue;
                    }
                    if c == '\n' && !n.multiline {
                        continue;
                    }
                    if !c.is_control() || (c == '\n' && n.multiline) {
                        insert.push(c);
                    }
                }
                let mut next = format!("{}{}{}", &n.value[..b0], insert, &n.value[b1..]);
                let cap = max_input_chars(n);
                if char_len(&next) > cap {
                    let end_byte = char_to_byte(&next, cap);
                    next.truncate(end_byte);
                }
                let caret_byte = (b0 + insert.len())
                    .min(char_to_byte(&next, cap))
                    .min(next.len());
                let pos = byte_to_char(&next, caret_byte);
                n.value = next;
                n.selection = Some([pos, pos]);
                let shown = if is_secret(n) {
                    mask_text(&n.value)
                } else {
                    n.value.clone()
                };
                events.push(
                    json!({"type": "change", "id": id, "value": shown, "selection": [pos, pos]}),
                );
            }
            PatchOp::SetScroll { id, offset } => {
                let w = root.bounds[2];
                let h = root.bounds[3];
                layout(root, 0.0, 0.0, w.max(1.0), h.max(1.0), 1.0);
                let n = find_mut(root, id).ok_or_else(|| format!("missing node: {id}"))?;
                if n.role != "scroll" {
                    return Err(format!("not a scroll container: {id}"));
                }
                undo.push(Undo::Scroll {
                    id: id.clone(),
                    old: n.scroll_y,
                });
                n.scroll_y = offset.clamp(0.0, n.scroll_max);
                let off = n.scroll_y;
                events.push(json!({"type": "scroll", "id": id, "offset": round1(off)}));
            }
            PatchOp::ScrollBy { id, delta } => {
                let w = root.bounds[2];
                let h = root.bounds[3];
                layout(root, 0.0, 0.0, w.max(1.0), h.max(1.0), 1.0);
                let n = find_mut(root, id).ok_or_else(|| format!("missing node: {id}"))?;
                if n.role != "scroll" {
                    return Err(format!("not a scroll container: {id}"));
                }
                undo.push(Undo::Scroll {
                    id: id.clone(),
                    old: n.scroll_y,
                });
                n.scroll_y = (n.scroll_y + delta).clamp(0.0, n.scroll_max);
                let off = n.scroll_y;
                events.push(json!({"type": "scroll", "id": id, "offset": round1(off)}));
            }
            PatchOp::EnsureVisible { id } => {
                let w = root.bounds[2];
                let h = root.bounds[3];
                // Force a full pass: the target may sit in a culled subtree.
                layout_all(root, 0.0, 0.0, w.max(1.0), h.max(1.0), 1.0);
                find(root, id).ok_or_else(|| format!("missing node: {id}"))?;
                let sid = scroll_ancestor_of(root, id)
                    .ok_or_else(|| format!("no scroll ancestor for: {id}"))?;
                let off = {
                    let s = find(root, &sid).unwrap();
                    let t = find(root, id).unwrap();
                    let top = s.bounds[1] + s.padding;
                    let bottom = s.bounds[1] + s.bounds[3] - s.padding;
                    let t_top = t.bounds[1];
                    let t_bot = t.bounds[1] + t.bounds[3];
                    let mut o = s.scroll_y;
                    if t_top < top {
                        o -= top - t_top;
                    } else if t_bot > bottom {
                        o += t_bot - bottom;
                    }
                    o.clamp(0.0, s.scroll_max)
                };
                {
                    let s = find_mut(root, &sid).unwrap();
                    undo.push(Undo::Scroll {
                        id: sid.clone(),
                        old: s.scroll_y,
                    });
                    s.scroll_y = off;
                }
                events.push(json!({"type": "scroll", "id": sid, "offset": round1(off), "reason": "ensure_visible", "target": id}));
            }
            PatchOp::SetBg { id, bg } => {
                let n = find_mut(root, id).ok_or_else(|| format!("missing node: {id}"))?;
                undo.push(Undo::Bg {
                    id: id.clone(),
                    old: n.bg,
                });
                n.bg = Some(*bg);
            }
            PatchOp::SetEnabled { id, enabled } => {
                let n = find_mut(root, id).ok_or_else(|| format!("missing node: {id}"))?;
                undo.push(Undo::Enabled {
                    id: id.clone(),
                    old: n.enabled,
                });
                n.enabled = *enabled;
            }
            PatchOp::Insert {
                parent,
                index,
                node,
            } => {
                let ids = subtree_ids(node)?;
                for nid in &ids {
                    if find(root, nid).is_some() {
                        return Err(format!("insert would duplicate node id: {nid}"));
                    }
                }
                let p =
                    find_mut(root, parent).ok_or_else(|| format!("missing parent: {parent}"))?;
                let idx = index.unwrap_or(p.children.len()).min(p.children.len());
                p.children.insert(idx, node.as_ref().clone());
                undo.push(Undo::Inserted {
                    id: node.id.clone(),
                });
            }
            PatchOp::Remove { id } => {
                if *id == root.id {
                    return Err(format!("cannot remove node: {id}"));
                }
                let parent =
                    parent_id_of(root, id).ok_or_else(|| format!("cannot remove node: {id}"))?;
                let (index, node) =
                    remove_child_at(root, id).ok_or_else(|| format!("cannot remove node: {id}"))?;
                undo.push(Undo::Removed {
                    parent,
                    index,
                    node: Box::new(node),
                });
            }
            PatchOp::Click { id } => {
                let n = find(root, id).ok_or_else(|| format!("missing node: {id}"))?;
                if !n.enabled {
                    return Err(format!("node disabled: {id}"));
                }
                events.push(json!({"type": "click", "id": id, "label": n.label}));
            }
        }
    }
    Ok(())
}

pub fn default_tree() -> Node {
    Node {
        id: "root".into(),
        role: "column".into(),
        label: String::new(),
        value: String::new(),
        width: None,
        height: None,
        padding: 24.0,
        gap: 12.0,
        bg: Some([0.96, 0.97, 0.99, 1.0]),
        fg: None,
        font_size: 14.0,
        radius: 0.0,
        enabled: true,
        selection: None,
        multiline: false,
        password: false,
        scroll_y: 0.0,
        cull: false,
        tooltip: None,
        image: None,
        spans: Vec::new(),
        wrap: false,
        overlay: false,
        anchor: None,
        drag: None,
        min_width: None,
        max_width: None,
        columns: None,
        bounds: [0.0; 4],
        content_height: 0.0,
        scroll_max: 0.0,
        measured_h: 0.0,
        culled: false,
        children: vec![
            Node {
                id: "title".into(),
                role: "text".into(),
                label: "Hinoki · Rust wgpu + Python".into(),
                font_size: 22.0,
                height: Some(34.0),
                fg: Some([0.08, 0.12, 0.20, 1.0]),
                ..Default::default()
            },
            Node {
                id: "status".into(),
                role: "text".into(),
                label: "UI 即数据。AI 可读写同一棵语义树。".into(),
                font_size: 14.0,
                fg: Some([0.30, 0.36, 0.45, 1.0]),
                ..Default::default()
            },
            Node {
                id: "card".into(),
                role: "column".into(),
                padding: 16.0,
                gap: 10.0,
                bg: Some([1.0, 1.0, 1.0, 1.0]),
                radius: 10.0,
                ..Default::default()
            },
            Node {
                id: "btn_hello".into(),
                role: "button".into(),
                label: "点击我（AI 也可通过 apply_patch 触发）".into(),
                bg: Some([0.13, 0.45, 0.92, 1.0]),
                fg: Some([1.0, 1.0, 1.0, 1.0]),
                radius: 8.0,
                ..Default::default()
            },
        ],
    }
}

impl Default for Node {
    fn default() -> Self {
        Self {
            id: String::new(),
            role: "column".into(),
            label: String::new(),
            value: String::new(),
            width: None,
            height: None,
            padding: 0.0,
            gap: 0.0,
            bg: None,
            fg: None,
            font_size: default_font_size(),
            radius: 0.0,
            enabled: true,
            selection: None,
            multiline: false,
            password: false,
            scroll_y: 0.0,
            cull: false,
            tooltip: None,
            image: None,
            spans: Vec::new(),
            wrap: false,
            overlay: false,
            anchor: None,
            drag: None,
            min_width: None,
            max_width: None,
            columns: None,
            children: Vec::new(),
            bounds: [0.0; 4],
            content_height: 0.0,
            scroll_max: 0.0,
            measured_h: 0.0,
            culled: false,
        }
    }
}

/// Semantic diff between two trees. Output ops can be fed straight into `apply_patch`.
/// Password values are masked (length-preserving) and their ids reported in the
/// second return value so observability consumers know a secret changed without
/// ever receiving it.
pub fn diff_nodes_checked(old: &Node, new: &Node) -> (Vec<Value>, Vec<String>) {
    fn walk(old: &Node, new: &Node, ops: &mut Vec<Value>, redacted: &mut Vec<String>) {
        if old.label != new.label {
            ops.push(json!({"op": "set_label", "id": new.id, "label": new.label}));
        }
        if old.value != new.value {
            if is_secret(new) {
                redacted.push(new.id.clone());
                ops.push(json!({"op": "set_value", "id": new.id, "value": mask_text(&new.value)}));
            } else {
                ops.push(json!({"op": "set_value", "id": new.id, "value": new.value}));
            }
        }
        if old.enabled != new.enabled {
            ops.push(json!({"op": "set_enabled", "id": new.id, "enabled": new.enabled}));
        }
        if old.bg != new.bg {
            if let Some(bg) = new.bg {
                ops.push(json!({"op": "set_bg", "id": new.id, "bg": bg}));
            }
        }
        if (old.scroll_y - new.scroll_y).abs() > 0.01 {
            ops.push(json!({"op": "set_scroll", "id": new.id, "offset": new.scroll_y}));
        }

        let old_by_id: HashMap<&str, &Node> =
            old.children.iter().map(|c| (c.id.as_str(), c)).collect();
        let new_by_id: HashMap<&str, usize> = new
            .children
            .iter()
            .enumerate()
            .map(|(i, c)| (c.id.as_str(), i))
            .collect();

        for c in &old.children {
            if !new_by_id.contains_key(c.id.as_str()) {
                ops.push(json!({"op": "remove", "id": c.id}));
            }
        }
        for (i, c) in new.children.iter().enumerate() {
            match old_by_id.get(c.id.as_str()) {
                Some(oc) => walk(oc, c, ops, redacted),
                None => {
                    if contains_secret(c) {
                        collect_secret_ids(c, redacted);
                        ops.push(json!({"op": "insert", "parent": new.id, "index": i,
                                        "node": redacted_tree_value(c)}));
                    } else {
                        ops.push(json!({"op": "insert", "parent": new.id, "index": i, "node": c}));
                    }
                }
            }
        }
    }
    let mut ops = Vec::new();
    let mut redacted = Vec::new();
    walk(old, new, &mut ops, &mut redacted);
    (ops, redacted)
}

pub fn diff_nodes(old: &Node, new: &Node) -> Vec<Value> {
    diff_nodes_checked(old, new).0
}

fn estimate_tokens(v: &Value) -> usize {
    serde_json::to_string(v)
        .map(|s| s.len().div_ceil(3))
        .unwrap_or(0)
}

fn priority(n: &Node) -> u8 {
    if interactive(&n.role) {
        0
    } else if !n.children.is_empty() || !n.label.is_empty() || !n.value.is_empty() {
        1
    } else {
        2
    }
}

fn build_budget(
    node: &Node,
    depth: usize,
    max_tokens: usize,
    max_depth: usize,
    truncated: &mut bool,
) -> Value {
    let [x, y, w, h] = node.bounds;
    let shown = if is_secret(node) {
        mask_text(&node.value)
    } else {
        node.value.clone()
    };
    let mut out = json!({
        "id": node.id,
        "role": node.role,
        "label": node.label,
        "value": shown,
        "enabled": node.enabled,
        "bounds": [round1(x), round1(y), round1(w), round1(h)],
    });
    if depth >= max_depth {
        if !node.children.is_empty() {
            *truncated = true;
        }
        return out;
    }
    let mut used = estimate_tokens(&out);
    let mut ordered: Vec<&Node> = node.children.iter().collect();
    ordered.sort_by_key(|a| priority(a));
    let mut kids = Vec::new();
    for c in ordered {
        let remaining = max_tokens.saturating_sub(used);
        if remaining == 0 {
            *truncated = true;
            break;
        }
        let child = build_budget(c, depth + 1, remaining, max_depth, truncated);
        let cost = estimate_tokens(&child);
        if used + cost > max_tokens {
            *truncated = true;
            break;
        }
        used += cost;
        kids.push(child);
    }
    if !kids.is_empty() {
        out["children"] = Value::Array(kids);
    }
    out
}

/// Token-budgeted semantic view for AI context windows. Interactive nodes are kept first.
pub fn budget_tree(node: &Node, max_tokens: usize, max_depth: usize) -> (Value, usize, bool) {
    let mut truncated = false;
    let view = build_budget(node, 0, max_tokens, max_depth, &mut truncated);
    let est = estimate_tokens(&view);
    (view, est, truncated)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree() -> Node {
        Node {
            id: "root".into(),
            role: "column".into(),
            padding: 10.0,
            gap: 5.0,
            children: vec![
                Node {
                    id: "a".into(),
                    role: "button".into(),
                    label: "A".into(),
                    height: Some(30.0),
                    ..Default::default()
                },
                Node {
                    id: "b".into(),
                    role: "input".into(),
                    value: "洛橙abc".into(),
                    ..Default::default()
                },
                Node {
                    id: "s".into(),
                    role: "scroll".into(),
                    height: Some(60.0),
                    gap: 2.0,
                    children: (0..10)
                        .map(|i| Node {
                            id: format!("i{i}"),
                            role: "button".into(),
                            height: Some(20.0),
                            ..Default::default()
                        })
                        .collect(),
                    ..Default::default()
                },
            ],
            ..Default::default()
        }
    }

    #[test]
    fn char_byte_roundtrip() {
        let s = "a洛👨‍👩‍👧z";
        for i in 0..=char_len(s) {
            let b = char_to_byte(s, i);
            assert_eq!(byte_to_char(s, b), i);
        }
        assert_eq!(char_to_byte(s, 999), s.len());
        assert_eq!(
            byte_to_char("洛", 2),
            0,
            "mid-codepoint floors to a boundary"
        );
    }

    #[test]
    fn line_mapping_roundtrip() {
        let s = "第一行\nsecond\n\n四";
        for i in 0..=char_len(s) {
            let (l, c) = char_to_line_col(s, i);
            assert_eq!(line_col_to_char(s, l, c), i, "char {i} -> ({l},{c})");
        }
    }

    #[test]
    fn selection_helpers() {
        let mut n = Node {
            role: "input".into(),
            value: "a洛橙b".into(),
            ..Default::default()
        };
        assert_eq!(effective_sel(&n), [4, 4]);
        n.selection = Some([1, 3]);
        assert_eq!(selected_bytes(&n), (1, 7));
        n.selection = Some([99, 0]);
        assert_eq!(
            effective_sel(&n),
            [4, 0],
            "selection clamps to value length"
        );
    }

    #[test]
    fn patch_rollback_restores_tree() {
        let mut t = tree();
        let before = serde_json::to_value(&t).unwrap();
        let ops = vec![
            PatchOp::SetLabel {
                id: "a".into(),
                label: "changed".into(),
            },
            PatchOp::SetValue {
                id: "b".into(),
                value: "new".into(),
            },
            PatchOp::SetLabel {
                id: "ghost".into(),
                label: "x".into(),
            },
        ];
        let mut evs = Vec::new();
        assert!(apply_ops(&mut t, &ops, &mut evs).is_err());
        assert!(
            evs.is_empty(),
            "events of a rolled-back patch must be discarded"
        );
        assert_eq!(before, serde_json::to_value(&t).unwrap());
    }

    #[test]
    fn patch_structural_rollback() {
        let mut t = tree();
        let before = serde_json::to_value(&t).unwrap();
        let ops = vec![
            PatchOp::Remove { id: "a".into() },
            PatchOp::Insert {
                parent: "root".into(),
                index: Some(0),
                node: Box::new(Node {
                    id: "new".into(),
                    role: "text".into(),
                    ..Default::default()
                }),
            },
            PatchOp::SetLabel {
                id: "ghost".into(),
                label: "x".into(),
            },
        ];
        let mut evs = Vec::new();
        assert!(apply_ops(&mut t, &ops, &mut evs).is_err());
        assert_eq!(
            before,
            serde_json::to_value(&t).unwrap(),
            "remove/insert must be undone too"
        );
    }

    #[test]
    fn grid_measure_and_layout() {
        let mut n = Node {
            id: "g".into(),
            role: "column".into(),
            columns: Some(2),
            gap: 4.0,
            children: (0..3)
                .map(|i| Node {
                    id: format!("c{i}"),
                    role: "text".into(),
                    height: Some(10.0 + i as f32),
                    ..Default::default()
                })
                .collect(),
            ..Default::default()
        };
        let h = measure(&mut n, 1.0, 200.0);
        assert_eq!(h, 11.0 + 4.0 + 12.0);
        layout(&mut n, 0.0, 0.0, 200.0, h, 1.0);
        assert_eq!(n.children[0].bounds[1], n.children[1].bounds[1]);
        assert!(n.children[2].bounds[1] > n.children[0].bounds[1]);
    }

    #[test]
    fn wrap_row_measure() {
        let mut r = Node {
            id: "r".into(),
            role: "row".into(),
            wrap: true,
            gap: 4.0,
            children: (0..5)
                .map(|i| Node {
                    id: format!("t{i}"),
                    role: "button".into(),
                    width: Some(60.0),
                    height: Some(24.0),
                    ..Default::default()
                })
                .collect(),
            ..Default::default()
        };
        // 3 x 60 + gaps fit in 200; 5 children -> 2 lines
        assert_eq!(measure(&mut r, 1.0, 200.0), 24.0 * 2.0 + 4.0);
    }

    #[test]
    fn scroll_clamp_and_geometry() {
        let mut t = tree();
        layout(&mut t, 0.0, 0.0, 300.0, 200.0, 1.0);
        let s = find(&t, "s").unwrap();
        // content = 10*20 + 9*2 = 218; inner h = 60 -> max 158
        assert!((s.scroll_max - 158.0).abs() < 0.1, "{}", s.scroll_max);
        assert!(scrollbar_geometry(s).is_some());
    }

    #[test]
    fn hit_test_respects_scroll_clip() {
        let mut t = tree();
        layout(&mut t, 0.0, 0.0, 300.0, 200.0, 1.0);
        let s = find(&t, "s").unwrap().bounds;
        assert!(hit_test(&t, s[0] + 5.0, s[1] + 1.0).is_some());
        assert_eq!(hit_test(&t, s[0] + 5.0, s[1] + s[3] + 5.0).unwrap(), "root");
    }

    #[test]
    fn diff_roundtrip() {
        let mut old = tree();
        let mut new = tree();
        find_mut(&mut new, "a").unwrap().label = "A2".into();
        find_mut(&mut new, "b").unwrap().value = "新".into();
        let ops = diff_nodes(&old, &new);
        let req: PatchRequest =
            serde_json::from_value(serde_json::json!({"tx": "d", "ops": ops})).unwrap();
        let mut evs = Vec::new();
        apply_ops(&mut old, &req.ops, &mut evs).unwrap();
        assert_eq!(semantic_tree(&old, false), semantic_tree(&new, false));
    }

    #[test]
    fn wrapped_text_and_multiline_input_grow_with_soft_wrap() {
        // Wrapped text node: auto height follows soft-wrapped line count.
        let mut t = Node {
            id: "t".into(),
            role: "text".into(),
            wrap: true,
            font_size: 14.0,
            label: "word ".repeat(40),
            ..Default::default()
        };
        let wide = measure(&mut t, 1.0, 900.0);
        let narrow = measure(&mut t, 1.0, 120.0);
        assert!(wide >= 18.0 && narrow > wide, "wide={wide} narrow={narrow}");
        layout(&mut t, 0.0, 0.0, 120.0, narrow, 1.0);
        assert!(
            (t.bounds[3] - narrow).abs() < 0.01,
            "layout uses measured height"
        );

        // Without wrap the text node keeps a single line height.
        let mut plain = Node {
            id: "p".into(),
            role: "text".into(),
            font_size: 14.0,
            label: "word ".repeat(40),
            ..Default::default()
        };
        assert_eq!(
            measure(&mut plain, 1.0, 120.0),
            measure(&mut plain, 1.0, 900.0)
        );

        // Multiline input: hard newlines and long soft-wrapped lines both add height.
        let mut m = Node {
            id: "m".into(),
            role: "input".into(),
            multiline: true,
            font_size: 14.0,
            value: "x".repeat(80),
            ..Default::default()
        };
        let h_wide = measure(&mut m, 1.0, 1200.0);
        let h_narrow = measure(&mut m, 1.0, 120.0);
        assert_eq!(h_wide, 34.0, "single visual line clamps to the min height");
        assert!(
            h_narrow > h_wide,
            "soft wrap adds lines: {h_narrow} vs {h_wide}"
        );
        m.value = "one\ntwo\nthree".into();
        let two_newlines = measure(&mut m, 1.0, 1200.0);
        assert!(
            (two_newlines - (3.0 * 19.0 + 12.0)).abs() < 0.01,
            "{two_newlines}"
        );
    }

    #[test]
    fn budget_tree_prioritizes_interactive() {
        let mut t = Node {
            id: "root".into(),
            role: "column".into(),
            ..Default::default()
        };
        for i in 0..20 {
            t.children.push(Node {
                id: format!("t{i}"),
                role: "text".into(),
                label: "some label text".into(),
                ..Default::default()
            });
        }
        t.children.push(Node {
            id: "inp".into(),
            role: "input".into(),
            value: "v".into(),
            ..Default::default()
        });
        let (view, _est, truncated) = budget_tree(&t, 300, 6);
        let ids: Vec<String> = view["children"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| c["id"].as_str().unwrap().to_owned())
            .collect();
        assert!(
            ids.contains(&"inp".to_owned()),
            "interactive node kept first: {ids:?}"
        );
        assert!(truncated);
    }

    #[test]
    fn validate_tree_rejects_empty_and_duplicate_ids() {
        let ok = Node {
            id: "root".into(),
            role: "column".into(),
            children: vec![Node {
                id: "a".into(),
                role: "text".into(),
                ..Default::default()
            }],
            ..Default::default()
        };
        assert!(validate_tree(&ok).is_ok());
        let dup = Node {
            id: "root".into(),
            role: "column".into(),
            children: vec![
                Node {
                    id: "a".into(),
                    role: "text".into(),
                    ..Default::default()
                },
                Node {
                    id: "a".into(),
                    role: "button".into(),
                    ..Default::default()
                },
            ],
            ..Default::default()
        };
        assert!(validate_tree(&dup).unwrap_err().contains("duplicate"));
        let empty = Node {
            id: "root".into(),
            role: "column".into(),
            children: vec![Node {
                id: String::new(),
                role: "text".into(),
                ..Default::default()
            }],
            ..Default::default()
        };
        assert!(validate_tree(&empty).unwrap_err().contains("empty"));
    }

    #[test]
    fn insert_rejects_duplicate_ids_and_rolls_back() {
        let mut t = tree();
        let before = serde_json::to_value(&t).unwrap();
        let ops = vec![
            PatchOp::SetLabel {
                id: "a".into(),
                label: "changed".into(),
            },
            PatchOp::Insert {
                parent: "root".into(),
                index: Some(0),
                node: Box::new(Node {
                    id: "s".into(),
                    role: "text".into(),
                    ..Default::default()
                }),
            },
        ];
        let mut evs = Vec::new();
        let err = apply_ops(&mut t, &ops, &mut evs).unwrap_err();
        assert!(err.contains("duplicate"), "{err}");
        assert_eq!(
            before,
            serde_json::to_value(&t).unwrap(),
            "earlier ops must roll back"
        );
        assert!(evs.is_empty());
        // duplicate ids inside the inserted subtree are rejected too
        let ops = vec![PatchOp::Insert {
            parent: "root".into(),
            index: None,
            node: Box::new(Node {
                id: "x".into(),
                role: "column".into(),
                children: vec![
                    Node {
                        id: "y".into(),
                        role: "text".into(),
                        ..Default::default()
                    },
                    Node {
                        id: "y".into(),
                        role: "text".into(),
                        ..Default::default()
                    },
                ],
                ..Default::default()
            }),
        }];
        let mut evs = Vec::new();
        assert!(apply_ops(&mut t, &ops, &mut evs)
            .unwrap_err()
            .contains("duplicate"));
        assert_eq!(before, serde_json::to_value(&t).unwrap());
    }

    #[test]
    fn patch_op_limit_is_enforced() {
        let mut t = tree();
        let mut evs = Vec::new();
        let ops = vec![
            PatchOp::SetLabel {
                id: "a".into(),
                label: "x".into()
            };
            MAX_PATCH_OPS + 1
        ];
        assert!(apply_ops(&mut t, &ops, &mut evs)
            .unwrap_err()
            .contains("too many"));
        assert_eq!(find(&t, "a").unwrap().label, "A");
    }

    #[test]
    fn password_values_stay_masked_in_events_and_views() {
        let mut t = Node {
            id: "root".into(),
            role: "column".into(),
            children: vec![
                Node {
                    id: "pin".into(),
                    role: "input".into(),
                    password: true,
                    value: "1234".into(),
                    ..Default::default()
                },
                Node {
                    id: "name".into(),
                    role: "input".into(),
                    value: "ab".into(),
                    ..Default::default()
                },
            ],
            ..Default::default()
        };
        let ops = vec![
            PatchOp::SetValue {
                id: "name".into(),
                value: "xy".into(),
            },
            PatchOp::SetValue {
                id: "pin".into(),
                value: "12345".into(),
            },
            PatchOp::ReplaceSelection {
                id: "pin".into(),
                text: "9".into(),
            },
        ];
        let mut evs = Vec::new();
        apply_ops(&mut t, &ops, &mut evs).unwrap();
        let ev_json = serde_json::to_string(&evs).unwrap();
        assert!(
            !ev_json.contains("12345") && !ev_json.contains("123459"),
            "{ev_json}"
        );
        assert_eq!(evs[0]["value"], "xy", "non-secret field stays readable");
        assert_eq!(evs[1]["value"], "•••••");
        assert_eq!(evs[2]["value"], "••••••");
        assert_eq!(
            find(&t, "pin").unwrap().value,
            "123459",
            "real value must still edit"
        );

        let (view, _, _) = budget_tree(&t, 600, 6);
        let budget = serde_json::to_string(&view).unwrap();
        assert!(
            !budget.contains("123459") && budget.contains("••••••"),
            "{budget}"
        );
        assert!(!serde_json::to_string(&semantic_tree(&t, false))
            .unwrap()
            .contains("123459"));
        assert!(!serde_json::to_string(&redacted_tree(&t))
            .unwrap()
            .contains("123459"));

        let req = PatchRequest { tx: None, ops };
        let rp = serde_json::to_string(&redacted_patch(&t, &req)).unwrap();
        assert!(
            !rp.contains("12345") && !rp.contains("\"text\":\"9\""),
            "{rp}"
        );
        assert!(
            rp.contains("•••••") && rp.contains("\"text\":\"•\""),
            "{rp}"
        );
        let req2 = PatchRequest {
            tx: None,
            ops: vec![PatchOp::SetValue {
                id: "name".into(),
                value: "xy".into(),
            }],
        };
        assert!(serde_json::to_string(&redacted_patch(&t, &req2))
            .unwrap()
            .contains("\"value\":\"xy\""));
    }

    #[test]
    fn diff_masks_password_values_and_reports_redacted_ids() {
        let mut old = tree();
        old.children.push(Node {
            id: "pin".into(),
            role: "input".into(),
            password: true,
            value: "1234".into(),
            ..Default::default()
        });
        let mut new = old.clone();
        find_mut(&mut new, "pin").unwrap().value = "56789".into();
        find_mut(&mut new, "a").unwrap().label = "A2".into();
        let (ops, redacted) = diff_nodes_checked(&old, &new);
        assert_eq!(redacted, vec!["pin".to_string()]);
        let out = serde_json::to_string(&ops).unwrap();
        assert!(!out.contains("56789") && out.contains("•••••"), "{out}");
        assert!(out.contains("A2"));
        // The payload still applies and lands on the same visible semantic state.
        let req: PatchRequest =
            serde_json::from_value(serde_json::json!({"tx": "d", "ops": ops})).unwrap();
        let mut applied = old.clone();
        let mut evs = Vec::new();
        apply_ops(&mut applied, &req.ops, &mut evs).unwrap();
        assert_eq!(find(&applied, "pin").unwrap().value, "•••••");
        assert_eq!(semantic_tree(&applied, false), semantic_tree(&new, false));
        // Inserting a subtree with a password masks the embedded value too.
        let mut with_new = old.clone();
        with_new.children.push(Node {
            id: "wrap".into(),
            role: "column".into(),
            children: vec![Node {
                id: "pin2".into(),
                role: "input".into(),
                password: true,
                value: "s3cret".into(),
                ..Default::default()
            }],
            ..Default::default()
        });
        let (ops, redacted) = diff_nodes_checked(&old, &with_new);
        assert_eq!(redacted, vec!["pin2".to_string()]);
        let out = serde_json::to_string(&ops).unwrap();
        assert!(!out.contains("s3cret") && out.contains("••••••"), "{out}");
    }
}
