# Changelog

> **发布状态**：0.1.0 / 0.1.1 / 0.1.2 曾发布到 crates.io，因整体尚不完善已于 2026-12-24 全部撤回（yank），
> GitHub Release 与标签同步删除。下一次发布将从 **0.2.0** 开始。

## 0.2.0 — 未发布（完善中）

在 0.1.2 基础上继续打磨，待整体完善后重新发布。已具备的基础：纯 Rust 默认构建、`App` / `Node` 高层 API、
零 clippy 告警、`cargo fmt`、33 单测 + 5 doctest、CI 质量门禁。

## 0.1.2 — 2026-12-24（已撤回）

- 代码质量：`cargo clippy --all-targets -- -D warnings` 零告警（纯 Rust 与 `python` feature 均通过）；全仓 `cargo fmt` 统一格式。
- 清理实现细节：移除 AX 遍历中未使用的 `focus` 参数；为 `Atlas` / `ShapeCache` / `AppState` 补 `Default`；
  使用 `as_chunks` / `div_ceil` / `sort_by_key` / `and_then` 等惯用写法；私有撤销日志 `Undo::Removed` 的 `Node` 装箱以缩小枚举。
- CI：新增 `cargo fmt --check` 与 `cargo clippy -D warnings`（纯 Rust + `python` feature）步骤。
- README 增加 crates.io / docs.rs / license 徽章（后续已随撤回移除）。
- 无 API 变更（`PatchOp::Insert.node` 保持 `Node` 类型，未做破坏性装箱）。

## 0.1.1 — 2026-12-24（已撤回）

- 文档清理：README 删除历史项目名与第三方框架引用；同步更新 `hinoki_api.py` 模块说明。
- 纯文档修订，无 API 变更，0.1.0 可无感升级。

## 0.1.0 — 2026-12-24（已撤回）

首个发布到 crates.io 的版本。核心是「单 `Node` 树 → 三投影」的 `wgpu` GUI 内核
（GPU 显示列表 / AI 语义树 / AccessKit 无障碍树），本版本重点是把内核作为 **Rust 库** 交付。

### 作为 Rust 库

- **默认纯 Rust**：`default = []`。`cargo add hinoki` 不再拉入 PyO3，普通 Rust 二进制无需 Python 即可链接；
  Python 绑定改为可选 `python` feature（`cargo build --release --features python`，`abi3-py39`）。
- **高层 API `hinoki::App`**（`src/app.rs`）：`set_tree` / `tree` / `update` / `dump_tree` / `inspect_json` /
  `apply_patch` / `dispatch` / `click` / `edit_key` / `events` / `hit_test` / `render_png` / `load_font` /
  `animate` / `tick_animations` / 窗口配置封装 / `start` / `run` / `stop` / 可观测性计数；`Clone` 共享 `Arc<AppState>`。
- **链式 `Node` 构造器**（`src/build.rs`）：`Node::column/row/grid/text/button/link/input/textarea/password_input/
  checkbox/switch/radio/slider/progress/scroll/divider/spacer/overlay_layer` 及全套字段 setter、`hex_color/rgba`。
- **`prelude` 模块**：`use hinoki::prelude::*;` 一次引入常用类型。
- **示例与文档**：新增 `examples/counter.rs`（纯 Rust 交互应用）；crate 级 rustdoc 含可运行 doctest；
  README 新增「作为 Rust 库使用」章节。
- **依赖兼容**：依赖要求由精确 `=x.y.z` 放宽为 caret，避免与下游的 `wgpu` 等依赖重复编译；
  `wasm-bindgen` 保持精确以匹配 `web/build.ps1` 使用的 CLI 版本。锁定 `owned_ttf_parser` 到未被 yank 的 0.25.3。
- **发布元数据**：新增 MIT `LICENSE`，补全 `license/repository/readme/keywords/categories`，打包排除仓库专用文件。
- **CI**：新增 `counter` 示例构建与 `cargo doc` 步骤；Python 扩展构建改为 `--features python`。

### 内核能力（0.1.0 基线）

- 单 pass WGSL SDF uber-quad 实例化渲染（80B Prim）；亚像素抗锯齿文字（dual-source blending）、彩色 emoji、
  PNG 图片、字形/RGBA 双图集与脏区域增量上传。
- 布局：行/列 flex、换行、网格、min/max 宽度、弹层、滚动容器与 `cull` 节点级虚拟化。
- 输入与文本：IME preedit/commit、选区与 RTL 视觉导航、undo/redo、字形簇删除、剪贴板。
- 无障碍：AccessKit（UIA）投影、增量推送与动作回灌。
- AI 原生：语义树、token 预算 `inspect`、语义 diff、事务化 patch（失败回滚）、JSONL trace/replay、MCP 服务器（Python 侧）。
- 窗口层：多窗口共享事件循环、无边框拖拽/缩放、`drag` 属性、系统拖放事件、窗口图标/置顶/居中/动作。
- 浏览器 wasm 运行时（`wasm32-unknown-unknown`）与纯 Rust 单测 33 个。
