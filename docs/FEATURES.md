# Hinoki 特性明细

> 本文件是 README 的展开版，记录当前版本（0.2.0，里程碑编号 M3.5）已经落地的能力、实现方式与已知边界。
> 当前版本的评审、验证数据与剩余风险见 [`docs/REVIEW.md`](REVIEW.md)。

## 1. 渲染与文本

- **GPU 渲染**：单 pass WGSL SDF uber-quad instanced draw（`draw(0..6, 0..N)`），矩形/线段/字形统一 Prim（80B），cosmic-text + swash 光栅化到 R8 遮罩图集 + RGBA 图集（1024² shelf 分配）。
- **清晰文字（ClearType 式亚像素抗锯齿）**：自研 `GlyphRasterizer` 直接驱动 swash 输出 `Format::Subpixel`（每像素 R/G/B 三通道覆盖率）→ RGBA 图集 + `KIND_SUBPIXEL_GLYPH` 图元；GPU 端用 **dual-source blending**（`@blend_src(0/1)` + `One / OneMinusSrc1`）逐通道混合，适配器不支持时自动降级为单源着色器；headless CPU 光栅化同公式逐通道混合。字形图元使用整数像素单元（仅整块原点取整、固定整数行高），消除「小数行高 + 逐字取整 → 采样器重采样 → 文字发虚」。
- **顶点裙边只给 SDF 形状**（圆角矩形/线段，`kind < 1.5`）留 2px 外扩；字形/图片等纹理图元 `margin = 0`，避免把图集单元最外圈 AA 纹素向外重复成重影。
- **字体**：`App.load_font(path)` 注册 TTF/OTF、`App.set_sans_font(family)` 覆盖默认无衬线族、`App.set_system_fonts(False)` 跳过系统字体库扫描（仅用注册字体，省内存/启动时间；须在 `start()` / 首次 `render_png()` 前调用）。窗口与 headless 同一 `FontSystem` 配置路径（`new_font_system`），注册字体以 `Arc<Vec<u8>>` 共享，多个 FontSystem 不重复拷贝字体字节。仓库本身不附带字体文件，应用可自行加载（如 MiSans、思源黑体等）。
- **彩色 emoji**：R8 遮罩图集 + RGBA 彩色图集双纹理，同一 SDF uber-quad 着色器按图元类型采样，headless 光栅化同源支持。
- **图片与图表**：PNG 图片解码一次后进入共享 RGBA 图集（`img()`）；`sparkline()` 折线图；右键 `context` 事件 + `menu()` 弹层构成右键菜单工作流。
- **帧内复用**：整树版本号 + `(version, w, h, scale)` 布局戳——hover / tooltip / 重绘帧跳过 measure+layout 仅重发图元（`layout_count` 可验证），图元缓冲跨帧复用容量。

## 2. 布局与控件

- **布局**：行/列 flex、`wrap=True` 自动换行、`grid(columns=N)` 等宽网格、`min_width/max_width` 约束、内边距/间距/滚动；`row` / `toolbar` / `tablist` / `breadcrumb` 参与横向布局。
- **文本自适应**：`text(..., wrap=True)` 按真实整形（换行/中英混排/CJK 断行）计算视觉行数自动增高；多行 `input`/`textarea` 高度按软换行行数计算（不再只数 `\n`）。
- **基础控件**：`text/link/button/input/textarea/checkbox/switch/radio/slider/progress/image/spark/scroll/divider`，均有 AccessKit 角色与动作映射。
- **组合控件**：`grid`、`table()`、`Dropdown`、`Tabs`、`alert()`（`Alert` 角色，info/success/warning/error）、`tag()`、`avatar()`、`toolbar()`、`breadcrumb()`（`Navigation`）、`TabList`（ARIA 标签页，`TabList`/`Tab` + `selected`，鼠标与键盘 Space/Enter 均可切换）、`Stepper`（`lo/hi` 钳制，`−/值/+` 原子同步）、`Collapsing` 折叠区、`Toast` 浮层通知（定时自动消失）、`password()` 掩码输入、`context` 右键菜单、`sync_children` 原子子树同步。
- **弹层**：`overlay` 节点不占布局、最后绘制、命中优先（backdrop 天然拦截底层点击）；组件 `modal()`/`menu()`；`hit_test(x, y)` 可观测任意点的命中节点。
- **样式与主题**：`Theme` 设计 token（内置 `LIGHT_THEME`/`DARK_THEME`），在构造时解析为具体节点字段——样式保持为数据，AI/AX 看到的就是实际渲染的值。
- **富文本**：`text(..., spans=[span(0, 4, "#F00", bold=True)])` 单节点多段样式（分段 attrs 整形、每字形颜色由 `color_opt` 烘焙），语义树可见 spans。
- **弹簧动画**：`animate(id, prop, to, stiffness, damping)`，可动画 `width/height/padding/gap/radius/font_size/scroll_y`；窗口循环按帧钟推进并在动画期间持续请求帧，`tick_animations(dt)` 可无窗口确定性步进。动画是时间驱动的树变更，**不进入 trace/replay**（需要确定性时用 patch 设值）。

## 3. 输入、编辑与 IME

- **统一输入路径**：AI patch、鼠标、键盘、IME、AccessKit 动作全部汇入 `commit_patch` / `dispatch_action` / `set_focus_inner`。
- **中文输入（IME）**：Windows IMM/TSF 组合串（preedit）与提交串（commit）分离渲染，preedit 下划线、候选窗跟随光标（`set_ime_cursor_area`），IME 激活时屏蔽重复键盘文本。
- **文本编辑与选区**：多行 `textarea` / 单行 `input`（Enter 提交）、Shift 扩选、Ctrl 词跳转、Ctrl+A/C/X/V（arboard 剪贴板 + 内存 fallback；浏览器用 `navigator.clipboard` 异步镜像）、Ctrl+Z/Y 撤销重做、字形簇（grapheme）感知的删除（emoji/组合字符整体处理）、双击选词 / 三击选行。
- **完整 RTL 视觉顺序交互**：左右方向键按视觉（bidi）顺序移动、上下方向键跨软换行/硬换行保持视觉列、Home/End 到视觉行两端、光标/选区高亮按 bidi 视觉边界与多行行基址映射。
- **键盘与悬停**：Tab / Shift+Tab 焦点遍历（含焦点环）；焦点在非文本控件上时 Enter / Space 激活（按钮/链接 `click`、勾选/开关/单选切换、滑块 ←/↓ 与 →/↑ ±5、Home/End 到 0/100、Esc 放弃焦点），全部汇入与鼠标/AX 相同的 `dispatch_action`；鼠标悬停高亮与 `tooltip` 悬浮提示（覆盖层，不裁剪，跟随指针重绘）；悬停光标按角色切换（输入框 I-Beam、可点击控件手型）。
- **滚动容器**：`scroll` 节点 `scroll_y` 状态、滚轮滚动、悬浮滚动条拖拽、`ensure_visible` 自动滚动；**Prim 级 CPU 裁剪保持 GPU 单 draw call**；`cull=True` 时启用**节点级虚拟化**（视口外子树跳过布局，语义/AX/绘制/命中统一剪枝并标记 `culled`）。
- **系统拖放**：Escape 统一派发 `{"type":"key","key":"escape"}`；拖放派发 `{"type":"drop","paths":[...]}`（同一次多文件在 `about_to_wait` 合并为一批）与 `{"type":"drop_hover","active":bool}`（拖入发 `true`，离开或放下发 `false`；悬停期间保持）。

## 4. 窗口层（框架自有窗口能力）

应用不再用 ctypes/Win32 改造窗口或弹系统对话框。声明式 `WindowConfig` + `App` API：

- `set_window_title(title)`、`set_window_size(w, h)`、`set_min_size(w, h)`（0 清除）、`set_window_decorations(bool)`（`false` 无边框）、`set_window_resizable(bool)`、`set_window_topmost(bool)`、`center_window()`、`set_window_icon(path)`（PNG 解码为 RGBA 图标）、`window_action("minimize" | "maximize" | "restore" | "toggle_maximize" | "close")`（队列化，窗口线程应用）、`window_state()`、`window_config()`（JSON）。
- `start()` 前设置即用于首窗创建（`window_attributes`），运行期设置由 `Gpu::apply_window_config` 差量应用。
- 节点 `drag` 属性：`drag="window"` 让该区域拖动窗口、双击切换最大化/还原；`drag="resize:e|w|n|s|ne|nw|se|sw"` 拖拽缩放；非交互后代继承，交互控件自动截断继承；无边框可缩放窗口自带 6px 边缘缩放带，悬停光标按方向切换（`ResizeCursor`）；`semantic_tree` 输出 `drag` 字段。
- `hinoki_api.py` 复用组件：`WindowControls`（最小化/最大化-还原/关闭按钮，`buttons=("min","max","close")` 可裁剪子集）、`FileDialog`（`files`/`folders` 模式画布内文件选择器）、`MessageDialog`（`info/success/warn/error` 图标色、任意按钮与返回值、Esc=`cancel`、模态 backdrop）。

## 5. 无障碍（AccessKit → Windows UIA）

- `TextInput/Label/CheckBox/Slider/Button/Group/ScrollView/PasswordInput/Alert/Toolbar/Navigation/TabList/Tab/ProgressIndicator/Image/Switch/RadioButton/Link` 角色映射。
- `TextRun` 子节点与 `character_lengths`，支持 `SetValue/ReplaceSelectedText/SetTextSelection/Click/Focus/Increment/Decrement/Scroll*` 等动作回灌统一输入路径。
- 密码输入在 AX 树中同样只暴露掩码。
- AX 树仅在 `ax_active` 且有唤醒时推送，且**增量推送**（只发送变化的节点，`ax_update_stats` 可验证）。
- `ax_tree()` JSON 投影与语义树同构（同一 id 集、同一 bounds），自测断言逐项相等。

## 6. AI 原生接口与自动化

- `dump_tree` / `inspect(max_tokens, max_depth)`（token 预算，interactive 优先）/ `diff_tree` 差量 patch（返回可回放的 `apply_patch` 载荷）/ 事务原子提交与回滚 / `start_trace`·`stop_trace`·`replay`（JSONL 确定性回放）/ `render_png`（headless 软件光栅化，与 GPU 同源 DisplayList）/ `bench_build`（CPU 帧构建基准）。
- **MCP 服务器**：`mcp_server.py` 以 stdio JSON-RPC 暴露 `set_tree/patch/inspect/dump_tree/events/ax_tree/screenshot/focus/edit_key/scroll/animate`，agent 可直接构建、检查、操作并截图 UI。
- **多窗口**：多个 `App` 实例共享同一个进程级 winit 事件循环，每个窗口独立的树、GPU 表面、IME 与无障碍适配器；关闭一个窗口不影响其他窗口。注意：事件循环退出后进程内不能再开新窗口（winit 限制）。
- **纯 Rust API**：`python` 是可选 feature（`cargo build --release --no-default-features` 即纯 Rust 构建），`examples/native.rs` 直接驱动 `AppState` + `run_loop`，不需要 Python 解释器。
- **浏览器 wasm 运行时**：`wasm32-unknown-unknown` 目标包含异步 `Gpu::new`、剪贴板、winit web canvas/事件循环，并导出 JS 入口 `hinoki_start/set_tree/apply_patch/dispatch/edit_key/events/dump_tree/ax_tree`；`web/` 提供示例页、`build.ps1` 与 `serve.py`（当前仅编译级验证，尚无浏览器端到端测试）。

## 7. 安全与数据契约（0.2 新增）

- **密码字段全链路脱敏**：`password=True` 的输入在渲染、`dump_tree`、`inspect`、`diff_tree`、AX 树、UIA 值、事件（`change`/`submit`/`select`/IME）、IME 状态、`selection_state`、trace 文件与 replay 中都只出现等长掩码 `•`；`diff_tree` 额外输出 `"redacted": [ids]` 告知消费方某密码字段发生了变化。受信任的宿主代码如需原始值，显式调用 `App.secret_value(id)`。
- **trace 可回放且不落明文**：trace 中 `tree` / `patch` / `ime_commit` / `event` 记录均为脱敏副本；掩码保持字符长度，因此回放后的可见语义视图与原会话一致。
- **树校验**：`set_tree` 拒绝空 id 与重复 id（Python/wasm/Rust 入口一致）；`replay` 同样校验。
- **Patch 校验**：`insert` 拒绝与现有树或自身子树重复的 id，失败时整批回滚（前置 op 一并撤销）；单次 patch 操作数上限 `MAX_PATCH_OPS = 4096`；`PatchOp::Insert.node` 与撤销日志节点装箱（`Box<Node>`），避免每个 op 都按最大变体分配。
- **协议版本**：patch 载荷接受可选 `"version"`（当前 `PATCH_VERSION = 1`，缺省视为 1）；`0` 或高于支持的版本在任何 op 执行前即被拒绝（`unsupported patch version: N`）。
- **幂等键**：patch 载荷接受可选 `"idempotency_key"`；已成功应用过的 key 再次提交时直接返回 `applied: false, duplicate: true`，不重复执行、不产生事件、不通知重绘、不写 trace。失败的回滚不会消耗 key（修正后可用同一 key 重试）；记忆窗口为最近 `IDEM_CAP = 256` 个 key 的 FIFO（`AppState.idem_seen`）。`apply_patch` 返回 `{ok, tx, ops, applied, duplicate, events}`。
- **原子性**：所有校验失败都经由 `apply_ops` 的撤销日志回滚，不会留下半更新状态。

## 8. 性能工程

- `AppState.dirty` 脏帧门控，空闲零 CPU/GPU 提交（`draw_count` 可验证）。
- 跨帧文本 shaping 缓存分桶 + 借用查询（命中零分配），满时按 LRU 淘汰 1/8；字形→Prim 缓存（按图集代际失效）；布局测量后序一遍缓存（O(n·depth)→O(n)）；R8 图集脏区域增量上传；atlas 耗尽延迟到帧边界重置；patch 原地应用 + 撤销日志；事件队列 1024 上限；整树提交互斥锁防并发丢更新；headless PNG 复用 FontSystem。
- 首帧实例缓冲按 4096 图元起配、不足时按需翻倍；`App.adapter_info()` 报告实时窗口实际使用的适配器/后端/是否支持 dual-source blending。
- 实测数字（历史记录，未纳入 CI 基准）：200 行文本密集树 shaping 优化后约 0.42 ms/帧；同树重复渲染约 6× 提速；同场景 CPU 帧构建约为 egui 的 1/23。**这些是单机数据，欢迎用 `bench_build` 复测。**

## 9. 平台与已知限制

- **Windows 实测**；ubuntu/macOS 在 CI 中 `cargo check` + Rust 单测；wasm32 编译级检查。
- 真实窗口 / Win32 IME / UIA 的完整自测由 CI 的 `windows-live` job 执行（PR 不跑；push 上 informational，nightly 强制），并附带截图回归对比（`tools/screenshot_diff.py`，基线为开发机 headless 截图，阈值 `--max-changed 5% / --max-mean 3.0`；有意变更后用 `--update` 刷新基线）。
- 默认 Windows 走 WARP（软件光栅）：本机 Intel UHD 630 上 DX12/Vulkan 的 `request_device` 会崩溃，因此 `HINOKI_GPU=hardware` 需手动开启；`HINOKI_BACKEND=gl HINOKI_GPU=hardware` 为已验证的硬件路径（OpenGL 4.6，支持 dual-source blending）。
- **未完成/路线图**：虚拟化列表/表格数据绑定层；富文本编辑（当前 spans 为只读展示）；真实微软拼音人工实测；浏览器端到端测试；完整控件库（日期选择、树视图、富文本编辑器等）。

## 10. 环境变量（仅实时窗口，须在 `App.start()` 前设置）

- `HINOKI_GPU=hardware`：放开硬件适配器选择（默认 WARP）。
- `HINOKI_BACKEND=vulkan` / `dx12` / `gl` / 逗号组合：限定 `wgpu::Instance` 后端。
- `HINOKI_NO_DUAL=1`：调试用，强制单源降级着色器。
- `HINOKI_DEBUG=1`：stderr 打印适配器与设备创建阶段（`[hinoki] ...`）。

## 11. 排障备忘

1. **Windows 非主线程建窗口**：需 `EventLoopBuilderExtWindows::with_any_thread(true)`。
2. **颜色发白**：surface 用非 sRGB 的 `Bgra8Unorm`。
3. **字形位置/发虚**：cosmic-text `placement.top` 取负（`gy - p.top`）；atlas UV 精确映射且 shelf 留 2px padding；GPU 字形/图片图元顶点不外扩 skirt（只有 SDF 形状需要 2px 外扩）。
4. **preedit 高亮**：`glyph.start/end` 已是整段字节索引，不要再加 `preedit_start`；selection 字节索引需对齐 UTF-8 边界。
5. **AccessKit 0.25**：角色名是 `Role::Label`（无 `StaticText`），方法 `set_label`；focus 通过 `TreeUpdate.focus` 字段；winit 0.30 用 `EventLoop::<AppEvent>::with_user_event()` + `create_proxy()`，Adapter 需 `accesskit_winit` feature `rwh_06`。
6. **非滚动容器裁剪**：`clip=None` 代表不裁剪（不可当不可见剔除）；滚动条要在子项之后绘制避免被遮挡。
7. **截图验证置顶**：后台窗口用 `SetWindowPos(hwnd, HWND_TOPMOST, ...)` 而非仅 `SetForegroundWindow`。
8. **GNU ld `export ordinal too large`**：Windows GNU 工具链下 debug 构建 cdylib 可能触发；用 `--release` 构建（`Cargo.toml` 已启用 `strip = true`）或加 `RUSTFLAGS="-C link-arg=-Wl,--exclude-libs,ALL"`。
9. **模块拆分**：`src/renderer.rs` 是 `renderer` 模块根（`AppState`、事件循环、输入分发、测试），`src/renderer/` 下的 `gpu.rs`、`wndcfg.rs`、`ime.rs`、`editkeys.rs`、`textedit.rs`、`clipboard.rs` 通过 `use super::*;` 共享父模块导入；跨模块 helper 用 `pub(super)`，对外 API 在根模块 `pub use` 再导出（`crate::renderer::handle_edit_key` 等路径不变）。
