//! Keyboard editing: undo/redo snapshots, Tab focus traversal, and the single
//! `handle_edit_key` entry shared by the winit window and headless scripts.

use super::*;

/// Pre-edit state of one input, for undo/redo.
#[derive(Clone)]
pub struct EditSnapshot {
    pub id: String,
    pub value: String,
    pub selection: Option<[usize; 2]>,
}

/// Record the pre-edit state of an input for Ctrl+Z (and clear redo).
pub(super) fn push_undo(state: &AppState, id: &str, value: &str, selection: Option<[usize; 2]>) {
    let mut undo = state.undo.lock().unwrap();
    if undo.len() >= 200 {
        undo.remove(0);
    }
    undo.push(EditSnapshot {
        id: id.to_owned(),
        value: value.to_owned(),
        selection,
    });
    state.redo.lock().unwrap().clear();
}

fn restore_snapshot(state: &AppState, e: EditSnapshot, to: &Mutex<Vec<EditSnapshot>>) {
    if let Some((v, s)) = {
        let tree = state.tree.read().unwrap();
        find(&tree, &e.id).map(|n| (n.value.clone(), n.selection))
    } {
        to.lock().unwrap().push(EditSnapshot {
            id: e.id.clone(),
            value: v,
            selection: s,
        });
    }
    let sel = e.selection.unwrap_or_else(|| {
        let l = char_len(&e.value);
        [l, l]
    });
    let req = PatchRequest {
        tx: Some("undo".into()),
        ops: vec![PatchOp::SetText {
            id: e.id,
            value: e.value,
            selection: Some(sel),
        }],
    };
    let _ = commit_patch(state, &req);
}

fn do_undo(state: &AppState, window: Option<&Window>) {
    let entry = state.undo.lock().unwrap().pop();
    if let Some(e) = entry {
        restore_snapshot(state, e, &state.redo);
    }
    sync_ime(state, window);
}

fn do_redo(state: &AppState, window: Option<&Window>) {
    let entry = state.redo.lock().unwrap().pop();
    if let Some(e) = entry {
        restore_snapshot(state, e, &state.undo);
    }
    sync_ime(state, window);
}

/// Unified keyboard/text editing entry. Both winit `KeyboardInput` and Python `edit_key`
/// call this; every mutation is committed atomically through `commit_patch`.
/// Enabled interactive nodes in tree order, skipping culled subtrees (Tab order).
fn collect_interactive(node: &Node, out: &mut Vec<String>) {
    if node.culled {
        return;
    }
    if node.enabled
        && matches!(
            node.role.as_str(),
            "button" | "input" | "checkbox" | "slider" | "radio" | "link" | "switch" | "tab"
        )
    {
        out.push(node.id.clone());
    }
    for c in &node.children {
        collect_interactive(c, out);
    }
}

/// Move focus to the next/previous interactive node (Tab / Shift+Tab), wrapping.
fn tab_focus(state: &AppState, back: bool, window: Option<&Window>) -> bool {
    let mut order = Vec::new();
    {
        let tree = state.tree.read().unwrap();
        collect_interactive(&tree, &mut order);
    }
    if order.is_empty() {
        return false;
    }
    let cur = state.focus.lock().unwrap().clone();
    let idx = cur
        .as_deref()
        .and_then(|c| order.iter().position(|id| id == c));
    let next = match (idx, back) {
        (None, false) => 0,
        (None, true) => order.len() - 1,
        (Some(i), false) => (i + 1) % order.len(),
        (Some(i), true) => (i + order.len() - 1) % order.len(),
    };
    set_focus_inner(state, Some(order[next].clone()));
    sync_ime(state, window);
    true
}

pub fn handle_edit_key(
    state: &AppState,
    key: &str,
    text: Option<&str>,
    shift: bool,
    ctrl: bool,
    window: Option<&Window>,
) -> bool {
    // Escape is also reported as a key event so in-canvas dialogs (which replace
    // OS message boxes / pickers) can cancel without polling focus state.
    if key.eq_ignore_ascii_case("escape") {
        let id = state.focus.lock().unwrap().clone();
        state.push_event(json!({"type": "key", "key": "escape", "id": id}));
        state.notify();
    }
    // Tab is global focus traversal, independent of the focused input.
    if key.eq_ignore_ascii_case("tab") {
        tab_focus(state, shift, window);
        return true;
    }
    let Some(id) = state.focus.lock().unwrap().clone() else {
        return false;
    };
    let info = {
        let tree = state.tree.read().unwrap();
        find(&tree, &id).filter(|n| n.enabled).map(|n| {
            (
                n.role.clone(),
                n.value.clone(),
                effective_sel(n),
                n.multiline,
                (n.bounds[2] - 16.0).max(1.0),
                n.font_size,
                n.password,
            )
        })
    };
    let Some((role, value, sel, multiline, text_w, font_size, password)) = info else {
        return false;
    };
    // Focused non-text controls (reached by Tab / Shift+Tab / UIA focus):
    // Enter / Space activate, arrows and Home/End drive sliders, Escape drops
    // focus. Everything funnels into the same `dispatch_action` path as clicks.
    if role != "input" {
        let k = key.to_ascii_lowercase();
        let mut ok = true;
        let mut activated = false;
        match k.as_str() {
            "enter" | "space" => {
                ok = dispatch_action(state, "click", &id, None, None, window);
                activated = true;
            }
            "insert" => {
                if text == Some(" ") {
                    ok = dispatch_action(state, "click", &id, None, None, window);
                    activated = true;
                } else {
                    ok = false;
                }
            }
            "escape" => {
                set_focus_inner(state, None);
                sync_ime(state, window);
            }
            "left" | "down" if role == "slider" => {
                ok = dispatch_action(state, "decrement", &id, None, None, window);
            }
            "right" | "up" if role == "slider" => {
                ok = dispatch_action(state, "increment", &id, None, None, window);
            }
            "home" if role == "slider" => {
                ok = dispatch_action(state, "set_value", &id, Some("0"), None, window);
            }
            "end" if role == "slider" => {
                ok = dispatch_action(state, "set_value", &id, Some("100"), None, window);
            }
            _ => ok = false,
        }
        // Buttons/links clear focus in the generic click path; keyboard activation
        // keeps focus on the control so repeated Space/Enter keeps working.
        if activated
            && ok
            && matches!(role.as_str(), "button" | "link")
            && state.focus.lock().unwrap().is_none()
        {
            set_focus_inner(state, Some(id));
        }
        return ok;
    }
    let [anchor, focus] = sel;
    let (lo, hi) = (anchor.min(focus), anchor.max(focus));
    let len = char_len(&value);
    let k = key.to_ascii_lowercase();

    match k.as_str() {
        "escape" => {
            set_focus_inner(state, None);
            sync_ime(state, window);
            true
        }
        "z" if ctrl => {
            if shift {
                do_redo(state, window)
            } else {
                do_undo(state, window)
            }
            true
        }
        "y" if ctrl => {
            do_redo(state, window);
            true
        }
        "a" if ctrl => {
            let req = PatchRequest {
                tx: Some("select-all".into()),
                ops: vec![PatchOp::SetSelection {
                    id,
                    anchor: 0,
                    focus: len,
                }],
            };
            let _ = commit_patch(state, &req);
            sync_ime(state, window);
            true
        }
        "c" if ctrl => {
            if lo != hi {
                let s: String = value.chars().skip(lo).take(hi - lo).collect();
                clipboard_write(&s);
            }
            true
        }
        "x" if ctrl => {
            if lo != hi {
                let s: String = value.chars().skip(lo).take(hi - lo).collect();
                clipboard_write(&s);
                push_undo(state, &id, &value, Some(sel));
                let next = delete_char_range(&value, lo, hi);
                let req = PatchRequest {
                    tx: Some("cut".into()),
                    ops: vec![PatchOp::SetText {
                        id,
                        value: next,
                        selection: Some([lo, lo]),
                    }],
                };
                let _ = commit_patch(state, &req);
                sync_ime(state, window);
            }
            true
        }
        "v" if ctrl => {
            let clip = clipboard_read();
            if !clip.is_empty() {
                let (next, caret) = insert_at_selection(&value, sel, &clip, multiline);
                push_undo(state, &id, &value, Some(sel));
                let req = PatchRequest {
                    tx: Some("paste".into()),
                    ops: vec![PatchOp::SetText {
                        id,
                        value: next,
                        selection: Some([caret, caret]),
                    }],
                };
                let _ = commit_patch(state, &req);
                sync_ime(state, window);
            }
            true
        }
        "insert" | "space" => {
            if ctrl {
                return false;
            }
            let t = if k == "space" && text.is_none() {
                Some(" ")
            } else {
                text
            };
            if let Some(t) = t {
                let (next, caret) = insert_at_selection(&value, sel, t, multiline);
                if next != value {
                    push_undo(state, &id, &value, Some(sel));
                    let req = PatchRequest {
                        tx: Some("type".into()),
                        ops: vec![PatchOp::SetText {
                            id,
                            value: next,
                            selection: Some([caret, caret]),
                        }],
                    };
                    let _ = commit_patch(state, &req);
                    sync_ime(state, window);
                }
            }
            true
        }
        "backspace" | "delete" => {
            let is_bs = k == "backspace";
            let (next, caret) = if lo != hi {
                (delete_char_range(&value, lo, hi), lo)
            } else if is_bs && focus > 0 {
                let p = prev_grapheme_char(&value, focus);
                (delete_char_range(&value, p, focus), p)
            } else if !is_bs && focus < len {
                let p = next_grapheme_char(&value, focus);
                (delete_char_range(&value, focus, p), focus)
            } else {
                return true;
            };
            push_undo(state, &id, &value, Some(sel));
            let req = PatchRequest {
                tx: Some("key".into()),
                ops: vec![PatchOp::SetText {
                    id,
                    value: next,
                    selection: Some([caret, caret]),
                }],
            };
            let _ = commit_patch(state, &req);
            sync_ime(state, window);
            true
        }
        "enter" => {
            if multiline {
                let (next, caret) = insert_at_selection(&value, sel, "\n", true);
                push_undo(state, &id, &value, Some(sel));
                let req = PatchRequest {
                    tx: Some("key".into()),
                    ops: vec![PatchOp::SetText {
                        id,
                        value: next,
                        selection: Some([caret, caret]),
                    }],
                };
                let _ = commit_patch(state, &req);
            } else {
                let shown = if role == "input" && password {
                    crate::model::mask_text(&value)
                } else {
                    value.clone()
                };
                let ev = json!({"type": "submit", "id": id, "value": shown});
                state.record_trace("event", &ev);
                state.push_event(ev);
                state.notify();
            }
            sync_ime(state, window);
            true
        }
        "left" | "right" | "home" | "end" | "up" | "down" => {
            // Visual (bidi-aware) movement: left/right follow visual order, up/down
            // keep the visual column across wrapped lines, home/end hit visual line
            // ends. Falls back to logical grapheme stepping if shaping fails.
            let vis = |dir: &str| {
                crate::display::visual_caret_move(&value, focus, dir, multiline, text_w, font_size)
            };
            let nf = match k.as_str() {
                "left" => {
                    if !shift && lo != hi {
                        lo
                    } else if ctrl {
                        word_prev_char(&value, focus)
                    } else {
                        vis("left").unwrap_or_else(|| prev_grapheme_char(&value, focus))
                    }
                }
                "right" => {
                    if !shift && lo != hi {
                        hi
                    } else if ctrl {
                        word_next_char(&value, focus)
                    } else {
                        vis("right").unwrap_or_else(|| next_grapheme_char(&value, focus))
                    }
                }
                "home" => {
                    if ctrl {
                        0
                    } else {
                        vis("home").unwrap_or(0)
                    }
                }
                "end" => {
                    if ctrl {
                        len
                    } else {
                        vis("end").unwrap_or(len)
                    }
                }
                "up" if multiline => vis("up").unwrap_or(focus),
                "down" if multiline => vis("down").unwrap_or(focus),
                _ => focus,
            };
            let na = if shift { anchor } else { nf };
            let req = PatchRequest {
                tx: Some("nav".into()),
                ops: vec![PatchOp::SetSelection {
                    id,
                    anchor: na,
                    focus: nf,
                }],
            };
            let _ = commit_patch(state, &req);
            sync_ime(state, window);
            true
        }
        _ => false,
    }
}
