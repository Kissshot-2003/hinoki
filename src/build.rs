//! Typed, chainable builders for [`Node`] trees (the Rust counterpart of the
//! Python `hinoki_api.py` constructors).
//!
//! Every helper only fills [`Node`] fields, so the tree stays the single source
//! of truth shared by the GPU display list, the AI semantic tree and AccessKit.
//!
//! ```
//! use hinoki::prelude::*;
//!
//! let tree = Node::column("root")
//!     .padding(16.0)
//!     .gap(8.0)
//!     .child(Node::text("title", "Counter").font_size(22.0))
//!     .child(
//!         Node::row("actions")
//!             .gap(8.0)
//!             .child(Node::button("inc", "+1").bg(hex_color(0x216EEA)).fg(hex_color(0xFFFFFF)))
//!             .child(Node::checkbox("auto", "Auto", true)),
//!     );
//! assert_eq!(tree.children.len(), 2);
//! ```

use crate::model::{Node, TextSpan};

/// Build an RGBA color from 0–255 channel values.
///
/// `a` is a 0.0–1.0 alpha value (matching the `[f32; 4]` fields on [`Node`]).
pub fn rgba(r: u8, g: u8, b: u8, a: f32) -> [f32; 4] {
    [r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, a]
}

/// Build an opaque RGBA color from a `0xRRGGBB` literal, e.g. `hex_color(0x216EEA)`.
pub fn hex_color(hex: u32) -> [f32; 4] {
    rgba(
        ((hex >> 16) & 0xFF) as u8,
        ((hex >> 8) & 0xFF) as u8,
        (hex & 0xFF) as u8,
        1.0,
    )
}

impl Node {
    /// Create a node with an explicit `id` and `role`.
    ///
    /// `role` selects rendering, layout, AccessKit mapping and interaction.
    /// Common roles have dedicated constructors ([`Node::column`],
    /// [`Node::text`], [`Node::button`], …); unknown roles fall back to a plain
    /// container.
    pub fn new(id: impl Into<String>, role: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            role: role.into(),
            ..Self::default()
        }
    }

    /// Vertical flex container (`role = "column"`).
    pub fn column(id: impl Into<String>) -> Self {
        Self::new(id, "column")
    }

    /// Horizontal flex container (`role = "row"`).
    pub fn row(id: impl Into<String>) -> Self {
        Self::new(id, "row")
    }

    /// Column laid out as a grid of `columns` equal-width cells per row.
    pub fn grid(id: impl Into<String>, columns: u32) -> Self {
        Self::column(id).columns(columns)
    }

    /// Read-only text label (`role = "text"`).
    pub fn text(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self::new(id, "text").label(label)
    }

    /// Push button (`role = "button"`); clicks emit `{"type": "click", "id": …}`.
    pub fn button(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self::new(id, "button").label(label)
    }

    /// Hyperlink-styled text (`role = "link"`); clicks emit a click event.
    pub fn link(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self::new(id, "link").label(label)
    }

    /// Single-line text input (`role = "input"`, `multiline = false`).
    pub fn input(id: impl Into<String>, value: impl Into<String>) -> Self {
        Self::new(id, "input").value(value)
    }

    /// Multiline text area (`role = "input"`, `multiline = true`, height 96).
    pub fn textarea(id: impl Into<String>, value: impl Into<String>) -> Self {
        Self::new(id, "input")
            .value(value)
            .multiline(true)
            .height(96.0)
    }

    /// Masked single-line input (AccessKit `PasswordInput`, bullets in the AI tree).
    pub fn password_input(id: impl Into<String>, value: impl Into<String>) -> Self {
        Self::new(id, "input").value(value).password(true)
    }

    /// Checkbox; the checked state is stored in `value` as `"1"` / `"0"`.
    pub fn checkbox(id: impl Into<String>, label: impl Into<String>, checked: bool) -> Self {
        Self::new(id, "checkbox").label(label).toggled(checked)
    }

    /// Toggle switch (`role = "switch"`); `value` is `"1"` / `"0"`.
    pub fn switch(id: impl Into<String>, label: impl Into<String>, on: bool) -> Self {
        Self::new(id, "switch").label(label).toggled(on)
    }

    /// Radio option (`role = "radio"`); `value` is `"1"` / `"0"`.
    /// Exclusivity within a group is the application's responsibility.
    pub fn radio(id: impl Into<String>, label: impl Into<String>, selected: bool) -> Self {
        Self::new(id, "radio").label(label).toggled(selected)
    }

    /// Slider (`role = "slider"`), value clamped to 0–100.
    pub fn slider(id: impl Into<String>, value: f32) -> Self {
        Self::new(id, "slider").value(format!("{value}"))
    }

    /// Progress bar (`role = "progress"`), value 0–100.
    pub fn progress(id: impl Into<String>, value: f32) -> Self {
        Self::new(id, "progress").value(format!("{value}"))
    }

    /// Scroll container (`role = "scroll"`).
    pub fn scroll(id: impl Into<String>) -> Self {
        Self::new(id, "scroll")
    }

    /// 1px horizontal rule (`role = "divider"`).
    pub fn divider(id: impl Into<String>) -> Self {
        Self::new(id, "divider").height(1.0)
    }

    /// Fixed-height vertical gap.
    pub fn spacer(id: impl Into<String>, height: f32) -> Self {
        Self::column(id).height(height)
    }

    /// Overlay layer child (painted last, wins hit-testing, takes no layout space).
    pub fn overlay_layer(id: impl Into<String>, role: impl Into<String>) -> Self {
        Self::new(id, role).overlay(true)
    }

    // ---- chainable field setters -------------------------------------------

    /// Set the visible text (`label`).
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = label.into();
        self
    }

    /// Set the raw string value (`value`), e.g. input text or `"1"`/`"0"`.
    pub fn value(mut self, value: impl Into<String>) -> Self {
        self.value = value.into();
        self
    }

    /// Set the control state for checkboxes, switches, radios and tabs:
    /// stores `"1"` when true, `"0"` otherwise.
    pub fn toggled(mut self, on: bool) -> Self {
        self.value = if on { "1" } else { "0" }.to_owned();
        self
    }

    /// Attach a hover tooltip.
    pub fn tooltip(mut self, text: impl Into<String>) -> Self {
        self.tooltip = Some(text.into());
        self
    }

    /// Draw a stretched PNG image into this node's bounds.
    pub fn image(mut self, path: impl Into<String>) -> Self {
        self.image = Some(path.into());
        self
    }

    /// Preferred width in logical pixels.
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    /// Preferred height in logical pixels.
    pub fn height(mut self, height: f32) -> Self {
        self.height = Some(height);
        self
    }

    /// Minimum width constraint applied after flex resolution.
    pub fn min_width(mut self, width: f32) -> Self {
        self.min_width = Some(width);
        self
    }

    /// Maximum width constraint applied after flex resolution.
    pub fn max_width(mut self, width: f32) -> Self {
        self.max_width = Some(width);
        self
    }

    /// Inner padding in logical pixels.
    pub fn padding(mut self, padding: f32) -> Self {
        self.padding = padding;
        self
    }

    /// Horizontal padding in logical pixels (falls back to `padding` when unset).
    pub fn padding_x(mut self, padding: f32) -> Self {
        self.padding_x = Some(padding);
        self
    }

    /// Vertical padding in logical pixels (falls back to `padding` when unset).
    pub fn padding_y(mut self, padding: f32) -> Self {
        self.padding_y = Some(padding);
        self
    }

    /// Gap between children in logical pixels.
    pub fn gap(mut self, gap: f32) -> Self {
        self.gap = gap;
        self
    }

    /// Background color (`[r, g, b, a]`, 0.0–1.0 per channel).
    pub fn bg(mut self, color: [f32; 4]) -> Self {
        self.bg = Some(color);
        self
    }

    /// Foreground (text) color (`[r, g, b, a]`).
    pub fn fg(mut self, color: [f32; 4]) -> Self {
        self.fg = Some(color);
        self
    }

    /// Font size in logical pixels.
    pub fn font_size(mut self, size: f32) -> Self {
        self.font_size = size;
        self
    }

    /// Corner radius in logical pixels.
    pub fn radius(mut self, radius: f32) -> Self {
        self.radius = radius;
        self
    }

    /// Enable or disable interaction (`enabled`); disabled nodes reject actions.
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Whether an `input` accepts line breaks.
    pub fn multiline(mut self, multiline: bool) -> Self {
        self.multiline = multiline;
        self
    }

    /// Mask an `input`'s text (bullets in rendering and the AI semantic tree).
    pub fn password(mut self, password: bool) -> Self {
        self.password = password;
        self
    }

    /// Initial vertical scroll offset for a `scroll` container.
    pub fn scroll_y(mut self, offset: f32) -> Self {
        self.scroll_y = offset;
        self
    }

    /// Enable node-level virtualization for a `scroll` container: off-viewport
    /// subtrees skip layout and are pruned from semantics/AX/draw/hit-test.
    pub fn cull(mut self, cull: bool) -> Self {
        self.cull = cull;
        self
    }

    /// Wrap children of a `row` onto new lines when the width is exceeded.
    pub fn wrap(mut self, wrap: bool) -> Self {
        self.wrap = wrap;
        self
    }

    /// Paint in the overlay layer (no layout space, painted last, hit-test first).
    pub fn overlay(mut self, overlay: bool) -> Self {
        self.overlay = overlay;
        self
    }

    /// Explicit `[x, y, w, h]` placement for an overlay node.
    pub fn anchor(mut self, anchor: [f32; 4]) -> Self {
        self.anchor = Some(anchor);
        self
    }

    /// Frameless-window interaction: `"window"` drags the window (double-click
    /// toggles maximize); `"resize:e|w|n|s|ne|nw|se|sw"` resizes that edge.
    pub fn drag(mut self, drag: impl Into<String>) -> Self {
        self.drag = Some(drag.into());
        self
    }

    /// Number of grid columns for a `column` node.
    pub fn columns(mut self, columns: u32) -> Self {
        self.columns = Some(columns);
        self
    }

    /// Append one styled char range to `spans` (rich text).
    pub fn span(mut self, start: usize, end: usize, fg: Option<[f32; 4]>, bold: bool) -> Self {
        self.spans.push(TextSpan {
            start,
            end,
            fg,
            bold,
        });
        self
    }

    /// Append a child node.
    pub fn child(mut self, child: Node) -> Self {
        self.children.push(child);
        self
    }

    /// Append several child nodes.
    pub fn children<I>(mut self, children: I) -> Self
    where
        I: IntoIterator<Item = Node>,
    {
        self.children.extend(children);
        self
    }
}
