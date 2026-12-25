# Hinoki

[![crates.io](https://img.shields.io/crates/v/hinoki.svg)](https://crates.io/crates/hinoki)
[![docs.rs](https://img.shields.io/docsrs/hinoki)](https://docs.rs/hinoki)
[![license](https://img.shields.io/crates/l/hinoki.svg)](LICENSE)

> 当前版本 **0.2.1**（早期原型，pre-1.0，API 可能变动；此前的 0.1.0–0.1.2 已撤回，详见 `CHANGELOG.md`）。

![Hinoki demo](screenshot.png)

Rust 原生 `wgpu` 渲染核心 + Python 声明式 API 的新一代 GUI 框架原型。
设计核心思想是 **UI 即数据**——同一棵 `Node` 树同时投影为 GPU 渲染 DisplayList、AI 语义树和 AccessKit 无障碍树（UIA）。

## 核心特性（0.2.1）

- **GPU 渲染**：单 pass WGSL SDF uber-quad instanced draw（`draw(0..6, 0..N)`），矩形/线段/字形统一 Prim（80B），cosmic-text + swash 光栅化到 R8 遮罩图集 + RGBA 图集（1024² shelf 分配）。
- **清晰文字（ClearType 式亚像素抗锯齿）**：自研 `GlyphRasterizer` 直接驱动 swash 输出 `Format::Subpixel`（每像素 R/G/B 三通道覆盖率）→ RGBA 图集 + `KIND_SUBPIXEL_GLYPH` 图元；GPU 端用 **dual-source blending**（`@blend_src(0/1)` + `One / OneMinusSrc1`）逐通道混合，适配器不支持时自动降级为单源着色器；headless CPU 光栅化同公式逐通道混合。字形图元使用整数像素单元（仅整块原点取整、固定整数行高），彻底消除此前「小数行高 + 逐字取整 → 采样器重采样 → 文字发虚」。**GPU 顶点裙边只给 SDF 形状（圆角矩形/线段，`kind < 1.5`）留 2px 外扩；字形/图片等纹理图元 `margin = 0`**——此前对所有图元统一外扩 2px，会把图集单元最外圈 AA 纹素行/列向外重复 2px（字形上下端出现 2~4 行半透明重影，即「上下端发虚」）。随包字体：`App.load_font(path)` 注册 TTF/OTF、`App.set_sans_font(family)` 覆盖默认无衬线族、`App.set_system_fonts(False)` 跳过系统字体库扫描（仅用注册字体，省内存/启动时间；须在 `start()` / 首次 `render_png()` 前调用），窗口与 headless 同一 `FontSystem` 配置路径（`new_font_system`），注册字体以 `Arc<Vec<u8>>` 共享、多个 FontSystem 不重复拷贝字体字节。
- **AI 原生接口**：`dump_tree` / `inspect(max_tokens, max_depth)`（token 预算，interactive 优先）/ `diff_tree` 差量 patch / 事务原子提交与回滚 / `start_trace`·`stop_trace`·`replay`（JSONL 确定性回放）/ `render_png`（headless 软件光栅化，与 GPU 同源 DisplayList）/ `bench_build`（CPU 帧构建基准，供框架对比）。
- **统一输入路径**：AI patch、鼠标、键盘、IME、AccessKit 动作全部汇入 `commit_patch` / `dispatch_action` / `set_focus_inner`。
- **中文输入（IME）**：Windows IMM/TSF 组合串（preedit）与提交串（commit）分离渲染，preedit 下划线、候选窗跟随光标（`set_ime_cursor_area`），IME 激活时屏蔽重复键盘文本。
- **无障碍（AccessKit → Windows UIA）**：`TextInput/Label/CheckBox/Slider/Button/Group/ScrollView` 角色映射，`TextRun` 子节点与 `character_lengths`，支持 `SetValue/ReplaceSelectedText/SetTextSelection/Click/Focus/Scroll*` 等动作回灌输入路径。
- **文本编辑与选区**：多行 `textarea` / 单行 `input`（Enter 提交）、Shift 扩选、Ctrl 词跳转、Ctrl+A/C/X/V（arboard 剪贴板 + 内存 fallback；浏览器用 `navigator.clipboard` 异步镜像）、Ctrl+Z/Y 撤销重做、字形簇（grapheme）感知的删除（emoji/组合字符整体处理）、双击选词 / 三击选行、**完整 RTL 视觉顺序交互**：左右方向键按视觉（bidi）顺序移动、上下方向键跨软换行/硬换行保持视觉列、Home/End 到视觉行两端、光标/选区高亮按 bidi 视觉边界与多行行基址映射。
- **自适应高度**：`text(..., wrap=True)` 按真实整形（换行/中英混排/CJK 断行）计算视觉行数自动增高；多行 `input`/`textarea` 高度按软换行行数计算（不再只数 `\n`）。
- **帧内复用**：整树版本号 + `(version, w, h, scale)` 布局戳——hover / tooltip / 重绘帧跳过 measure+layout 仅重发图元（`layout_count` 可验证），图元缓冲跨帧复用容量。
- **键盘与悬停**：Tab / Shift+Tab 焦点遍历（含焦点环）；焦点在非文本控件上时 **Enter / Space 激活**（按钮/链接 `click`、勾选/开关/单选切换、滑块 ←/↓ 与 →/↑ ±5、Home/End 到 0/100、Esc 放弃焦点），全部汇入与鼠标/AX 相同的 `dispatch_action`；鼠标悬停高亮与 `tooltip` 悬浮提示（覆盖层，不裁剪，跟随指针重绘）；悬停光标按角色切换（输入框 I-Beam、可点击控件手型）。
- **控件**：`text/link/button/input/textarea/checkbox/switch/radio/slider/progress/image/spark/scroll/divider`，均有 AccessKit 角色与动作映射（`Link/Switch/RadioButton/ProgressIndicator/Image` 等）；`grid(columns=N)` 网格、`table()` 表格、`Dropdown`/`Tabs` 组合控件与 `sync_children` 原子子树同步。
- **控件库纵深**：`alert()` 通知条（`Alert` 角色，info/success/warning/error）、`tag()` 状态标签、`avatar()` 圆形头像（`Image`）、`toolbar()`（`Toolbar`）、`breadcrumb()`（`Navigation`）、`TabList` ARIA 标签页（`TabList`/`Tab` + `selected` 状态，鼠标与键盘 Space/Enter 均可切换）、`Stepper` 步进器（`lo/hi` 钳制，`−/值/+` 原子同步）。`tablist/toolbar/breadcrumb` 与 `row` 一样参与横向 flex 布局。
- **图片与图表**：PNG 图片解码一次后进入共享 RGBA 图集（`img()`）；`sparkline()` 折线图；右键 `context` 事件 + `menu()` 弹层构成完整右键菜单工作流。
- **富文本**：`text(..., spans=[span(0, 4, "#F00", bold=True)])` 单节点多段样式（分段 attrs 整形、每字形颜色由 `color_opt` 烘焙），语义树可见 spans。
- **更多组合件**：`password()` 掩码输入（AccessKit `PasswordInput`，AI 语义树只见圆点）、`Collapsing` 折叠区、`Toast` 浮层通知（定时自动消失）、`viewport()` 查询。
- **纯 Rust API（默认）**：crate 默认 feature 为空，作为依赖引入即纯 Rust 构建（不需要 Python）；`python` 是可选 feature，仅构建 PyO3 扩展时启用。高层句柄 `hinoki::App`（`src/app.rs`：树、事件、`click/dispatch/edit_key`、`set_selection/selection_state`、`scroll_to/by/ensure_visible`、`simulate_ime/ime_state`、`simulate_ax_action`、`dump_tree/inspect_json/ax_tree_json/apply_patch`、`render_png`、`animate`、`start_trace/stop_trace/replay`、`bench_build`、窗口配置与可观测性——与 Python `App` 能力对齐）与链式 `Node` 构造器（`src/build.rs`：`Node::column/row/grid/text/button/input/textarea/password_input/checkbox/switch/radio/slider/progress/scroll/divider/...`、全套字段 setter、`hex_color/rgba`）。示例：`examples/todo.rs`（交互式待办应用，`HINOKI_HEADLESS=1` 可无窗口脚本验证并渲染 PNG）、`examples/counter.rs`、低层 `examples/native.rs`（`AppState` + `run_loop`）；crate 文档见 `cargo doc --no-deps --open`。
- **多窗口**：多个 `App` 实例共享同一个进程级 winit 事件循环（winit 每进程仅允许一个 EventLoop），每个窗口独立的树、GPU 表面、IME 与无障碍适配器；关闭一个窗口不影响其他窗口。注意：事件循环退出后进程内不能再开新窗口（winit 限制）。
- **浏览器 wasm 运行时**：`wasm32-unknown-unknown` 目标包含异步 `Gpu::new`（`wasm-bindgen-futures::spawn_local` + 事件循环唤醒挂载）、`navigator.clipboard` 读写、winit web canvas/事件循环，并导出 JS 入口 `hinoki_start/set_tree/apply_patch/dispatch/edit_key/events/dump_tree/ax_tree`；`web/` 提供示例页、`build.ps1`（cargo + wasm-bindgen CLI）与 `serve.py`。
- **滚动容器**：`scroll` 节点 `scroll_y` 状态、滚轮滚动、悬浮滚动条拖拽、`ensure_visible` 自动滚动；**Prim 级 CPU 裁剪保持 GPU 单 draw call**；`cull=True` 时启用**节点级虚拟化**（视口外子树跳过布局，语义/AX/绘制/命中统一剪枝并标记 `culled`）。
- **布局**：行/列 flex、`wrap=True` 自动换行、`grid(columns=N)` 等宽网格、`min_width/max_width` 约束、内边距/间距/滚动。
- **弹层**：`overlay` 节点不占布局、最后绘制、命中优先（backdrop 天然拦截底层点击）；组件 `modal()`/`menu()`；`hit_test(x, y)` 可观测任意点的命中节点。
- **框架窗口层（覆盖替代系统窗口）**：应用不再用 ctypes/Win32 改造窗口或弹系统对话框。声明式 `WindowConfig` + `App` API：`set_window_title(title)`、`set_window_size(w, h)`、`set_min_size(w, h)`（0 清除）、`set_window_decorations(bool)`（`false` 无边框）、`set_window_topmost(bool)`、`set_window_resizable(bool)`、`center_window()`、`set_window_icon(path)`（解码 PNG 为 RGBA 图标）、`window_action("minimize" | "maximize" | "restore" | "toggle_maximize" | "close")`（队列化，窗口线程应用）、`window_state() -> "normal" | "maximized" | "minimized"`、`window_config()`（JSON：标题/尺寸/最小尺寸/resizable/decorations/topmost/centered/has_icon）。`start()` 前设置即用于首窗创建（`window_attributes`），运行期设置由 `Gpu::apply_window_config` 差量应用。节点新增 `drag` 属性：`drag="window"` 让该区域拖动窗口、双击切换最大化/还原；`drag="resize:e|w|n|s|ne|nw|se|sw"` 拖拽缩放；非交互后代继承、交互控件（button/input/checkbox/slider/radio/link/switch）自动截断继承；无边框可缩放窗口自带 6px 边缘缩放带，悬停光标按方向切换（`ResizeCursor`）；`semantic_tree` 输出 `drag` 字段，AI 可读。Escape 键统一派发 `{"type":"key","key":"escape"}` 事件供画布内对话框取消；系统拖放统一派发 `{"type":"drop","paths":[...]}`（同一次多文件拖放在 `about_to_wait` 合并为一个批次）与 `{"type":"drop_hover","active":bool}`（拖入发 `true`、离开或放下发 `false`；悬停期间保持，不会因空事件循环周期误清）。`hinoki_api.py` 提供可复用组件：`WindowControls`（最小化/最大化-还原/关闭按钮：内置 SDF 矢量图标 `icon="min"|"max"|"restore"|"close"`，笔画居中且不随字体回退漂移；`gap=2`/`inset`/`radius=6` 分隔命中区并留出上下留白，悬停为按底色自适应的圆角块，关闭按钮悬停红底白图标（`hover_bg`/`hover_fg` 节点属性可覆盖）；`buttons=("min","max","close")` 可裁剪子集，如小窗仅 `("close",)`，直接调用 `window_action`）、`FileDialog`（`files`/`folders` 模式画布内文件选择器：位置侧栏、路径输入 + Enter 导航、按扩展名过滤、多选、Esc 取消/确定返回值）、`MessageDialog`（`info/success/warn/error` 图标色、任意按钮与返回值、Esc=`cancel`、模态 backdrop）。
- **彩色 emoji**：R8 遮罩图集 + RGBA 彩色图集双纹理，同一 SDF uber-quad 着色器按图元类型采样，headless 光栅化同源支持。
- **弹簧动画**：`animate(id, prop, to, stiffness, damping)`，可动画 `width/height/padding/gap/radius/font_size/scroll_y`；窗口循环按帧钟推进并在动画期间持续请求帧，`tick_animations(dt)` 可无窗口确定性步进。动画是时间驱动的树变更，**不进入 trace/replay**（需要确定性时用 patch 设值）。
- **样式与主题**：`Theme` 设计 token（内置 `LIGHT_THEME`/`DARK_THEME`），在构造时解析为具体节点字段——样式保持为数据，AI/AX 看到的就是实际渲染的值；新增 `divider/spacer/badge` 等控件。
- **MCP 服务器**：`mcp_server.py` 以 stdio JSON-RPC 暴露 `set_tree/patch/inspect/dump_tree/events/ax_tree/screenshot/focus/edit_key/scroll/animate`，agent 可直接构建、检查、操作并截图 UI。
- **低占用**：`AppState.dirty` 脏帧门控，空闲零 CPU/GPU 提交（`draw_count` 可验证）；AX 树仅在 `ax_active` 且有唤醒时推送，且**增量推送**（只发送变化的节点，`ax_update_stats` 可验证）。首帧实例缓冲按 4096 图元起配、不足时按需翻倍（原先固定 80×1024×80B≈6.4MB）；`App.adapter_info()` 报告当前实时窗口实际使用的适配器/后端/是否支持 dual-source blending。
- **性能细节**：跨帧文本 shaping 缓存改为**分桶 + 借用查询**（命中零分配）且满时按 LRU 淘汰 1/8（不再整表清空；200 行文本密集树从 15.5 ms/帧降到 0.42 ms/帧，约 37×；同树重复渲染约 6× 提速；拖选/IME 不再每次重新排版）、字形→Prim 缓存（按图集代际失效，重复帧零字形查找）、布局测量后序一遍缓存（O(n·depth)→O(n)）、R8 图集脏区域增量上传（打字不再整张 1MB 上传）、atlas 耗尽延迟到帧边界重置（不破坏同帧已生成图元）、patch 原地应用 + 撤销日志（失败原子回滚，不再整树克隆）、事件队列 1024 上限、整树提交互斥锁防并发丢更新、headless PNG 复用 FontSystem。

## 目录结构

| 文件 | 说明 |
|---|---|
| `src/model.rs` | `Node` 树、`PatchOp`、UTF-8 char 索引选区、布局与滚动、语义树/diff |
| `src/display.rs` | DisplayList 构建（含 preedit/选区/光标/滚动条/clip 裁剪）、R8 Atlas、headless 光栅化 |
| `src/renderer.rs` | wgpu + winit 事件循环、IME、键盘/鼠标编辑、滚动、AccessKit Adapter 与动作分发 |
| `src/access.rs` | AccessKit `TreeUpdate` 构建与无障碍树 JSON 投影 |
| `src/lib.rs` | crate 入口：模块导出 + `python` feature 开关 + wasm 浏览器导出（`hinoki_start` 等） |
| `src/python.rs` | PyO3 `App` 绑定（全部 Python API，仅 `python` feature） |
| `src/app.rs` | 高层 Rust API `App`：与 Python `App` 能力对齐（树/输入/选区/IME/AX/滚动/补丁/截图/动画/trace+replay/bench/窗口配置/生命周期/可观测性） |
| `src/build.rs` | 链式 `Node` 构造器与颜色工具（Rust 版 `hinoki_api.py` 构造函数）：`Node::column/row/grid/text/button/input/textarea/password_input/checkbox/switch/radio/slider/progress/scroll/divider/...`、`hex_color/rgba` |
| `examples/todo.rs` | 完整纯 Rust 示例：待办应用（输入/Enter 提交、复选框、删除、清空、虚拟化滚动），`HINOKI_HEADLESS=1` 时脚本驱动并出图 |
| `examples/counter.rs` | 纯 Rust 最小交互示例：`App` + `Node` 构造器 + `start()` 事件循环（`cargo run --release --example counter`） |
| `examples/native.rs` | 低层纯 Rust 示例：直接驱动 `AppState` + `run_loop` |
| `tests/rust_api.rs` | 下游视角集成测试（仅用公开 API）：语义/AX 投影、事件与补丁回滚、选区/键盘/IME/AX 动作、滚动裁剪与命中、动画、窗口配置、headless PNG、trace 回放、bench |
| `hinoki_api.py` | Python 声明式构造函数（`el/col/row/text/button/input/textarea/scroll/patch/Theme/alert/tag/avatar/toolbar/breadcrumb/TabList/Stepper/Toast/WindowControls/FileDialog/MessageDialog` 等） |
| `web/` | 浏览器 wasm 运行时示例页 `index.html`/`app.js`、`build.ps1`（cargo + wasm-bindgen）、`serve.py` 静态服务 |
| `demo.py` | 演示窗口（多行文本选区、中文 IME、滚动列表、弹簧动画） |
| `demo_app.py` | 实用示例：任务清单应用（主题、事件驱动 patch、虚拟化滚动、动画） |
| `selftest.py` | 44 组自测（含真实 Win32 IME 门控、真实 UIA provider 检测、MCP 往返、彩色 emoji、多窗口、密码掩码、RTL 视觉导航、亚像素/自动高度/布局戳、控件库、shaping 缓存淘汰） |
| `.github/workflows/ci.yml` | CI：`cargo fmt --check` + `cargo clippy -D warnings`（纯 Rust / python）+ 单测 34 + 集成测试 9 + doctest 5 + 示例构建与 todo 无窗口脚本（native/counter/todo）+ `cargo doc` + headless 自测 + 跨平台 check + wasm32 check |
| `LICENSE` | MIT 许可证 |
| `practicality_test.py` | 实用性评价：headless 驱动 `demo_app` 全交互链路并截图 |
| `mcp_server.py` | MCP stdio 服务器：把 App 的 AI 接口暴露为 agent 可调用的工具 |
| `run.bat` | 一键编译 + 拷贝 `hinoki.pyd` + 运行 demo；`run.bat selftest` 跑自测 |

## 构建与运行（Windows）

前置：Rust stable（cargo）、Python 3.9+（开发机上 Python 3.13 验证过）。

```bat
run.bat            :: 编译并启动 demo（内部使用 --features python）
run.bat selftest   :: 编译并运行 44 组自测

:: 纯 Rust（默认 feature，不需要 Python）：
cargo run --release --example counter
cargo run --release --example native
```

接入 MCP（agent 可通过工具直接读写 UI）：

```json
{
  "mcpServers": {
    "hinoki": { "command": "python", "args": ["mcp_server.py", "--window"], "cwd": "<repo>" }
  }
}
```

Python 绑定是可选 feature：`cargo build --release --features python` 启用 `abi3-py39` + PyO3 extension-module，编译产物 `target/release/hinoki.dll` 复制为 `hinoki.pyd` 即可被 `import hinoki` 加载（`run.bat` 已带上该 feature）。
若自定义了 `CARGO_TARGET_DIR` 环境变量，`run.bat` 会自动识别。

## 作为 Rust 库使用

crate 默认 feature 为空，可作为纯 Rust 库直接依赖（MIT 许可，见 `LICENSE`）：

```toml
[dependencies]
hinoki = { path = "../hinoki" }          # 或发布后：hinoki = "0.2"
```

```rust
use std::time::Duration;
use hinoki::prelude::*;

fn view(clicks: u32) -> Node {
    Node::column("root")
        .padding(20.0)
        .gap(8.0)
        .child(Node::text("count", format!("{clicks} clicks")))
        .child(Node::button("inc", "+1").bg(hex_color(0x216EEA)).fg(hex_color(0xFFFFFF)))
}

fn main() {
    let app = App::new();
    app.set_window_title("Counter");
    app.set_tree(view(0));
    app.start(); // 非阻塞，事件循环在自己的线程；app.run() 则阻塞到窗口关闭
    let mut clicks = 0;
    while app.is_running() {
        for ev in app.events() {
            if ev["type"] == "click" && ev["id"] == "inc" {
                clicks += 1;
                app.update(|tree| *tree = view(clicks));
            }
        }
        std::thread::sleep(Duration::from_millis(16));
    }
}
```

- 无窗口 headless（AI/自动化/测试）：`App::new()` → `set_tree` / `click` / `dispatch` / `edit_key` / `set_selection` / `simulate_ime` / `simulate_ax_action` / `scroll_to` / `dump_tree` / `apply_patch` / `render_png` / `start_trace`+`replay`，全部走与窗口相同的统一输入路径。
- 完整示例：`cargo run --release --example todo`；无窗口脚本验证并出两张 PNG：`HINOKI_HEADLESS=1 cargo run --example todo`。
- 低层控制：`App::state()` 暴露 `Arc<AppState>`；`hinoki::model`、`display`、`renderer`（`run_loop`/`start_window`）、`access` 模块保持公开。
- 特性开关：默认无 feature；`python` = PyO3 扩展模块。wasm 目标（`--target wasm32-unknown-unknown`）导出 `hinoki_start` 等 JS 入口。
- 复现/发布校验：`cargo fmt --check`、`cargo clippy --all-targets -- -D warnings`（纯 Rust 与 `--features python`）、`cargo test`（34 单测 + 9 集成测试 + 5 doctest）、`cargo doc --no-deps`、`cargo package`。

环境变量（仅实时窗口，均须在 `App.start()` 前设置）：
- **默认适配器选择（Windows）**：依次尝试 GL 硬件 → 其他硬件后端 → 软件回退（WARP）。以前默认强制 `force_fallback_adapter`（WARP 软件光栅），每帧高达数百毫秒、界面明显卡顿；现在开箱即用硬件加速。本机实测 GL 硬件（Intel UHD 630，OpenGL 4.6 + dual-source blending）单帧 16.7 ms（vsync），WARP 下打开文件对话框会卡到秒级。DX12/Vulkan 的 `request_device` 在 Intel UHD 630 驱动上可能崩溃，因此 GL 优先，避免先探测 DX12。
- `HINOKI_GPU=hardware` / `software`：强制只用硬件 / 只用软件回退适配器，跳过上面的自动降级链。
- `HINOKI_BACKEND=vulkan` / `dx12` / `gl` / 逗号组合（`Backends::from_comma_list` 语法）：限定 `wgpu::Instance` 后端（与 `HINOKI_GPU` 组合使用）。
- `HINOKI_NO_DUAL=1`：调试用，强制单源降级着色器。
- `HINOKI_DEBUG=1`：stderr 打印适配器与设备创建阶段（`[hinoki] ...`），用于排查驱动卡死/崩溃发生在 `request_device` 还是渲染阶段。

**内存构成参考（Windows）**：WARP 软件光栅会在进程提交里占数百 MB；硬件后端（默认自动选择）下提交降到与普通 GPU 应用相当。系统字体库扫描（`FontSystem::new`）拿到的只是元数据，真正的大头是随包字体原始字节（MiSans Regular+Bold 约 16MB）与扩展模块本身；自绘字形图集恒定 1024²（R8 1MB + RGBA 4MB）。

平台：Windows 实测；ubuntu/macOS 在 CI 中 `cargo check` + 单测；**wasm32-unknown-unknown 浏览器运行时已接入**（`cargo check --target wasm32-unknown-unknown --no-default-features` 通过；实际打包需 `rustup target add wasm32-unknown-unknown` 与 `cargo install wasm-bindgen-cli --version 0.2.130`，再运行 `web/build.ps1`，`python web/serve.py` 打开 `http://127.0.0.1:8000/`）。浏览器剪贴板为异步镜像语义（外部复制的内容需一次粘贴后进入镜像）。

## 关键排障备忘

1. **Windows 非主线程建窗口**：需 `EventLoopBuilderExtWindows::with_any_thread(true)`。
2. **颜色发白**：surface 用非 sRGB 的 `Bgra8Unorm`（不要用 `Bgra8UnormSrgb`）。
3. **字形位置/发虚**：cosmic-text `placement.top` 需取负（`gy - p.top`）；atlas UV 必须精确映射且 shelf 留 2px padding，否则相邻字形 bleeding 出横线。**GPU 字形/图片图元顶点不得外扩 skirt**（只有 SDF 形状需要 2px 外扩）：图元外扩会让线性采样夹紧在图集单元边缘，把最外圈抗锯齿纹素向外重复成 2px 重影（字形上下端发虚）。
4. **preedit 高亮**：`glyph.start/end` 已是整段字节索引，不要再加 `preedit_start`；selection 字节索引需对齐 UTF-8 边界。
5. **AccessKit 0.25**：角色名是 `Role::Label`（无 `StaticText`），方法 `set_label`；focus 通过 `TreeUpdate.focus` 字段；winit 0.30 用 `EventLoop::<AppEvent>::with_user_event()` + `create_proxy()`，Adapter 需 `accesskit_winit` feature `rwh_06`。
6. **非滚动容器裁剪**：`clip=None` 代表不裁剪（不可当不可见剔除）；滚动条要在子项之后绘制避免被遮挡。
7. **截图验证置顶**：后台窗口用 `SetWindowPos(hwnd, HWND_TOPMOST, ...)` 而非仅 `SetForegroundWindow`（后者受 Windows 焦点锁拦截）。

## 后续候选方向

- 真实浏览器端到端验证（需 wasm-bindgen CLI 与 WebGPU/WebGL 适配器；当前为编译级验证 + 示例页）
- 虚拟化列表/表格控件与数据绑定层
- 富文本编辑（当前富文本为只读展示）
- 接入真实微软拼音人工实测（自动化注入受 IMM 上下文限制，已用合成 preedit/commit 覆盖逻辑）
