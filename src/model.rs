use std::collections::HashMap;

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
                while i > 0 && !self.preedit.is_char_boundary(i) { i -= 1; }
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
    #[serde(default)]
    pub scroll_y: f32,
    /// Scroll containers only: skip layout of off-viewport subtrees (node-level
    /// virtualization). Off-screen children stay in the tree with outer bounds,
    /// their subtree is pruned from semantic/AX/display/hit-test and marked `culled`.
    #[serde(default)]
    pub cull: bool,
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

fn default_font_size() -> f32 { 14.0 }
fn default_true() -> bool { true }

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum PatchOp {
    SetLabel { id: String, label: String },
    SetValue { id: String, value: String },
    SetText { id: String, value: String, selection: Option<[usize; 2]> },
    SetSelection { id: String, anchor: usize, focus: usize },
    ReplaceSelection { id: String, text: String },
    SetScroll { id: String, offset: f32 },
    ScrollBy { id: String, delta: f32 },
    EnsureVisible { id: String },
    SetBg { id: String, bg: [f32; 4] },
    SetEnabled { id: String, enabled: bool },
    Insert { parent: String, index: Option<usize>, node: Node },
    Remove { id: String },
    Click { id: String },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PatchRequest {
    #[serde(default)]
    pub tx: Option<String>,
    #[serde(default)]
    pub ops: Vec<PatchOp>,
}

pub fn find_mut<'a>(node: &'a mut Node, id: &str) -> Option<&'a mut Node> {
    if node.id == id { return Some(node); }
    for c in &mut node.children {
        if let Some(found) = find_mut(c, id) { return Some(found); }
    }
    None
}

pub fn find<'a>(node: &'a Node, id: &str) -> Option<&'a Node> {
    if node.id == id { return Some(node); }
    for c in &node.children {
        if let Some(found) = find(c, id) { return Some(found); }
    }
    None
}

pub fn remove_child(node: &mut Node, id: &str) -> bool {
    if let Some(pos) = node.children.iter().position(|c| c.id == id) {
        node.children.remove(pos);
        return true;
    }
    for c in &mut node.children {
        if remove_child(c, id) { return true; }
    }
    false
}

fn interactive(role: &str) -> bool {
    matches!(role, "button" | "input" | "checkbox" | "slider" | "radio" | "link" | "switch")
}

pub fn char_len(s: &str) -> usize { s.chars().count() }

pub fn max_input_chars(n: &Node) -> usize {
    if n.multiline { 2000 } else { 120 }
}

/// Convert a char index into a UTF-8 byte offset, clamped to `s.len()`.
pub fn char_to_byte(s: &str, idx: usize) -> usize {
    s.char_indices().nth(idx).map(|(b, _)| b).unwrap_or(s.len())
}

/// Convert a byte offset into a char index, flooring to a UTF-8 char boundary.
pub fn byte_to_char(s: &str, byte: usize) -> usize {
    let mut b = byte.min(s.len());
    while b > 0 && !s.is_char_boundary(b) { b -= 1; }
    s[..b].chars().count()
}

/// Byte offset of the start of each logical line (`\n` separated).
pub fn line_starts(s: &str) -> Vec<usize> {
    let mut v = vec![0];
    for (i, b) in s.bytes().enumerate() {
        if b == b'\n' { v.push(i + 1); }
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
    if end > start && s.as_bytes()[end - 1] == b'\n' { end -= 1; }
    let seg = &s[start..end];
    let local = seg.char_indices().nth(target_col).map(|(b, _)| b).unwrap_or(seg.len());
    byte_to_char(s, start + local)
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
    (char_to_byte(&n.value, a.min(f)), char_to_byte(&n.value, a.max(f)))
}

/// Nearest ancestor with role == "scroll" for `target_id` (excluding target itself).
pub fn scroll_ancestor_of(root: &Node, target_id: &str) -> Option<String> {
    fn walk(cur: &Node, target: &str, found_scroll: Option<&str>) -> Option<String> {
        let here = if cur.role == "scroll" { Some(cur.id.as_str()) } else { found_scroll };
        if cur.id == target { return here.filter(|id| *id != target).map(str::to_owned); }
        cur.children.iter().find_map(|c| walk(c, target, here))
    }
    walk(root, target_id, None)
}

fn leaf_height(node: &Node, scale: f32) -> f32 {
    match node.role.as_str() {
        "button" => 36.0 * scale,
        "input" if node.multiline => {
            let lines = node.value.split('\n').count().max(1) as f32;
            (lines * node.font_size * 1.35 + 14.0).max(34.0) * scale
        }
        "input" => 34.0 * scale,
        "checkbox" => 26.0 * scale,
        "slider" => 26.0 * scale,
        "radio" => 26.0 * scale,
        "switch" => 26.0 * scale,
        "text" | "link" => (node.font_size * 1.55).max(18.0 * scale),
        "progress" => 16.0 * scale,
        "divider" => 1.0,
        _ => 0.0,
    }
}

/// Natural height of a subtree in one post-order pass, cached in `node.measured_h`
/// so layout never re-measures the same subtree (was O(n·depth), now O(n)).
fn measure(node: &mut Node, scale: f32) -> f32 {
    // Always measure the subtree first: descendants of a fixed-height parent
    // still need their own measured_h for layout.
    let mut kids_sum = 0.0;
    let mut kids_max = 0.0f32;
    for c in &mut node.children {
        let ch = measure(c, scale);
        kids_sum += ch;
        kids_max = kids_max.max(ch);
    }
    let h = if let Some(h) = node.height {
        h * scale
    } else if node.children.is_empty() {
        leaf_height(node, scale)
    } else {
        let pad = node.padding * scale * 2.0;
        if node.role == "row" {
            kids_max
        } else if let Some(cols) = node.columns.filter(|&c| c > 1) {
            // Grid: rows of `cols`, height = sum of row maxima.
            let cols = cols as usize;
            let rows = node.children.len().div_ceil(cols);
            let body: f32 = node.children.chunks(cols)
                .map(|row| row.iter().map(|c| c.measured_h).fold(0.0, f32::max))
                .sum();
            body + pad + node.gap * scale * rows.saturating_sub(1) as f32
        } else {
            let gap = node.gap * scale * node.children.len().saturating_sub(1) as f32;
            kids_sum + pad + gap
        }
    };
    node.measured_h = h;
    h
}

pub fn layout(node: &mut Node, x: f32, y: f32, w: f32, h: f32, scale: f32) {
    measure(node, scale);
    layout_inner(node, x, y, w, h, scale, false);
}

/// Layout every subtree, ignoring scroll `cull` flags (used by ensure_visible,
/// which needs real bounds of a possibly off-screen target).
pub fn layout_all(node: &mut Node, x: f32, y: f32, w: f32, h: f32, scale: f32) {
    measure(node, scale);
    layout_inner(node, x, y, w, h, scale, true);
}

fn layout_inner(node: &mut Node, x: f32, y: f32, w: f32, h: f32, scale: f32, force_all: bool) {
    node.bounds = [x, y, w, h];
    node.culled = false;
    let pad = node.padding * scale;
    let gap = node.gap * scale;
    let cx = x + pad;
    let cy = y + pad;
    let cw = (w - pad * 2.0).max(0.0);

    if node.children.is_empty() { return; }

    let count = node.children.len();
    let grid_cols = if node.role == "scroll" { None } else { node.columns.filter(|&c| c > 1).map(|c| c as usize) };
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
    if node.role == "row" {
        let fixed: f32 = node.children.iter()
            .filter_map(|c| c.width.map(|v| v * scale))
            .sum();
        let flex_count = node.children.iter().filter(|c| c.width.is_none()).count();
        let mut cur_x = cx;
        for c in &mut node.children {
            let cw_i = match c.width {
                Some(v) => v * scale,
                None if flex_count > 0 => ((cw - fixed - gap * (count - 1) as f32) / flex_count as f32).max(0.0),
                None => cw,
            };
            let ch_i = c.measured_h;
            layout_inner(c, cur_x, cy, cw_i, ch_i, scale, force_all);
            cur_x += cw_i + gap;
        }
    } else if let Some(cols) = grid_cols {
        let cell_w = ((cw - gap * (cols - 1) as f32) / cols as f32).max(0.0);
        let mut cur_y = cy;
        for start in (0..node.children.len()).step_by(cols) {
            let end = (start + cols).min(node.children.len());
            let row_h = node.children[start..end].iter().map(|c| c.measured_h).fold(0.0, f32::max);
            for (j, c) in node.children[start..end].iter_mut().enumerate() {
                let cw_i = c.width.map(|v| v * scale).unwrap_or(cell_w);
                layout_inner(c, cx + j as f32 * (cell_w + gap), cur_y, cw_i, row_h, scale, force_all);
            }
            cur_y += row_h + gap;
        }
    } else {
        let mut cur_y = if node.role == "scroll" { cy - node.scroll_y } else { cy };
        let cull_here = node.role == "scroll" && node.cull && !force_all;
        let iy1 = cy + (h - pad * 2.0).max(0.0);
        for c in &mut node.children {
            let cw_i = c.width.map(|v| v * scale).unwrap_or(cw);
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
    let [nx, ny, nw, nh] = node.bounds;
    if x < nx || y < ny || x > nx + nw || y > ny + nh { return None; }
    // A culled subtree has stale descendant bounds: never descend into it.
    if node.culled { return Some(node.id.clone()); }
    // Scroll containers clip child hit-testing to their inner viewport.
    let child_test_ok = node.role != "scroll" || {
        let p = node.padding;
        x >= nx + p && x <= nx + nw - p && y >= ny + p && y <= ny + nh - p
    };
    if child_test_ok {
        for c in node.children.iter().rev() {
            if let Some(hit) = hit_test(c, x, y) { return Some(hit); }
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
    if node.role != "scroll" || node.scroll_max <= 0.0 { return None; }
    let [x, y, w, h] = node.bounds;
    let tw = 10.0;
    let track_x = x + w - tw - 2.0;
    let track_y = y + 3.0;
    let track_h = (h - 6.0).max(1.0);
    let content = node.content_height.max(1.0);
    let thumb_h = (track_h * track_h / (content + track_h)).max(20.0).min(track_h);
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
    if node.role == "input" {
        out["selection"] = json!(effective_sel(node));
        if node.multiline { out["multiline"] = json!(true); }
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
    let kids: Vec<Value> = node.children.iter()
        .filter(|c| !compact || interactive(&c.role) || !c.label.is_empty() || !c.value.is_empty() || !c.children.is_empty())
        .map(|c| semantic_tree(c, compact))
        .collect();
    if !kids.is_empty() {
        out["children"] = Value::Array(kids);
    }
    out
}

fn round1(v: f32) -> f32 { (v * 10.0).round() / 10.0 }

/// Inverse of one mutating op, replayed in reverse order on failure so a
/// rejected patch leaves the tree exactly as it was (no whole-tree clone).
enum Undo {
    Label { id: String, old: String },
    Value { id: String, old_value: String, old_sel: Option<[usize; 2]> },
    Selection { id: String, old: Option<[usize; 2]> },
    Bg { id: String, old: Option<[f32; 4]> },
    Enabled { id: String, old: bool },
    Scroll { id: String, old: f32 },
    Inserted { id: String },
    Removed { parent: String, index: usize, node: Node },
}

fn parent_id_of(node: &Node, id: &str) -> Option<String> {
    if node.children.iter().any(|c| c.id == id) { return Some(node.id.clone()); }
    node.children.iter().find_map(|c| parent_id_of(c, id))
}

fn remove_child_at(node: &mut Node, id: &str) -> Option<(usize, Node)> {
    if let Some(pos) = node.children.iter().position(|c| c.id == id) {
        return Some((pos, node.children.remove(pos)));
    }
    for c in &mut node.children {
        if let Some(found) = remove_child_at(c, id) { return Some(found); }
    }
    None
}

fn rollback(root: &mut Node, undo: Vec<Undo>) {
    for u in undo.into_iter().rev() {
        match u {
            Undo::Label { id, old } => { if let Some(n) = find_mut(root, &id) { n.label = old; } }
            Undo::Value { id, old_value, old_sel } => {
                if let Some(n) = find_mut(root, &id) { n.value = old_value; n.selection = old_sel; }
            }
            Undo::Selection { id, old } => { if let Some(n) = find_mut(root, &id) { n.selection = old; } }
            Undo::Bg { id, old } => { if let Some(n) = find_mut(root, &id) { n.bg = old; } }
            Undo::Enabled { id, old } => { if let Some(n) = find_mut(root, &id) { n.enabled = old; } }
            Undo::Scroll { id, old } => { if let Some(n) = find_mut(root, &id) { n.scroll_y = old; } }
            Undo::Inserted { id } => { remove_child(root, &id); }
            Undo::Removed { parent, index, node } => {
                if let Some(p) = find_mut(root, &parent) {
                    let idx = index.min(p.children.len());
                    p.children.insert(idx, node);
                }
            }
        }
    }
}

pub fn apply_ops(root: &mut Node, ops: &[PatchOp], events: &mut Vec<Value>) -> Result<(), String> {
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
                undo.push(Undo::Label { id: id.clone(), old: n.label.clone() });
                n.label = label.clone();
            }
            PatchOp::SetValue { id, value } => {
                let n = find_mut(root, id).ok_or_else(|| format!("missing node: {id}"))?;
                undo.push(Undo::Value { id: id.clone(), old_value: n.value.clone(), old_sel: n.selection });
                let cap = max_input_chars(n);
                // Truncate only when over the cap: avoids reallocating every keystroke.
                n.value = if n.role == "input" && char_len(value) > cap {
                    value.chars().take(cap).collect()
                } else {
                    value.clone()
                };
                let end = char_len(&n.value);
                n.selection = Some([end, end]);
                if n.role == "input" {
                    events.push(json!({"type": "change", "id": id, "value": n.value, "selection": [end, end]}));
                } else {
                    events.push(json!({"type": "change", "id": id, "value": n.value}));
                }
            }
            PatchOp::SetText { id, value, selection } => {
                let n = find_mut(root, id).ok_or_else(|| format!("missing node: {id}"))?;
                if n.role != "input" { return Err(format!("not an input: {id}")); }
                undo.push(Undo::Value { id: id.clone(), old_value: n.value.clone(), old_sel: n.selection });
                let cap = max_input_chars(n);
                n.value = if char_len(value) > cap { value.chars().take(cap).collect() } else { value.clone() };
                let len = char_len(&n.value);
                let sel = match selection {
                    Some([a, f]) => [(*a).min(len), (*f).min(len)],
                    None => [len, len],
                };
                n.selection = Some(sel);
                events.push(json!({"type": "change", "id": id, "value": n.value, "selection": sel}));
            }
            PatchOp::SetSelection { id, anchor, focus } => {
                let n = find_mut(root, id).ok_or_else(|| format!("missing node: {id}"))?;
                if n.role != "input" { return Err(format!("not an input: {id}")); }
                undo.push(Undo::Selection { id: id.clone(), old: n.selection });
                let len = char_len(&n.value);
                let sel = [(*anchor).min(len), (*focus).min(len)];
                n.selection = Some(sel);
                events.push(json!({"type": "select", "id": id, "selection": sel}));
            }
            PatchOp::ReplaceSelection { id, text } => {
                let n = find_mut(root, id).ok_or_else(|| format!("missing node: {id}"))?;
                if n.role != "input" { return Err(format!("not an input: {id}")); }
                undo.push(Undo::Value { id: id.clone(), old_value: n.value.clone(), old_sel: n.selection });
                let (b0, b1) = selected_bytes(n);
                let mut insert = String::new();
                for c in text.chars() {
                    if c == '\r' { continue; }
                    if c == '\n' && !n.multiline { continue; }
                    if !c.is_control() || (c == '\n' && n.multiline) { insert.push(c); }
                }
                let mut next = format!("{}{}{}", &n.value[..b0], insert, &n.value[b1..]);
                let cap = max_input_chars(n);
                if char_len(&next) > cap {
                    let end_byte = char_to_byte(&next, cap);
                    next.truncate(end_byte);
                }
                let caret_byte = (b0 + insert.len()).min(char_to_byte(&next, cap)).min(next.len());
                let pos = byte_to_char(&next, caret_byte);
                n.value = next;
                n.selection = Some([pos, pos]);
                events.push(json!({"type": "change", "id": id, "value": n.value, "selection": [pos, pos]}));
            }
            PatchOp::SetScroll { id, offset } => {
                let w = root.bounds[2];
                let h = root.bounds[3];
                layout(root, 0.0, 0.0, w.max(1.0), h.max(1.0), 1.0);
                let n = find_mut(root, id).ok_or_else(|| format!("missing node: {id}"))?;
                if n.role != "scroll" { return Err(format!("not a scroll container: {id}")); }
                undo.push(Undo::Scroll { id: id.clone(), old: n.scroll_y });
                n.scroll_y = offset.clamp(0.0, n.scroll_max);
                let off = n.scroll_y;
                events.push(json!({"type": "scroll", "id": id, "offset": round1(off)}));
            }
            PatchOp::ScrollBy { id, delta } => {
                let w = root.bounds[2];
                let h = root.bounds[3];
                layout(root, 0.0, 0.0, w.max(1.0), h.max(1.0), 1.0);
                let n = find_mut(root, id).ok_or_else(|| format!("missing node: {id}"))?;
                if n.role != "scroll" { return Err(format!("not a scroll container: {id}")); }
                undo.push(Undo::Scroll { id: id.clone(), old: n.scroll_y });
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
                    if t_top < top { o -= top - t_top; }
                    else if t_bot > bottom { o += t_bot - bottom; }
                    o.clamp(0.0, s.scroll_max)
                };
                {
                    let s = find_mut(root, &sid).unwrap();
                    undo.push(Undo::Scroll { id: sid.clone(), old: s.scroll_y });
                    s.scroll_y = off;
                }
                events.push(json!({"type": "scroll", "id": sid, "offset": round1(off), "reason": "ensure_visible", "target": id}));
            }
            PatchOp::SetBg { id, bg } => {
                let n = find_mut(root, id).ok_or_else(|| format!("missing node: {id}"))?;
                undo.push(Undo::Bg { id: id.clone(), old: n.bg });
                n.bg = Some(*bg);
            }
            PatchOp::SetEnabled { id, enabled } => {
                let n = find_mut(root, id).ok_or_else(|| format!("missing node: {id}"))?;
                undo.push(Undo::Enabled { id: id.clone(), old: n.enabled });
                n.enabled = *enabled;
            }
            PatchOp::Insert { parent, index, node } => {
                let p = find_mut(root, parent).ok_or_else(|| format!("missing parent: {parent}"))?;
                let idx = index.unwrap_or(p.children.len()).min(p.children.len());
                p.children.insert(idx, node.clone());
                undo.push(Undo::Inserted { id: node.id.clone() });
            }
            PatchOp::Remove { id } => {
                if *id == root.id {
                    return Err(format!("cannot remove node: {id}"));
                }
                let parent = parent_id_of(root, id).ok_or_else(|| format!("cannot remove node: {id}"))?;
                let (index, node) = remove_child_at(root, id)
                    .ok_or_else(|| format!("cannot remove node: {id}"))?;
                undo.push(Undo::Removed { parent, index, node });
            }
            PatchOp::Click { id } => {
                let n = find(root, id).ok_or_else(|| format!("missing node: {id}"))?;
                if !n.enabled { return Err(format!("node disabled: {id}")); }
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
        width: None, height: None,
        padding: 24.0, gap: 12.0,
        bg: Some([0.96, 0.97, 0.99, 1.0]),
        fg: None,
        font_size: 14.0,
        radius: 0.0,
        enabled: true,
        selection: None,
        multiline: false,
        scroll_y: 0.0,
        cull: false,
        tooltip: None,
        columns: None,
        bounds: [0.0; 4],
        content_height: 0.0,
        scroll_max: 0.0,
        measured_h: 0.0,
        culled: false,
        children: vec![
            Node {
                id: "title".into(), role: "text".into(),
                label: "Vela · Rust wgpu + Python".into(),
                font_size: 22.0, height: Some(34.0),
                fg: Some([0.08, 0.12, 0.20, 1.0]),
                ..Default::default()
            },
            Node {
                id: "status".into(), role: "text".into(),
                label: "UI 即数据。AI 可读写同一棵语义树。".into(),
                font_size: 14.0,
                fg: Some([0.30, 0.36, 0.45, 1.0]),
                ..Default::default()
            },
            Node {
                id: "card".into(), role: "column".into(),
                padding: 16.0, gap: 10.0,
                bg: Some([1.0, 1.0, 1.0, 1.0]),
                radius: 10.0,
                ..Default::default()
            },
            Node {
                id: "btn_hello".into(), role: "button".into(),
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
            id: String::new(), role: "column".into(),
            label: String::new(), value: String::new(),
            width: None, height: None,
            padding: 0.0, gap: 0.0,
            bg: None, fg: None,
            font_size: default_font_size(),
            radius: 0.0, enabled: true,
            selection: None, multiline: false, scroll_y: 0.0, cull: false, tooltip: None, columns: None,
            children: Vec::new(), bounds: [0.0; 4],
            content_height: 0.0, scroll_max: 0.0, measured_h: 0.0, culled: false,
        }
    }
}

/// Semantic diff between two trees. Output ops can be fed straight into `apply_patch`.
pub fn diff_nodes(old: &Node, new: &Node) -> Vec<Value> {
    let mut ops = Vec::new();
    if old.label != new.label {
        ops.push(json!({"op": "set_label", "id": new.id, "label": new.label}));
    }
    if old.value != new.value {
        ops.push(json!({"op": "set_value", "id": new.id, "value": new.value}));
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

    let old_by_id: HashMap<&str, &Node> = old.children.iter().map(|c| (c.id.as_str(), c)).collect();
    let new_by_id: HashMap<&str, usize> = new.children.iter().enumerate().map(|(i, c)| (c.id.as_str(), i)).collect();

    for c in &old.children {
        if !new_by_id.contains_key(c.id.as_str()) {
            ops.push(json!({"op": "remove", "id": c.id}));
        }
    }
    for (i, c) in new.children.iter().enumerate() {
        match old_by_id.get(c.id.as_str()) {
            Some(oc) => ops.extend(diff_nodes(oc, c)),
            None => ops.push(json!({"op": "insert", "parent": new.id, "index": i, "node": c})),
        }
    }
    ops
}

fn estimate_tokens(v: &Value) -> usize {
    serde_json::to_string(v).map(|s| (s.len() + 2) / 3).unwrap_or(0)
}

fn priority(n: &Node) -> u8 {
    if interactive(&n.role) { 0 }
    else if !n.children.is_empty() || !n.label.is_empty() || !n.value.is_empty() { 1 }
    else { 2 }
}

fn build_budget(node: &Node, depth: usize, max_tokens: usize, max_depth: usize, truncated: &mut bool) -> Value {
    let [x, y, w, h] = node.bounds;
    let mut out = json!({
        "id": node.id,
        "role": node.role,
        "label": node.label,
        "value": node.value,
        "enabled": node.enabled,
        "bounds": [round1(x), round1(y), round1(w), round1(h)],
    });
    if depth >= max_depth {
        if !node.children.is_empty() { *truncated = true; }
        return out;
    }
    let mut used = estimate_tokens(&out);
    let mut ordered: Vec<&Node> = node.children.iter().collect();
    ordered.sort_by(|a, b| priority(a).cmp(&priority(b)));
    let mut kids = Vec::new();
    for c in ordered {
        let remaining = max_tokens.saturating_sub(used);
        if remaining == 0 { *truncated = true; break; }
        let child = build_budget(c, depth + 1, remaining, max_depth, truncated);
        let cost = estimate_tokens(&child);
        if used + cost > max_tokens {
            *truncated = true;
            break;
        }
        used += cost;
        kids.push(child);
    }
    if !kids.is_empty() { out["children"] = Value::Array(kids); }
    out
}

/// Token-budgeted semantic view for AI context windows. Interactive nodes are kept first.
pub fn budget_tree(node: &Node, max_tokens: usize, max_depth: usize) -> (Value, usize, bool) {
    let mut truncated = false;
    let view = build_budget(node, 0, max_tokens, max_depth, &mut truncated);
    let est = estimate_tokens(&view);
    (view, est, truncated)
}
