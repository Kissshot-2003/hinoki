//! AccessKit projection of the single semantic tree.
//!
//! `Node.id` -> stable numeric `accesskit::NodeId`; `Node.bounds` -> `Rect`;
//! `TreeUpdate.focus` mirrors `AppState.focus`. Nothing here builds a second
//! model: AI (`dump_tree`), screen readers (UIA) and rendering all read the
//! same `Node` tree.

use std::collections::HashMap;

use accesskit::{
    Action, ActionData, Affine, Node as AxNode, NodeId, Point, Rect, Role, TextDirection,
    TextPosition, TextSelection, Toggled, TreeId, TreeInfo, TreeUpdate,
};

use crate::model::{effective_sel, Node};
use crate::renderer::AppState;

fn role_of(node: &Node, is_root: bool) -> Role {
    match node.role.as_str() {
        "root" => Role::Pane,
        "column" if is_root => Role::Pane,
        "column" => Role::Group,
        "row" => Role::GenericContainer,
        "text" => Role::Label,
        "button" => Role::Button,
        "link" => Role::Link,
        "input" => {
            if node.password {
                Role::PasswordInput
            } else {
                Role::TextInput
            }
        }
        "checkbox" => Role::CheckBox,
        "switch" => Role::Switch,
        "radio" => Role::RadioButton,
        "progress" => Role::ProgressIndicator,
        "spark" => Role::Image,
        "image" => Role::Image,
        "slider" => Role::Slider,
        "scroll" => Role::ScrollView,
        "alert" => Role::Alert,
        "tag" => Role::Label,
        "avatar" => Role::Image,
        "breadcrumb" => Role::Navigation,
        "toolbar" => Role::Toolbar,
        "tablist" => Role::TabList,
        "tab" => Role::Tab,
        "divider" => Role::GenericContainer,
        _ => Role::GenericContainer,
    }
}

fn rect_of(node: &Node) -> Rect {
    let [x, y, w, h] = node.bounds;
    Rect {
        x0: x as f64,
        y0: y as f64,
        x1: (x + w) as f64,
        y1: (y + h) as f64,
    }
}

/// Stable raw numeric id for a node's internal TextRun child.
pub fn text_run_key(input_id: &str) -> String {
    format!("{input_id}\u{1f}text")
}

#[allow(clippy::too_many_arguments)]
fn visit(
    node: &Node,
    is_root: bool,
    in_scroll: bool,
    ids: &mut HashMap<String, u64>,
    rev: &mut HashMap<u64, String>,
    out: &mut Vec<(NodeId, AxNode)>,
    focus: Option<&str>,
    scale: f64,
) -> u64 {
    let raw = match ids.get(&node.id) {
        Some(&v) => v,
        None => {
            let v = (ids.len() as u64) + 1;
            ids.insert(node.id.clone(), v);
            v
        }
    };
    rev.insert(raw, node.id.clone());

    let mut ax = AxNode::new(role_of(node, is_root));
    ax.set_bounds(rect_of(node));
    if is_root {
        ax.set_transform(Affine::scale(scale));
    }
    if !node.enabled {
        ax.set_disabled();
    }
    if !node.label.is_empty() {
        ax.set_label(&node.label);
    }
    if in_scroll && node.role != "scroll" {
        ax.add_action(Action::ScrollIntoView);
    }

    let next_in_scroll = in_scroll || node.role == "scroll";
    let mut children = Vec::with_capacity(node.children.len() + 1);
    // Culled subtrees have stale descendant bounds; keep the node, prune below it.
    if !node.culled {
        for c in &node.children {
            if c.role == "divider" {
                continue;
            }
            children.push(NodeId(visit(
                c,
                false,
                next_in_scroll,
                ids,
                rev,
                out,
                focus,
                scale,
            )));
        }
    }

    match node.role.as_str() {
        "text" => {
            let value = if !node.label.is_empty() {
                &node.label
            } else {
                &node.value
            };
            if !value.is_empty() {
                ax.set_value(value);
            }
        }
        "tab" => {
            ax.set_selected(node.value == "1");
            if node.enabled {
                ax.add_action(Action::Click);
                ax.add_action(Action::Focus);
            }
        }
        "button" | "link" if node.enabled => {
            ax.add_action(Action::Click);
            ax.add_action(Action::Focus);
        }
        "switch" => {
            ax.set_toggled(if node.value == "1" {
                Toggled::True
            } else {
                Toggled::False
            });
            if node.enabled {
                ax.add_action(Action::Click);
                ax.add_action(Action::Focus);
            }
        }
        "input" => {
            // Password fields expose masking characters only (per AccessKit contract).
            let shown = crate::model::shown_value(node);
            ax.set_value(shown.as_ref());
            // UIA TextPattern requires a Role::TextRun child with per-char UTF-8 byte lengths.
            // One entry per Unicode scalar => character_index == our char index.
            let lengths: Vec<u8> = shown.chars().map(|c| c.len_utf8() as u8).collect();
            let tr_key = text_run_key(&node.id);
            let tr_raw = match ids.get(&tr_key) {
                Some(&v) => v,
                None => {
                    let v = (ids.len() as u64) + 1;
                    ids.insert(tr_key.clone(), v);
                    v
                }
            };
            rev.insert(tr_raw, tr_key);
            let mut tr = AxNode::new(Role::TextRun);
            tr.set_value(shown.as_ref());
            tr.set_bounds(rect_of(node));
            tr.set_character_lengths(lengths);
            tr.set_text_direction(TextDirection::LeftToRight);
            out.push((NodeId(tr_raw), tr));
            children.push(NodeId(tr_raw));

            let [a, f] = effective_sel(node);
            ax.set_text_selection(TextSelection {
                anchor: TextPosition {
                    node: NodeId(tr_raw),
                    character_index: a,
                },
                focus: TextPosition {
                    node: NodeId(tr_raw),
                    character_index: f,
                },
            });
            if node.enabled {
                ax.add_action(Action::Focus);
                ax.add_action(Action::SetValue);
                ax.add_action(Action::SetTextSelection);
                ax.add_action(Action::ReplaceSelectedText);
            }
        }
        "checkbox" => {
            ax.set_toggled(if node.value == "1" {
                Toggled::True
            } else {
                Toggled::False
            });
            if node.enabled {
                ax.add_action(Action::Click);
                ax.add_action(Action::Focus);
            }
        }
        "radio" => {
            ax.set_toggled(if node.value == "1" {
                Toggled::True
            } else {
                Toggled::False
            });
            if node.enabled {
                ax.add_action(Action::Click);
                ax.add_action(Action::Focus);
            }
        }
        "progress" => {
            let v = node.value.parse::<f64>().unwrap_or(0.0).clamp(0.0, 100.0);
            ax.set_numeric_value(v);
            ax.set_min_numeric_value(0.0);
            ax.set_max_numeric_value(100.0);
        }
        "slider" => {
            let v = node.value.parse::<f64>().unwrap_or(0.0).clamp(0.0, 100.0);
            ax.set_numeric_value(v);
            ax.set_min_numeric_value(0.0);
            ax.set_max_numeric_value(100.0);
            ax.set_numeric_value_step(1.0);
            if node.enabled {
                ax.add_action(Action::Focus);
                ax.add_action(Action::SetValue);
                ax.add_action(Action::Increment);
                ax.add_action(Action::Decrement);
            }
        }
        "scroll" => {
            ax.set_scroll_y(node.scroll_y as f64);
            ax.set_scroll_y_min(0.0);
            ax.set_scroll_y_max(node.scroll_max as f64);
            ax.add_action(Action::ScrollUp);
            ax.add_action(Action::ScrollDown);
            ax.add_action(Action::SetScrollOffset);
        }
        _ => {}
    }

    if !children.is_empty() {
        ax.set_children(children);
    }
    out.push((NodeId(raw), ax));
    raw
}

/// Build a complete AccessKit update from the current semantic tree.
/// Called only on dirty frames, so idle windows have zero AX overhead.
pub fn build_tree_update(state: &AppState) -> TreeUpdate {
    let (w, h) = *state.viewport.read().unwrap();
    let scale = *state.ax_scale.lock().unwrap();
    let focus = state.focus.lock().unwrap().clone();
    let mut ids = state.ax_ids.lock().unwrap();
    let mut tree = state.tree.write().unwrap();
    state.ensure_layout(&mut tree, w, h, 1.0);

    let mut nodes = Vec::with_capacity(tree.children.len() * 2 + 6);
    let mut rev = HashMap::new();
    let root_raw = visit(
        &tree,
        true,
        false,
        &mut ids,
        &mut rev,
        &mut nodes,
        focus.as_deref(),
        scale,
    );
    let focus_raw = focus
        .as_deref()
        .and_then(|k| ids.get(k).copied())
        .unwrap_or(root_raw);
    *state.ax_rev.lock().unwrap() = rev;
    TreeUpdate {
        nodes,
        tree: Some(TreeInfo::new(NodeId(root_raw))),
        tree_id: TreeId::ROOT,
        focus: NodeId(focus_raw),
    }
}

/// Incremental AX push: only nodes whose projection changed since the last push.
/// AccessKit clients keep the rest of the tree, so typing in a large UI sends one
/// or two nodes instead of rebuilding everything.
pub fn build_incremental_tree_update(state: &AppState) -> TreeUpdate {
    use std::sync::atomic::Ordering;
    let full = build_tree_update(state);
    let TreeUpdate {
        nodes: all_nodes,
        tree,
        tree_id,
        focus,
    } = full;
    let mut last = state.ax_last.lock().unwrap();
    let mut nodes = Vec::new();
    let mut seen = std::collections::HashSet::with_capacity(all_nodes.len());
    for (id, n) in all_nodes {
        seen.insert(id.0);
        let repr = serde_json::to_value(&n).unwrap_or(serde_json::Value::Null);
        if last.get(&id.0) != Some(&repr) {
            last.insert(id.0, repr);
            nodes.push((id, n));
        }
    }
    last.retain(|k, _| seen.contains(k));
    state.ax_sent_total.fetch_add(nodes.len(), Ordering::SeqCst);
    state.ax_sent_last.store(nodes.len(), Ordering::SeqCst);
    TreeUpdate {
        nodes,
        tree,
        tree_id,
        focus,
    }
}

/// JSON view of the AccessKit projection (excluding internal TextRun leaf nodes so it
/// matches the AI semantic tree's id set and bounds one-to-one).
pub fn ax_tree_json(state: &AppState) -> serde_json::Value {
    use serde_json::{json, Value};

    let update = build_tree_update(state);
    let by_id = state.ax_rev.lock().unwrap().clone();
    let mut out = Vec::with_capacity(update.nodes.len());
    for (id, ax) in &update.nodes {
        if ax.role() == Role::TextRun {
            continue;
        }
        let actions: Vec<String> = [
            Action::Click,
            Action::Focus,
            Action::SetValue,
            Action::Increment,
            Action::Decrement,
            Action::SetTextSelection,
            Action::ReplaceSelectedText,
            Action::ScrollUp,
            Action::ScrollDown,
            Action::SetScrollOffset,
            Action::ScrollIntoView,
        ]
        .iter()
        .filter(|a| ax.supports_action(**a))
        .map(|a| format!("{a:?}"))
        .collect();
        out.push(json!({
            "id": by_id.get(&id.0).cloned().unwrap_or_default(),
            "role": format!("{:?}", ax.role()),
            "label": ax.label().unwrap_or(""),
            "value": ax.value().unwrap_or(""),
            "toggled": ax.toggled().map(|t| format!("{t:?}")),
            "selected": ax.is_selected(),
            "numeric_value": ax.numeric_value(),
            "selection": ax.text_selection().map(|t| [t.anchor.character_index, t.focus.character_index]),
            "scroll_y": ax.scroll_y(),
            "scroll_y_max": ax.scroll_y_max(),
            "bounds": ax.bounds().map(|r| {
                let round1 = |v: f64| (v * 10.0).round() / 10.0;
                [round1(r.x0), round1(r.y0), round1(r.x1 - r.x0), round1(r.y1 - r.y0)]
            }),
            "actions": actions,
            "disabled": ax.is_disabled(),
            "focused": update.focus == *id,
        }));
    }
    let _ = Value::Null;
    Value::Array(out)
}

/// Drive the exact same `ActionRequest` path as a Windows UIA client, headlessly.
pub fn simulate_action(
    state: &AppState,
    action: &str,
    id: &str,
    value: Option<String>,
) -> Result<(), String> {
    // Ensure numeric node ids (including internal TextRun ids) are populated.
    let _ = build_tree_update(state);
    let raw = *state
        .ax_ids
        .lock()
        .unwrap()
        .get(id)
        .ok_or_else(|| format!("unknown AX node: {id}"))?;
    let (action, data) = match action {
        "click" => (Action::Click, None),
        "focus" => (Action::Focus, None),
        "set_value" => (
            Action::SetValue,
            value.map(|v| ActionData::Value(v.into_boxed_str())),
        ),
        "replace_selected_text" => (
            Action::ReplaceSelectedText,
            Some(ActionData::Value(
                value.unwrap_or_default().into_boxed_str(),
            )),
        ),
        "increment" => (Action::Increment, None),
        "decrement" => (Action::Decrement, None),
        "scroll_up" => (Action::ScrollUp, None),
        "scroll_down" => (Action::ScrollDown, None),
        "scroll_into_view" => (Action::ScrollIntoView, None),
        "set_scroll_offset" => {
            let y = value
                .as_deref()
                .and_then(|s| s.parse::<f64>().ok())
                .unwrap_or(0.0);
            (
                Action::SetScrollOffset,
                Some(ActionData::SetScrollOffset(Point { x: 0.0, y })),
            )
        }
        "set_text_selection" => {
            let v = value.ok_or("set_text_selection requires 'anchor:focus' value")?;
            let (a, b) = v.split_once(':').ok_or("expected 'anchor:focus'")?;
            let a: usize = a.trim().parse().map_err(|_| "bad anchor")?;
            let b: usize = b.trim().parse().map_err(|_| "bad focus")?;
            let tr_raw = *state
                .ax_ids
                .lock()
                .unwrap()
                .get(&text_run_key(id))
                .ok_or_else(|| format!("{id} has no TextRun"))?;
            (
                Action::SetTextSelection,
                Some(ActionData::SetTextSelection(TextSelection {
                    anchor: TextPosition {
                        node: NodeId(tr_raw),
                        character_index: a,
                    },
                    focus: TextPosition {
                        node: NodeId(tr_raw),
                        character_index: b,
                    },
                })),
            )
        }
        _ => return Err(format!("unknown AX action: {action}")),
    };
    let req = accesskit::ActionRequest {
        action,
        target_tree: TreeId::ROOT,
        target_node: NodeId(raw),
        data,
    };
    crate::renderer::handle_ax_action(state, &req, None);
    Ok(())
}
