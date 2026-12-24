# Vela

Rust 原生 `wgpu` 渲染核心 + Python 声明式 API 的新一代 GUI 框架原型。
设计吸收 Rune 的核心思想：**UI 即数据**——同一棵 `Node` 树同时投影为 GPU 渲染 DisplayList、AI 语义树和 AccessKit 无障碍树（UIA）。

## 核心特性（当前进度 v3.4）

- **GPU 渲染**：单 pass WGSL SDF uber-quad instanced draw（`draw(0..6, 0..N)`），矩形/线段/字形统一 Prim（80B），cosmic-text + swash 光栅化到 R8 glyph atlas（1024² shelf 分配）。
- **AI 原生接口**：`dump_tree` / `inspect(max_tokens, max_depth)`（token 预算，interactive 优先）/ `diff_tree` 差量 patch / 事务原子提交与回滚 / `start_trace`·`stop_trace`·`replay`（JSONL 确定性回放）/ `render_png`（headless 软件光栅化，与 GPU 同源 DisplayList）/ `bench_build`（CPU 帧构建基准，供框架对比）。
- **统一输入路径**：AI patch、鼠标、键盘、IME、AccessKit 动作全部汇入 `commit_patch` / `dispatch_action` / `set_focus_inner`。
- **中文输入（IME）**：Windows IMM/TSF 组合串（preedit）与提交串（commit）分离渲染，preedit 下划线、候选窗跟随光标（`set_ime_cursor_area`），IME 激活时屏蔽重复键盘文本。
- **无障碍（AccessKit → Windows UIA）**：`TextInput/Label/CheckBox/Slider/Button/Group/ScrollView` 角色映射，`TextRun` 子节点与 `character_lengths`，支持 `SetValue/ReplaceSelectedText/SetTextSelection/Click/Focus/Scroll*` 等动作回灌输入路径。
- **文本编辑与选区**：多行 `textarea` / 单行 `input`（Enter 提交）、Shift 扩选、Ctrl 词跳转、Ctrl+A/C/X/V（arboard 剪贴板 + 内存 fallback）、Ctrl+Z/Y 撤销重做、字形簇（grapheme）感知的光标移动与删除（emoji/组合字符整体处理）、双击选词 / 三击选行、软换行感知的光标移动（line_starts）。
- **键盘与悬停**：Tab / Shift+Tab 焦点遍历（含焦点环）；焦点在非文本控件上时 **Enter / Space 激活**（按钮/链接 `click`、勾选/开关/单选切换、滑块 ←/↓ 与 →/↑ ±5、Home/End 到 0/100、Esc 放弃焦点），全部汇入与鼠标/AX 相同的 `dispatch_action`；鼠标悬停高亮与 `tooltip` 悬浮提示（覆盖层，不裁剪，跟随指针重绘）；悬停光标按角色切换（输入框 I-Beam、可点击控件手型）。
- **控件**：`text/link/button/input/textarea/checkbox/switch/radio/slider/progress/image/spark/scroll/divider`，均有 AccessKit 角色与动作映射（`Link/Switch/RadioButton/ProgressIndicator/Image` 等）；`grid(columns=N)` 网格、`table()` 表格、`Dropdown`/`Tabs` 组合控件与 `sync_children` 原子子树同步。
- **图片与图表**：PNG 图片解码一次后进入共享 RGBA 图集（`img()`）；`sparkline()` 折线图；右键 `context` 事件 + `menu()` 弹层构成完整右键菜单工作流。
- **富文本**：`text(..., spans=[span(0, 4, "#F00", bold=True)])` 单节点多段样式（分段 attrs 整形、每字形颜色由 `color_opt` 烘焙），语义树可见 spans。
- **更多组合件**：`password()` 掩码输入（AccessKit `PasswordInput`，AI 语义树只见圆点）、`Collapsing` 折叠区、`Toast` 浮层通知（定时自动消失）、`viewport()` 查询。
- **纯 Rust API**：`python` 是可选 feature（`cargo build --release --no-default-features` 即纯 Rust 构建），`examples/native.rs` 直接驱动 `AppState` + `run_loop`，不需要 Python 解释器。
- **多窗口**：多个 `App` 实例共享同一个进程级 winit 事件循环（winit 每进程仅允许一个 EventLoop），每个窗口独立的树、GPU 表面、IME 与无障碍适配器；关闭一个窗口不影响其他窗口。注意：事件循环退出后进程内不能再开新窗口（winit 限制）。
- **滚动容器**：`scroll` 节点 `scroll_y` 状态、滚轮滚动、悬浮滚动条拖拽、`ensure_visible` 自动滚动；**Prim 级 CPU 裁剪保持 GPU 单 draw call**；`cull=True` 时启用**节点级虚拟化**（视口外子树跳过布局，语义/AX/绘制/命中统一剪枝并标记 `culled`）。
- **布局**：行/列 flex、`wrap=True` 自动换行、`grid(columns=N)` 等宽网格、`min_width/max_width` 约束、内边距/间距/滚动。
- **弹层**：`overlay` 节点不占布局、最后绘制、命中优先（backdrop 天然拦截底层点击）；组件 `modal()`/`menu()`；`hit_test(x, y)` 可观测任意点的命中节点。
- **彩色 emoji**：R8 遮罩图集 + RGBA 彩色图集双纹理，同一 SDF uber-quad 着色器按图元类型采样，headless 光栅化同源支持。
- **弹簧动画**：`animate(id, prop, to, stiffness, damping)`，可动画 `width/height/padding/gap/radius/font_size/scroll_y`；窗口循环按帧钟推进并在动画期间持续请求帧，`tick_animations(dt)` 可无窗口确定性步进。动画是时间驱动的树变更，**不进入 trace/replay**（需要确定性时用 patch 设值）。
- **样式与主题**：`Theme` 设计 token（内置 `LIGHT_THEME`/`DARK_THEME`），在构造时解析为具体节点字段——样式保持为数据，AI/AX 看到的就是实际渲染的值；新增 `divider/spacer/badge` 等控件。
- **MCP 服务器**：`mcp_server.py` 以 stdio JSON-RPC 暴露 `set_tree/patch/inspect/dump_tree/events/ax_tree/screenshot/focus/edit_key/scroll/animate`，agent 可直接构建、检查、操作并截图 UI。
- **低占用**：`AppState.dirty` 脏帧门控，空闲零 CPU/GPU 提交（`draw_count` 可验证）；AX 树仅在 `ax_active` 且有唤醒时推送，且**增量推送**（只发送变化的节点，`ax_update_stats` 可验证）。
- **性能细节**：跨帧文本 shaping 缓存改为**分桶 + 借用查询**（命中零分配）且满时按 LRU 淘汰 1/8（不再整表清空；200 行文本密集树从 15.5 ms/帧降到 0.42 ms/帧，约 37×；同树重复渲染约 6× 提速；拖选/IME 不再每次重新排版）、字形→Prim 缓存（按图集代际失效，重复帧零字形查找）、布局测量后序一遍缓存（O(n·depth)→O(n)）、R8 图集脏区域增量上传（打字不再整张 1MB 上传）、atlas 耗尽延迟到帧边界重置（不破坏同帧已生成图元）、patch 原地应用 + 撤销日志（失败原子回滚，不再整树克隆）、事件队列 1024 上限、整树提交互斥锁防并发丢更新、headless PNG 复用 FontSystem。

## 目录结构

| 文件 | 说明 |
|---|---|
| `src/model.rs` | `Node` 树、`PatchOp`、UTF-8 char 索引选区、布局与滚动、语义树/diff |
| `src/display.rs` | DisplayList 构建（含 preedit/选区/光标/滚动条/clip 裁剪）、R8 Atlas、headless 光栅化 |
| `src/renderer.rs` | wgpu + winit 事件循环、IME、键盘/鼠标编辑、滚动、AccessKit Adapter 与动作分发 |
| `src/access.rs` | AccessKit `TreeUpdate` 构建与无障碍树 JSON 投影 |
| `src/lib.rs` | crate 入口：模块导出 + `python` feature 开关 |
| `src/python.rs` | PyO3 `App` 绑定（全部 Python API，仅 `python` feature） |
| `examples/native.rs` | 纯 Rust 示例：无需 Python 直接运行窗口（`--no-default-features`） |
| `vela_api.py` | Python 声明式构造函数（`el/col/row/text/button/input/textarea/scroll/patch/Theme` 等） |
| `demo.py` | 演示窗口（多行文本选区、中文 IME、滚动列表、弹簧动画） |
| `demo_app.py` | 实用示例：任务清单应用（主题、事件驱动 patch、虚拟化滚动、动画） |
| `selftest.py` | 39 组自测（含真实 Win32 IME 门控、真实 UIA provider 检测、MCP 往返、彩色 emoji、多窗口、密码掩码、RTL 混排、键盘控件操作、shaping 缓存淘汰） |
| `.github/workflows/ci.yml` | CI：纯 Rust 单测（16 个）+ 示例构建 + headless 自测 |
| `practicality_test.py` | 实用性评价：headless 驱动 `demo_app` 全交互链路并截图 |
| `mcp_server.py` | MCP stdio 服务器：把 App 的 AI 接口暴露为 agent 可调用的工具 |
| `REVIEW.md` | 项目评审、同类框架对比与实用性评价 |
| `run.bat` | 一键编译 + 拷贝 `vela.pyd` + 运行 demo；`run.bat selftest` 跑自测 |

## 构建与运行（Windows）

前置：Rust stable（cargo）、Python 3.9+（开发机上 Python 3.13 验证过）。

```bat
run.bat            :: 编译并启动 demo
run.bat selftest   :: 编译并运行 39 组自测

:: 纯 Rust（不需要 Python）：
cargo run --release --example native --no-default-features
```

接入 MCP（agent 可通过工具直接读写 UI）：

```json
{
  "mcpServers": {
    "vela": { "command": "python", "args": ["mcp_server.py", "--window"], "cwd": "<repo>" }
  }
}
```

默认启用 `abi3-py39` + PyO3 extension-module，编译产物 `target/release/vela.dll` 复制为 `vela.pyd` 即可被 `import vela` 加载。
若自定义了 `CARGO_TARGET_DIR` 环境变量，`run.bat` 会自动识别。

环境变量：
- `VELA_GPU=hardware`：默认 Windows 强制 `force_fallback_adapter`（WARP，规避本机 DX12 驱动 `request_device` 段错误），设置此项可切换硬件 GPU。

平台：Windows 实测；ubuntu/macOS 在 CI 中 `cargo check` + 单测；**wasm32-unknown-unknown 可编译**（`cargo check --target wasm32-unknown-unknown --no-default-features`，无需 Python）。浏览器运行时仍需异步 GPU 初始化、Web 剪贴板等适配。

## 关键排障备忘

1. **Windows 非主线程建窗口**：需 `EventLoopBuilderExtWindows::with_any_thread(true)`。
2. **颜色发白**：surface 用非 sRGB 的 `Bgra8Unorm`（不要用 `Bgra8UnormSrgb`）。
3. **字形位置/发虚**：cosmic-text `placement.top` 需取负（`gy - p.top`）；atlas UV 必须精确映射且 shelf 留 2px padding，否则相邻字形 bleeding 出横线。
4. **preedit 高亮**：`glyph.start/end` 已是整段字节索引，不要再加 `preedit_start`；selection 字节索引需对齐 UTF-8 边界。
5. **AccessKit 0.25**：角色名是 `Role::Label`（无 `StaticText`），方法 `set_label`；focus 通过 `TreeUpdate.focus` 字段；winit 0.30 用 `EventLoop::<AppEvent>::with_user_event()` + `create_proxy()`，Adapter 需 `accesskit_winit` feature `rwh_06`。
6. **非滚动容器裁剪**：`clip=None` 代表不裁剪（不可当不可见剔除）；滚动条要在子项之后绘制避免被遮挡。
7. **截图验证置顶**：后台窗口用 `SetWindowPos(hwnd, HWND_TOPMOST, ...)` 而非仅 `SetForegroundWindow`（后者受 Windows 焦点锁拦截）。

## 后续候选方向

- 图片/图标纹理与自定义绘制
- 表格/绘图控件、右键菜单与模态对话框工作流
- 完整 RTL 编辑与富文本
- 多窗口与 Web (wasm) 目标
- 接入真实微软拼音人工实测（自动化注入受 IMM 上下文限制，已用合成 preedit/commit 覆盖逻辑）
