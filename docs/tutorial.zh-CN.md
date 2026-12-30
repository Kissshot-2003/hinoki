# Hinoki 教程

[English](tutorial.md) | [简体中文](tutorial.zh-CN.md) | [项目 README](../README.md)

[![CI](https://github.com/Kissshot-2003/hinoki/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/Kissshot-2003/hinoki/actions/workflows/ci.yml)
[![crates.io](https://img.shields.io/crates/v/hinoki.svg)](https://crates.io/crates/hinoki)
[![docs.rs](https://img.shields.io/docsrs/hinoki)](https://docs.rs/hinoki)
[![license](https://img.shields.io/crates/l/hinoki.svg)](../LICENSE)

> 当前版本 **0.3.0**（早期原型，pre-1.0，API 可能变动；此前的 0.1.0–0.1.2 已撤回，详见 [`CHANGELOG.md`](../CHANGELOG.md)）。

![Hinoki demo](../screenshot.png)

Hinoki 是一个用 Rust 编写的原生 GUI 框架原型：**wgpu 渲染核心 + 声明式节点树 + Python 绑定**。
它遵循「**UI 即数据**」的设计原则——应用只维护一棵 `Node` 树，框架把同一棵树同时投影为三种消费者可读的形式，让屏幕渲染、辅助技术（AccessKit：Windows 上为 UIA、Linux 上为 AT-SPI、macOS 上为 NSAccessibility）与 AI 工具操作的是同一份真相。

---

## 教程简介

### Hinoki 是什么

一句话概括：**你写一棵树，Hinoki 负责把它画出来、读出来、并且让 AI 也能操作它。**

| 投影 | 入口 | 消费者 |
|---|---|---|
| GPU 渲染 | 同源 DisplayList（单 pass WGSL SDF uber-quad） | 屏幕上的像素 |
| 语义树 | `dump_tree` / `inspect` / `diff_tree` | 程序与 AI agent |
| 无障碍树 | `ax_tree` / AccessKit → UIA（Windows）、AT-SPI（Linux）、NSAccessibility（macOS） | 读屏器、键盘辅助技术 |

框架提供两套对等的 API：

- **纯 Rust 库**（默认 feature，无需 Python）：`hinoki::App` + 链式 `Node` 构造器；
- **Python 绑定**（`--features python` 编译为 `hinoki.pyd`）：声明式 `hinoki_api.py` + `hinoki.App`。

### 核心特性

- **GPU 渲染**：单 pass WGSL SDF uber-quad instanced draw（`draw(0..6, 0..N)`），矩形 / 线段 / 字形统一 80B `Prim`；cosmic-text + swash 整形，R8 遮罩图集 + RGBA 图集（1024² shelf 分配）。
- **清晰文字**：自研 `GlyphRasterizer` 输出亚像素覆盖率（R/G/B 三通道），GPU 端 dual-source blending 逐通道混合，不支持时自动降级单源着色器；字形图元使用整数像素单元、不加顶点裙边，避免发虚与重影。
- **AI 原生接口**：`dump_tree` / `inspect(max_tokens, max_depth)` / `diff_tree` / 事务化 `apply_patch`（失败原子回滚）/ `start_trace`·`stop_trace`·`replay` / `render_png` / `bench_build`。
- **统一输入路径**：AI patch、鼠标、键盘、IME、AccessKit 动作全部汇入 `commit_patch` / `dispatch_action` / `set_focus_inner`。
- **中文输入（IME）**：Windows IMM/TSF 组合串（preedit）与提交串（commit）分离渲染，preedit 下划线、候选窗跟随光标。
- **文本编辑与选区**：多行 / 单行输入、Shift 扩选、Ctrl 词跳转、Ctrl+A/C/X/V、Ctrl+Z/Y、字形簇感知删除、双击选词 / 三击选行、完整 RTL 视觉顺序交互。
- **控件**：`text/link/button/input/textarea/password/checkbox/switch/radio/slider/progress/image/spark/scroll/divider` 以及 `alert/tag/badge/avatar/toolbar/breadcrumb/table/grid`，均有 AccessKit 角色与动作映射。
- **布局**：行 / 列 flex、`wrap=True` 自动换行、`grid(columns=N)`、`min_width/max_width`、`padding_x/padding_y`、滚动容器与 `cull=True` 虚拟化。
- **框架窗口层**：无边框窗口、`drag="window"` 拖动与双击最大化、6px 边缘缩放带、`WindowControls` 矢量图标按钮、画布内 `FileDialog` / `MessageDialog` / `Toast`。
- **弹簧动画**：`animate(id, prop, to)` 可动画 `width/height/padding/gap/radius/font_size/scroll_y`。
- **MCP 服务器**：`mcp_server.py` 以 stdio JSON-RPC 暴露 UI 读写、事件与截图工具，agent 可直接构建与操作界面。
- **浏览器 wasm 运行时**：`wasm32-unknown-unknown` 目标已接入，`web/` 提供示例页与构建脚本；CI 还会构建 wasm 包并在 headless Chromium 中运行端到端测试（`web/e2e.py`：画布像素、点击→补丁闭环、AccessKit 投影）。

### 谁适合阅读本教程

本教程面向想要**快速上手 Hinoki 并做出可交互界面**的开发者：

- 会 Rust 或 Python 任一即可（两套 API 对等，可按需跳读）；
- 不需要 GPU 编程经验，渲染细节在第 12 章按需查阅；
- 想把 UI 开放给 AI / 自动化测试的开发者，请重点阅读第 10 章。

### 本教程约定

- 标注 `python` 的实例用 `hinoki.pyd` + `hinoki_api.py`，标注 `rust` 的实例用 crate 默认 feature；
- 每个实例都可以独立运行；无窗口示例（headless）可直接在终端验证；
- **注意**：表示容易踩的坑或版本差异，建议不要跳过。

---

## 教程目录

| 章节 | 内容 |
|---|---|
| [第 1 章 环境搭建](#第-1-章-环境搭建) | 前置条件、编译、安装 `hinoki.pyd`、环境变量 |
| [第 2 章 快速开始](#第-2-章-快速开始) | 第一个 Rust 窗口、第一个 Python 窗口、无窗口运行 |
| [第 3 章 核心概念与三投影](#第-3-章-核心概念与三投影) | `Node` 树、语义树 / 无障碍树 / 渲染、`inspect` |
| [第 4 章 布局](#第-4-章-布局) | 行 / 列 / 网格、内边距、换行、滚动、overlay |
| [第 5 章 控件](#第-5-章-控件) | 常用控件清单与属性 |
| [第 6 章 事件与补丁](#第-6-章-事件与补丁) | 事件类型、`patch` 操作、事务回滚、局部更新 |
| [第 7 章 样式与主题](#第-7-章-样式与主题) | 颜色、`Theme` token、亮 / 暗主题 |
| [第 8 章 组合控件](#第-8-章-组合控件) | `Dropdown` / `Tabs` / `Stepper` / `Collapsing` / `Toast` / `modal` / `menu` |
| [第 9 章 窗口层与画布内对话框](#第-9-章-窗口层与画布内对话框) | 无边框窗口、`WindowControls`、`FileDialog`、`MessageDialog` |
| [第 10 章 AI 接口与 MCP](#第-10-章-ai-接口与-mcp) | `inspect` / `diff_tree` / trace 回放 / MCP 工具 |
| [第 11 章 Rust 库使用](#第-11-章-rust-库使用) | Cargo 依赖、`App` / `Node` API、examples |
| [第 12 章 进阶主题](#第-12-章-进阶主题) | 富文本、动画、无障碍、多窗口、wasm、性能设计 |
| [第 13 章 Python API 速查](#第-13-章-python-api-速查) | 构造函数、`App` 方法、`El` 字段表 |
| [第 14 章 项目结构与测试](#第-14-章-项目结构与测试) | 目录说明、测试矩阵、CI |
| [第 15 章 常见问题](#第-15-章-常见问题) | FAQ 与排障备忘 |

---

## 第 1 章 环境搭建

本章目标：把 Hinoki 在本机跑起来，并确认自测通过。

### 前置条件

| 组件 | 要求 | 说明 |
|---|---|---|
| Rust | stable（含 `cargo`） | 渲染核心与绑定 |
| Python | 3.9+（开发机 3.13 验证） | 仅 Python 绑定需要；纯 Rust 不需要 |
| 平台 | Windows 实测 | Linux / macOS 在 CI 做 `check`、单测与真实窗口冒烟；wasm 在 CI 构建并在 headless Chromium 中做端到端测试 |

### 获取源码

```bash
git clone https://github.com/Kissshot-2003/hinoki
cd hinoki
```

### 方式 A：一键脚本（Windows）

```bat
run.bat            :: 编译 + 拷贝 hinoki.pyd + 运行 demo.py
run.bat selftest   :: 编译 + 运行 Python 测试套件（pytest，tests_py/）
```

`run.bat` 会先尝试 `cargo build --release --features python --offline`，缓存缺失时自动联网重试，并自动识别自定义的 `CARGO_TARGET_DIR`。

### 方式 B：手动编译 Python 绑定

```bash
cargo build --release --features python
```

编译产物是 `target/release/hinoki.dll`（Linux/macOS 为 `libhinoki.so` / `libhinoki.dylib`），复制并改名为 `hinoki.pyd`（Linux / macOS 为 `hinoki.so`）放在仓库根目录即可 `import hinoki`：

```bat
copy /Y target\release\hinoki.dll hinoki.pyd
```

**注意**：`python` 是可选 feature（`abi3-py39` + PyO3 extension-module）；不启用时 crate 构建为纯 Rust 库，不需要 Python 环境。

### 方式 C：纯 Rust（不装 Python）

```bash
cargo run --release --example counter    # 最小交互窗口
cargo run --release --example native     # 低层 AppState + run_loop
cargo run --release --example todo       # 完整待办应用
```

### 方式 D：作为依赖引入

```toml
[dependencies]
hinoki = "0.3"                                        # 纯 Rust 库
# hinoki = { version = "0.3", features = ["python"] }  # 构建 Python 扩展时
```

（crates.io 上当前版本为 0.3.0，0.1.x 已撤回；本地开发也可用 `path = "../hinoki"` 依赖。）

### 验证安装

```bat
python -m pip install pytest pillow  :: 安装测试依赖（一次）
python -m pytest tests_py -q        :: Python 绑定测试套件（协议、控件、文本/IME、AX、渲染、截图、性能）
python demo.py                      :: 打开演示窗口
```

### 环境变量（仅实时窗口，须在 `App.start()` 前设置）

| 变量 | 取值 | 作用 |
|---|---|---|
| `HINOKI_GPU` | `hardware` / `software` | 强制只用硬件 / 只用软件回退适配器 |
| `HINOKI_BACKEND` | `vulkan` / `dx12` / `gl`，可逗号组合 | 限定 `wgpu::Instance` 后端 |
| `HINOKI_NO_DUAL` | `1` | 调试用，强制单源着色器 |
| `HINOKI_DEBUG` | `1` | stderr 打印适配器与设备创建阶段日志 `[hinoki] ...` |

**注意**：Windows 默认依次尝试 GL 硬件 → 其他硬件后端 → 软件回退（WARP）。DX12 / Vulkan 的 `request_device` 在部分 Intel 驱动上可能崩溃，因此 GL 优先。

---

## 第 2 章 快速开始

本章目标：分别用 Rust 和 Python 写出第一个可交互窗口，并学会无窗口运行。

### 第一个 Rust 窗口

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

    // 非阻塞启动：事件循环在自己的线程，主线程轮询事件并更新树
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

运行：`cargo run --release --example counter`。

- `Node::column(...).child(...)` 链式构造节点树；
- `app.start()` 非阻塞，`app.run()` 阻塞直到窗口关闭；
- `app.events()` 返回 `Vec<serde_json::Value>`，事件字段用 `ev["type"]` / `ev["id"]` 读取。

### 第一个 Python 窗口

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
            # 只改发生变化的那一个节点
            app.apply_patch(patch("inc", {"op": "set_label", "id": "count",
                                          "label": f"{count} clicks"}))
    time.sleep(0.016)
```

与 Rust 版对比：

| 步骤 | Rust | Python |
|---|---|---|
| 建窗口 | `App::new()` | `hinoki.App()` |
| 提交树 | `app.set_tree(node)` | `app.set_tree(el.to_json())` |
| 取事件 | `app.events() -> Vec<Value>` | `json.loads(app.events())` |
| 局部更新 | `app.apply_patch(&PatchRequest { .. })` 或 `apply_patch_json` | `app.apply_patch(patch(tx, *ops))` |
| 点击（脚本） | `app.click("inc")` | `patch(tx, {"op": "click", "id": "inc"})` |

### 无窗口运行（headless）

自动化、测试与 AI 场景不需要打开窗口——同一套输入路径在无窗口模式下完全可用：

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

# 与鼠标点击走同一条 dispatch 路径
app.apply_patch(patch("t1", {"op": "click", "id": "go"}))
print(app.events())
# [{"count":1,"id":"go","label":"Go","type":"click"}]

app.render_png("hello.png", 320, 160)   # CPU 光栅化，与 GPU 同源 DisplayList
```

**注意**：Python 绑定没有 `app.click()`，脚本点击使用补丁 `{"op": "click", "id": ...}`（可带 `count` 模拟双击 / 三击）；Rust 的 `App::click(id)` 是便捷封装。

---

## 第 3 章 核心概念与三投影

本章目标：理解「一棵树、三种投影」，并学会用 `dump_tree` / `inspect` / `ax_tree` 观察界面。

### Node 树

一切界面元素都是 `Node`：

```python
from hinoki_api import col, row, text, button, hex_color

ui = (
    col("root", padding=20, gap=10, bg=hex_color("#F4F6FA"))
    .child(text("title", "待办", font_size=22))
    .child(row("add", gap=8)
           .child(button("add_btn", "添加", width=80)))
)
```

每个节点至少包含 `id` 与 `role`，其余是数据字段：

| 字段 | 类型 | 作用 |
|---|---|---|
| `id` | str | 全树唯一标识；事件、补丁、焦点、无障碍都按 `id` 定位 |
| `role` | str | `column/row/text/button/input/scroll/...`，决定布局、绘制、AX 角色与交互 |
| `label` / `value` | str | 展示文本 / 当前值（输入框、勾选 `"1"/"0"`、滑块进度等） |
| `width` / `height` | float? | 显式尺寸；`None` 交给布局推算 |
| `min_width` / `max_width` | float? | 宽度约束 |
| `padding`、`padding_x`、`padding_y`、`gap` | float | 内边距与子项间距 |
| `bg` / `fg` | `[r,g,b,a]`? | 背景色 / 前景色（0–1 浮点，用 `hex_color("#216EEA")` 生成） |
| `font_size` / `radius` | float | 字号 / 圆角 |
| `enabled` | bool | 禁用后不响应交互 |
| `multiline` / `password` | bool | 输入框多行 / 掩码 |
| `scroll_y` / `cull` | float / bool | 滚动偏移 / 滚动容器节点级虚拟化 |
| `tooltip` / `icon` / `image` | str? | 悬浮提示 / 内置矢量图标 / 图片路径 |
| `hover_bg` / `hover_fg` | `[r,g,b,a]`? | 悬停背景 / 前景覆盖 |
| `spans` | list | 富文本分段样式 `[span(start, end, fg, bold)]` |
| `wrap` | bool | 文本自动换行并按视觉行数增高 |
| `overlay` / `anchor` | bool / `[x,y,w,h]` | 弹层不占布局 / 锚定矩形 |
| `columns` | int? | `grid` 每行等宽列数 |
| `drag` | str? | `"window"` 拖动窗口，`"resize:e\|w\|n\|s\|ne\|nw\|se\|sw"` 缩放 |

**注意**：`id` 必须唯一。补丁、`find_node`、`set_focus` 都按 `id` 查找；重复 `id` 会让定位落到第一处。

### 三种投影

**1）语义树 `dump_tree(compact)`**：返回 JSON 字符串，含 `id/role/label/value/enabled/bounds`（布局后的矩形），输入框附带 `selection`，滚动容器附带 `scroll_y/scroll_max/content_height`。`compact=True` 省略无语义的空容器，适合给 AI 看。

**2）AI 视图 `inspect(max_tokens, max_depth)`**：在 token 预算内优先保留可交互节点与有文本的节点，返回 `{est_tokens, truncated, tree}`。

**3）无障碍树 `ax_tree()`**：AccessKit 投影后的节点列表（`role` 为 `button/text_input/checkbox/switch/radio_button/slider/progress_indicator/...`）。

**4）渲染**：`render_png(path, w, h)` 用与 GPU 同源的 DisplayList 做 CPU 光栅化，直接出图。

实例——把上面的树送进来看看：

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

输出（节选，坐标由布局计算）：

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

**注意**：`inspect` 与 `render_png` 之前会先做一次布局，因此 headless 下的 `bounds` 与真实窗口一致。

---

## 第 4 章 布局

本章目标：掌握 Hinoki 的 flex 布局规则与常用尺寸控制。

### 容器类型

| 容器 | 构造 | 布局行为 |
|---|---|---|
| 列 | `col(key, gap=..., padding=...)` | 子项自上而下排列 |
| 行 | `row(key, ...)` | 子项自左向右排列，`gap` 生效，`wrap=True` 自动折行 |
| 网格 | `grid(key, columns=3, ...)` | 每行 `columns` 个等宽单元，超出自动换行 |
| 滚动 | `scroll(key, height=240, cull=True)` | 列布局 + 纵向滚动条 + 可选虚拟化 |
| 弹层 | `overlay=True`（或 `modal()` / `menu()`） | 不参与流式布局，最后绘制，命中优先 |

### 尺寸与间距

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

要点：

- `padding` 四边相同；`padding_x` / `padding_y` 可单独覆盖水平 / 垂直方向（未设时回退到 `padding`）；
- `width` / `height` 显式给值时优先；`row` / `col` 中显式宽度的子项不会自动撑满剩余空间；
- 子项未指定宽度时，`column` 中通常铺满容器宽度，`row` 中通常按内容宽度（文本实际测量值）排布；
- `wrap=True` 的 `text` 按真实整形（换行 / 中英混排 / CJK 断行）计算视觉行数自动增高；
- `scroll` 的内容超出高度后可滚轮滚动、拖拽滚动条，或由 `ensure_visible(id)` 自动滚动到指定节点。

**注意**：`overlay=True` 的节点（弹层、菜单、对话框）不占父容器布局，也不会把行内其它子项挤开；需要定位时用 `anchor=[x, y, w, h]`。

---

## 第 5 章 控件

本章目标：知道有哪些控件、怎么造、交互后发什么事件。

### 基础控件

| 控件 | Python 构造 | role | 说明 / 事件 |
|---|---|---|---|
| 文本 | `text(key, label)` | `text` | `wrap=True` 自动换行；`spans=[...]` 富文本；无交互 |
| 链接 | `link(key, label)` | `link` | 点击发 `click`，默认蓝色 |
| 按钮 | `button(key, label)` | `button` | 点击发 `click`（含 `label` 与 `count`）；`enabled=False` 禁用 |
| 单行输入 | `input(key, value="")` | `input` | 输入发 `change`；Enter 发 `submit` |
| 多行输入 | `textarea(key, value="")` | `input` (multiline) | 同上，默认高度 96 |
| 密码 | `password(key, value="")` | `input` (password) | 掩码显示，语义树中 `value` 为圆点 |
| 复选框 | `checkbox(key, label, checked=False)` | `checkbox` | 切换发 `change`，`value` 为 `"1"` / `"0"` |
| 开关 | `switch(key, label, checked=False)` | `switch` | 同上 |
| 单选框 | `radio(key, label, selected=False)` | `radio` | 同组互斥由调用方维护 |
| 滑块 | `slider(key, value=50)` | `slider` | 值 0–100；拖动或方向键发 `change` |
| 进度条 | `progress(key, value)` | `progress` | 0–100 只读展示 |
| 滚动容器 | `scroll(key, **kw)` | `scroll` | 见第 4 章；`cull=True` 开启节点级虚拟化 |
| 分隔线 | `divider(key)` | `divider` | 1px 横线，不进入无障碍树 |
| 占位 | `spacer(height=8)` | `column` | 固定高度间距 |

### 展示组件

| 组件 | 构造 | 说明 |
|---|---|---|
| 徽章 | `badge(key, label, bg=..., fg=...)` | 小号圆角标签 |
| 状态标签 | `tag(key, label, tone="neutral")` | `tone`: `neutral/primary/success/warning/error`；放进 `row` 时给显式 `width` |
| 通知条 | `alert(key, message, kind="info")` | `kind`: `info/success/warning/error`，AccessKit `Alert` |
| 头像 | `avatar(key, initials, size=36)` | 圆形首字母头像 |
| 工具栏 | `toolbar(key, *children)` | 横向工具条，带默认底色与间距 |
| 面包屑 | `breadcrumb(key, items)` | 祖先项为链接，末项为当前页文本 |
| 表格 | `table(key, headers, rows, widths=None)` | 表头 + 分隔线 + 数据行（每行是 `row`） |
| 图片 | `img(key, path, width=None, height=80)` | PNG 解码后进入共享 RGBA 图集 |
| 折线图 | `sparkline(key, values)` | 一维数值序列归一化到节点高度 |
| 富文本片段 | `span(start, end, fg="#F00", bold=False)` | 传给 `text(..., spans=[...])`，按字符索引 |

### 节点通用属性

`tooltip` 悬浮提示、`enabled` 禁用、`cull` 虚拟化、`wrap` 自动换行、`icon` 内置矢量图标（`"min" | "max" | "restore" | "close"`）、`hover_bg` / `hover_fg` 悬停覆盖、`drag` 拖动 / 缩放、`spans` 富文本。

### 实例：表单卡片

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

**注意**：`checkbox` / `switch` / `radio` 的 `value` 是字符串 `"1"` / `"0"`；`slider` / `progress` 的值也是数字字符串。读取或补丁更新时按字符串处理，展示数值用 `int(node["value"])`。

---

## 第 6 章 事件与补丁

本章目标：让界面真正响应交互——理解事件格式，并学会用 `patch` 只改需要改的节点。

### 事件格式

Python 通过 `json.loads(app.events())` 得到事件列表，每条是一个带 `type` 的字典：

| 事件 | 触发时机 | 主要字段 |
|---|---|---|
| `click` | 点击按钮 / 链接 / 标签页 / 弹层项，或补丁 `click` | `id`, `label`, `count`（1 单击 / 2 双击 / 3 三击） |
| `change` | 输入框内容改变、勾选 / 开关 / 单选 / 滑块值改变 | `id`, `value`，输入框附 `selection` |
| `submit` | 输入框按 Enter | `id`, `value` |
| `select` | 文本选区改变 | `id`, `selection` |
| `key` | 焦点在非文本控件上按 Esc | `key`: `"escape"`, `id` |
| `scroll` | 滚轮 / 拖动滚动条 / `ensure_visible` | `id`, `offset`（附 `reason`/`target`） |
| `hover` | 指针悬停目标变化（离开时 `id` 为 `null`） | `id`, `x`, `y` |
| `context` | 右键 | `id`, `x`, `y` |
| `drop` / `drop_hover` | 系统拖入文件 / 拖入悬停状态变化 | `paths` / `active` |
| `ime_enabled` / `ime_preedit` / `ime_commit` / `ime_disabled` | 中文输入法组合与提交 | `text`（`ime_commit` 附 `value`、`changed`） |

事件循环的基本骨架（Python）：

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

### 整树重建还是局部补丁

| 方式 | 写法 | 适用场景 | 代价 |
|---|---|---|---|
| 整树重建 | `app.set_tree(build().to_json())` / `app.update(\|t\| *t = view())` | 表单整体切换、结构大改 | 重新提交整棵树；未受控的局部状态（焦点等）可能丢失 |
| 局部补丁 | `app.apply_patch(patch(tx, *ops))` | 计数、状态切换、增删单行、更新进度 | 只改受影响节点，保留焦点与选区 |

补丁是**事务**：同一事务里的操作要么全部生效，要么全部回滚并抛出 `ValueError`。

### 补丁操作（PatchOp）

`patch(tx, *ops)` 把多个操作打包成一个事务；每个操作用字典描述，字段名即 `op`：

| `op` | 字段 | 作用 |
|---|---|---|
| `set_label` | `id`, `label` | 改展示文本 |
| `set_value` | `id`, `value` | 改值（输入框 / 勾选 / 进度 / 滑块） |
| `set_text` | `id`, `value`, `selection?` | 改文本并可选设置选区 |
| `set_selection` | `id`, `anchor`, `focus` | 设置文本选区（字符索引） |
| `replace_selection` | `id`, `text` | 用文本替换当前选区 |
| `set_scroll` | `id`, `offset` | 设置滚动容器偏移 |
| `scroll_by` | `id`, `delta` | 相对滚动 |
| `ensure_visible` | `id` | 滚动到节点可见 |
| `set_bg` | `id`, `bg` | 改背景色 |
| `set_enabled` | `id`, `enabled` | 启用 / 禁用 |
| `insert` | `parent`, `index?`, `node` | 在父节点插入子树（`index` 省略表示追加到末尾） |
| `remove` | `id` | 删除节点及其子树 |
| `click` | `id`, `count?` | 脚本触发点击（走与鼠标相同的分发路径） |

`sync_children(app, parent_id, children)` 是组合封装：先 `remove` 该父节点现有子项，再逐个 `insert`，整个过程在一个事务中完成——适合标签页、下拉框、步进器等需要整体替换子树的组件。

### 实例：带增删的待办清单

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
    if kind == "submit" and eid == "draft":          # Enter 提交
        add(ev.get("value", ""))
    elif kind == "click" and eid == "add_btn":       # 或点按钮读取当前输入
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

### 失败回滚

```python
try:
    app.apply_patch(patch(
        "bad",
        {"op": "set_label", "id": "title", "label": "不该生效"},
        {"op": "set_label", "id": "missing", "label": "x"},   # 不存在 → 整单失败
    ))
except ValueError as e:
    print("已回滚:", e)

# title 仍保持原值
```

**注意**：插入子节点时，`node` 既可以传 `El.data`（`task_row(...).data`），也可以直接传字典字面量（如 `{"id": "ai_note", "role": "text", "label": "..."}`）。

---

## 第 7 章 样式与主题

本章目标：统一管理颜色、字号、圆角与间距，并能一键切换亮 / 暗主题。

### 颜色

颜色一律是 `[r, g, b, a]` 的 0–1 浮点数组：

```python
from hinoki_api import hex_color, rgba

hex_color("#216EEA")        # [0.129, 0.431, 0.918, 1.0]
hex_color("#216EEA", 0.5)   # 半透明
rgba(33, 110, 234)          # 0–255 整数写法
```

### Theme 设计 token

`Theme` 是纯数据层：构造节点时把 token 解析成具体的节点字段，因此语义树 / 无障碍树 / AI 看到的就是实际渲染的值。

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

| token | 默认（LIGHT） | 用途 |
|---|---|---|
| `bg` / `fg` / `muted` | `#F4F6FA` / `#141E33` / `#4B5870` | 页面底色 / 主文字 / 次要文字 |
| `card` / `card_alt` | `#FFFFFF` / `#E5E9F2` | 卡片底色 / 次级底色（按钮、选中态） |
| `primary` / `on_primary` | `#216EEA` / `#FFFFFF` | 主色 / 主色上的文字 |
| `radius` / `radius_btn` | `10` / `8` | 卡片与按钮圆角 |
| `padding` / `gap` | `16` / `10` | 卡片内边距 / 子项间距 |
| `font` / `font_small` / `font_h1` / `font_h2` | `14` / `12` / `22` / `18` | 字号档位 |

`Theme` 的构建方法：

| 方法 | 说明 |
|---|---|
| `T.root(key="root", **kw)` | 页面根列：套用 `padding_root`/`gap_root`/`bg` |
| `T.text(key, label, variant="body", **kw)` | `variant`: `h1` / `h2` / `body` / `small` |
| `T.button(key, label, variant="primary", **kw)` | `primary` 主色按钮，`secondary` 次级按钮 |
| `T.card(key="card", **kw)` | 圆角卡片列 |
| `T.input(key, value="", **kw)` | 输入框，默认套用 `fg` |

完整示例：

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

### 节点级样式

- 背景 / 前景：`bg` / `fg`；悬停覆盖：`hover_bg` / `hover_fg`（未设时按底色明暗自适应叠加 7%–10% 的黑 / 白）；
- 字体：`font_size`（默认 14）；粗体等强调用 `spans=[span(0, len(label), bold=True)]`；
- 圆角：`radius`；边框 / 卡片阴影不在 0.3.x 支持范围内，用底色差与圆角区分层次；
- 图标：`icon="min"|"max"|"restore"|"close"` 以内置 SDF 笔画绘制，替代 Unicode 字形，不受字体回退影响。

**注意**：`Theme` 只在**构建树**时解析。切换亮 / 暗主题需要重建树（或自行用 `patch` 更新 `bg`/`fg`）；框架没有全局运行时主题切换状态。

---

## 第 8 章 组合控件

本章目标：用 `hinoki_api.py` 自带的组合件快速做出下拉、标签页、步进器、折叠区与浮层提示。

### 组件一览

| 组件 | 构造 | 交互接口 | 说明 |
|---|---|---|---|
| `Dropdown` | `Dropdown(key, options, width=180, placeholder="请选择", button_kw=None)` | `el()` / `handle(app, ev)`；读 `selected`、`open` | 流式下拉：展开 / 选中后只补丁自己的子树 |
| `Tabs` | `Tabs(key, labels, width=110)` | `el()` / `handle(app, ev)`；读 `active` | 点击切换后补丁按钮条，内容由应用按 `active` 渲染 |
| `TabList` | `TabList(key, labels, active=0, width=110)` | `el()` / `handle(app, ev)`；读 `active` | ARIA 语义版标签页（`tablist`/`tab` 角色，选中态 `value="1"`） |
| `Stepper` | `Stepper(key, value=0, lo=0, hi=10, step=1, button_width=34)` | `el()` / `handle(app, ev)`；读 `value` | `− / 值 / +`，自动钳制在 `[lo, hi]` |
| `Collapsing` | `Collapsing(key, title, *children, open=False, width=None)` | `el()` / `handle(app, ev)`；读 `open` | 折叠区，头部按钮切换子列 |
| `Toast` | `Toast(key="toast", width=320, ttl=3.0)` | `show(app, message, ttl=None)` / `tick(app, dt)` / `close(app)` | 右下角浮层通知，需在主循环里 `tick` 计时 |
| `modal` | `modal(key, *content, width=460, height=None, bg="#FFFFFF", backdrop=True, dim=0.55)` | 返回 `El` 列表，需自行插入 / 移除 | 遮罩 + 居中卡片；backdrop 拦截底层点击 |
| `menu` | `menu(key, *items, x=0, y=0, width=180, item_height=36, bg="#1A2130")` | 返回一个 `El`，需自行插入 / 移除 | 锚定在 `(x, y)` 的弹层菜单 |

### 事件分发顺序

组件与对话框都需要「先看一遍事件」。推荐的统一入口：

```python
def on_event(ev):
    if dlg_open():                 # 打开中的对话框优先消费
        ...
        return
    if priority.handle(app, ev):   # Dropdown / Stepper / Tabs ...
        return
    # 其余交给应用自己的逻辑
    ...
```

### 实例：设置卡片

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
    toast.tick(app, dt)          # 计时到期后自动移除 Toast
    time.sleep(0.016)
```

**注意**：
- `Dropdown` / `Stepper` / `Tabs` / `TabList` 的 `handle` 返回 `True` 表示命中并已补丁；补丁依靠 `find_node` 读取父节点子项，因此组件必须已经挂到树上。
- `modal()` 返回多个 `El`（backdrop 与卡片）；关闭时需要按 id 逐个 `remove`，或改用第 9 章的 `MessageDialog`（它替你管理插入 / 移除 / 焦点）。

---

## 第 9 章 窗口层与画布内对话框

本章目标：用框架自带的窗口层做无边框标题栏、窗口拖动与缩放，并用画布内对话框替代系统弹窗。

Hinoki 的原则是**不依赖 ctypes / Win32 改造系统窗口，不弹原生对话框**：标题栏按钮、文件选择器、消息框都是节点树的一部分，因此同样可被无障碍读取、可被 AI 操作、可在 headless 下测试。

### 窗口控制 API

Python 与 Rust 方法名基本一致：

| 方法 | 作用 |
|---|---|
| `set_window_title(title)` | 设置标题 |
| `set_window_size(w, h)` | 设置尺寸（`start()` 前生效于首窗；运行期差量应用） |
| `set_min_size(w, h)` | 最小尺寸，`(0, 0)` 清除（Rust 为 `set_window_min_size`） |
| `set_window_decorations(bool)` | `False` 关闭系统边框（无边框窗口） |
| `set_window_resizable(bool)` | 是否允许缩放 |
| `set_window_topmost(bool)` | 置顶 |
| `center_window()` | 居中 |
| `set_window_icon(path)` | 用 PNG 设置图标 |
| `window_action("minimize" \| "maximize" \| "restore" \| "toggle_maximize" \| "close")` | 动作队列化，窗口线程应用 |
| `window_state()` | 返回 `"normal"` / `"maximized"` / `"minimized"` |
| `window_config()` | 返回 JSON：标题 / 尺寸 / 最小尺寸 / resizable / decorations / topmost / centered / has_icon |
| `adapter_info()` | 当前窗口实际使用的适配器 / 后端 / 是否支持 dual-source blending |

### 拖动与缩放：`drag` 属性

- `drag="window"`：该区域按住可拖动窗口，双击切换最大化 / 还原；
- `drag="resize:e|w|n|s|ne|nw|se|sw"`：该区域拖拽缩放；
- 非交互后代继承父节点 `drag`；`button/input/checkbox/slider/radio/link/switch` 等交互控件自动截断继承，保证按钮仍可点击；
- 无边框可缩放窗口自带 6px 边缘缩放带，悬停光标按方向切换；
- `dump_tree` / `inspect` 输出 `drag` 字段，AI 可读。

### 无边框标题栏与 `WindowControls`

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


app.set_window_decorations(False)   # 关闭系统标题栏
# 在事件循环里：
# for ev in json.loads(app.events()):
#     wc.handle(app, ev)
```

`WindowControls` 参数：

| 参数 | 默认 | 说明 |
|---|---|---|
| `key` | `"win"` | id 前缀：`win_min` / `win_max` / `win_close` |
| `width` / `height` | `42` / `30` | 单按钮宽 / 标题栏高 |
| `bg` / `fg` / `close_fg` | `None` | 按钮底色 / 图标色 / 关闭图标色（支持十六进制字符串或 RGBA 列表） |
| `radius` | `6.0` | 悬停圆角块 |
| `gap` | `2` | 按钮命中区之间的间隙 |
| `inset` | 高度 ≥36 时 `4`，否则 `2` | 按钮在标题栏内的上下留白 |
| `buttons` | `("min", "max", "close")` | 可裁剪子集，如小窗只留 `("close",)` |
| `hover_bg` | `None` | 普通按钮悬停背景（默认按底色自适应） |
| `close_hover_bg` / `close_hover_fg` | `#E81123` / `#FFFFFF` | 关闭按钮悬停红底白图标 |

图标是内置 SDF 矢量笔画（`min` / `max` / `restore` / `close`），居中于按钮且不受字体回退影响；`label` 仍保留为可访问名称（「最小化 / 最大化或还原 / 关闭」）。

### 画布内文件选择器 `FileDialog`

```python
from hinoki_api import FileDialog

dlg = FileDialog(mode="files", title="选择压缩包", patterns=["*.zip", "*.7z", "*.rar"])
# 也可以 mode="folders" 选择文件夹


def open_picker():
    dlg.show(app)        # 插入 overlay 节点并聚焦路径输入框

# 事件循环里：对话框打开时优先交给它
# for ev in json.loads(app.events()):
#     if dlg.open:
#         dlg.handle(app, ev)
#         if not dlg.open:
#             if dlg.result:
#                 print("选中:", dlg.result)   # 绝对路径列表
#             else:
#                 print("已取消")
#         continue
```

特性：位置侧栏（主目录 / 桌面 / 根目录 / 驱动器）、路径输入框 + Enter 直达、`patterns` 扩展名过滤（`*.*` 表示不过滤）、多选、Esc 取消、确定返回。`result` 为路径列表，取消为 `[]`。

**注意**：超大目录只渲染前 `FileDialog.MAX_ROWS = 300` 行（目录优先），并提示截断；此时直接在路径框输入路径回车即可跳转。

### 画布内消息框 `MessageDialog`

```python
from hinoki_api import MessageDialog

msg = MessageDialog("confirm")
msg.show(app, title="删除确认", message="删除后不可恢复，是否继续？",
         kind="warn",
         buttons=[("cancel", "取消", "default"), ("delete", "删除", "danger")])

# 事件循环里：
# if msg.open:
#     msg.handle(app, ev)
#     if not msg.open:
#         print("结果:", msg.result)   # "delete" | "cancel" | "ok" ...
#     continue
```

- `kind`：`info` / `success` / `warn` / `error`（头部图标色）；
- `buttons`：`(id, label, style)` 列表，`style` 为 `primary` / `default` / `danger`；省略时默认单个「确定」；
- Esc 或点击遮罩（`dismissable=True`）返回 `"cancel"`；
- 若打开期间需要**整树重建**，把 `msg.els()` 一并放进新树，避免对话框消失。

---

## 第 10 章 AI 接口与 MCP

本章目标：把界面暴露给 AI agent——读取语义树、差量修改、录制回放、通过 MCP 工具操作。

### 四个核心接口

| 接口 | 返回 | 用途 |
|---|---|---|
| `dump_tree(compact)` | 完整语义树 JSON | 调试、测试断言、`find_node` 查找 |
| `inspect(max_tokens=600, max_depth=6)` | `{est_tokens, truncated, tree}` | 按 token 预算给 AI 的上下文视图，交互节点优先 |
| `diff_tree()` | 可直接当 `apply_patch` 负载的差量 | 对比上次快照，只传变化 |
| `ax_tree()` | 无障碍树 JSON | 验证无障碍投影 |

脚本化操作：

```python
from hinoki_api import patch, find_node

# 1) 直接打补丁
app.apply_patch(patch("tx-1",
    {"op": "set_label", "id": "title", "label": "AI 已接管界面"},
    {"op": "set_value", "id": "volume", "value": "88"},
    {"op": "insert", "parent": "card", "index": 1,
     "node": {"id": "ai_note", "role": "text", "label": "由 AI 插入"}}))

# 2) 点击按钮 / 模拟键盘 / 模拟无障碍动作
app.apply_patch(patch("tx-click", {"op": "click", "id": "btn_primary"}))
app.set_focus("draft")
app.edit_key("a", None, False, True)          # key, text, shift, ctrl
app.simulate_ax_action("set_value", "draft", "AX 写入")

# 3) 确定性录制与回放
app.start_trace("trace.jsonl")
# ... 应用 set_tree / apply_patch ...
app.stop_trace()
app.replay("trace.jsonl")                     # 返回应用结果摘要
```

**注意**：trace 记录 `set_tree` 与 `apply_patch` 记录（以及注入事件）；弹簧动画是时间驱动的树变更，**不进入 trace**——需要确定性时用 patch 设值。

### 其它观测接口

| 接口 | 说明 |
|---|---|
| `render_png(path, w, h)` | CPU 光栅化截图（与 GPU 同源 DisplayList） |
| `bench_build(w=960, h=640, iters=50)` | 显示列表构建的平均毫秒数（热缓存，供框架对比） |
| `hit_test(x, y)` | 返回坐标命中的节点 id（无则 `None`） |
| `viewport()` | 当前视口 `(w, h)` |
| `draw_count()` / `prim_count()` / `layout_count()` | 脏帧提交次数 / 图元数 / 布局次数（验证缓存与脏帧门控） |
| `ax_active()` / `ax_update_stats()` | 无障碍是否激活 / 增量推送统计 |
| `adapter_info()` | 实时窗口适配器信息 |

### MCP 服务器

`mcp_server.py` 以 stdio JSON-RPC 暴露以下工具：

| 工具 | 作用 |
|---|---|
| `set_tree` | 提交整棵树（JSON） |
| `patch` | 应用补丁事务 |
| `inspect` | token 预算内的语义视图 |
| `dump_tree` | 完整 / 紧凑语义树 |
| `events` | 取出待处理事件 |
| `ax_tree` | 无障碍树投影 |
| `screenshot` | 渲染 PNG 并返回路径 / 数据 |
| `focus` | 设置焦点节点 |
| `edit_key` | 模拟按键 / 文本输入 |
| `scroll` | 滚动容器到指定位置 |
| `animate` | 触发属性弹簧动画 |

接入 MCP 客户端：

```json
{
  "mcpServers": {
    "hinoki": {
      "command": "python",
      "args": ["mcp_server.py", "--window"],
      "cwd": "<仓库路径>"
    }
  }
}
```

省略 `--window` 时以 headless 方式运行（无需显示设备）；`--tree <file.json>` 可指定初始界面树。

---

## 第 11 章 Rust 库使用

本章目标：把 Hinoki 当作普通 Rust crate 使用。

### Cargo 依赖与 feature

```toml
[dependencies]
hinoki = { path = "../hinoki" }   # 纯 Rust 库（默认 feature 为空）
```

| feature | 默认 | 说明 |
|---|---|---|
| （无） | 是 | 纯 Rust 构建，不依赖 Python |
| `python` | 否 | PyO3 扩展模块（`abi3-py39`、`extension-module`） |

### 高层 API：`hinoki::App`

```rust
use hinoki::prelude::*;   // App, Node, hex_color, rgba, PatchOp, PatchRequest, TextSpan, WindowConfig
```

| 分组 | 方法 |
|---|---|
| 树 | `set_tree`、`tree`、`update(\|tree\| ...)`、`apply_patch(&PatchRequest)`、`apply_patch_json` |
| 读取 | `dump_tree`、`dump_tree_json`、`inspect_json`、`ax_tree_json`、`viewport`、`hit_test` |
| 输入 | `click`、`dispatch(action, id, value)`、`edit_key`、`set_focus`、`set_selection`、`selection_state`、`simulate_ime`、`ime_state`、`simulate_ax_action`、`events` |
| 滚动 | `scroll_to`、`scroll_by`、`ensure_visible` |
| 渲染与字体 | `render_png`、`load_font`、`set_sans_font`、`set_system_fonts` |
| 动画 | `animate`、`animate_with`、`tick_animations` |
| 窗口 | `set_window_title`、`set_window_size`、`set_window_min_size`、`set_window_decorations`、`set_window_resizable`、`set_window_topmost`、`center_window`、`set_window_icon`、`window_action`、`window_state`、`window_config` |
| 生命周期 | `start`（非阻塞）、`run`（阻塞）、`stop`、`is_running` |
| AI 与观测 | `start_trace`、`stop_trace`、`replay`、`bench_build`、`adapter_info`、`draw_count`、`prim_count`、`layout_count`、`ax_active`、`ax_update_stats` |

### 节点构造器：`Node`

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

构造函数：`Node::column`、`row`、`grid(id, columns)`、`text`、`button`、`link`、`input`、`textarea`、`password_input`、`checkbox(id, label, checked)`、`switch(id, label, on)`、`radio(id, label, selected)`、`slider(id, value)`、`progress(id, value)`、`scroll`、`divider`、`spacer(id, height)`、`overlay_layer`、`new(id, role)`。

链式 setter：`label`、`value`、`toggled`、`tooltip`、`image`、`width`、`height`、`min_width`、`max_width`、`padding`、`padding_x`、`padding_y`、`gap`、`bg`、`fg`、`font_size`、`radius`、`enabled`、`multiline`、`password`、`scroll_y`、`cull`、`wrap`、`overlay`、`anchor`、`drag`、`columns`、`span`、`child`、`children`。

颜色工具：`hex_color(0x216EEA)`（u32 RGB）、`rgba(r, g, b, a)`。

### 实例：无窗口操作与补丁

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

    assert!(app.click("inc"));                       // 与鼠标点击同一路径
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

### 低层控制

- `App::state()` 返回 `Arc<AppState>`；低层入口 `AppState`、`run_loop`、`default_tree`、`WindowConfig`、`WindowIcon` 从 crate 根部重新导出，可用来自建事件循环（见 `examples/native.rs`）；
- 只有 crate 根与 `prelude` 属于公共 API（`App`、`Node` 及其构造器、`PatchRequest` / `PatchOp` / `TextSpan`、`WindowConfig`）；布局、显示列表、渲染器与 AccessKit 等内部模块均已私有化；
- 完整的纯 Rust 应用见 `examples/todo.rs`：`cargo run --release --example todo`，或 `HINOKI_HEADLESS=1 cargo run --release --example todo` 做无窗口脚本验证并输出 PNG；
- 文档：`cargo doc --no-deps --open`。

**注意**：`App::new()` 默认视口为 960×640（headless）；真实窗口尺寸由 `set_window_size` 指定。Windows 非主线程建窗口需要 `EventLoopBuilderExtWindows::with_any_thread(true)`（`renderer` 内部已处理）。

---

## 第 12 章 进阶主题

本章目标：按需查阅高级能力与实现要点。

### 文本编辑、选区与 IME

- 输入框支持：Enter 提交（`submit`）、Shift 扩选、Ctrl 词跳转、Ctrl+A/C/X/V（arboard 剪贴板 + 内存 fallback，wasm 用 `navigator.clipboard` 异步镜像）、Ctrl+Z/Y 撤销重做、字形簇感知删除（emoji / 组合字符整体处理）、双击选词 / 三击选行；
- RTL 视觉顺序：方向键按 bidi 视觉顺序移动，Home/End 到视觉行两端，光标与选区高亮按 bidi 边界映射；
- 中文输入法：组合串（preedit）与提交串（commit）分离，preedit 带下划线，候选窗跟随光标；
- 脚本化验证：

```python
app.set_focus("username")
app.simulate_ime("enabled")
app.simulate_ime("preedit", "nan", (0, 3))
print(app.ime_state())
app.simulate_ime("commit", "南京")
app.simulate_ime("disabled")
```

（`simulate_ime(kind, text, sel=None)`，`kind` 取 `enabled` / `preedit` / `commit` / `disabled`。）

### 富文本、图片与图标

```python
from hinoki_api import img, sparkline, span, text

label = text("rich", "Hinoki 富文本", spans=[
    span(0, 6, "#216EEA", bold=True),     # 前 6 个字符加粗蓝色
    span(7, 10, "#C0392B"),               # 后 3 个字符红色
])
chart = sparkline("trend", [3, 5, 4, 8, 6, 9])
pic = img("logo", "logo.png", width=64, height=64)
```

- `spans` 按**字符**索引（不是字节）；语义树会输出 `spans` 字段；
- `icon` 为内置矢量图标：`min` / `max` / `restore` / `close`；`img` 的 PNG 只解码一次，之后进入共享 RGBA 图集。

### 弹簧动画

```python
app.animate("card", "padding", 16.0)                # 默认 stiffness=170, damping=26
app.animate("card", "radius", 12.0, 220.0, 28.0)    # 自定义刚度 / 阻尼
app.tick_animations(0.016)                          # headless 确定性步进；窗口循环自动推进
```

可动画属性：`width`、`height`、`padding`、`padding_x`、`padding_y`、`gap`、`radius`、`font_size`、`scroll_y`。

### 滚动与虚拟化

- `scroll_to(id, offset)` / `scroll_by(id, delta)` / `ensure_visible(id)`；
- 滚轮滚动、悬浮滚动条拖拽默认可用；
- `cull=True`：视口外子树跳过布局与绘制，语义 / 无障碍 / 命中统一剪枝，并标记 `culled`（子树不展开）——大列表务必开启；
- 裁剪在 Prim 级用 CPU 完成，GPU 始终是单 draw call。

### 无障碍（AccessKit → UIA / AT-SPI / NSAccessibility）

同一棵 `Node` 树通过 `accesskit_winit` 投影，适配器在编译期按平台选择：Windows 用 UIA，Linux 用基于 D-Bus 的 AT-SPI（`accesskit_unix` + `async-io` feature），macOS 用 NSAccessibility。窗口的移动、缩放、焦点事件都会转发给适配器，保证边界与焦点状态同步。

角色映射：`text→Label`、`button→Button`、`input→TextInput / PasswordInput`、`checkbox→CheckBox`、`switch→Switch`、`radio→RadioButton`、`slider→Slider`、`progress→ProgressIndicator`、`scroll→ScrollView`、`alert→Alert`、`toolbar→Toolbar`、`breadcrumb→Navigation`、`tablist→TabList`、`tab→Tab` 等。

- 文本输入支持 `character_lengths` 与选区动作；
- `simulate_ax_action(action, id, value=None)` 可脚本化 `set_value` / `click` / `focus` / `replace_selected_text` / `scroll_*`；
- AX 树增量推送，`ax_active()` 判断是否激活，`ax_update_stats()` 查看已发送数量与节点数；
- Linux 上 AccessKit 默认休眠，直到运行期间 `org.a11y.Status.IsEnabled` 变为 `true`（由读屏器或 AT 客户端触发）；CI 通过 `tools/linux_atspi_smoke.sh` 在 Xvfb 下用真实窗口验证这一路径（详见 `CONTRIBUTING.md`）。

### 多窗口

多个 `App` 实例共享同一进程级 winit 事件循环，各自独立的树、 GPU 表面、IME 与无障碍适配器；关闭一个窗口不影响其余窗口。**注意**：事件循环退出后进程内不能再开新窗口（winit 限制）。

### 浏览器 wasm

```powershell
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.130
cd web; .\build.ps1
python web/serve.py        # http://127.0.0.1:8000/
```

`wasm32-unknown-unknown` 目标导出 `hinoki_start / set_tree / apply_patch / dispatch / edit_key / events / dump_tree / ax_tree`，`Gpu::new` 为异步（`wasm-bindgen-futures::spawn_local`），剪贴板使用 `navigator.clipboard` 异步镜像。`web/app.js` 还暴露了一个小型 `window.hinokiTest` 自动化钩子（`dumpTree / axTree / events / applyPatch / setTree`）。浏览器没有系统字体目录：页面在启动前加载 `web/fonts/Roboto-Regular.ttf`（Apache-2.0）并通过 `hinoki_load_font` 导出注册（需要中文等 CJK 字形时用同样方式注册 CJK 字体）。

CI 会构建 wasm 包（`cargo build --target wasm32-unknown-unknown` + `wasm-bindgen --target web`），并由 `web/e2e.py` 在 headless Chromium（WebGPU on SwiftShader）中驱动示例页：通过 `hinoki_stats()` 确认 WebGPU 后端确实绘制了帧（draws ≥ 1、prims > 20；headless Chromium 能提供画布快照时再核对像素）、鼠标点击 “+1” 按钮经动画帧轮询产生 `set_label` 补丁、直接 `applyPatch` 更新语义树，以及 AccessKit 投影包含预期节点。

### 性能设计要点

| 机制 | 说明 | 可观测 |
|---|---|---|
| 脏帧门控 | `AppState.dirty`，空闲时零 CPU / GPU 提交 | `draw_count()` |
| 布局戳 | `(version, w, h, scale)` 未变时 hover / tooltip 帧跳过 measure + layout | `layout_count()` |
| shaping 缓存 | 分桶 + 借用查询（命中零分配），满时 LRU 淘汰 1/8 | `bench_build()` |
| 图集增量上传 | R8 图集脏区域上传，打字不重传整张 | — |
| 单 draw call | 所有图元统一 SDF uber-quad | `prim_count()` |
| 惰性布局测量 | 后序一遍缓存，O(n·depth) → O(n) | — |
| 首帧缓冲起步 | 实例缓冲 4096 图元起配，不足按需翻倍 | — |
| 增量 AX | 只推送变化节点 | `ax_update_stats()` |

首帧渲染、选中、IME 组合、拖选等场景不再重复整形；实机 GL 硬件（Intel UHD 630）单帧约 16.7 ms（vsync）。

### 字体

```python
app.load_font("fonts/SourceHanSansSC-Regular.otf")   # 注册 TTF/OTF（在 start / render_png 前调用）
app.set_sans_font("Source Han Sans SC")              # 覆盖默认无衬线族
app.set_system_fonts(False)                          # 跳过系统字体扫描，仅用注册字体（省内存 / 启动时间）
```

随包字体原始字节约 16MB（MiSans Regular+Bold）；字形图集恒定 1024²（R8 1MB + RGBA 4MB）。

### 系统拖放

文件拖入窗口派发 `{"type":"drop","paths":[...]}`（同一次多文件拖放在 `about_to_wait` 合并为一批）；拖入 / 离开通过 `{"type":"drop_hover","active":true|false}` 通知。

---

## 第 13 章 Python API 速查

本章目标：查表用，不需要通读。

### 构造函数（`hinoki_api.py`）

| 函数 | 签名要点 |
|---|---|
| `el / col / row / grid` | `el(key, role="column", **kw)`；`col(key, **kw)`；`row(key, **kw)`；`grid(key, columns=2, **kw)` |
| `text / link / button` | `text(key, label, **kw)`；`link(key, label, **kw)`；`button(key, label, **kw)` |
| `input / textarea / password` | `input(key, value="", **kw)`；`textarea` 默认 `multiline=True, height=96`；`password` 设置 `password=True` |
| `checkbox / switch / radio` | `(key, label, checked=False)` / `(key, label, checked=False)` / `(key, label, selected=False)` |
| `slider / progress` | `slider(key, value=50)`；`progress(key, value)`（0–100） |
| `scroll / divider / spacer` | `scroll(key, **kw)`；`divider(key)`；`spacer(height=8, key="spacer")` |
| `img / sparkline` | `img(key, path, width=None, height=80)`；`sparkline(key, values, **kw)`（默认高 40） |
| `badge / tag / alert / avatar` | `badge(key, label)`；`tag(key, label, tone="neutral")`；`alert(key, message, kind="info")`；`avatar(key, initials, size=36)` |
| `toolbar / breadcrumb` | `toolbar(key, *children)`；`breadcrumb(key, items)` |
| `table` | `table(key, headers, rows, widths=None, header_bg="#E5E9F2", row_bg=None, fg="#141E33")` |
| `span` | `span(start, end, fg=None, bold=False)` |
| `modal / menu` | `modal(key, *content, width=460, height=None, bg="#FFFFFF", backdrop=True, dim=0.55)`；`menu(key, *items, x=0, y=0, width=180, item_height=36, bg="#1A2130")` |
| `patch / sync_children / find_node` | `patch(tx, *ops)` 生成事务 JSON；`sync_children(app, parent_id, children)` 原子替换子项；`find_node(app, node_id)` 返回语义节点字典 |
| `Theme` 及 `LIGHT_THEME` / `DARK_THEME` | 见第 7 章 |
| 组合控件 | `Dropdown` / `Tabs` / `TabList` / `Stepper` / `Collapsing` / `Toast` / `WindowControls` / `FileDialog` / `MessageDialog`，见第 8、9 章 |

### 通用 `El` 字段

`El(key, role, **kw)` 接受并输出：`label`、`value`、`width`、`height`、`padding`、`padding_x`、`padding_y`、`gap`、`bg`、`fg`、`font_size`、`radius`、`enabled`、`multiline`、`password`、`scroll_y`、`cull`、`tooltip`、`image`、`icon`、`hover_bg`、`hover_fg`、`spans`、`wrap`、`overlay`、`anchor`、`min_width`、`max_width`、`columns`、`drag`。

`El.child(*children)` 追加子项并返回自身；`El.to_json()` 序列化为 JSON 字符串。

### `hinoki.App` 方法

| 分组 | 方法 |
|---|---|
| 树与补丁 | `set_tree(json)`、`dump_tree(compact)`、`inspect(max_tokens=600, max_depth=6)`、`diff_tree()`、`apply_patch(patch_json)` |
| 渲染与字体 | `render_png(path, w, h)`、`load_font(path)`、`set_sans_font(family)`、`set_system_fonts(enabled)`、`adapter_info()` |
| 窗口 | `set_window_title`、`set_window_size`、`set_min_size`、`set_window_decorations`、`set_window_resizable`、`set_window_topmost`、`center_window`、`set_window_icon`、`window_action`、`window_state`、`window_config` |
| 输入与焦点 | `events()`、`set_focus(id)`、`edit_key(key, text, shift, ctrl)`、`hit_test(x, y)`、`viewport()`、`set_selection(id, anchor, focus)`、`selection_state(id)` |
| 滚动 | `scroll_to(id, offset)`、`scroll_by(id, delta)`、`ensure_visible(id)` |
| 无障碍 | `ax_tree()`、`simulate_ax_action(action, id, value=None)` |
| IME | `ime_state()`、`simulate_ime(kind, text, sel=None)` |
| 动画 | `animate(id, prop, to, stiffness=170.0, damping=26.0)`、`tick_animations(dt)` |
| 观测 | `draw_count()`、`prim_count()`、`layout_count()`、`ax_active()`、`ax_update_stats()`、`bench_build(width=960, height=640, iters=50)` |
| 轨迹 | `start_trace(path)`、`stop_trace()`、`replay(path)` |
| 生命周期 | `start()`（非阻塞）、`stop()`、`is_running()` |

---

## 第 14 章 项目结构与测试

### 目录结构

| 文件 | 说明 |
|---|---|
| `src/model.rs` | `Node` 树、`PatchOp`、字符索引选区、布局与滚动、语义树 / diff |
| `src/display.rs` | DisplayList 构建（preedit / 选区 / 光标 / 滚动条 / clip 裁剪）、R8 Atlas、headless 光栅化 |
| `src/renderer.rs` | wgpu + winit 事件循环、IME、键鼠编辑、滚动、AccessKit 适配与动作分发 |
| `src/access.rs` | AccessKit `TreeUpdate` 构建与无障碍树 JSON 投影 |
| `src/lib.rs` | crate 入口：模块导出 + `python` feature 开关 + wasm 导出 |
| `src/python.rs` | PyO3 `App` 绑定（仅 `python` feature） |
| `src/app.rs` | 高层 Rust API `App` |
| `src/build.rs` | 链式 `Node` 构造器与颜色工具 |
| `examples/todo.rs` | 完整纯 Rust 待办应用（`HINOKI_HEADLESS=1` 可脚本验证出图） |
| `examples/counter.rs` | 最小交互示例：`App` + 构造器 + `start()` |
| `examples/native.rs` | 低层示例：直接驱动 `AppState` + `run_loop` |
| `tests/rust_api.rs` | 下游视角集成测试（仅公开 API） |
| `hinoki_api.py` | Python 声明式构造函数与组合控件 |
| `demo.py` | 演示窗口：多行选区、中文 IME、滚动列表、弹簧动画 |
| `demo_app.py` | 任务清单应用：主题、事件驱动 patch、虚拟化滚动、动画 |
| `tests_py/` | Python 绑定的 pytest 套件：协议/AI 闭环、控件、文本/IME/RTL、布局/渲染像素、AccessKit、回归、截图基准、性能预算；真实窗口/Win32 IME/UIA 用例带 `live` 标记，在 `HINOKI_HEADLESS_ONLY=1` 时跳过 |
| `tests_py/test_screenshots.py` | headless 重新生成 `screenshot.png`、`ime_preedit.png`、`scroll_top.png`、`scroll_bottom.png`、`selection_initial.png`，并与仓库中已提交的基准图对比（变化像素 >5% 或平均通道差 >3 即失败） |
| `tests_py/test_perf.py` | `App.bench_build` 性能预算（打印 `[perf] … ms/build`）以及只读查询不重排布局的不变量测试 |
| `tests_py/test_regressions.py` | 9 项回归测试（P0/P1 修复与窗口控件） |
| `tools/screenshot_diff.py` | 重新生成的截图与基准图的对比/差异报告 CLI（有意改动视觉后用 `--update` 刷新基准） |
| `tests/patch_props.rs`、`fuzz/` | proptest 属性测试（事务回滚、JSON 往返）与 `apply_patch_json` 的 cargo-fuzz 目标 |
| `practicality_test.py` | headless 驱动 `demo_app` 全交互链路并截图 |
| `mcp_server.py` | MCP stdio 服务器 |
| `web/` | wasm 运行时示例页 `index.html` / `app.js`、`build.ps1`、`serve.py` |
| `run.bat` | 一键编译 + 安装 `hinoki.pyd` + 运行 demo / 自测 |
| `.github/workflows/ci.yml` | CI：fmt + clippy（双 feature）+ 测试 + 示例 + 文档 + pytest（headless）+ 截图回归 + 性能预算 + 跨平台 + MSRV + cargo-deny + 覆盖率 + wasm check |

### 测试矩阵

| 命令 | 覆盖 |
|---|---|
| `cargo fmt --check` | 格式 |
| `cargo clippy --all-targets -- -D warnings`（纯 Rust 与 `--features python`） | 静态检查 |
| `cargo test`（release） | 单元测试、集成测试、proptest 属性测试与 doctest |
| `cargo doc --no-deps` | 文档构建 |
| `python -m pytest tests_py -q`（CI headless：`HINOKI_HEADLESS_ONLY=1`） | Python 绑定：协议、控件、文本/IME/RTL、布局/渲染像素、AccessKit、回归、截图基准、性能预算 |
| `python tools/screenshot_diff.py . build/shots` | 生成截图与已提交基准的回归报告 |
| `python -m pytest tests_py/test_live_window.py -q -k live_window_smoke -s` | 真实窗口冒烟（GPU 适配器、首帧、补丁后重绘、干净退出）；CI 在 Linux（Xvfb）运行，macOS 运行 `cargo run --release --example window_smoke`（主线程 `App::run()`） |
| `python web/e2e.py` | 浏览器 wasm 端到端（headless Chromium/WebGPU）：画布像素、点击→补丁闭环、直接补丁、AccessKit 投影 |
| `cargo check --target wasm32-unknown-unknown --no-default-features` | 浏览器目标编译 |
| `cargo package` | crates 打包完整性 |
| `maturin build --release --locked --out dist` | Python wheel（编译好的 `hinoki` + `hinoki_api.py` + `mcp_server.py` + `hinoki-mcp`），CI 在 Windows/Linux/macOS 三平台构建 |

### 发布校验

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test --release
cargo doc --no-deps
cargo package
```

**注意**：本机 MinGW 工具链在 debug 模式下链接 `cdylib` 可能出现 `export ordinal too large`，`cargo publish` 可加 `--no-verify`（release 构建与完整测试通过即可）；若 `~/.cargo/config.toml` 配置了 `source.crates-io` 镜像，发布时需加 `--registry crates-io`。

---

## 第 15 章 常见问题

### 界面卡顿、打开文件慢？

先看 `app.adapter_info()` 用的是哪个适配器。Windows 默认优先 GL 硬件，其次其它硬件，最后软件回退（WARP）。旧版本曾强制 `force_fallback_adapter`（WARP 软件光栅），每帧数百毫秒、对话框卡到秒级。可用 `HINOKI_GPU=hardware` 强制硬件；用 `HINOKI_DEBUG=1` 查看设备创建日志判断问题出在 `request_device` 还是渲染阶段。

### 文字发虚、上下端有重影？

已修复的历史坑：GPU 顶点裙边只给 SDF 形状（圆角矩形 / 线段）留 2px 外扩，字形与图片图元 `margin = 0`；字形使用整数像素单元（仅整块原点取整、固定整数行高）。如果自行改造渲染管线，请保持这两条。

### 颜色发白？

Surface 格式用非 sRGB 的 `Bgra8Unorm`，不要用 `Bgra8UnormSrgb`。

### 改完界面后输入框焦点 / 选区丢了？

用 `apply_patch` 局部更新，不要整树 `set_tree`；输入框的 `id` 在多次重建之间保持稳定。

### `apply_patch` 报错 `patch rejected (rolled back)`？

补丁是原子的：任一操作引用了不存在的 `id` 或字段不合法，整单回滚。检查被操作的 `id` 是否已挂到树上（`find_node` / `dump_tree` 可确认），并核对 `op` 名称与字段拼写。

### 无边框窗口点按钮没反应 / 标题栏拖不动？

- 把 `drag="window"` 放在标题栏 `row` 上，交互控件（`button` / `input` / …）会自动截断 `drag` 继承；
- `WindowControls` 要把事件交给 `wc.handle(app, ev)`，否则点击不会触发 `window_action`。

### 对话框打开后点击穿透、或者关不掉？

`FileDialog` / `MessageDialog` 打开期间，事件循环里应先把事件交给 `handle(app, ev)`（返回 `True` 表示已消费）；它们自带 `overlay` 节点与 backdrop，不会误点到下层。用 `modal()` 手写弹层时，记得 backdrop 本身也是 `overlay=True` 的节点。

### 文件选择器进大目录卡住？

`FileDialog.MAX_ROWS = 300`，超大目录只渲染前 300 行并提示截断；在路径框输入完整路径按 Enter 直接跳转。

### 截图 / 自动化测试窗口找不到？

按 PID + 标题精确匹配窗口（`EnumWindows` + `GetWindowThreadProcessId`）；后台窗口需要置顶时用 `SetWindowPos(hwnd, HWND_TOPMOST, ...)`，仅 `SetForegroundWindow` 会被 Windows 焦点锁拦截。

### `import hinoki` 失败？

确认 `hinoki.pyd` 与 Python 进程同为 64 位、位于 `sys.path` 能搜到的目录（仓库根目录或脚本同目录），并且是用 `--features python` 编译的 `release` 产物改名而来。

### 编译时内存不足（cargo 被系统终止）？

```bash
CARGO_BUILD_JOBS=1 cargo rustc --release --lib --features python -- -C codegen-units=1
```

### wasm 怎么跑？

见第 12 章「浏览器 wasm」：安装 `wasm32-unknown-unknown` 目标与 `wasm-bindgen-cli 0.2.130`，运行 `web/build.ps1` 后 `python web/serve.py`。

### 排障备忘（开发向）

1. Windows 非主线程建窗口：需 `EventLoopBuilderExtWindows::with_any_thread(true)`。
2. cosmic-text `placement.top` 取负（`gy - p.top`）；图集 UV 精确映射且 shelf 留 2px padding，否则出现相邻字形 bleeding 横线。
3. preedit 高亮：`glyph.start/end` 已是整段字节索引，不要重复加 `preedit_start`；selection 字节索引须对齐 UTF-8 边界。
4. AccessKit 0.25：角色名是 `Role::Label`（无 `StaticText`），方法 `set_label`；焦点通过 `TreeUpdate.focus`；winit 0.30 用 `EventLoop::<AppEvent>::with_user_event()` + `create_proxy()`，Adapter 需 `accesskit_winit` 的 `rwh_06` feature，Linux 上还需 `accesskit_unix` + `async-io` feature 以启用 AT-SPI 适配器。
5. 非滚动容器 `clip=None` 表示不裁剪（不能当作不可见剔除）；滚动条需在子项之后绘制避免被遮挡。

---

## 后续路线

- 超出 CI 现有 headless Chromium + SwiftShader WebGPU 范围（`web/e2e.py`）的真实浏览器/GPU 验证，例如 WebGL 回退与 Windows/macOS 浏览器真实 GPU
- 虚拟化列表 / 表格控件与数据绑定层
- 富文本编辑（当前富文本为只读展示）
- 接入真实微软拼音人工实测（自动化注入受 IMM 上下文限制，已用合成 preedit/commit 覆盖逻辑）

## 参考链接

- 项目仓库：<https://github.com/Kissshot-2003/hinoki>
- crates.io：<https://crates.io/crates/hinoki>
- 文档：<https://docs.rs/hinoki>
- 变更记录：[`CHANGELOG.md`](../CHANGELOG.md)
- 问题反馈：<https://github.com/Kissshot-2003/hinoki/issues>
- 相关技术：wgpu、winit、cosmic-text、swash、AccessKit、PyO3

## 许可证

MIT，详见 [`LICENSE`](../LICENSE)。
