# Hinoki

> 原名 **Vela**；因与已有项目重名，2026-12-24 起更名为 **Hinoki**（crate / Python 模块名 `hinoki`，环境变量前缀 `HINOKI_`，仓库 `Kissshot-2003/hinoki`）。

Rust 原生 `wgpu` 渲染核心 + Python 声明式 API 的 GUI 框架。设计吸收 Rune 的核心思想：**UI 即数据**——同一棵 `Node` 树同时投影为 GPU 渲染 DisplayList、AI 语义树和 AccessKit 无障碍树（UIA）。

## 为什么是 Hinoki

- **唯一事实来源**：`Node` 树同时投影为三种消费视图，自测逐项断言语义树与 AX 树节点集合、bounds 相等——不需要维护两套模型。
- **统一输入路径**：鼠标、键盘、IME、UIA 动作、AI patch、MCP 工具调用全部汇入 `commit_patch` / `dispatch_action` / `set_focus_inner`，并统一进 JSONL trace，可确定性回放。
- **AI 原生**：`inspect` token 预算视图、`diff_tree` 差量、事务化 patch + 回滚、带 `version` 与 `idempotency_key` 的 patch 协议、trace/replay、MCP server——agent 可以直接读、写、操作、截图 UI。
- **自研渲染与文本内核**：单 pass WGSL SDF uber-quad、R8/RGBA 双图集、亚像素 AA（dual-source blending + 单源降级）、IME preedit/commit、grapheme 编辑、完整 RTL 视觉顺序导航、AccessKit 增量推送。

## 架构

```
                        ┌───────────────────────────────┐
   Python / Rust 调用   │           Node 树              │  唯一事实来源
  ┌─────────────────┐   │  id / role / label / value /   │
  │ hinoki_api.py   │──▶│  bounds / children / ...       │
  │ App.apply_patch │   └───────┬───────────┬───────────┘
  │ Rust AppState   │           │           │
  └─────────────────┘     ┌─────▼─────┐ ┌───▼───────────┐ ┌────────────────┐
  AI / MCP / UIA / IME ──▶│DisplayList│ │semantic_tree  │ │AccessKit (UIA) │
                          │  → wgpu   │ │ → AI / MCP    │ │  → 屏幕阅读器   │
                          └───────────┘ └───────────────┘ └────────────────┘
```

## 快速开始（Windows）

前置：Rust stable（cargo）、Python 3.9+。

```bat
:: 方式一：maturin 安装为 Python 扩展模块
pip install maturin
maturin develop --release
python demo.py            :: 演示窗口（选区、IME、滚动、动画）
python demo_app.py        :: 任务清单示例（事件驱动 patch、虚拟化）
python selftest.py        :: 集成自测（HINOKI_HEADLESS_ONLY=1 跳过窗口/IME/UIA）

:: 方式二：脚本一键构建（等价于 cargo build --release + 复制 dll 为 pyd）
run.bat                   :: 编译并启动 demo
run.bat selftest          :: 编译并运行自测

:: 纯 Rust（不需要 Python）
cargo run --release --example native --no-default-features
```

Rust 单测与扩展构建：

```bash
cargo test --release --no-default-features   # 纯 Rust 单测
cargo build --release                        # 带 Python 扩展（hinoki.dll）
```

> GNU 工具链下 debug 构建 cdylib 可能触发链接器 `export ordinal too large`；请用 `--release` 构建（CI 即如此）。

接入 MCP（agent 可通过工具直接读写 UI）：

```json
{
  "mcpServers": {
    "hinoki": { "command": "python", "args": ["mcp_server.py", "--window"], "cwd": "<repo>" }
  }
}
```

## 能力概览

| 领域 | 已实现（摘要） | 详情 |
|---|---|---|
| 渲染 / 文本 | SDF uber-quad 单 draw call、亚像素 AA、R8/RGBA 双图集、彩色 emoji、PNG 图片、sparkline | [docs/FEATURES.md §1](docs/FEATURES.md) |
| 布局 / 控件 | 行/列 flex、wrap、grid、min/max 宽度、overlay 弹层、modal/menu；button/input/textarea/checkbox/switch/radio/slider/progress/tabs/dropdown/toast/stepper/file dialog 等 | [§2](docs/FEATURES.md) |
| 输入 / IME | 中文 IME preedit/commit 分离、grapheme 编辑、撤销重做、RTL 视觉顺序导航、双击/三击选词选行、系统拖放 | [§3](docs/FEATURES.md) |
| 窗口层 | 声明式 `WindowConfig`、无边框拖动/缩放、置顶/居中/图标、`WindowControls`/`FileDialog`/`MessageDialog` | [§4](docs/FEATURES.md) |
| 无障碍 | AccessKit → UIA 角色/动作/TextRun、增量推送、`ax_tree()` 与语义树同构 | [§5](docs/FEATURES.md) |
| AI / 自动化 | `inspect`/`diff_tree`/事务 patch/trace·replay/`bench_build`、MCP stdio 服务、多窗口、wasm 运行时 | [§6](docs/FEATURES.md) |
| 安全 / 契约 | 密码字段全链路脱敏（含 trace/事件/diff）、`secret_value(id)` 显式取原值；树 id 唯一性校验、patch op 上限、schema `version` 守卫、`idempotency_key` 去重、失败原子回滚 | [§7](docs/FEATURES.md) |
| 性能 | 脏帧门控、分桶 shaping 缓存 + LRU、布局戳复用、增量图集上传、节点级虚拟化 | [§8](docs/FEATURES.md) |

## 密码字段与隐私

`password=True` 的输入在渲染、`dump_tree`、`inspect`、`diff_tree`、AX 树、事件（`change`/`submit`/`select`/IME）、`ime_state`、`selection_state`、trace 文件与 replay 中都只出现等长掩码 `•`；`diff_tree` 额外返回 `"redacted": [ids]`。受信任的宿主代码如需原始值，调用 `App.secret_value(id)`（不在 MCP 工具中暴露）。详见 [docs/FEATURES.md §7](docs/FEATURES.md)。

## 状态与限制

- **平台**：Windows 实测；ubuntu/macOS 为 CI `cargo check` + Rust 单测；wasm32 为编译级检查 + 示例页（尚无浏览器端到端测试）。
- **GPU 后端**：Windows 默认 WARP 软件光栅（规避部分 Intel 驱动 `request_device` 崩溃）；`HINOKI_GPU=hardware` 开启硬件，已验证 `HINOKI_BACKEND=gl HINOKI_GPU=hardware`。
- **未完成**：虚拟化列表/表格数据绑定层、富文本编辑（当前 spans 只读）、真实微软拼音人工实测、完整控件库。
- 部分历史性能数字是单机测量，请用 `App.bench_build()` 复测。
- 版本号：`Cargo.toml` / `pyproject.toml` 为 `0.2.0`（里程碑 M3.5）。

## 目录结构

| 路径 | 说明 |
|---|---|
| `src/model.rs` | `Node` 树、`PatchOp`、UTF-8 char 索引选区、布局与滚动、语义树/diff、校验与脱敏 |
| `src/display.rs` | DisplayList 构建（含 preedit/选区/光标/滚动条/clip 裁剪）、图集、shaping 缓存、headless 光栅化 |
| `src/renderer.rs` | `AppState`、事件循环（多窗口）、输入分发、提交/幂等协议、窗口单元 `WindowUnit`、AccessKit 桥接、headless `render_png` |
| `src/renderer/gpu.rs` | wgpu 表面/管线/着色器/每帧提交与 `Gpu::draw` |
| `src/renderer/wndcfg.rs` | 声明式 `WindowConfig`、窗口图标、无边框拖拽/缩放辅助、窗口属性构建 |
| `src/renderer/ime.rs` | IME 组合/提交、候选窗光标定位、密码 preedit/commit 脱敏 |
| `src/renderer/editkeys.rs` | `handle_edit_key`、撤销/重做快照、Tab 焦点遍历 |
| `src/renderer/textedit.rs` | 纯文本编辑辅助（字形簇/词/行边界、按选区插入删除） |
| `src/renderer/clipboard.rs` | 剪贴板读写（桌面 arboard + 内存兜底；wasm 镜像） |
| `src/access.rs` | AccessKit `TreeUpdate` 构建与无障碍树 JSON 投影 |
| `src/lib.rs` | crate 入口：模块导出 + `python` feature 开关 + wasm 浏览器导出 |
| `src/python.rs` | PyO3 `App` 绑定（Python API） |
| `hinoki_api.py` | Python 声明式构造函数与组合组件 |
| `demo.py` / `demo_app.py` | 演示窗口 / 任务清单示例 |
| `selftest.py` | 集成自测（真实 Win32 IME 门控、真实 UIA provider 检测、MCP 往返、像素断言等） |
| `practicality_test.py` | headless 驱动 `demo_app` 全交互链路并截图 |
| `mcp_server.py` | MCP stdio 服务器 |
| `examples/` | `native.rs`（纯 Rust 窗口）、`device_probe.rs`（adapter 探测） |
| `web/` | wasm 浏览器运行时示例页与构建脚本 |
| `docs/FEATURES.md` | 完整特性、环境变量、排障备忘与已知限制 |
| `docs/REVIEW.md` | v0.2.0 评审报告：评分、已验证数据、仍存在的风险与路线图 |
| `tools/screenshot_diff.py` | 截图回归对比（headless 截图 vs 基线，含差异图输出）；`windows-live` CI 使用 |
| `.github/workflows/ci.yml` | CI：纯 Rust 单测 + 示例构建 + Python 扩展 + headless 自测 + 跨平台 check/wasm check |
| `LICENSE` | MIT |

## 许可

[MIT](LICENSE) © 2026 LuoChen
