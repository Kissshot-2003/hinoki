# Hinoki

[English](README.md) | [简体中文](README.zh-CN.md)

[![CI](https://github.com/Kissshot-2003/hinoki/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/Kissshot-2003/hinoki/actions/workflows/ci.yml)
[![crates.io](https://img.shields.io/crates/v/hinoki.svg)](https://crates.io/crates/hinoki)
[![docs.rs](https://img.shields.io/docsrs/hinoki)](https://docs.rs/hinoki)
[![license](https://img.shields.io/crates/l/hinoki.svg)](https://github.com/Kissshot-2003/hinoki/blob/main/LICENSE)

**A Rust-native `wgpu` GUI core where UI is data.** One `Node` tree is projected to three consumers at once — the GPU renderer, an AI-readable semantic tree, and the AccessKit accessibility tree — so pixels, assistive technology and AI agents all operate on the same source of truth.

> Latest release on crates.io: **0.3.0** — this minor release contains breaking changes (fenced public API, structured `Error` type); see [CHANGELOG.md](https://github.com/Kissshot-2003/hinoki/blob/main/CHANGELOG.md) for the upgrade notes.

![Hinoki demo](https://raw.githubusercontent.com/Kissshot-2003/hinoki/main/screenshot.png)

## What you get

| Projection | Entry points | Consumer |
|---|---|---|
| GPU rendering | Same-source `DisplayList` (single-pass WGSL SDF uber-quad on `wgpu`) | Pixels on screen |
| Semantic tree | `dump_tree` / `inspect` / `diff_tree` / transactional `apply_patch` | Programs and AI agents |
| Accessibility tree | `ax_tree` + AccessKit actions (adapters for Windows UIA, Linux AT-SPI and macOS NSAccessibility) | Screen readers, keyboard AT |

- **Rendering**: `wgpu`/`winit`, frameless windows, SDF rounded rects/lines/icons, subpixel-antialiased text (dual-source blending with a single-source fallback), colour emoji, images, sparklines, clip + cull.
- **Layout**: row/column flex, wrapping, grid, min/max width, axis padding, scroll containers, node-level virtualization (`cull`), overlay/modal/menu layers.
- **Widgets**: text, link, button, input, textarea, password, checkbox, switch, radio, slider, progress, image, sparkline, scroll, divider, table — plus alert, tag, badge, avatar, toolbar, breadcrumb, tabs and stepper helpers in `hinoki_api.py`.
- **Input & text**: mouse, keyboard, IME preedit/commit, clipboard, undo/redo, grapheme-safe editing, RTL visual navigation, window drag/resize, in-canvas `FileDialog` / `MessageDialog` / `Toast`.
- **AI-native**: token-budgeted `inspect`, diffable semantic trees, atomic patches with rollback, JSONL trace/replay, an MCP stdio server (`mcp_server.py`) and a browser `wasm` runtime.
- **Two equivalent APIs**: a pure-Rust library (default, no Python needed) and optional Python bindings (`python` feature, abi3 CPython ≥ 3.9).

## Install and run

**Rust** (pure library, no Python):

```bash
cargo add hinoki
```

```rust
use hinoki::prelude::*;

fn main() {
    let app = App::new();
    app.set_tree(
        Node::column("root")
            .padding(16.0)
            .gap(8.0)
            .child(Node::text("title", "Counter"))
            .child(Node::button("inc", "+1")),
    );
    assert!(app.click("inc"));
    let events = app.events();
    assert_eq!(events[0]["type"], "click");
    assert_eq!(events[0]["id"], "inc");
    println!("{}", app.dump_tree(true));
}
```

A complete interactive app is in [`examples/todo.rs`](https://github.com/Kissshot-2003/hinoki/blob/main/examples/todo.rs) (`cargo run --release --example todo`); `examples/counter.rs`, `examples/native.rs` and `examples/window_smoke.rs` cover the minimal, low-level and real-window paths.

**Python bindings** (PyPI distribution [`hinoki-gui`](https://pypi.org/project/hinoki-gui/), import name `hinoki`; release tags publish it with Trusted Publishing and CI also attaches the sdist and wheels — Windows x64, Linux x86_64/aarch64 on `manylinux_2_28`, macOS x86_64/arm64 — to every GitHub Release):

```bash
pip install hinoki-gui
```

Or build from source with maturin:

```bash
python -m pip install maturin
maturin build --release --locked --out dist
python -m pip install dist/hinoki_gui-*.whl
```

```python
import hinoki
from hinoki_api import button, col, patch, text

app = hinoki.App()
app.set_tree(
    col("root", padding=12, gap=8)
    .child(text("title", "Hello Hinoki"))
    .child(button("go", "Click me"))
    .to_json()
)
app.apply_patch(patch("go", {"op": "click", "id": "go"}))
app.render_png("hello.png", 480, 240)
print(app.dump_tree(True))
```

On Windows, `run.bat` builds the extension and runs the demo; `run.bat selftest` runs the pytest suite.

## Documentation

- **Full tutorial** (15 chapters: setup, quick start, layout, widgets, patches, themes, window layer, AI/MCP, Rust library, advanced topics, API reference, tests, FAQ): [English](https://github.com/Kissshot-2003/hinoki/blob/main/docs/tutorial.md) · [简体中文](https://github.com/Kissshot-2003/hinoki/blob/main/docs/tutorial.zh-CN.md)
- **API reference**: <https://docs.rs/hinoki>
- [CHANGELOG.md](https://github.com/Kissshot-2003/hinoki/blob/main/CHANGELOG.md) · [CONTRIBUTING.md](https://github.com/Kissshot-2003/hinoki/blob/main/CONTRIBUTING.md) · [SECURITY.md](https://github.com/Kissshot-2003/hinoki/blob/main/SECURITY.md) · [CODE_OF_CONDUCT.md](https://github.com/Kissshot-2003/hinoki/blob/main/CODE_OF_CONDUCT.md)

## Quality and CI

Every push to `main` and every pull request runs the CI suite on GitHub Actions:

- **Correctness**: `cargo fmt --check`, `clippy -D warnings` for both feature sets, unit + integration tests, proptest properties for transactional patches and JSON round trips, doctests, docs build, MSRV 1.90 check.
- **SemVer**: a `semver` job runs `cargo-semver-checks` against the latest crates.io release; a breaking change to the public Rust API must come with the matching version bump (minor while 0.x, major from 1.0).
- **Supply chain**: `cargo-deny` (advisories, licenses, bans, sources), Dependabot, actions pinned to commit SHAs, least-privilege workflow permissions, crates.io Trusted Publishing on tags.
- **Python**: pytest suite (protocol/AI loop, widgets, text/IME/RTL, layout/render pixels, AccessKit, regressions, screenshot baselines, performance budget), screenshot regression against committed baselines, an sdist plus maturin wheels for Windows x64, Linux x86_64/aarch64 (manylinux_2_28) and macOS x86_64/arm64 (host wheels smoke-tested from `site-packages`, cross-compiled wheels inspected), plus a cargo-fuzz target for `apply_patch_json`.
- **Real platforms**: a real GPU window smoke test on Linux (Xvfb + Mesa Vulkan) and macOS (Metal); a browser end-to-end test of the `wasm` runtime in headless Chromium with WebGPU (SwiftShader) covering frame rendering, click→patch loop, direct patches and the AccessKit projection.

| Platform | Verified in CI | Notes |
|---|---|---|
| Windows x64 | tests, pytest, docs, wheel, screenshots, perf | primary target; UIA accessibility checks run locally (`pytest -m live`) |
| Linux x64 | tests, real-window smoke + AT-SPI bridge (llvmpipe Vulkan), `manylinux_2_28` wheel, wasm e2e | AT-SPI verified via `tools/linux_atspi_smoke.sh` |
| Linux arm64 | `manylinux_2_28` wheel (cross-compiled, inspected) | not executed on an arm64 runner |
| macOS x64 | tests, real Metal window smoke, wheel | use blocking `App::run()` from `main`; non-blocking `App::start()` is not supported by AppKit |
| macOS arm64 | `arm64` wheel (cross-compiled on the Intel runner, inspected) | not executed on an arm64 runner |
| wasm32 | compile check, wasm-bindgen bundle, browser e2e | needs WebGPU; register a font with `hinoki_load_font` (a Latin font is bundled, add a CJK font for Chinese text) |

## Status

Hinoki is pre-1.0: minor releases may contain breaking changes, patch releases do not. The stable public API is what the crate root and `prelude` export (`App`, `Node` and its builders, `PatchRequest`/`PatchOp`/`TextSpan`, `WindowConfig`/`WindowIcon`, `Error`, color helpers, and the low-level `AppState`/`run_loop`/`default_tree` hooks).

Not there yet: rich-text editing, a data-binding layer, virtualized table widgets, and real-device manual IME testing (synthetic preedit/commit is covered).

## License

MIT — see [LICENSE](https://github.com/Kissshot-2003/hinoki/blob/main/LICENSE).
