//! IME composition and commit handling, caret placement for the candidate
//! window, and secret masking of password preedit/commit text.

use super::*;

pub(super) fn attach_ime(node: &mut Value, focus_id: &str, ime: &ImeState, secret: bool) {
    let Some(obj) = node.as_object_mut() else {
        return;
    };
    if obj.get("id").and_then(|v| v.as_str()) == Some(focus_id) {
        if obj.get("role").and_then(|v| v.as_str()) == Some("input") {
            let preedit = if secret {
                crate::model::mask_text(&ime.preedit)
            } else {
                ime.preedit.clone()
            };
            obj.insert("preedit".into(), json!(preedit));
            obj.insert("ime_selection".into(), json!(ime.selection));
        }
        return;
    }
    if let Some(children) = obj.get_mut("children").and_then(|v| v.as_array_mut()) {
        for c in children {
            attach_ime(c, focus_id, ime, secret);
        }
    }
}

/// True when the focused node accepts text input.
fn focused_input(state: &AppState) -> Option<([f32; 4], String, f32)> {
    let focus = state.focus.lock().unwrap().clone()?;
    let (w, h) = *state.viewport.read().unwrap();
    let mut tree = state.tree.write().unwrap();
    state.ensure_layout(&mut tree, w, h, 1.0);
    crate::model::find(&tree, &focus)
        .filter(|n| n.role == "input")
        .map(|n| (n.bounds, n.value.clone(), n.font_size))
}

/// Keep OS IME enabled only while an input is focused, and pin the candidate window to the caret.
pub fn sync_ime(state: &AppState, window: Option<&Window>) {
    let Some(window) = window else { return };
    let input = focused_input(state);
    let allowed = input.is_some();
    let ime_snapshot = {
        let mut ime = state.ime.lock().unwrap();
        if !allowed {
            ime.active = false;
            ime.clear_preedit();
        }
        (ime.active, ime.preedit.clone())
    };
    let prev = state.ime_allowed.swap(allowed, Ordering::SeqCst);
    if allowed != prev {
        window.set_ime_allowed(allowed);
    }
    if allowed {
        if let Some(([x, y, bw, bh], value, font_size)) = input {
            let caret_char = focused_caret_char(state);
            let prefix: String = value.chars().take(caret_char).collect();
            let text = format!("{}{}", prefix, ime_snapshot.1);
            let width: f32 = text
                .chars()
                .map(|c| {
                    if c.is_ascii() {
                        font_size * 0.56
                    } else {
                        font_size
                    }
                })
                .sum::<f32>()
                + 10.0;
            let cx = x + width.min((bw - 12.0).max(0.0));
            window.set_ime_cursor_area(
                LogicalPosition::new(cx, y + bh),
                LogicalSize::new(1.0, font_size * 1.4),
            );
        }
    }
}

fn focused_caret_char(state: &AppState) -> usize {
    let Some(id) = state.focus.lock().unwrap().clone() else {
        return 0;
    };
    find(&state.tree.read().unwrap(), &id)
        .map(effective_sel)
        .map(|s| s[1])
        .unwrap_or(0)
}

/// Insert committed IME text into the focused input at the current selection.
pub fn commit_ime_text(state: &AppState, s: &str) -> (String, bool) {
    let focus = state.focus.lock().unwrap().clone();
    let Some(id) = focus else {
        return (String::new(), false);
    };
    let is_input = find(&state.tree.read().unwrap(), &id)
        .map(|n| n.role == "input")
        .unwrap_or(false);
    if !is_input {
        return (String::new(), false);
    }
    let snap = {
        let tree = state.tree.read().unwrap();
        find(&tree, &id).map(|n| (n.value.clone(), n.selection))
    };
    if let Some((v, sel)) = snap {
        push_undo(state, &id, &v, sel);
    }
    let req = PatchRequest {
        tx: Some("ime-commit".into()),
        ops: vec![PatchOp::ReplaceSelection {
            id: id.clone(),
            text: s.to_owned(),
        }],
    };
    // record=false: handle_ime records an explicit "ime_commit" trace entry instead.
    let _ = commit_patch_keyed(state, &req, None, false);
    let value = find(&state.tree.read().unwrap(), &id)
        .map(|n| n.value.clone())
        .unwrap_or_default();
    (value, true)
}

/// True when the focused node is a password input (its text must stay masked in
/// events, trace and views).
fn focused_is_secret(state: &AppState) -> bool {
    let id = state.focus.lock().unwrap().clone();
    let Some(id) = id else { return false };
    let tree = state.tree.read().unwrap();
    find(&tree, &id).is_some_and(crate::model::is_secret)
}

/// Single IME event path shared by the real winit window and headless scripted input.
pub fn handle_ime(state: &AppState, ime: Ime, window: Option<&Window>) {
    let ev = match ime {
        Ime::Enabled => {
            state.ime.lock().unwrap().active = true;
            Some(json!({"type": "ime_enabled"}))
        }
        Ime::Preedit(s, sel) => {
            {
                let mut im = state.ime.lock().unwrap();
                im.preedit = s.clone();
                im.selection = sel;
                im.sanitize();
            }
            let shown = if focused_is_secret(state) {
                crate::model::mask_text(&s)
            } else {
                s
            };
            Some(json!({"type": "ime_preedit", "text": shown}))
        }
        Ime::Commit(s) => {
            let (value, changed) = commit_ime_text(state, &s);
            state.ime.lock().unwrap().clear_preedit();
            let secret = focused_is_secret(state);
            let shown_text = if secret {
                crate::model::mask_text(&s)
            } else {
                s
            };
            let shown_value = if secret {
                crate::model::mask_text(&value)
            } else {
                value
            };
            // Traces carry the masked text; replaying it keeps the same visible
            // (bullet) length without ever storing the secret.
            state.record_trace("ime_commit", &json!({"text": shown_text}));
            Some(json!({"type": "ime_commit", "text": shown_text,
                             "value": shown_value, "changed": changed}))
        }
        Ime::Disabled => {
            {
                let mut im = state.ime.lock().unwrap();
                im.active = false;
                im.clear_preedit();
            }
            Some(json!({"type": "ime_disabled"}))
        }
    };
    if let Some(e) = ev {
        state.record_trace("event", &e);
        state.push_event(e);
    }
    state.notify();
    sync_ime(state, window);
}
