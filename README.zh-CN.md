# Hinoki

[English](README.md) | [简体中文](README.zh-CN.md)

[![CI](https://github.com/Kissshot-2003/hinoki/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/Kissshot-2003/hinoki/actions/workflows/ci.yml)
[![crates.io](https://img.shields.io/crates/v/hinoki.svg)](https://crates.io/crates/hinoki)
[![docs.rs](https://img.shields.io/docsrs/hinoki)](https://docs.rs/hinoki)
[![license](https://img.shields.io/crates/l/hinoki.svg)](https://github.com/Kissshot-2003/hinoki/blob/main/LICENSE)

**以 Rust 为核心、`wgpu` 渲染的 GUI 内核，UI 即数据。** 同一棵 `Node` 树同时投影给三类消费者——GPU 渲染器、可被 AI 读取的语义树、AccessKit 无障碍树——像素、读屏软件与 AI agent 共用同一份事实来源。

> crates.io 最新发布：**0.3.0**。本次次版本包含破坏性改动（收敛公共 API、结构化 `Error` 类型）；升级前请先阅读 [CHANGELOG.md](https://github.com/Kissshot-2003/hinoki/blob/main/CHANGELOG.md) 的升级说明。

![Hinoki 演示](https://raw.githubusercontent.com/Kissshot-2003/hinoki/main/screenshot.png)

## 能力概览

| 投影 | 入口 | 消费者 |
|---|---|---|
| GPU 渲染 | 同源 `DisplayList`（`wgpu` 上单 pass WGSL SDF uber-quad） | 屏幕像素 |
| 语义树 | `dump_tree` / `inspect` / `diff_tree` / 事务化 `apply_patch` | 程序与 AI agent |
| 无障碍树 | `ax_tree` 与 AccessKit 动作（适配器：Windows UIA、Linux AT-SPI、macOS NSAccessibility） | 读屏软件、键盘辅助技术 |

- **渲染**：`wgpu`/`winit`、无边框窗口、SDF 圆角矩形/线段/矢量图标、亚像素抗锯齿文字（dual-source blending，带单源回退）、彩色 emoji、图片、sparkline、裁剪与剔除。
- **布局**：行/列 flex、自动换行、网格、最小/最大宽度、轴向 padding、滚动容器、节点级虚拟化（`cull`）、overlay / modal / menu 弹层。
- **控件**：text、link、button、input、textarea、password、checkbox、switch、radio、slider、progress、image、sparkline、scroll、divider、table，以及 `hinoki_api.py` 里的 alert、tag、badge、avatar、toolbar、breadcrumb、tabs、stepper 组合助手。
- **输入与文本**：鼠标、键盘、IME preedit/commit、剪贴板、撤销/重做、字形簇安全编辑、RTL 视觉导航、窗口拖拽缩放、画布内 `FileDialog` / `MessageDialog` / `Toast`。
- **AI 原生**：带 token 预算的 `inspect`、可 diff 的语义树、失败自动回滚的原子补丁、JSONL trace/replay、MCP stdio 服务器（`mcp_server.py`）以及浏览器 `wasm` 运行时。
- **两套等价 API**：纯 Rust 库（默认，无需 Python）；可选 Python 绑定（`python` feature，abi3 CPython ≥ 3.9）。

## 安装与运行

**Rust**（纯库，无需 Python）：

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

完整交互应用见 [`examples/todo.rs`](https://github.com/Kissshot-2003/hinoki/blob/main/examples/todo.rs)（`cargo run --release --example todo`）；`examples/counter.rs`、`examples/native.rs`、`examples/window_smoke.rs` 分别覆盖最小应用、低层入口与真实窗口冒烟。

**Python 绑定**（PyPI 发行包 [`hinoki-gui`](https://pypi.org/project/hinoki-gui/)，import 模块名仍为 `hinoki`；发布 tag 会通过 Trusted Publishing 上传 PyPI，CI 同时构建 sdist 与 wheel——Windows x64、Linux x86_64/aarch64 `manylinux_2_28`、macOS x86_64/arm64——并附在每个 GitHub Release 上）：

```bash
pip install hinoki-gui
```

或用 maturin 从源码构建：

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

Windows 上 `run.bat` 会构建扩展并运行 demo；`run.bat selftest` 运行 pytest 套件。

## 文档

- **完整教程**（15 章：环境搭建、快速开始、布局、控件、事件与补丁、样式主题、窗口层、AI/MCP、Rust 库用法、进阶主题、API 速查、测试、FAQ）：[English](https://github.com/Kissshot-2003/hinoki/blob/main/docs/tutorial.md) · [简体中文](https://github.com/Kissshot-2003/hinoki/blob/main/docs/tutorial.zh-CN.md)
- **API 文档**：<https://docs.rs/hinoki>
- [CHANGELOG.md](https://github.com/Kissshot-2003/hinoki/blob/main/CHANGELOG.md) · [CONTRIBUTING.md](https://github.com/Kissshot-2003/hinoki/blob/main/CONTRIBUTING.md) · [SECURITY.md](https://github.com/Kissshot-2003/hinoki/blob/main/SECURITY.md) · [CODE_OF_CONDUCT.md](https://github.com/Kissshot-2003/hinoki/blob/main/CODE_OF_CONDUCT.md)

## 质量与 CI

每次推送到 `main` 与每个 PR 都会在 GitHub Actions 上运行完整 CI：

- **正确性**：`cargo fmt --check`、双 feature 的 `clippy -D warnings`、单元与集成测试、事务补丁与 JSON 往返的 proptest 属性测试、doctest、文档构建、MSRV 1.90 检查。
- **SemVer**：`semver` job 用 `cargo-semver-checks` 对比 crates.io 最新正式版；对 Rust 公开 API 的破坏性改动必须伴随对应版本号提升（0.x 提次版本，1.0 起提主版本）。
- **供应链**：`cargo-deny`（advisories / licenses / bans / sources）、Dependabot、actions 固定到提交 SHA、最小权限工作流、tag 触发 crates.io Trusted Publishing。
- **Python**：pytest 套件（协议/AI 闭环、控件、文本/IME/RTL、布局/渲染像素、AccessKit、回归、截图基准、性能预算）、截图回归对比、sdist 与 maturin wheel（Windows x64、Linux x86_64/aarch64 `manylinux_2_28`、macOS x86_64/arm64；宿主架构 wheel 从 `site-packages` 冒烟，交叉编译 wheel 做内容检查），以及 `apply_patch_json` 的 cargo-fuzz 目标。
- **真实平台**：Linux（Xvfb + Mesa Vulkan 软件渲染）与 macOS（Metal）的真实 GPU 窗口冒烟；无头 Chromium（WebGPU on SwiftShader）里的 wasm 端到端测试，覆盖帧渲染、点击→补丁闭环、直接补丁与 AccessKit 投影。

| 平台 | CI 已验证 | 说明 |
|---|---|---|
| Windows x64 | 测试、pytest、文档、wheel、截图、性能 | 主目标平台；UIA 无障碍检查在本地运行（`pytest -m live`） |
| Linux x64 | 测试、真实窗口冒烟 + AT-SPI 桥（llvmpipe Vulkan）、`manylinux_2_28` wheel、wasm e2e | AT-SPI 由 `tools/linux_atspi_smoke.sh` 验证 |
| Linux arm64 | `manylinux_2_28` wheel（交叉编译，做内容检查） | 未在 arm64 runner 上实际运行 |
| macOS x64 | 测试、Metal 真实窗口冒烟、wheel | 请在 `main` 中用阻塞的 `App::run()`；AppKit 不支持非阻塞 `App::start()` |
| macOS arm64 | `arm64` wheel（在 Intel runner 上交叉编译，做内容检查） | 未在 arm64 runner 上实际运行 |
| wasm32 | 编译检查、wasm-bindgen 包、浏览器 e2e | 需要 WebGPU；用 `hinoki_load_font` 注册字体（内置拉丁字体，中文需自行注册 CJK 字体） |

## 项目状态

Hinoki 仍处于 pre-1.0：次版本可能包含破坏性改动，补丁版本不会。稳定公共 API 是 crate 根与 `prelude` 导出的内容（`App`、`Node` 及其构造器、`PatchRequest`/`PatchOp`/`TextSpan`、`WindowConfig`/`WindowIcon`、`Error`、颜色助手，以及低层 `AppState`/`run_loop`/`default_tree` 入口）。

尚未完成：富文本编辑、数据绑定层、虚拟化表格控件，以及真实输入法的人工测试（已有合成 preedit/commit 覆盖逻辑）。

## 许可证

MIT — 见 [LICENSE](https://github.com/Kissshot-2003/hinoki/blob/main/LICENSE)。
