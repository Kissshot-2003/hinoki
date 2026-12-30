# Hinoki Tutorial

[English](tutorial.md) | [简体中文](tutorial.zh-CN.md) | [Project README](../README.md)

[![CI](https://github.com/Kissshot-2003/hinoki/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/Kissshot-2003/hinoki/actions/workflows/ci.yml)
[![crates.io](https://img.shields.io/crates/v/hinoki.svg)](https://crates.io/crates/hinoki)
[![docs.rs](https://img.shields.io/docsrs/hinoki)](https://docs.rs/hinoki)
[![license](https://img.shields.io/crates/l/hinoki.svg)](../LICENSE)

> Current version **0.2.3** (early prototype, pre-1.0, API may change; the earlier 0.1.0–0.1.2 releases have been yanked — see [`CHANGELOG.md`](../CHANGELOG.md) for details).

![Hinoki demo](../screenshot.png)

Hinoki is a native GUI framework prototype written in Rust: **a wgpu rendering core + a declarative node tree + Python bindings**.
It follows the "**UI as data**" principle — an application maintains only one `Node` tree, and the framework projects that same tree into three forms readable by different consumers at once, so that on-screen rendering, assistive technology (AccessKit: UIA on Windows, AT-SPI on Linux, NSAccessibility on macOS), and AI tooling all operate on the same source of truth.

---

## Tutorial Overview

### What Is Hinoki

In one sentence: **you write a tree, and Hinoki draws it, reads it out, and lets AI operate it.**

| Projection | Entry point | Consumer |
|---|---|---|
| GPU rendering | Same-source DisplayList (single-pass WGSL SDF uber-quad) | Pixels on screen |
| Semantic tree | `dump_tree` / `inspect` / `diff_tree` | Programs and AI agents |
| Accessibility tree | `ax_tree` / AccessKit → UIA (Windows), AT-SPI (Linux), NSAccessibility (macOS) | Screen readers, keyboard assistive tech |

The framework offers two equivalent APIs:

- **Pure Rust library** (default feature, no Python required): `hinoki::App` + chainable `Node` builders;
- **Python bindings** (`--features python` builds `hinoki.pyd`): declarative `hinoki_api.py` + `hinoki.App`.

### Core Features

- **GPU rendering**: single-pass WGSL SDF uber-quad instanced draw (`draw(0..6, 0..N)`), with rectangles / line segments / glyphs sharing one 80B `Prim`; cosmic-text + swash shaping, R8 mask atlas + RGBA atlas (1024² shelf allocation).
- **Crisp text**: a custom `GlyphRasterizer` outputs subpixel coverage (R/G/B channels), and the GPU mixes them per channel with dual-source blending, automatically falling back to a single-source shader when unsupported; glyph primitives use integer pixel cells with no vertex skirt, avoiding blur and ghosting.
- **AI-native interface**: `dump_tree` / `inspect(max_tokens, max_depth)` / `diff_tree` / transactional `apply_patch` (atomic rollback on failure) / `start_trace`·`stop_trace`·`replay` / `render_png` / `bench_build`.
- **Unified input path**: AI patches, mouse, keyboard, IME, and AccessKit actions all funnel into `commit_patch` / `dispatch_action` / `set_focus_inner`.
- **Chinese input (IME)**: Windows IMM/TSF composition string (preedit) and commit string are rendered separately, with preedit underlining and a candidate window that follows the caret.
- **Text editing and selection**: multiline / single-line input, Shift to extend selection, Ctrl word navigation, Ctrl+A/C/X/V, Ctrl+Z/Y, grapheme-cluster-aware deletion, double-click word / triple-click line selection, and full RTL visual-order interaction.
- **Widgets**: `text/link/button/input/textarea/password/checkbox/switch/radio/slider/progress/image/spark/scroll/divider` plus `alert/tag/badge/avatar/toolbar/breadcrumb/table/grid`, all with AccessKit roles and action mappings.
- **Layout**: row / column flex, `wrap=True` automatic wrapping, `grid(columns=N)`, `min_width/max_width`, `padding_x/padding_y`, scroll containers and `cull=True` virtualization.
- **Framework window layer**: frameless windows, `drag="window"` dragging and double-click maximize, 6px edge resize bands, `WindowControls` vector icon buttons, and in-canvas `FileDialog` / `MessageDialog` / `Toast`.
- **Spring animations**: `animate(id, prop, to)` can animate `width/height/padding/gap/radius/font_size/scroll_y`.
- **MCP server**: `mcp_server.py` exposes UI read/write, events, and screenshot tools over stdio JSON-RPC, so agents can build and operate the interface directly.
- **Browser wasm runtime**: the `wasm32-unknown-unknown` target is wired up, and `web/` provides a sample page plus build scripts; CI also builds the bundle and runs a headless-Chromium end-to-end test (`web/e2e.py`: canvas pixels, click→patch loop, AccessKit projection).

### Who Should Read This Tutorial

This tutorial is for developers who want to **get started with Hinoki quickly and build interactive interfaces**:

- Knowing either Rust or Python is enough (the two APIs are equivalent; read whichever you prefer);
- No GPU programming experience is needed — consult Chapter 12 for rendering details on demand;
- If you want to expose your UI to AI / automated testing, focus on Chapter 10.

### Conventions

- Examples marked `python` use `hinoki.pyd` + `hinoki_api.py`; examples marked `rust` use the crate's default feature;
- Every example runs on its own; headless examples can be verified straight from a terminal;
- **Note** marks pitfalls or version differences that are worth not skipping.

---

## Table of Contents

| Chapter | Contents |
|---|---|
| [Chapter 1: Environment Setup](#chapter-1-environment-setup) | Prerequisites, building, installing `hinoki.pyd`, environment variables |
| [Chapter 2: Quick Start](#chapter-2-quick-start) | First Rust window, first Python window, headless mode |
| [Chapter 3: Core Concepts and the Three Projections](#chapter-3-core-concepts-and-the-three-projections) | `Node` tree, semantic tree / accessibility tree / rendering, `inspect` |
| [Chapter 4: Layout](#chapter-4-layout) | Row / column / grid, padding, wrapping, scrolling, overlay |
| [Chapter 5: Widgets](#chapter-5-widgets) | Common widget list and attributes |
| [Chapter 6: Events and Patches](#chapter-6-events-and-patches) | Event types, `patch` operations, transactional rollback, local updates |
| [Chapter 7: Styles and Themes](#chapter-7-styles-and-themes) | Colors, `Theme` tokens, light / dark themes |
| [Chapter 8: Composite Widgets](#chapter-8-composite-widgets) | `Dropdown` / `Tabs` / `Stepper` / `Collapsing` / `Toast` / `modal` / `menu` |
| [Chapter 9: Window Layer and In-Canvas Dialogs](#chapter-9-window-layer-and-in-canvas-dialogs) | Frameless windows, `WindowControls`, `FileDialog`, `MessageDialog` |
| [Chapter 10: AI Interface and MCP](#chapter-10-ai-interface-and-mcp) | `inspect` / `diff_tree` / trace replay / MCP tools |
| [Chapter 11: Using the Rust Library](#chapter-11-using-the-rust-library) | Cargo dependency, `App` / `Node` API, examples |
| [Chapter 12: Advanced Topics](#chapter-12-advanced-topics) | Rich text, animations, accessibility, multiple windows, wasm, performance design |
| [Chapter 13: Python API Quick Reference](#chapter-13-python-api-quick-reference) | Constructors, `App` methods, `El` field table |
| [Chapter 14: Project Structure and Tests](#chapter-14-project-structure-and-tests) | Directory guide, test matrix, CI |
| [Chapter 15: FAQ](#chapter-15-faq) | FAQ and troubleshooting notes |

---

## Chapter 1: Environment Setup

Goal: get Hinoki running on your machine and confirm the self-tests pass.

### Prerequisites

| Component | Requirement | Notes |
|---|---|---|
| Rust | stable (with `cargo`) | Rendering core and bindings |
| Python | 3.9+ (verified on 3.13 on the dev machine) | Only needed for Python bindings; pure Rust does not need it |
| Platform | Tested on Windows | Linux / macOS run `check`, tests and a real-window smoke test in CI; wasm is built and end-to-end tested in headless Chromium in CI |

### Getting the Source

```bash
git clone https://github.com/Kissshot-2003/hinoki
cd hinoki
```

### Option A: One-Click Script (Windows)

```bat
run.bat            :: build + copy hinoki.pyd + run demo.py
run.bat selftest   :: build + run the Python test suite (pytest, tests_py/)
```

`run.bat` first tries `cargo build --release --features python --offline`, retries online automatically if the cache is missing, and detects a custom `CARGO_TARGET_DIR`.

### Option B: Build the Python Bindings Manually

```bash
cargo build --release --features python
```

The build output is `target/release/hinoki.dll` (`libhinoki.so` / `libhinoki.dylib` on Linux/macOS). Copy it as `hinoki.pyd` (or `hinoki.so` on Linux/macOS) into the repository root and `import hinoki` will work:

```bat
copy /Y target\release\hinoki.dll hinoki.pyd
```

**Note**: `python` is an optional feature (`abi3-py39` + PyO3 extension-module); when disabled the crate builds as a pure Rust library and needs no Python environment.

### Option C: Pure Rust (No Python)

```bash
cargo run --release --example counter    # minimal interactive window
cargo run --release --example native     # low-level AppState + run_loop
cargo run --release --example todo       # complete todo application
```

### Option D: Use as a Dependency

```toml
[dependencies]
hinoki = "0.2"                                        # pure Rust library
# hinoki = { version = "0.2", features = ["python"] }  # when building the Python extension
```

(The current crates.io release is 0.2.3, with 0.1.x yanked. For local development a `path = "../hinoki"` dependency also works.)

### Verify the Installation

```bat
python -m pip install pytest pillow  :: test dependencies (once)
python -m pytest tests_py -q        :: Python binding test suite (protocol, widgets, text/IME, AX, render, screenshots, perf)
python demo.py                      :: open the demo window
```

### Environment Variables (Live Windows Only — Set Before `App.start()`)

| Variable | Values | Purpose |
|---|---|---|
| `HINOKI_GPU` | `hardware` / `software` | Force hardware-only / software-fallback-only adapters |
| `HINOKI_BACKEND` | `vulkan` / `dx12` / `gl`, combinable with commas | Restrict `wgpu::Instance` backends |
| `HINOKI_NO_DUAL` | `1` | Debug aid: force the single-source shader |
| `HINOKI_DEBUG` | `1` | Print adapter and device-creation stage logs `[hinoki] ...` to stderr |

**Note**: On Windows the default order is GL hardware → other hardware backends → software fallback (WARP). DX12 / Vulkan `request_device` can crash on some Intel drivers, which is why GL comes first.

---

## Chapter 2: Quick Start

Goal: build your first interactive window in both Rust and Python, and learn to run without a window.

### First Rust Window

```rust
use std::time::Duration;
use hinoki::prelude::*;

fn view(count: u32) -> Node {
    Node::column("root")
        .padding(24.0)
        .gap(12.0)
        .bg(hex_color(0xF4F6FB))
        .child(Node::text("title", "Hinoki Counter").font_size(24.0))
        .child(Node::text("count", format!("{count} clicks")).font_size(18.0))
        .child(
            Node::row("actions")
                .gap(8.0)
                .child(
                    Node::button("inc", "+1")
                        .bg(hex_color(0x216EEA))
                        .fg(hex_color(0xFFFFFF))
                        .radius(8.0)
                        .padding(8.0),
                ),
        )
}

fn main() {
    let app = App::new();
    app.set_window_title("Hinoki Counter");
    app.set_window_size(420, 240).expect("positive window size");
    app.set_tree(view(0));

    // Non-blocking start: the event loop runs on its own thread;
    // the main thread polls events and updates the tree.
    app.start();
    let mut count = 0u32;
    while app.is_running() {
        for ev in app.events() {
            if ev["type"] == "click" && ev["id"] == "inc" {
                count += 1;
                app.update(|tree| *tree = view(count));
            }
        }
        std::thread::sleep(Duration::from_millis(16));
    }
}
```

Run: `cargo run --release --example counter`.

- `Node::column(...).child(...)` builds the node tree with chained calls;
- `app.start()` is non-blocking; `app.run()` blocks until the window is closed;
- `app.events()` returns `Vec<serde_json::Value>`; read event fields with `ev["type"]` / `ev["id"]`.

### First Python Window

```python
import json
import time

import hinoki
from hinoki_api import button, col, hex_color, patch, text

app = hinoki.App()
app.set_window_title("Hinoki Counter")
app.set_window_size(420, 260)

root = (
    col("root", padding=24, gap=12, bg=hex_color("#F4F6FA"))
    .child(text("title", "Hinoki Counter", font_size=22, fg=hex_color("#141E33")))
    .child(text("count", "0 clicks", font_size=18, fg=hex_color("#141E33")))
    .child(button("inc", "+1", width=120, height=36, radius=8,
                  bg=hex_color("#216EEA"), fg=hex_color("#FFFFFF")))
)
app.set_tree(root.to_json())

count = 0
app.start()
while app.is_running():
    for ev in json.loads(app.events()):
        if ev["type"] == "click" and ev["id"] == "inc":
            count += 1
            # Update only the one node that changed
            app.apply_patch(patch("inc", {"op": "set_label", "id": "count",
                                          "label": f"{count} clicks"}))
    time.sleep(0.016)
```

Comparison with the Rust version:

| Step | Rust | Python |
|---|---|---|
| Create window | `App::new()` | `hinoki.App()` |
| Submit tree | `app.set_tree(node)` | `app.set_tree(el.to_json())` |
| Read events | `app.events() -> Vec<Value>` | `json.loads(app.events())` |
| Local update | `app.apply_patch(&PatchRequest { .. })` or `apply_patch_json` | `app.apply_patch(patch(tx, *ops))` |
| Scripted click | `app.click("inc")` | `patch(tx, {"op": "click", "id": "inc"})` |

### Headless Mode

Automation, tests, and AI scenarios do not need a window — the same input path works fully in headless mode:

```python
import hinoki
from hinoki_api import button, col, patch, text

app = hinoki.App()
app.set_tree(
    col("root")
    .child(text("hello", "Hello, Hinoki"))
    .child(button("go", "Go"))
    .to_json()
)

# Takes the same dispatch path as a mouse click
app.apply_patch(patch("t1", {"op": "click", "id": "go"}))
print(app.events())
# [{"count":1,"id":"go","label":"Go","type":"click"}]

app.render_png("hello.png", 320, 160)   # CPU rasterization, same DisplayList as the GPU
```

**Note**: The Python bindings do not expose `app.click()`; scripted clicks use the patch `{"op": "click", "id": ...}` (optionally with `count` to simulate double / triple clicks). Rust's `App::click(id)` is a convenience wrapper.

---

## Chapter 3: Core Concepts and the Three Projections

Goal: understand "one tree, three projections" and learn to inspect the UI with `dump_tree` / `inspect` / `ax_tree`.

### The Node Tree

Every UI element is a `Node`:

```python
from hinoki_api import col, row, text, button, hex_color

ui = (
    col("root", padding=20, gap=10, bg=hex_color("#F4F6FA"))
    .child(text("title", "待办", font_size=22))
    .child(row("add", gap=8)
           .child(button("add_btn", "添加", width=80)))
)
```

Each node has at least `id` and `role`; everything else is a data field:

| Field | Type | Purpose |
|---|---|---|
| `id` | str | Unique identifier within the tree; events, patches, focus, and accessibility all address nodes by `id` |
| `role` | str | `column/row/text/button/input/scroll/...` — determines layout, painting, AX role, and interaction |
| `label` / `value` | str | Display text / current value (inputs, checked `"1"/"0"`, slider progress, etc.) |
| `width` / `height` | float? | Explicit size; `None` lets layout compute it |
| `min_width` / `max_width` | float? | Width constraints |
| `padding`, `padding_x`, `padding_y`, `gap` | float | Padding and spacing between children |
| `bg` / `fg` | `[r,g,b,a]`? | Background / foreground color (0–1 floats; build with `hex_color("#216EEA")`) |
| `font_size` / `radius` | float | Font size / corner radius |
| `enabled` | bool | Disables interaction when false |
| `multiline` / `password` | bool | Multiline / masked input |
| `scroll_y` / `cull` | float / bool | Scroll offset / node-level virtualization inside scroll containers |
| `tooltip` / `icon` / `image` | str? | Hover tooltip / built-in vector icon / image path |
| `hover_bg` / `hover_fg` | `[r,g,b,a]`? | Hover background / foreground overrides |
| `spans` | list | Rich-text run styles `[span(start, end, fg, bold)]` |
| `wrap` | bool | Auto-wrap text and grow node height by visual line count |
| `overlay` / `anchor` | bool / `[x,y,w,h]` | Overlay nodes do not take part in layout / anchor rectangle |
| `columns` | int? | Number of equal-width columns per row in a `grid` |
| `drag` | str? | `"window"` to drag the window, `"resize:e\|w\|n\|s\|ne\|nw\|se\|sw"` to resize |

**Note**: `id` must be unique. Patches, `find_node`, and `set_focus` all look up by `id`; duplicate `id`s resolve to the first match.

### The Three Projections

**1) Semantic tree `dump_tree(compact)`**: returns a JSON string containing `id/role/label/value/enabled/bounds` (post-layout rectangles), with `selection` attached to inputs and `scroll_y/scroll_max/content_height` attached to scroll containers. `compact=True` omits semantic-empty containers, which is what you want for AI.

**2) AI view `inspect(max_tokens, max_depth)`**: within the token budget it prioritizes interactive nodes and nodes that carry text, returning `{est_tokens, truncated, tree}`.

**3) Accessibility tree `ax_tree()`**: the node list after the AccessKit projection (`role` is `button/text_input/checkbox/switch/radio_button/slider/progress_indicator/...`).

**4) Rendering**: `render_png(path, w, h)` rasterizes the same-source DisplayList on the CPU and writes an image directly.

Example — feed the tree above in and take a look:

```python
import hinoki
from hinoki_api import button, col, hex_color, input as inp, row, text

app = hinoki.App()
app.set_tree(
    col("root", padding=20, gap=10, bg=hex_color("#F4F6FA"))
    .child(text("title", "待办", font_size=22))
    .child(row("add", gap=8)
           .child(inp("draft", "", width=240))
           .child(button("add_btn", "添加", width=80)))
    .to_json()
)

print(app.inspect(260, 4))
app.render_png("todo.png", 360, 140)
```

Output (excerpt; coordinates are computed by layout):

```json
{
  "est_tokens": 193,
  "truncated": false,
  "tree": {
    "bounds": [0.0, 0.0, 960.0, 640.0],
    "id": "root", "role": "column",
    "children": [
      {"id": "title", "role": "text", "label": "待办",
       "bounds": [20.0, 20.0, 920.0, 34.1], "enabled": true},
      {"id": "add", "role": "row",
       "bounds": [20.0, 64.1, 920.0, 36.0],
       "children": [
         {"id": "draft", "role": "input", "value": "",
          "bounds": [20.0, 64.1, 240.0, 34.0], "enabled": true},
         {"id": "add_btn", "role": "button", "label": "添加",
          "bounds": [268.0, 64.1, 80.0, 36.0], "enabled": true}
       ]}
    ]
  }
}
```

**Note**: `inspect` and `render_png` run layout first, so headless `bounds` match a real window.

---

## Chapter 4: Layout

Goal: master Hinoki's flex layout rules and common sizing controls.

### Container Types

| Container | Constructor | Layout behavior |
|---|---|---|
| Column | `col(key, gap=..., padding=...)` | Children stack top to bottom |
| Row | `row(key, ...)` | Children stack left to right; `gap` applies; `wrap=True` wraps automatically |
| Grid | `grid(key, columns=3, ...)` | `columns` equal-width cells per row; overflows wrap |
| Scroll | `scroll(key, height=240, cull=True)` | Column layout + vertical scrollbar + optional virtualization |
| Overlay | `overlay=True` (or `modal()` / `menu()`) | Does not participate in flow layout; painted last; hit-tested first |

### Sizing and Spacing

```python
from hinoki_api import col, row, button, grid, text, hex_color

page = (
    col("root", padding=20, gap=12, bg=hex_color("#F4F6FA"))
    .child(
        row("bar", gap=8)
        .child(button("new", "新建", width=88, height=32, radius=8,
                      bg=hex_color("#216EEA"), fg=hex_color("#FFFFFF")))
        .child(button("refresh", "刷新", width=88, height=32, radius=8,
                      bg=hex_color("#E5E9F2"), fg=hex_color("#33415C")))
    )
    .child(text("note", "很长的说明文字会自动换行并按视觉行数撑高节点", wrap=True,
                max_width=420, fg=hex_color("#4B5870")))
    .child(
        grid("cards", columns=3, gap=10)
        .child(col("c1", padding=12, radius=8, bg=hex_color("#FFFFFF"))
               .child(text("c1t", "卡片 1")))
        .child(col("c2", padding=12, radius=8, bg=hex_color("#FFFFFF"))
               .child(text("c2t", "卡片 2")))
        .child(col("c3", padding=12, radius=8, bg=hex_color("#FFFFFF"))
               .child(text("c3t", "卡片 3")))
    )
)
```

Key points:

- `padding` applies to all four sides; `padding_x` / `padding_y` override horizontal / vertical respectively (falling back to `padding` when unset);
- Explicit `width` / `height` takes priority; a child with an explicit width inside a `row` / `col` does not automatically grow to fill the remaining space;
- When a child has no explicit width, it usually fills the container width inside a `column`, and takes its content width (measured text) inside a `row`;
- `text` with `wrap=True` computes visual line count from real shaping (line breaks / mixed CJK-Latin / CJK line breaking) and grows automatically;
- When `scroll` content exceeds the height, it scrolls with the wheel, by dragging the scrollbar, or via `ensure_visible(id)`.

**Note**: Nodes with `overlay=True` (popups, menus, dialogs) do not take part in the parent's layout and do not push other row items aside; use `anchor=[x, y, w, h]` when you need positioning.

---

## Chapter 5: Widgets

Goal: know which widgets exist, how to build them, and what events they emit.

### Basic Widgets

| Widget | Python constructor | role | Notes / events |
|---|---|---|---|
| Text | `text(key, label)` | `text` | `wrap=True` wraps automatically; `spans=[...]` for rich text; no interaction |
| Link | `link(key, label)` | `link` | Emits `click`; blue by default |
| Button | `button(key, label)` | `button` | Emits `click` (with `label` and `count`); `enabled=False` disables it |
| Single-line input | `input(key, value="")` | `input` | Typing emits `change`; Enter emits `submit` |
| Multiline input | `textarea(key, value="")` | `input` (multiline) | Same as above; default height 96 |
| Password | `password(key, value="")` | `input` (password) | Masked display; semantic `value` is dots |
| Checkbox | `checkbox(key, label, checked=False)` | `checkbox` | Toggling emits `change`; `value` is `"1"` / `"0"` |
| Switch | `switch(key, label, checked=False)` | `switch` | Same as above |
| Radio | `radio(key, label, selected=False)` | `radio` | Group exclusivity is maintained by the caller |
| Slider | `slider(key, value=50)` | `slider` | Value 0–100; dragging or arrow keys emit `change` |
| Progress | `progress(key, value)` | `progress` | 0–100 read-only display |
| Scroll container | `scroll(key, **kw)` | `scroll` | See Chapter 4; `cull=True` enables node-level virtualization |
| Divider | `divider(key)` | `divider` | 1px horizontal line; excluded from the accessibility tree |
| Spacer | `spacer(height=8)` | `column` | Fixed-height gap |

### Display Components

| Component | Constructor | Notes |
|---|---|---|
| Badge | `badge(key, label, bg=..., fg=...)` | Small rounded label |
| Tag | `tag(key, label, tone="neutral")` | `tone`: `neutral/primary/success/warning/error`; give it an explicit `width` inside a `row` |
| Alert | `alert(key, message, kind="info")` | `kind`: `info/success/warning/error`; AccessKit `Alert` |
| Avatar | `avatar(key, initials, size=36)` | Circular initials avatar |
| Toolbar | `toolbar(key, *children)` | Horizontal toolbar with default background and spacing |
| Breadcrumb | `breadcrumb(key, items)` | Ancestors are links; the last item is the current page text |
| Table | `table(key, headers, rows, widths=None)` | Header + divider + data rows (each row is a `row`) |
| Image | `img(key, path, width=None, height=80)` | PNG decoded into the shared RGBA atlas |
| Sparkline | `sparkline(key, values)` | 1-D value series normalized to the node height |
| Rich-text span | `span(start, end, fg="#F00", bold=False)` | Passed to `text(..., spans=[...])`, indexed by characters |

### Common Node Attributes

`tooltip` hover tooltip, `enabled` disable, `cull` virtualization, `wrap` auto-wrap, `icon` built-in vector icons (`"min" | "max" | "restore" | "close"`), `hover_bg` / `hover_fg` hover overrides, `drag` drag / resize, `spans` rich text.

### Example: Form Card

```python
from hinoki_api import (checkbox, col, hex_color, input as inp, progress,
                        slider, switch, text, textarea)

form = (
    col("card", padding=16, gap=10, radius=10, bg=hex_color("#FFFFFF"))
    .child(text("card_title", "新建任务", font_size=16, fg=hex_color("#1F2A40")))
    .child(inp("name", "", width=280, tooltip="任务名称"))
    .child(textarea("desc", "", width=280, height=90))
    .child(checkbox("urgent", "加急", fg=hex_color("#1F2A40")))
    .child(switch("notify", "完成后通知我", checked=True))
    .child(slider("weight", 40, width=280))
    .child(progress("pct", 40, width=280, height=12,
                    bg=hex_color("#E3E8F0"), fg=hex_color("#216EEA")))
)
```

**Note**: The `value` of `checkbox` / `switch` / `radio` is the string `"1"` / `"0"`; `slider` / `progress` values are numeric strings too. Treat them as strings when reading or patching, and use `int(node["value"])` to display numbers.

---

## Chapter 6: Events and Patches

Goal: make the interface actually respond to interaction — understand the event format and learn to update only the nodes that changed with `patch`.

### Event Format

Python gets the event list from `json.loads(app.events())`; each item is a dictionary with a `type` field:

| Event | When it fires | Main fields |
|---|---|---|
| `click` | Clicking a button / link / tab / menu item, or a patch `click` | `id`, `label`, `count` (1 single / 2 double / 3 triple) |
| `change` | Input content changed, checkbox / switch / radio / slider value changed | `id`, `value`; inputs include `selection` |
| `submit` | Enter pressed in an input | `id`, `value` |
| `select` | Text selection changed | `id`, `selection` |
| `key` | Esc pressed while a non-text widget has focus | `key`: `"escape"`, `id` |
| `scroll` | Wheel / scrollbar drag / `ensure_visible` | `id`, `offset` (plus `reason` / `target`) |
| `hover` | Pointer hover target changed (`id` is `null` on leave) | `id`, `x`, `y` |
| `context` | Right click | `id`, `x`, `y` |
| `drop` / `drop_hover` | System file drag-in / drag-hover state change | `paths` / `active` |
| `ime_enabled` / `ime_preedit` / `ime_commit` / `ime_disabled` | IME composition and commit | `text` (`ime_commit` includes `value`, `changed`) |

Basic event loop skeleton (Python):

```python
import json
import time

while app.is_running():
    for ev in json.loads(app.events()):
        if ev["type"] == "click" and ev["id"] == "add_btn":
            ...
        elif ev["type"] == "change" and ev["id"] == "done_1":
            ...
    time.sleep(0.016)
```

### Full-Tree Rebuild vs. Local Patches

| Approach | How | When to use | Cost |
|---|---|---|---|
| Full-tree rebuild | `app.set_tree(build().to_json())` / `app.update(\|t\| *t = view())` | Switching whole forms, major structural changes | Re-submits the entire tree; uncontrolled local state (focus, etc.) may be lost |
| Local patch | `app.apply_patch(patch(tx, *ops))` | Counters, toggles, adding/removing a row, progress updates | Touches only affected nodes; preserves focus and selection |

A patch is a **transaction**: either every operation in it applies, or everything rolls back and a `ValueError` is raised.

### Patch Operations (PatchOp)

`patch(tx, *ops)` bundles multiple operations into one transaction; each operation is described by a dictionary whose field names are the operation's fields (the operation name is in `op`):

| `op` | Fields | Effect |
|---|---|---|
| `set_label` | `id`, `label` | Change display text |
| `set_value` | `id`, `value` | Change a value (input / checkbox / progress / slider) |
| `set_text` | `id`, `value`, `selection?` | Change text and optionally set selection |
| `set_selection` | `id`, `anchor`, `focus` | Set text selection (character indices) |
| `replace_selection` | `id`, `text` | Replace the current selection with text |
| `set_scroll` | `id`, `offset` | Set scroll container offset |
| `scroll_by` | `id`, `delta` | Scroll relative |
| `ensure_visible` | `id` | Scroll the node into view |
| `set_bg` | `id`, `bg` | Change background color |
| `set_enabled` | `id`, `enabled` | Enable / disable |
| `insert` | `parent`, `index?`, `node` | Insert a subtree under a parent (`index` omitted appends to the end) |
| `remove` | `id` | Remove a node and its subtree |
| `click` | `id`, `count?` | Scripted click (same dispatch path as the mouse) |

`sync_children(app, parent_id, children)` is a composite helper: it `remove`s the parent's existing children and then `insert`s each new one, all in one transaction — handy for tabs, dropdowns, steppers, and other components that replace a whole subtree.

### Example: Todo List with Add and Check

```python
import json
import time

import hinoki
from hinoki_api import (button, checkbox, col, find_node, hex_color, input as inp,
                        patch, row, scroll, text)

app = hinoki.App()
items = []


def task_row(i, label, done=False):
    return row(f"row_{i}", gap=8, padding=6, radius=8, bg=hex_color("#FFFFFF")).child(
        checkbox(f"done_{i}", label, checked=done, fg=hex_color("#141E33"))
    )


def build():
    return (
        col("root", padding=20, gap=10, bg=hex_color("#F4F6FA"))
        .child(text("title", "待办清单", font_size=22, fg=hex_color("#141E33")))
        .child(row("add", gap=8)
               .child(inp("draft", "", width=320, fg=hex_color("#141E33")))
               .child(button("add_btn", "添加", width=80, height=32, radius=8,
                             bg=hex_color("#216EEA"), fg=hex_color("#FFFFFF"))))
        .child(scroll("list", height=200, width=440, padding=8, gap=6, cull=True)
               .child(*[task_row(i, it["label"], it["done"]) for i, it in enumerate(items)]))
    )


def add(label):
    label = (label or "").strip()
    if not label:
        return
    i = len(items)
    items.append({"label": label, "done": False})
    app.apply_patch(patch(
        "add",
        {"op": "insert", "parent": "list", "node": task_row(i, label).data},
        {"op": "set_value", "id": "draft", "value": ""},
    ))


def handle(ev):
    kind, eid = ev.get("type"), ev.get("id", "")
    if kind == "submit" and eid == "draft":          # Enter submits
        add(ev.get("value", ""))
    elif kind == "click" and eid == "add_btn":       # or read the current input on button click
        add(find_node(app, "draft")["value"])
    elif kind == "change" and eid.startswith("done_"):
        items[int(eid.split("_")[1])]["done"] = ev.get("value") == "1"


app.set_tree(build().to_json())
app.start()
while app.is_running():
    for ev in json.loads(app.events()):
        handle(ev)
    time.sleep(0.016)
```

### Rollback on Failure

```python
try:
    app.apply_patch(patch(
        "bad",
        {"op": "set_label", "id": "title", "label": "should not apply"},
        {"op": "set_label", "id": "missing", "label": "x"},   # does not exist -> whole patch fails
    ))
except ValueError as e:
    print("rolled back:", e)

# title still has its original value
```

**Note**: When inserting a child, `node` can either be `El.data` (`task_row(...).data`) or a plain dictionary literal (for example `{"id": "ai_note", "role": "text", "label": "..."}`).

---

## Chapter 7: Styles and Themes

Goal: manage colors, font sizes, corner radii, and spacing consistently, and switch between light / dark themes with one call.

### Colors

Colors are always `[r, g, b, a]` arrays of 0–1 floats:

```python
from hinoki_api import hex_color, rgba

hex_color("#216EEA")        # [0.129, 0.431, 0.918, 1.0]
hex_color("#216EEA", 0.5)   # semi-transparent
rgba(33, 110, 234)          # 0–255 integer form
```

### Theme Design Tokens

`Theme` is a pure data layer: tokens are resolved into concrete node fields when nodes are built, so the semantic tree / accessibility tree / AI see exactly the values that are rendered.

```python
from hinoki_api import Theme, LIGHT_THEME, DARK_THEME

T = Theme(
    bg="#0F1420", fg="#E6EAF2", muted="#9AA5B8",
    card="#1A2130", card_alt="#243044",
    primary="#4C8DFF", on_primary="#FFFFFF",
    radius=10, radius_btn=8, padding=16, gap=10,
    font=14, font_small=12, font_h1=22, font_h2=18,
)
```

| Token | Default (LIGHT) | Purpose |
|---|---|---|
| `bg` / `fg` / `muted` | `#F4F6FA` / `#141E33` / `#4B5870` | Page background / primary text / secondary text |
| `card` / `card_alt` | `#FFFFFF` / `#E5E9F2` | Card background / secondary background (buttons, selected states) |
| `primary` / `on_primary` | `#216EEA` / `#FFFFFF` | Accent color / text on the accent |
| `radius` / `radius_btn` | `10` / `8` | Card and button corner radii |
| `padding` / `gap` | `16` / `10` | Card padding / spacing between children |
| `font` / `font_small` / `font_h1` / `font_h2` | `14` / `12` / `22` / `18` | Font-size scale |

`Theme` builder methods:

| Method | Notes |
|---|---|
| `T.root(key="root", **kw)` | Page root column: applies `padding_root` / `gap_root` / `bg` |
| `T.text(key, label, variant="body", **kw)` | `variant`: `h1` / `h2` / `body` / `small` |
| `T.button(key, label, variant="primary", **kw)` | `primary` accent button, `secondary` secondary button |
| `T.card(key="card", **kw)` | Rounded card column |
| `T.input(key, value="", **kw)` | Input, using `fg` by default |

Complete example:

```python
from hinoki_api import DARK_THEME as T, button, hex_color, row, text

root = (
    T.root("root")
    .child(T.text("title", "任务清单", variant="h1", height=34))
    .child(
        row("actions", gap=10)
        .child(T.button("add", "添加", width=88))
        .child(T.button("clear", "清空", variant="secondary", width=88))
    )
    .child(
        T.card("card")
        .child(T.text("hint", "卡片与按钮样式都来自同一组 token", variant="small"))
        .child(button("ghost", "自定义按钮", width=140, height=34, radius=8,
                      bg=hex_color("#243044"), fg=hex_color("#E6EAF2")))
    )
)
```

### Node-Level Styling

- Background / foreground: `bg` / `fg`; hover overrides: `hover_bg` / `hover_fg` (when unset, they adapt to the base color's lightness with a 7%–10% black / white overlay);
- Font: `font_size` (default 14); emphasis such as bold uses `spans=[span(0, len(label), bold=True)]`;
- Corner radius: `radius`; borders / card shadows are outside the 0.2.x scope — use background contrast and rounded corners to separate layers;
- Icons: `icon="min"|"max"|"restore"|"close"` are drawn as built-in SDF strokes instead of Unicode glyphs, so font fallback does not affect them.

**Note**: `Theme` is resolved only when **building the tree**. Switching light / dark themes requires rebuilding the tree (or updating `bg`/`fg` with your own `patch` calls); the framework has no global runtime theme-switch state.

---

## Chapter 8: Composite Widgets

Goal: quickly build dropdowns, tabs, steppers, collapsing sections, and toast notifications with the composite components shipped in `hinoki_api.py`.

### Component Overview

| Component | Constructor | Interaction API | Notes |
|---|---|---|---|
| `Dropdown` | `Dropdown(key, options, width=180, placeholder="请选择", button_kw=None)` | `el()` / `handle(app, ev)`; read `selected`, `open` | Flow dropdown: expanding / selecting patches only its own subtree |
| `Tabs` | `Tabs(key, labels, width=110)` | `el()` / `handle(app, ev)`; read `active` | Clicking patches the button strip; the app renders content based on `active` |
| `TabList` | `TabList(key, labels, active=0, width=110)` | `el()` / `handle(app, ev)`; read `active` | ARIA-semantic tabs (`tablist`/`tab` roles, selected state `value="1"`) |
| `Stepper` | `Stepper(key, value=0, lo=0, hi=10, step=1, button_width=34)` | `el()` / `handle(app, ev)`; read `value` | `− / value / +`, automatically clamped to `[lo, hi]` |
| `Collapsing` | `Collapsing(key, title, *children, open=False, width=None)` | `el()` / `handle(app, ev)`; read `open` | Collapsible section; the header button toggles the child column |
| `Toast` | `Toast(key="toast", width=320, ttl=3.0)` | `show(app, message, ttl=None)` / `tick(app, dt)` / `close(app)` | Bottom-right overlay notification; call `tick` in your main loop for timing |
| `modal` | `modal(key, *content, width=460, height=None, bg="#FFFFFF", backdrop=True, dim=0.55)` | Returns a list of `El`s; insert / remove yourself | Backdrop + centered card; the backdrop intercepts clicks underneath |
| `menu` | `menu(key, *items, x=0, y=0, width=180, item_height=36, bg="#1A2130")` | Returns one `El`; insert / remove yourself | Overlay menu anchored at `(x, y)` |

### Event Dispatch Order

Components and dialogs all need to "see the event first". Recommended unified entry point:

```python
def on_event(ev):
    if dlg_open():                 # open dialogs consume events first
        ...
        return
    if priority.handle(app, ev):   # Dropdown / Stepper / Tabs ...
        return
    # everything else goes to the application's own logic
    ...
```

### Example: Settings Card

```python
import json
import time

import hinoki
from hinoki_api import (Collapsing, Dropdown, Stepper, Toast, button, col,
                        hex_color, row, text)

app = hinoki.App()

prio = Dropdown("prio", ["高", "中", "低"], width=110, placeholder="优先级")
count = Stepper("count", value=3, lo=1, hi=20)
more = Collapsing("more", "高级选项", text("hint", "这里放次要配置"), width=200)
toast = Toast(ttl=2.5)

root = (
    col("root", padding=20, gap=12, bg=hex_color("#F4F6FA"))
    .child(text("title", "设置", font_size=22, fg=hex_color("#141E33")))
    .child(row("row", gap=10).child(prio.el()).child(count.el()))
    .child(more.el())
    .child(button("save", "保存", width=100, height=34, radius=8,
                  bg=hex_color("#216EEA"), fg=hex_color("#FFFFFF")))
)


def handle(ev):
    if prio.handle(app, ev) or count.handle(app, ev) or more.handle(app, ev):
        return
    if ev.get("type") == "click" and ev.get("id") == "save":
        toast.show(app, f"已保存：优先级 {prio.selected or '未选'}，数量 {count.value}")


app.set_tree(root.to_json())
app.start()
last = time.time()
while app.is_running():
    now = time.time()
    dt, last = now - last, now
    for ev in json.loads(app.events()):
        handle(ev)
    toast.tick(app, dt)          # removes the Toast automatically when the timer expires
    time.sleep(0.016)
```

**Note**:
- `handle` on `Dropdown` / `Stepper` / `Tabs` / `TabList` returns `True` when it matched and already patched; the patch reads the parent's children via `find_node`, so the component must already be attached to the tree.
- `modal()` returns several `El`s (backdrop and card); to close it, `remove` each by id, or use `MessageDialog` from Chapter 9 instead (it manages insertion / removal / focus for you).

---

## Chapter 9: Window Layer and In-Canvas Dialogs

Goal: use the framework's own window layer for frameless title bars, window dragging and resizing, and replace native dialogs with in-canvas dialogs.

Hinoki's principle is to **not rely on ctypes / Win32 to modify system windows, and not to pop native dialogs**: title-bar buttons, file pickers, and message boxes are all part of the node tree, so they can be read by assistive technology, operated by AI, and tested headless.

### Window Control API

Python and Rust method names are basically identical:

| Method | Purpose |
|---|---|
| `set_window_title(title)` | Set the title |
| `set_window_size(w, h)` | Set the size (applies to the first window before `start()`; applied as a delta at runtime) |
| `set_min_size(w, h)` | Minimum size; `(0, 0)` clears it (Rust: `set_window_min_size`) |
| `set_window_decorations(bool)` | `False` disables system borders (frameless window) |
| `set_window_resizable(bool)` | Whether resizing is allowed |
| `set_window_topmost(bool)` | Always on top |
| `center_window()` | Center the window |
| `set_window_icon(path)` | Set the icon from a PNG |
| `window_action("minimize" \| "maximize" \| "restore" \| "toggle_maximize" \| "close")` | Actions are queued and applied by the window thread |
| `window_state()` | Returns `"normal"` / `"maximized"` / `"minimized"` |
| `window_config()` | Returns JSON: title / size / min size / resizable / decorations / topmost / centered / has_icon |
| `adapter_info()` | Adapter / backend actually used by the current window / whether dual-source blending is supported |

### Dragging and Resizing: the `drag` Attribute

- `drag="window"`: hold this region to drag the window; double-click toggles maximize / restore;
- `drag="resize:e|w|n|s|ne|nw|se|sw"`: drag this region to resize;
- Non-interactive descendants inherit the parent's `drag`; interactive widgets such as `button/input/checkbox/slider/radio/link/switch` automatically cut off inheritance, so buttons stay clickable;
- Frameless resizable windows come with 6px edge resize bands; the hover cursor changes per direction;
- `dump_tree` / `inspect` output the `drag` field, so AI can read it.

### Frameless Title Bar and `WindowControls`

```python
from hinoki_api import WindowControls, col, hex_color, row, text

wc = WindowControls("win", width=44, height=38,
                    bg=hex_color("#EEF2F8"), fg=hex_color("#33415C"),
                    close_fg=hex_color("#C0392B"), buttons=("min", "max", "close"))


def titlebar(maximized=False):
    bar = row("titlebar", height=38, padding=0, gap=0,
              bg=hex_color("#EEF2F8"), drag="window")
    bar.child(col("brand_wrap", height=38, padding=11)
              .child(text("brand", "我的应用 · Hinoki", font_size=13,
                          fg=hex_color("#1F4E9E"))))
    bar.child(col("spacer", height=1))
    bar.child(wc.el(maximized))
    return bar


app.set_window_decorations(False)   # turn off the system title bar
# in the event loop:
# for ev in json.loads(app.events()):
#     wc.handle(app, ev)
```

`WindowControls` parameters:

| Parameter | Default | Notes |
|---|---|---|
| `key` | `"win"` | id prefix: `win_min` / `win_max` / `win_close` |
| `width` / `height` | `42` / `30` | Width per button / title-bar height |
| `bg` / `fg` / `close_fg` | `None` | Button background / icon color / close icon color (hex string or RGBA list) |
| `radius` | `6.0` | Corner radius of the hover block |
| `gap` | `2` | Gap between button hit areas |
| `inset` | `4` when height ≥36, else `2` | Vertical padding of buttons inside the title bar |
| `buttons` | `("min", "max", "close")` | Trim table subset, e.g. `("close",)` for a small window |
| `hover_bg` | `None` | Hover background for normal buttons (adaptive to the base color by default) |
| `close_hover_bg` / `close_hover_fg` | `#E81123` / `#FFFFFF` | Red background with a white icon on close-button hover |

The icons are built-in SDF vector strokes (`min` / `max` / `restore` / `close`), centered in the button and unaffected by font fallback; `label` is still kept as the accessible name ("Minimize / Maximize or Restore / Close").

### In-Canvas File Picker: `FileDialog`

```python
from hinoki_api import FileDialog

dlg = FileDialog(mode="files", title="选择压缩包", patterns=["*.zip", "*.7z", "*.rar"])
# mode="folders" picks folders instead


def open_picker():
    dlg.show(app)        # inserts the overlay node and focuses the path input

# in the event loop: hand events to the dialog first while it is open
# for ev in json.loads(app.events()):
#     if dlg.open:
#         dlg.handle(app, ev)
#         if not dlg.open:
#             if dlg.result:
#                 print("selected:", dlg.result)   # list of absolute paths
#             else:
#                 print("cancelled")
#         continue
```

Features: location sidebar (home / desktop / root / drives), path input with Enter to jump directly, `patterns` extension filtering (`*.*` means no filter), multi-select, Esc to cancel, confirm to return. `result` is a path list; on cancel it is `[]`.

**Note**: Very large directories only render the first `FileDialog.MAX_ROWS = 300` rows (directories first) with a truncation notice; type a full path in the path box and press Enter to jump directly.

### In-Canvas Message Box: `MessageDialog`

```python
from hinoki_api import MessageDialog

msg = MessageDialog("confirm")
msg.show(app, title="删除确认", message="删除后不可恢复，是否继续？",
         kind="warn",
         buttons=[("cancel", "取消", "default"), ("delete", "删除", "danger")])

# in the event loop:
# if msg.open:
#     msg.handle(app, ev)
#     if not msg.open:
#         print("result:", msg.result)   # "delete" | "cancel" | "ok" ...
#     continue
```

- `kind`: `info` / `success` / `warn` / `error` (header icon color);
- `buttons`: list of `(id, label, style)` where `style` is `primary` / `default` / `danger`; when omitted, a single "OK" button is used;
- Esc or clicking the backdrop (with `dismissable=True`) returns `"cancel"`;
- If you need to **rebuild the whole tree** while a dialog is open, include `msg.els()` in the new tree so the dialog does not disappear.

---

## Chapter 10: AI Interface and MCP

Goal: expose the interface to AI agents — read the semantic tree, apply incremental changes, record and replay sessions, and operate through MCP tools.

### The Four Core Interfaces

| Interface | Returns | Purpose |
|---|---|---|
| `dump_tree(compact)` | Full semantic tree JSON | Debugging, test assertions, `find_node` lookups |
| `inspect(max_tokens=600, max_depth=6)` | `{est_tokens, truncated, tree}` | Token-budgeted context view for AI; interactive nodes come first |
| `diff_tree()` | A delta usable directly as an `apply_patch` payload | Compare against the last snapshot; send only what changed |
| `ax_tree()` | Accessibility tree JSON | Verify the accessibility projection |

Scripted operations:

```python
from hinoki_api import patch, find_node

# 1) Apply a patch directly
app.apply_patch(patch("tx-1",
    {"op": "set_label", "id": "title", "label": "AI 已接管界面"},
    {"op": "set_value", "id": "volume", "value": "88"},
    {"op": "insert", "parent": "card", "index": 1,
     "node": {"id": "ai_note", "role": "text", "label": "由 AI 插入"}}))

# 2) Click a button / simulate keyboard / simulate an accessibility action
app.apply_patch(patch("tx-click", {"op": "click", "id": "btn_primary"}))
app.set_focus("draft")
app.edit_key("a", None, False, True)          # key, text, shift, ctrl
app.simulate_ax_action("set_value", "draft", "AX 写入")

# 3) Deterministic recording and replay
app.start_trace("trace.jsonl")
# ... the app calls set_tree / apply_patch ...
app.stop_trace()
app.replay("trace.jsonl")                     # returns an application result summary
```

**Note**: A trace records `set_tree` and `apply_patch` records (as well as injected events); spring animations are time-driven tree changes and **do not enter the trace** — use patches to set values when determinism is needed.

### Other Observation Interfaces

| Interface | Notes |
|---|---|
| `render_png(path, w, h)` | CPU-rasterized screenshot (same-source DisplayList as the GPU) |
| `bench_build(w=960, h=640, iters=50)` | Average milliseconds to build the display list (warm cache, for framework comparisons) |
| `hit_test(x, y)` | Returns the id of the node hit at a coordinate (or `None`) |
| `viewport()` | Current viewport `(w, h)` |
| `draw_count()` / `prim_count()` / `layout_count()` | Dirty-frame commits / primitive count / layout count (verify caching and dirty-frame gating) |
| `ax_active()` / `ax_update_stats()` | Whether accessibility is active / incremental push stats |
| `adapter_info()` | Adapter info for the live window |

### MCP Server

`mcp_server.py` exposes the following tools over stdio JSON-RPC:

| Tool | Purpose |
|---|---|
| `set_tree` | Submit the whole tree (JSON) |
| `patch` | Apply a patch transaction |
| `inspect` | Token-budgeted semantic view |
| `dump_tree` | Full / compact semantic tree |
| `events` | Drain pending events |
| `ax_tree` | Accessibility tree projection |
| `screenshot` | Render a PNG and return its path / data |
| `focus` | Set the focused node |
| `edit_key` | Simulate key / text input |
| `scroll` | Scroll a container to a given offset |
| `animate` | Trigger a property spring animation |

Connect an MCP client:

```json
{
  "mcpServers": {
    "hinoki": {
      "command": "python",
      "args": ["mcp_server.py", "--window"],
      "cwd": "<repository path>"
    }
  }
}
```

When `--window` is omitted it runs headless (no display needed); `--tree <file.json>` can specify the initial UI tree.

---

## Chapter 11: Using the Rust Library

Goal: use Hinoki as an ordinary Rust crate.

### Cargo Dependency and Features

```toml
[dependencies]
hinoki = { path = "../hinoki" }   # pure Rust library (default feature set is empty)
```

| Feature | Default | Notes |
|---|---|---|
| (none) | yes | Pure Rust build, no Python dependency |
| `python` | no | PyO3 extension module (`abi3-py39`, `extension-module`) |

### High-Level API: `hinoki::App`

```rust
use hinoki::prelude::*;   // App, Node, hex_color, rgba, PatchOp, PatchRequest, TextSpan, WindowConfig
```

| Group | Methods |
|---|---|
| Tree | `set_tree`, `tree`, `update(\|tree\| ...)`, `apply_patch(&PatchRequest)`, `apply_patch_json` |
| Reading | `dump_tree`, `dump_tree_json`, `inspect_json`, `ax_tree_json`, `viewport`, `hit_test` |
| Input | `click`, `dispatch(action, id, value)`, `edit_key`, `set_focus`, `set_selection`, `selection_state`, `simulate_ime`, `ime_state`, `simulate_ax_action`, `events` |
| Scrolling | `scroll_to`, `scroll_by`, `ensure_visible` |
| Rendering and fonts | `render_png`, `load_font`, `set_sans_font`, `set_system_fonts` |
| Animations | `animate`, `animate_with`, `tick_animations` |
| Window | `set_window_title`, `set_window_size`, `set_window_min_size`, `set_window_decorations`, `set_window_resizable`, `set_window_topmost`, `center_window`, `set_window_icon`, `window_action`, `window_state`, `window_config` |
| Lifecycle | `start` (non-blocking), `run` (blocking), `stop`, `is_running` |
| AI and observation | `start_trace`, `stop_trace`, `replay`, `bench_build`, `adapter_info`, `draw_count`, `prim_count`, `layout_count`, `ax_active`, `ax_update_stats` |

### Node Builders: `Node`

```rust
let ui = Node::column("root")
    .padding(20.0)
    .gap(8.0)
    .child(Node::text("title", "Counter").font_size(22.0))
    .child(
        Node::row("actions")
            .gap(8.0)
            .child(Node::button("inc", "+1").radius(8.0).padding(8.0))
            .child(Node::input("name", "").width(200.0)),
    );
```

Constructors: `Node::column`, `row`, `grid(id, columns)`, `text`, `button`, `link`, `input`, `textarea`, `password_input`, `checkbox(id, label, checked)`, `switch(id, label, on)`, `radio(id, label, selected)`, `slider(id, value)`, `progress(id, value)`, `scroll`, `divider`, `spacer(id, height)`, `overlay_layer`, `new(id, role)`.

Chainable setters: `label`, `value`, `toggled`, `tooltip`, `image`, `width`, `height`, `min_width`, `max_width`, `padding`, `padding_x`, `padding_y`, `gap`, `bg`, `fg`, `font_size`, `radius`, `enabled`, `multiline`, `password`, `scroll_y`, `cull`, `wrap`, `overlay`, `anchor`, `drag`, `columns`, `span`, `child`, `children`.

Color helpers: `hex_color(0x216EEA)` (u32 RGB), `rgba(r, g, b, a)`.

### Example: Headless Operations and Patches

```rust
use hinoki::prelude::*;

fn main() {
    let app = App::new();
    app.set_viewport(360, 180);
    app.set_tree(
        Node::column("root")
            .padding(16.0)
            .gap(8.0)
            .child(Node::text("title", "Counter").font_size(20.0))
            .child(Node::button("inc", "+1")),
    );

    assert!(app.click("inc"));                       // same path as a mouse click
    let ev = app.events();
    assert_eq!(ev[0]["type"], "click");
    assert_eq!(ev[0]["id"], "inc");

    let req = PatchRequest {
        tx: Some("inc".into()),
        ops: vec![PatchOp::SetLabel { id: "title".into(), label: "Clicked".into() }],
    };
    app.apply_patch(&req).expect("patch ok");
    app.render_png("counter.png", 360, 180).expect("png");
}
```

### Low-Level Control

- `App::state()` returns `Arc<AppState>`; the low-level host hooks `AppState`, `run_loop`, `default_tree`, `WindowConfig` and `WindowIcon` are re-exported at the crate root and can be used to host your own event loop (see `examples/native.rs`);
- Only the crate root and `prelude` are public API (`App`, `Node` and its builders, `PatchRequest` / `PatchOp` / `TextSpan`, `WindowConfig`); the internal modules for layout, display list, renderer and AccessKit are private;
- For a complete pure Rust application see `examples/todo.rs`: `cargo run --release --example todo`, or `HINOKI_HEADLESS=1 cargo run --release --example todo` for a headless scripted verification that writes PNG output;
- Docs: `cargo doc --no-deps --open`.

**Note**: `App::new()` defaults to a 960×640 viewport (headless); real window size is set with `set_window_size`. Creating a window from a non-main thread on Windows requires `EventLoopBuilderExtWindows::with_any_thread(true)` (already handled inside `renderer`).

---

## Chapter 12: Advanced Topics

Goal: look up advanced capabilities and implementation notes as needed.

### Text Editing, Selection, and IME

- Inputs support: Enter to submit (`submit`), Shift to extend selection, Ctrl word navigation, Ctrl+A/C/X/V (arboard clipboard + in-memory fallback; wasm uses an async mirror through `navigator.clipboard`), Ctrl+Z/Y undo/redo, grapheme-cluster-aware deletion (emoji / combining marks handled as a unit), double-click word / triple-click line selection;
- RTL visual order: arrow keys move in bidi visual order, Home/End go to the visual line ends, and the caret and selection highlight map along bidi boundaries;
- Chinese IME: composition string (preedit) and commit string are separate; preedit is underlined, and the candidate window follows the caret;
- Scripted verification:

```python
app.set_focus("username")
app.simulate_ime("enabled")
app.simulate_ime("preedit", "nan", (0, 3))
print(app.ime_state())
app.simulate_ime("commit", "南京")
app.simulate_ime("disabled")
```

(`simulate_ime(kind, text, sel=None)`, where `kind` is `enabled` / `preedit` / `commit` / `disabled`.)

### Rich Text, Images, and Icons

```python
from hinoki_api import img, sparkline, span, text

label = text("rich", "Hinoki 富文本", spans=[
    span(0, 6, "#216EEA", bold=True),     # first 6 characters: bold blue
    span(7, 10, "#C0392B"),               # last 3 characters: red
])
chart = sparkline("trend", [3, 5, 4, 8, 6, 9])
pic = img("logo", "logo.png", width=64, height=64)
```

- `spans` are indexed by **character** (not byte); the semantic tree outputs a `spans` field;
- `icon` values are built-in vector icons: `min` / `max` / `restore` / `close`; a PNG passed to `img` is decoded once and then enters the shared RGBA atlas.

### Spring Animations

```python
app.animate("card", "padding", 16.0)                # default stiffness=170, damping=26
app.animate("card", "radius", 12.0, 220.0, 28.0)    # custom stiffness / damping
app.tick_animations(0.016)                          # deterministic stepping headless; the window loop advances automatically
```

Animatable properties: `width`, `height`, `padding`, `padding_x`, `padding_y`, `gap`, `radius`, `font_size`, `scroll_y`.

### Scrolling and Virtualization

- `scroll_to(id, offset)` / `scroll_by(id, delta)` / `ensure_visible(id)`;
- Wheel scrolling and dragging the hover scrollbar work by default;
- `cull=True`: subtrees outside the viewport skip layout and painting; semantic / accessibility / hit-testing all prune them uniformly and mark them `culled` (subtree not expanded) — turn this on for large lists;
- Clipping is done on the CPU at the Prim level; the GPU always stays at a single draw call.

### Accessibility (AccessKit → UIA / AT-SPI / NSAccessibility)

The same `Node` tree is projected through `accesskit_winit`, which selects the platform adapter at compile time: UIA on Windows, AT-SPI over D-Bus on Linux (`accesskit_unix` + `async-io` features), and NSAccessibility on macOS. Window events (move, resize, focus) are forwarded to the adapter so its bounds and focus state stay current.

Role mapping: `text→Label`, `button→Button`, `input→TextInput / PasswordInput`, `checkbox→CheckBox`, `switch→Switch`, `radio→RadioButton`, `slider→Slider`, `progress→ProgressIndicator`, `scroll→ScrollView`, `alert→Alert`, `toolbar→Toolbar`, `breadcrumb→Navigation`, `tablist→TabList`, `tab→Tab`, etc.

- Text inputs support `character_lengths` and selection actions;
- `simulate_ax_action(action, id, value=None)` can script `set_value` / `click` / `focus` / `replace_selected_text` / `scroll_*`;
- The AX tree pushes incrementally; `ax_active()` tells whether it is active, and `ax_update_stats()` reports the number sent and node count;
- On Linux, AccessKit stays dormant until `org.a11y.Status.IsEnabled` changes to `true` (a screen reader or AT client does this while the app is running); CI verifies this with a real window under Xvfb through `tools/linux_atspi_smoke.sh` (see `CONTRIBUTING.md`).

### Multiple Windows

Multiple `App` instances share the same process-level winit event loop, each with its own tree, GPU surface, IME, and accessibility adapter; closing one window does not affect the others. **Note**: Once the event loop exits, no new window can be opened in the process (a winit limitation).

### Browser wasm

```powershell
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.130
cd web; .\build.ps1
python web/serve.py        # http://127.0.0.1:8000/
```

The `wasm32-unknown-unknown` target exports `hinoki_start / set_tree / apply_patch / dispatch / edit_key / events / dump_tree / ax_tree`; `Gpu::new` is async (`wasm-bindgen-futures::spawn_local`), and the clipboard uses an async mirror through `navigator.clipboard`. `web/app.js` also installs a small `window.hinokiTest` hook object (`dumpTree / axTree / events / applyPatch / setTree`) for automation. Browsers have no system font directory: the page loads `web/fonts/Roboto-Regular.ttf` (Apache-2.0) and registers it through the `hinoki_load_font` wasm export before starting (register a CJK font the same way to render Chinese glyphs).

CI builds the bundle (`cargo build --target wasm32-unknown-unknown` + `wasm-bindgen --target web`) and `web/e2e.py` drives the page in headless Chromium with WebGPU on SwiftShader: it checks that the WebGPU backend draws frames (`hinoki_stats()`: draws ≥ 1, prims > 20; a canvas snapshot is pixel-checked when headless Chromium provides one), that a mouse click on the "+1" button flows through the animation-frame pump into a `set_label` patch, that a direct `applyPatch` updates the semantic tree, and that the AccessKit projection contains the expected nodes.

### Performance Design Highlights

| Mechanism | Notes | Observable |
|---|---|---|
| Dirty-frame gating | `AppState.dirty`; idle means zero CPU / GPU submissions | `draw_count()` |
| Layout stamp | Hover / tooltip frames skip measure + layout while `(version, w, h, scale)` is unchanged | `layout_count()` |
| Shaping cache | Bucketed + borrowed lookups (zero allocation on hit); LRU evicts 1/8 when full | `bench_build()` |
| Incremental atlas upload | Dirty regions of the R8 atlas are uploaded; typing does not re-upload the whole atlas | — |
| Single draw call | All primitives share the SDF uber-quad | `prim_count()` |
| Lazy layout measurement | Single post-order cached pass, O(n·depth) → O(n) | — |
| First-frame buffer ramp | Instance buffer starts at 4096 primitives, doubles on demand | — |
| Incremental AX | Push only changed nodes | `ax_update_stats()` |

First-frame rendering, selection, IME composition, drag-selection, and similar scenarios no longer re-shape; on real GL hardware (Intel UHD 630) a frame takes about 16.7 ms (vsync).

### Fonts

```python
app.load_font("fonts/SourceHanSansSC-Regular.otf")   # register TTF/OTF (call before start / render_png)
app.set_sans_font("Source Han Sans SC")              # override the default sans-serif family
app.set_system_fonts(False)                          # skip system font scanning; use only registered fonts (saves memory / startup time)
```

The bundled font data is about 16 MB raw (MiSans Regular+Bold); the glyph atlas is a fixed 1024² (1 MB R8 + 4 MB RGBA).

### System Drag and Drop

Dropping files into the window dispatches `{"type":"drop","paths":[...]}` (multiple files dropped together are merged into one batch during `about_to_wait`); drag-enter / leave is signaled with `{"type":"drop_hover","active":true|false}`.

---

## Chapter 13: Python API Quick Reference

Goal: for table lookups only — no need to read straight through.

### Constructors (`hinoki_api.py`)

| Function | Signature highlights |
|---|---|
| `el / col / row / grid` | `el(key, role="column", **kw)`; `col(key, **kw)`; `row(key, **kw)`; `grid(key, columns=2, **kw)` |
| `text / link / button` | `text(key, label, **kw)`; `link(key, label, **kw)`; `button(key, label, **kw)` |
| `input / textarea / password` | `input(key, value="", **kw)`; `textarea` defaults to `multiline=True, height=96`; `password` sets `password=True` |
| `checkbox / switch / radio` | `(key, label, checked=False)` / `(key, label, checked=False)` / `(key, label, selected=False)` |
| `slider / progress` | `slider(key, value=50)`; `progress(key, value)` (0–100) |
| `scroll / divider / spacer` | `scroll(key, **kw)`; `divider(key)`; `spacer(height=8, key="spacer")` |
| `img / sparkline` | `img(key, path, width=None, height=80)`; `sparkline(key, values, **kw)` (default height 40) |
| `badge / tag / alert / avatar` | `badge(key, label)`; `tag(key, label, tone="neutral")`; `alert(key, message, kind="info")`; `avatar(key, initials, size=36)` |
| `toolbar / breadcrumb` | `toolbar(key, *children)`; `breadcrumb(key, items)` |
| `table` | `table(key, headers, rows, widths=None, header_bg="#E5E9F2", row_bg=None, fg="#141E33")` |
| `span` | `span(start, end, fg=None, bold=False)` |
| `modal / menu` | `modal(key, *content, width=460, height=None, bg="#FFFFFF", backdrop=True, dim=0.55)`; `menu(key, *items, x=0, y=0, width=180, item_height=36, bg="#1A2130")` |
| `patch / sync_children / find_node` | `patch(tx, *ops)` builds a transaction JSON; `sync_children(app, parent_id, children)` atomically replaces children; `find_node(app, node_id)` returns a semantic node dictionary |
| `Theme` and `LIGHT_THEME` / `DARK_THEME` | See Chapter 7 |
| Composite widgets | `Dropdown` / `Tabs` / `TabList` / `Stepper` / `Collapsing` / `Toast` / `WindowControls` / `FileDialog` / `MessageDialog` — see Chapters 8 and 9 |

### Common `El` Fields

`El(key, role, **kw)` accepts and outputs: `label`, `value`, `width`, `height`, `padding`, `padding_x`, `padding_y`, `gap`, `bg`, `fg`, `font_size`, `radius`, `enabled`, `multiline`, `password`, `scroll_y`, `cull`, `tooltip`, `image`, `icon`, `hover_bg`, `hover_fg`, `spans`, `wrap`, `overlay`, `anchor`, `min_width`, `max_width`, `columns`, `drag`.

`El.child(*children)` appends children and returns the element itself; `El.to_json()` serializes it to a JSON string.

### `hinoki.App` Methods

| Group | Methods |
|---|---|
| Tree and patches | `set_tree(json)`, `dump_tree(compact)`, `inspect(max_tokens=600, max_depth=6)`, `diff_tree()`, `apply_patch(patch_json)` |
| Rendering and fonts | `render_png(path, w, h)`, `load_font(path)`, `set_sans_font(family)`, `set_system_fonts(enabled)`, `adapter_info()` |
| Window | `set_window_title`, `set_window_size`, `set_min_size`, `set_window_decorations`, `set_window_resizable`, `set_window_topmost`, `center_window`, `set_window_icon`, `window_action`, `window_state`, `window_config` |
| Input and focus | `events()`, `set_focus(id)`, `edit_key(key, text, shift, ctrl)`, `hit_test(x, y)`, `viewport()`, `set_selection(id, anchor, focus)`, `selection_state(id)` |
| Scrolling | `scroll_to(id, offset)`, `scroll_by(id, delta)`, `ensure_visible(id)` |
| Accessibility | `ax_tree()`, `simulate_ax_action(action, id, value=None)` |
| IME | `ime_state()`, `simulate_ime(kind, text, sel=None)` |
| Animations | `animate(id, prop, to, stiffness=170.0, damping=26.0)`, `tick_animations(dt)` |
| Observation | `draw_count()`, `prim_count()`, `layout_count()`, `ax_active()`, `ax_update_stats()`, `bench_build(width=960, height=640, iters=50)` |
| Tracing | `start_trace(path)`, `stop_trace()`, `replay(path)` |
| Lifecycle | `start()` (non-blocking), `stop()`, `is_running()` |

---

## Chapter 14: Project Structure and Tests

### Directory Structure

| File | Notes |
|---|---|
| `src/model.rs` | `Node` tree, `PatchOp`, character-indexed selection, layout and scrolling, semantic tree / diff |
| `src/display.rs` | DisplayList construction (preedit / selection / caret / scrollbar / clip), R8 Atlas, headless rasterization |
| `src/renderer.rs` | wgpu + winit event loop, IME, keyboard/mouse editing, scrolling, AccessKit adaptation and action dispatch |
| `src/access.rs` | AccessKit `TreeUpdate` construction and accessibility tree JSON projection |
| `src/lib.rs` | Crate entry: module exports + `python` feature switch + wasm exports |
| `src/python.rs` | PyO3 `App` bindings (`python` feature only) |
| `src/app.rs` | High-level Rust API `App` |
| `src/build.rs` | Chainable `Node` builders and color helpers |
| `examples/todo.rs` | Complete pure Rust todo app (`HINOKI_HEADLESS=1` runs a scripted check and writes images) |
| `examples/counter.rs` | Minimal interactive example: `App` + builders + `start()` |
| `examples/native.rs` | Low-level example: driving `AppState` + `run_loop` directly |
| `tests/rust_api.rs` | Integration tests from a downstream perspective (public API only) |
| `hinoki_api.py` | Python declarative constructors and composite widgets |
| `demo.py` | Demo window: multiline selection, Chinese IME, scrolling list, spring animations |
| `demo_app.py` | Task list app: themes, event-driven patches, virtualized scrolling, animations |
| `tests_py/` | pytest suite for the Python bindings: protocol/AI loop, widgets, text/IME/RTL, layout/render pixels, AccessKit, regressions, screenshot baselines, performance budget. Real-window/Win32 IME/UIA tests carry the `live` marker and are skipped when `HINOKI_HEADLESS_ONLY=1` |
| `tests_py/test_screenshots.py` | Regenerates `screenshot.png`, `ime_preedit.png`, `scroll_top.png`, `scroll_bottom.png`, `selection_initial.png` headlessly and compares them with the committed baselines (fails above 5% changed pixels / mean delta 3) |
| `tests_py/test_perf.py` | Performance budget for `App.bench_build` (prints `[perf] … ms/build`) plus a no-relayout invariant for read-only queries |
| `tests_py/test_regressions.py` | 9 focused regression tests (P0/P1 fixes and window controls) |
| `tools/screenshot_diff.py` | CLI report/diff of regenerated screenshots against baselines (`--update` refreshes baselines after an intentional visual change) |
| `tests/patch_props.rs`, `fuzz/` | proptest properties (transactional rollback, JSON round trips) and a cargo-fuzz target for `apply_patch_json` |
| `practicality_test.py` | Headless end-to-end interaction of `demo_app` with screenshots |
| `mcp_server.py` | MCP stdio server |
| `web/` | wasm runtime sample page `index.html` / `app.js`, `build.ps1`, `serve.py` |
| `run.bat` | One-click build + install `hinoki.pyd` + run demo / self-tests |
| `.github/workflows/ci.yml` | CI: fmt + clippy (both feature sets) + tests + examples + docs + pytest (headless) + screenshot diff + perf budget + cross-platform + MSRV + cargo-deny + coverage + wasm check |

### Test Matrix

| Command | Coverage |
|---|---|
| `cargo fmt --check` | Formatting |
| `cargo clippy --all-targets -- -D warnings` (pure Rust and `--features python`) | Static checks |
| `cargo test` (release) | Unit tests, integration tests, proptest properties and doctests |
| `cargo doc --no-deps` | Documentation build |
| `python -m pytest tests_py -q` (headless CI: `HINOKI_HEADLESS_ONLY=1`) | Python bindings: protocol, widgets, text/IME/RTL, layout/render pixels, AccessKit, regressions, screenshot baselines, perf budget |
| `python tools/screenshot_diff.py . build/shots` | Screenshot regression report against the committed baselines |
| `python -m pytest tests_py/test_live_window.py -q -k live_window_smoke -s` | Real-window smoke (GPU adapter, first frame, redraw after patch, clean stop); CI runs it under Xvfb on Linux, and `cargo run --release --example window_smoke` on macOS (main-thread `App::run()`) |
| `python web/e2e.py` | Browser wasm end-to-end in headless Chromium (WebGPU/SwiftShader): canvas pixels, click→patch loop, direct patch, AccessKit projection |
| `cargo check --target wasm32-unknown-unknown --no-default-features` | Browser target compilation |
| `cargo package` | crates packaging integrity |
| `maturin build --release --locked --out dist` | Python wheel (compiled `hinoki` + `hinoki_api.py` + `mcp_server.py` + `hinoki-mcp`), built on Windows/Linux/macOS in CI |

### Release Checklist

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test --release
cargo doc --no-deps
cargo package
```

**Note**: With a local MinGW toolchain, linking `cdylib` in debug mode may fail with `export ordinal too large`; `cargo publish` may be run with `--no-verify` in that case (as long as release builds and the full test suite pass). If `~/.cargo/config.toml` configures a `source.crates-io` mirror, add `--registry crates-io` when publishing.

---

## Chapter 15: FAQ

### UI feels laggy or files open slowly?

First check which adapter `app.adapter_info()` reports. Windows defaults to GL hardware first, then other hardware, and finally software fallback (WARP). Older versions forced `force_fallback_adapter` (WARP software rasterization), costing hundreds of milliseconds per frame and making dialogs stall for seconds. Use `HINOKI_GPU=hardware` to force hardware; use `HINOKI_DEBUG=1` to inspect device-creation logs and tell whether the problem is in `request_device` or in rendering.

### Blurry text or ghosting at the top and bottom?

A pitfall fixed in the past: the GPU vertex skirt only adds a 2px outward margin for SDF shapes (rounded rectangles / line segments); glyph and image primitives use `margin = 0`; glyphs use integer pixel cells (only the whole-block origin is rounded, with a fixed integer line height). If you modify the render pipeline yourself, keep both of these rules.

### Colors look washed out?

The surface format uses non-sRGB `Bgra8Unorm`, not `Bgra8UnormSrgb`.

### Focus or selection lost after updating the UI?

Use `apply_patch` for local updates instead of rebuilding the whole tree with `set_tree`; keep input `id`s stable across rebuilds.

### `apply_patch` fails with `patch rejected (rolled back)`?

Patches are atomic: if any operation references a non-existent `id` or has an invalid field, the whole patch rolls back. Check that the target `id` is attached to the tree (`find_node` / `dump_tree` can confirm), and verify the `op` names and field spellings.

### Frameless window: buttons do not respond or the title bar will not drag?

- Put `drag="window"` on the title-bar `row`; interactive widgets (`button` / `input` / ...) automatically cut off `drag` inheritance;
- `WindowControls` needs events forwarded to `wc.handle(app, ev)`, otherwise clicks never trigger `window_action`.

### Dialog clicks pass through, or the dialog will not close?

While `FileDialog` / `MessageDialog` is open, the event loop should hand events to `handle(app, ev)` first (returning `True` means consumed); they bring their own `overlay` nodes and backdrop, so clicks do not fall through to layers below. When building an overlay manually with `modal()`, remember that the backdrop itself is also a node with `overlay=True`.

### The file picker hangs when entering a huge directory?

`FileDialog.MAX_ROWS = 300` renders only the first 300 rows of very large directories and shows a truncation notice; type the full path into the path box and press Enter to jump directly.

### Screenshot / automation cannot find the test window?

Match the window precisely by PID + title (`EnumWindows` + `GetWindowThreadProcessId`); when a background window must be brought to the top use `SetWindowPos(hwnd, HWND_TOPMOST, ...)` — `SetForegroundWindow` alone gets blocked by the Windows focus lock.

### `import hinoki` fails?

Make sure `hinoki.pyd` and the Python process are both 64-bit, that the file sits somewhere on `sys.path` (the repository root or the script's directory), and that it is the renamed `release` artifact built with `--features python`.

### Out of memory while compiling (cargo killed by the system)?

```bash
CARGO_BUILD_JOBS=1 cargo rustc --release --lib --features python -- -C codegen-units=1
```

### How do I run wasm?

See "Browser wasm" in Chapter 12: install the `wasm32-unknown-unknown` target and `wasm-bindgen-cli 0.2.130`, run `web/build.ps1`, then `python web/serve.py`.

### Troubleshooting Notes (for development)

1. Creating a window from a non-main thread on Windows requires `EventLoopBuilderExtWindows::with_any_thread(true)`.
2. cosmic-text `placement.top` is negative (`gy - p.top`); atlas UVs map precisely and shelves keep 2px padding, otherwise adjacent glyphs bleed as horizontal lines.
3. preedit highlight: `glyph.start/end` are already whole-run byte indices; do not add `preedit_start` again; selection byte indices must align to UTF-8 boundaries.
4. AccessKit 0.25: the role name is `Role::Label` (no `StaticText`), the method is `set_label`; focus goes through `TreeUpdate.focus`; winit 0.30 uses `EventLoop::<AppEvent>::with_user_event()` + `create_proxy()`, and the Adapter needs `accesskit_winit`'s `rwh_06` feature, plus `accesskit_unix` + `async-io` on Linux for the AT-SPI adapter.
5. For non-scrolling containers `clip=None` means no clipping (it must not be treated as invisible culling); scrollbars must be painted after children so they are not covered.

---

## Roadmap

- Real browser/GPU verification beyond CI's headless Chromium + SwiftShader WebGPU run (`web/e2e.py`), e.g. WebGL fallback and real GPUs on Windows/macOS browsers
- Virtualized list / table widgets and a data-binding layer
- Rich-text editing (rich text is currently read-only display)
- Real manual testing with Microsoft Pinyin (automated injection is limited by IMM context; synthetic preedit/commit covers the logic)

## Links

- Repository: <https://github.com/Kissshot-2003/hinoki>
- crates.io: <https://crates.io/crates/hinoki>
- Docs: <https://docs.rs/hinoki>
- Changelog: [`CHANGELOG.md`](../CHANGELOG.md)
- Issues: <https://github.com/Kissshot-2003/hinoki/issues>
- Related technologies: wgpu, winit, cosmic-text, swash, AccessKit, PyO3

## License

MIT — see [`LICENSE`](../LICENSE) for details.
