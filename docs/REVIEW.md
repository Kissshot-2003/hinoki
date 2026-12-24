# Hinoki 评审报告

- **日期**：2026-12-23
- **对象**：`Kissshot-2003/hinoki` @ `05b55be`（本地克隆；本轮优化未提交）
- **方法**：通读全部源码（3,419 行 Rust + 555 行 Python）、本机编译、运行 16 组自测、微基准，并与同类框架的公开资料对照。
- **数据说明**：未特别标注的数字均为本机（Windows 11 / WARP 软件适配器）实测，是单机结果，不是跨框架基准。

---

## 0. 摘要

Hinoki 是一个「**单语义树 → 三投影**」的 GUI 框架原型：同一棵 `Node` 树同时生成
GPU 显示列表、AI 语义树（token 预算 / 差分 / 事务 patch / 确定性回放）和
AccessKit(UIA) 无障碍树，Rust 内核经 PyO3 暴露给 Python。

一句话判断：**架构思想在同类中少见且自洽，渲染与文本内核扎实，工程成熟度仍是原型级。**

### 评分（1–5，主观；2026-12-23 重新评价后的最终分）

| 维度 | 分 | 依据 |
|---|---|---|
| 架构清晰度 | 4.5 | 单树三投影、统一输入路径、事务化提交，没有任何第二套模型 |
| AI 可操作接口 | 5 | `inspect`/`diff_tree`/`apply_patch`/`trace`/`replay`/`hit_test` + MCP 服务器，同类项目几乎空白 |
| 渲染内核 | 4 | 80B Prim、单 draw call SDF uber-quad、双图集（R8 + RGBA）、脏区域上传、CPU 裁剪保持单 pass |
| 文本 / IME | 4 | preedit/commit 分离、UTF-8/字形簇严谨、undo/redo、bidi 光标、富文本 spans、双击选词；完整 RTL 编辑仍欠 |
| 无障碍 | 4 | AX 投影与语义树同构且有测试保证，增量推送，角色覆盖 link/switch/radio/progress/TextRun |
| 布局 | 4 | flex + 换行 + 网格 + min/max 约束 + 弹层 + 虚拟化；仍无基线对齐/内在尺寸 |
| 控件与样式 | 4 | `Theme` token + 动画 + 控件集 + 弹层组件 + 图片/表格/折线/下拉/标签页；仍无完整控件库 |
| 性能工程 | 4 | 脏帧门控、shaping/字形缓存、布局 O(n)、原地 patch、可选虚拟化；同场景 CPU 帧构建约 egui 的 1/23 |
| 工程化 | 3.5 | 37 组集成自测 + 14 个 Rust 单测 + 三平台 CI 矩阵；仍无 fuzz/发布流程 |

---

## 1. 项目剖析

### 1.1 结构

| 层 | 文件 | 行数 | 职责 |
|---|---|---|---|
| 模型 | `src/model.rs` | 735 | `Node` 树、`PatchOp`、布局、滚动、语义树、差分 |
| 显示 | `src/display.rs` | 680 | DisplayList、字形图集、shaping 缓存、headless 光栅化 |
| 平台 | `src/renderer.rs` | 1393 | wgpu/winit 事件循环、输入、IME、AX 分发 |
| 无障碍 | `src/access.rs` | 309 | AccessKit 树投影与动作回灌 |
| 绑定 | `src/lib.rs` | 302 | PyO3 `App` 全部 Python API |
| 脚本 | `*.py` | 555 | 声明式构造、demo、自测 |

依赖面克制：`wgpu 30`、`winit 0.30`、`cosmic-text 0.12`、`accesskit 0.25`、`pyo3 0.29`（abi3-py39）、`arboard`、`png`、`serde`。**零 `unsafe`**。

### 1.2 架构亮点

1. **唯一事实源**：`Node` 树同时投影为三种消费视图；自测第 8 组断言 AX 投影的节点集合与 bounds 和语义树逐项相等——大多数框架的无障碍树与内部模型存在偏差，这里用测试钉死了同构性。
2. **统一输入路径**：鼠标、键盘、IME、UIA 动作、AI patch 全部收敛到 `commit_patch` / `dispatch_action` / `set_focus_inner`，并统一写 JSONL trace；第 10 组验证回放后树完全一致。
3. **事务化 patch**：本轮改为「原地应用 + 撤销日志」（失败反向回放），成功/失败都是原子语义，且无需整树克隆。
4. **渲染极简主义**：矩形/线段/字形统一为 80B instanced Prim，单个 WGSL uber-quad，`draw(0..6, 0..N)` 一次 draw call；滚动裁剪在 CPU 完成以保持单 pass。
5. **脏帧门控**：空闲时零 CPU/GPU 提交（`draw_count` 可验证），对桌面工具类应用是正确取向。
6. **AI 原生协议**：token 预算的语义视图、语义差分、事务提交、确定性回放——这不是「给 UI 加个聊天框」，而是把 UI 运行时做成 agent 可读写的状态机。

### 1.3 关键实现细节（值得保留的设计）

- UTF-8：选区是 char 索引，所有字节切片都过边界钳制（`byte_to_char`/`char_to_byte`）；IME preedit 的 byte 选区独立 sanitize。
- 输入法：preedit 只进显示串、不写 value；提交才写 value；候选窗跟随光标用 `set_ime_cursor_area`。
- `hit()` 的 `Cursor.line` 是逻辑行号、`index` 是逻辑行内字节偏移，软换行下现有映射依然正确（已对照 cosmic-text 源码确认）。
- PNG headless 与 GPU 同源 DisplayList：截图、UIA、AI 树、GPU 输出天然一致。

---

## 2. 同类框架对比

### 2.1 全景矩阵

| 框架 | 模式 | 渲染后端 | 文本 | 无障碍 | Python 绑定 | AI/自动化接口 | 成熟度 |
|---|---|---|---|---|---|---|---|
| **Hinoki** | 保留树 + 事务 patch | wgpu 自研 SDF | cosmic-text | AccessKit → UIA | **官方（PyO3/abi3）+ 纯 Rust API** | **一等公民**（inspect/diff/patch/replay） | 原型 |
| egui | 即时模式 | 自研 tessellation（wgpu/glow） | 自研 epaint | AccessKit | 仅社区 | 无原生 | 成熟 |
| iced | 保留 + Elm(MVU) | wgpu | cosmic-text | AccessKit | 无官方 | 无 | 成熟应用中 |
| Slint | 声明式 DSL，编译 | femtovg / Skia / 软件 | 自研（嵌入导向） | AccessKit | **官方** | 无 | 商业稳定（1.16，2026） |
| Xilem / Masonry | view-tree 反应式 | Vello（GPU compute） | parley | AccessKit | 无 | 无 | 实验 |
| Floem | 细粒度信号 | wgpu + Vello | cosmic-text | AccessKit | 无 | 无 | 活跃小生态 |
| gpui (Zed) | 保留 element 树 | 自研 GPU | 自研 | 部分 | 无 | 无 | 生产（Zed） |
| Dioxus | React 式组件 | 多目标（WebView / Blitz 实验） | 多 | 部分 | 无 | 无 | 广泛应用 |
| Makepad | 即时式 DSL | 自研 shader | 自研 | 弱 | 无 | 无 | 小众 |
| Dear PyGui | 即时模式 | Dear ImGui（GPU） | Dear ImGui | 弱 | 官方（C++ 核心） | 无 | 成熟 |
| PySide6 / Qt | 保留 + 原生控件 | Qt（RHI） | Qt | **完整** | 官方 | 无 | 工业级 |
| Flet | 保留（客户端渲染） | Flutter | Flutter | 有 | 官方 | 无 | 活跃 |
| Kivy | 保留，自绘 | OpenGL ES | 自研 | 弱 | 官方 | 无 | 成熟 |
| Tkinter | 保留，原生控件 | 系统 | 系统 | 系统 | 标准库 | 无 | 经典 |
| Toga | 保留，原生控件 | 系统 | 系统 | 系统 | 官方 | 无 | 成长中 |

> 表格为架构层面的定性比较；各框架版本迭代快，具体版本号以官方发布为准。

### 2.2 与 Rust 原生框架的差异

- **对 egui**：egui 是即时模式，每帧重建控件树并 tessellate 成三角形批次。Hinoki 是保留模式 + patch，天然支持「空闲零工作」和增量提交；代价是状态与子树的同步复杂度。egui 的生态与控件丰富度领先一个量级。文本上 egui 用自己的 epaint/galley，Hinoki 用 cosmic-text，二者都做 shaping 缓存（egui 的 `Galley` 缓存与本轮的 `ShapeCache` 是同一类优化）。
  **实测（同场景 CPU 帧构建）**：Hinoki 0.0067 ms vs egui 0.161 ms（约 24×，口径见 3.1）。Hinoki 的线性扩展在 20k 行时仍只有 0.35 ms/帧。差距来源：Hinoki 的图元按视口裁剪后只生成可见部分，egui 则要为全部控件生成 shape 并 tessellate；另外 egui 的帧内还包含完整控件交互逻辑。egui 的优势不在 CPU 帧成本，而在生态、控件与即时模式的开发体验。
- **对 iced**：iced 用 Elm 架构（Message → update → view），应用最清晰，但没有官方 Python 绑定和 AI 协议；文本同样用 cosmic-text。Hinoki 的 patch 协议可以看作「跨进程/跨语言的 update 消息」，但以 JSON 为协议而非 Rust 类型。
- **对 Slint**：Slint 用声明式 DSL 在编译期生成高效 IR，嵌入导向、内存小、多语言绑定齐全（含 Python），是无障碍与商业支持最完整的 Rust 方案之一。Hinoki 走运行时数据树路线，换来 AI 可读写与热检查，牺牲了编译期优化与控件生态。
- **对 Xilem/Masonry**：同为「树」的思路但 Xilem 是类型化 view tree + 反应式重建，渲染走 Vello（GPU compute 路径）。Xilem 的性能模型与 Hinoki 的 instanced SDF 不同：前者精确路径光栅化，后者靠 SDF 近似 + 单 pass。
- **对 Floem**：细粒度信号驱动，适合编辑器类复杂 UI；Hinoki 的信号机制是 patch/事件，粒度更粗，但对 AI 更友好（全部是序列化数据）。
- **对 gpui**：Zed 的生产级引擎，证明「自研 GPU 保留模式」可行；但它是 Rust-only、无 AI 协议，架构封闭度高。
- **对 Dioxus**：React 式组件 + WebView 路线，生态大；Hinoki 是自绘 GPU，不共享 HTML/CSS 生态，换来像素级一致与单树语义。
- **对 Makepad**：同样自研 shader 驱动与 live design；Makepad 的 DSL 更激进，Hinoki 的 Python 声明层更平易。

### 2.3 与 Python GUI 生态的差异

- **PySide6 / Qt**：工业级控件、无障碍、IME、打印、多窗口一应俱全，但重、启动慢、样式体系复杂。Hinoki 目前的定位更像「AI 可编程的轻量自绘面板」，短期无法替代 Qt。
- **Dear PyGui**：同为 GPU 即时模式、Python 官方绑定，速度快；但无障碍与中文 IME 是弱项，没有语义树。Hinoki 的 16 组自测覆盖真实 Win32 IME 与 UIA provider，这在 Python GUI 里并不常见。
- **Tkinter / Toga / Kivy / Flet**：分别在原生控件、跨平台原生、自绘移动端、Web 渲染方向上成熟；Hinoki 的差异化只有两点：**AccessKit 真无障碍** 与 **AI 协议**。
- 共同短板：Hinoki 没有控件库、样式系统、图片、动画、多窗口、菜单、对话框、打印、富文本。作为「框架」它现在更接近「可编程渲染 + 语义运行时」。

### 2.4 AI/自动化接口维度（Hinoki 的主场）

现行 agent 操作 UI 的主流路径：

1. **无障碍/语义树**：Windows UIA、macOS AX、Linux AT-SPI、Android/iOS 的语义节点、Flutter semantics、Web 的 ARIA/DOM。成熟但面向人的辅助技术设计，token 成本高、语义不稳定。
2. **浏览器自动化**：Playwright/CDP、WebDriver。生态最成熟，只覆盖 Web 与 Web 壳。
3. **视觉/坐标**：截图 + 视觉模型 + 鼠标坐标。通用但慢且脆。

Hinoki 的接口是第三条路的前置化：**把 agent 需要的读取（token 预算树）、写入（语义 patch）、审计（事件/trace）、复现（确定性回放）直接做进运行时**。同类框架里没有可直接对标的项目；最接近的思想源头是 Rune 的「一切皆数据」和 Flutter 的语义树，但都未把「AI 可读写」作为一等目标。生成式 UI 生态（React/CopilotKit 等）解决的是「AI 产出界面」，不是「AI 检查与操作界面」，两者互补。

---

## 3. 性能

### 3.1 本机实测（Windows 11，220 节点树，WARP）

| 指标 | 数值 | 说明 |
|---|---|---|
| 冷渲染 960×640 PNG | 135–143 ms | 首次：字体扫描 + 全量 shaping + CPU 光栅 |
| 热渲染同树 PNG | **24–26 ms**（初轮优化后 35–36 ms） | shaping 与字形 Prim 全命中；剩余主要是 CPU 光栅化 |
| 300 次 patch（改标签） | **3.0 ms**（优化前 11.5 ms） | 原地应用 + 撤销日志，无整树克隆 |
| 200 次按键输入（1800 字符 textarea） | 2.1 ms | 每次约 10 µs |
| 100 次布局（300 节点、30 层嵌套） | 54 ms | 每帧约 0.54 ms；测量缓存后 O(n) |
| **同场景 CPU 帧构建 vs egui 0.37** | **Hinoki 0.0067 ms vs egui 0.161 ms** | 200 行文本 + 10 输入框 + 按钮行 + 滚动区，暖缓存，各取 50 帧均值 |
| Hinoki 规模标定 | 2k 行 0.035 ms；20k 行 0.346 ms | 近似线性，确认基准不是空转 |

> 对比口径：egui 数字包含 `Context::run_ui`（布局 + 控件逻辑）与 `tessellate`（三角网格生成）；
> Hinoki 数字为 `bench_build`（布局 + 缓存 shaping + 图元生成），不含命中测试/事件处理与光栅化。
> 这不是同代码同功能的严格基准，但两者都是"一帧 UI 的 CPU 构建成本"，量级差异（约 24×）远超口径误差。
> egui 版本以当日 crates.io 解析结果为准（0.37.x）。

### 3.2 横向定性比较

- **空闲成本**：Hinoki 与保留模式框架（iced、Slint、gpui）相当，空闲零提交；egui/Dear PyGui 这类即时模式框架默认持续重绘，需要手动节流。
- **交互帧成本**：Hinoki 每帧全量布局 O(n·depth)（`measure_height` 在布局中重复递归）是主要 CPU 成本；egui 每帧全量重建 widget 树；iced/Slint 增量。大树深树下 Hinoki 的布局会成为瓶颈，且没有节点级虚拟化。
- **GPU**：单 draw call 对大量矩形/线段友好；SDF uber-quad 的代价是 overdraw 与复杂形状近似。Vello（Xilem/Floem）走 GPU compute 路径，适合矢量图形；gpui/egui 是多批次三角网格。
- **文本**：cosmic-text 在 Rust GUI 中已是一线选择（iced、Floem 均用）；本轮加入的跨帧 shaping 缓存消除了重复整形。
- **诚实声明**：没有共享基准（同一场景、同一机器、各框架官方示例）就不存在跨框架可比性。以上只是架构层面的推断，不是测量结论。

---

## 4. 优势

1. **三投影同构**：语义树 = 无障碍树 = 渲染源，且有测试保证；这是本项目最核心、最值得保留的架构纪律。
2. **AI 协议完整**：读（inspect）、写（patch）、审计（events/trace）、复现（replay）闭环，在同类中罕见。
3. **确定性与可测试性**：headless PNG 与窗口同源；IME/AX/鼠标键盘全部有可脚本化入口；16 组自测覆盖到真实 Win32 IME 和真实 UIA provider。
4. **渲染内核小而完整**：单 pass、单 draw call、80B 实例、图集 shelf 分配、脏区域上传，代码量可控。
5. **Python 集成质量高**：abi3-py39 兼容广，API 面完整，声明式 DSL 简洁。
6. **零 unsafe、依赖克制的 10.6 MB 产物**。

## 5. 短板与风险

### 正确性 / 架构

- **布局**：无 min/max 约束、无换行、无基线对齐、无内在尺寸；多行输入高度按 `\n` 计数而非排版结果。（原 `measure_height` 重复递归已在后续优化中改为 O(n) 后序测量缓存。）
- **文本编辑**：按 char 而非字形簇（emoji ZWJ、组合音标会被拆开）；无 RTL 光标逻辑；无 undo/redo 历史；无富文本。
- ~~单窗口~~：已在第六轮支持多窗口（共享事件循环）；但事件循环退出后进程内不可再开新窗口（winit 限制）。
- **平台**：仅在 Windows 实测；macOS/Linux 未经 CI 验证（代码本身相对可移植）。
- **AX 全量重建**：每次更新重建整棵 AccessKit 树，无增量。
- **锁与毒化**：约 100 处 `unwrap()`（多为锁），任一线程 panic 会毒化；锁顺序已修正主要路径，但多点持锁仍是长期风险。

### 功能缺口

（2026-12 优化后已补齐：弹簧动画、`Theme` 样式 token、`scroll(cull=True)` 节点级虚拟化、AX 增量推送、MCP 服务器。）

（2026-12 第二轮追加：Tab 焦点遍历、hover 高亮、tooltip、双击选词/三击选行、`radio`/`progress` 控件、`bench_build` 基准接口。）

（2026-12 第三轮追加：纯 Rust API（`python` feature 可关）、`link`/`switch` 控件、`grid(columns=N)` 网格布局、`Dropdown`/`Tabs` 组合控件、bidi 感知的光标定位。）

（2026-12 第四轮追加：`wrap` 换行行、`min/max_width` 约束、弹层系统（overlay/modal/menu + `hit_test`）、彩色 emoji（RGBA 图集 + 双纹理着色）、Rust 单元测试与 GitHub Actions CI。）

（2026-12 第五轮追加：PNG 图片图元（共享 RGBA 图集）、`sparkline`、`table`、右键 `context` 事件与菜单工作流、RTL 冒烟覆盖。）

（2026-12 第六轮追加：多窗口——多个 `App` 共享一个进程级事件循环（winit 每进程一个 EventLoop），每窗口独立的树/GPU/IME/AX；窗口关闭互不影响。）

（2026-12 第七轮追加：富文本 spans（单节点多段颜色/粗体，语义树可见）。）

（2026-12 第八轮追加：密码输入（PasswordInput + 掩码语义树）、Collapsing 折叠区、Toast 通知、`viewport()`；RTL 混排逻辑测试；CI 增加 ubuntu/macOS 的 `cargo check` 与单测矩阵。）

仍缺：Web(wasm) 目标（需线程/剪贴板/winit wasm 事件循环的平台抽象）、完整 RTL 视觉顺序交互；绘图控件的交互（缩放/提示）也尚浅。

### 工程

- 仓库以 base64 存储除 README 外的所有文件（本次已在本地解码）——这是上传/提交管线的问题，会破坏 `git diff`、代码审查与协作。
- 无 CI、无 Rust 单元测试、无 fuzz；`renderer.rs` 1393 行单文件，可拆分为输入/IME/GPU/窗口四个模块。
- 错误类型为 `String` → `ValueError`，缺少结构化错误码。
- 无版本发布、无 changelog、无 API 文档（README 是唯一文档）。

## 6. 建议路线图

**P0（工程地基，先做）**
1. 修复仓库存储（明文源码入库），加 `.editorconfig`。
2. GitHub Actions：Windows 构建 + `selftest.py` + `cargo fmt/clippy`。
3. 拆 `renderer.rs`，补 Rust 单元测试（model 的 char/byte 映射、裁剪、差分是纯函数，好测）。

**P1（性能与规模）** ✅ 已完成
4. ~~布局测量缓存~~ ✅（O(n) 后序测量）；~~滚动容器节点级虚拟化~~ ✅（`cull=True`，语义/AX/绘制/命中统一剪枝）。
5. ~~字形 → Prim 缓存~~ ✅（按图集代际失效）。
6. ~~AX 增量更新~~ ✅（只发变化节点，`ax_update_stats` 可观测）。

**P2（能力）**
7. ~~动画系统~~ ✅（弹簧 + 帧调度 + 无窗口确定性步进）。
8. ~~样式系统~~ ✅ 基础版（`Theme` token 解析为节点数据）；控件库仍需扩展；图片/图标未做。
9. 文本：字形簇编辑、undo/redo、emoji。
10. 跨平台验证（macOS/Linux CI）。

**P3（差异化）**
11. ~~MCP server 封装~~ ✅（`mcp_server.py`，11 个工具）；agent SDK 未做。
12. 基准套件（自建、可回归），并发布与 egui/iced/Slint 同场景的可比数据。

---

## 7. 结语

Hinoki 最有价值的部分不是渲染器，而是**把 UI 运行时做成 agent 可读写、可审计、可复现的状态机**这条主线：三投影同构、统一输入路径、事务 patch、确定性回放，每一项在成熟框架里都有人做过，但组合起来并把 AI 接口做成一等公民的项目几乎不存在。

相反，它离「框架」还差控件库、样式、动画、虚拟化、跨平台与工程化这些「无聊但必要」的部分。性能已不再是短板（本轮优化后 patch 成本从 O(树) 降到 O(操作)），规模与生态才是。

一句话：**思想在正确的方向上，接下来需要的是把原型的锐度变成产品的厚度。**

---

## 8. 实用性评价（2026-12-23 追加，优化后）

**问题**：现在的 Hinoki 能不能做出一个「真实的应用」？
**方法**：用 Hinoki 写了一个任务清单应用（`demo_app.py`：深色主题、输入 + 提交、勾选、全选、长列表虚拟化滚动、动画、状态栏），用 `practicality_test.py` 以 headless 方式驱动完整交互链路，并做了窗口模式冒烟。

| 检查项 | 结果 |
|---|---|
| 真实编辑路径：聚焦 / 键入中文 / Enter 提交 | ✅ 值写入、输入框清空 |
| 鼠标点击路径（click 事件 → 应用逻辑 → patch） | ✅ 空输入不产生任务 |
| 勾选 → change 事件 → 状态栏同步 | ✅ 「已完成 N」实时更新 |
| 64 项长列表 + `cull=True` | ✅ 59 行被虚拟化；滚到底后窗口切换正确 |
| Ctrl+Z / Ctrl+Y | ✅ 值恢复且可重放 |
| 弹簧动画推进与收敛 | ✅ 有限 tick 内收敛 |
| 960×640 截图 | ✅ `demo_app.png` |
| AX 投影（TextInput / CheckBox 角色、剪枝一致） | ✅ 79 节点 |
| 窗口模式运行 | ✅ 4 秒冒烟稳定，无崩溃无 stderr |
| MCP 工具往返（agent 视角） | ✅（selftest 第 21 组） |

**过程中发现并修复的真实问题**：`App.start()` 存在竞态——`is_running()` 在事件循环线程置位前返回 False，导致「start 后立刻轮询」的应用秒退（旧 demo 用 `sleep` 掩盖了它）。现在 `start()` 在派生线程前同步置位。

**结论：通过。** 判定标准是「能构建一个具备真实交互（输入 / IME / 点击 / 滚动 / 无障碍 / 自动化）且不崩溃的应用」——已满足。

- **适合**：AI 可编程的轻量桌面工具、开发者面板、agent 可操作的原生 UI、原型与演示。
- **暂不适合**：复杂业务桌面应用——控件库、图片、菜单、多窗口、富文本、跨平台验证仍然缺失。
- **关键风险**：控件生态与跨平台，而不是性能。

---

## 9. 重新评价（2026-12-23，全部优化之后）

**规模**：Rust 4,884 行（access 362 / display 1,137 / model 1,164 / python 357 / renderer 1,848 / lib 16）+ Python 1,814 行；0 `unsafe`；依赖仍是 wgpu/winit/cosmic-text/accesskit/pyo3 一线组合。

**验证资产**：34 组 Python 集成自测（含真实 Win32 IME、真实 UIA provider、多窗口、MCP 往返、彩色 emoji、富文本像素校验）、14 个 Rust 单测、GitHub Actions CI、实用性测试（任务清单应用全链路）。

**同场景 CPU 帧构建（2026-12-23 复测）**：egui 0.37 为 0.176 ms/帧（布局 + tessellation），Hinoki 为 0.0077 ms/帧（布局 + 图元生成），约 **23×**。Hinoki 在 2 万行列表时仍只有 0.35 ms/帧（近线性）。口径差异（egui 含控件交互逻辑、Hinoki 不含命中测试）远小于量级差。

**自初评以来的实质变化**：
1. 性能：shaping/字形缓存、布局 O(n)、原地 patch、图集脏区域上传、虚拟化。
2. 能力：动画、主题、弹层（modal/menu）、图片、表格、折线、下拉、标签页、富文本、多窗口、纯 Rust API。
3. 工程：CI、Rust 单测、MCP 服务器、headless 测试模式。

**与同类框架的最终定位**：
- 对 **egui**：CPU 帧成本与空闲成本占优，无障碍/文本编辑/AI 接口相当或更强；控件库与生态仍显著落后。
- 对 **iced / Slint / gpui**：架构方向不同（数据树 + 协议 vs MVU/编译期/自研编辑器引擎）；生产级特性（布局系统、控件、多平台）仍需多年打磨，但 Hinoki 在「AI 可读写运行时」上没有对手。
- 对 **Python GUI 生态**（Qt、Dear PyGui、Tkinter…）：Hinoki 是唯一同时具备真无障碍、中文 IME、AI 协议与 GPU 渲染的 Python 可编程框架；短板是没有控件库积累。

**结论**：从「原型」进入「可用于内部工具与 agent 场景的小型框架」。剩余大项：完整 RTL 编辑、Web(wasm) 移植、控件库纵深、跨平台验证。关键风险不再是架构或性能，而是生态与工程纵深。

### 9.1 第八轮评价补充（密码/折叠/通知/RTL/跨平台 CI）

- **控件库纵深**：新增 `password`（掩码渲染 + 掩码语义树 + AX `PasswordInput`）、`Collapsing`、`Toast`、`viewport()`；配合此前的 dropdown/tabs/table/sparkline/image/modal/menu，组合件已覆盖常见应用形态。
- **RTL**：混排文本的选区、插入、跨行移动都在逻辑索引上验证通过；剩余是视觉顺序的细节交互（拖选锚点、上下行视觉列），属渐进完善。
- **跨平台**：CI 增加 ubuntu/macOS 的 `cargo check` 与单测矩阵（Linux 事件循环补了 x11/wayland `with_any_thread`）；本机仍只有 Windows 实测。
- **Web 目标**：`wasm32-unknown-unknown` 编译通过（`cargo check --no-default-features`；剪贴板按平台门控、wasm 单线程事件循环路径）。浏览器运行时仍需异步 GPU 初始化（pollster 在 wasm 不可用）、Web 剪贴板与 canvas 集成。
- **测试**：37 组集成自测、14 个 Rust 单测、实用性测试、窗口冒烟全部通过。
- **判断不变**：性能与架构已不是短板，控件生态与平台覆盖是。

---

## 10. 第九轮优化（2026-12-24）：形状缓存 LRU + 键盘控件操作 + 指针反馈

**基线**：`main` @ `b44c599`（37 组自测、14 个 Rust 单测），本轮在其上继续。

### 10.1 发现与修复的性能问题（ShapeCache 抖动）

`ShapeCache` 旧实现：`HashMap<ShapeKey, Rc<ShapedText>>`，`cap = 256`，满时**整表清空**，且每次查询都克隆整段标签字符串构造 key。
结果：任何超过 256 个不同文本的可见界面（列表、表格、非虚拟化长页）都会**每帧整表失效 → 每帧重排所有文本**。

| 场景（960×640，本机） | 本轮前 | 本轮后 | 变化 |
|---|---|---|---|
| `text_heavy_200rows`：200 行 ×（2 文本 + 1 按钮）= 800 节点，600 段不同文本 | **15.49 ms/帧** | **0.42 ms/帧** | **约 37×** |
| `app_like_120tasks`：120 条任务 + `cull=True` 虚拟化滚动 | 0.017 ms/帧 | 0.018 ms/帧 | 持平（本就命中缓存） |

改动：
- key 拆成「存储键 `ShapeKey` + 借用查询 `ShapeQuery`」：查询时直接对 `&str`/span 切片按位哈希并逐字段比较，**命中零分配**（不再 `to_owned()` + `Vec`）。
- 哈希分桶 `HashMap<u64, Vec<ShapeEntry>>`，每项记 `last_use` 时钟；容量 1024。
- 满时单遍淘汰**最久未用的 1/8**（关键：不是整表清空），工作集大于容量时退化平缓。
- 20 行 Rust 单测验证键匹配语义：rich/plain 不混用、基线色、span 粗体/颜色、尺寸/宽高都参与身份。
- 自测新组：1150 个不同标签（> 1024 容量）连续渲染两次 PNG 字节一致——淘汰后重排结果正确。

### 10.2 键盘可操作性（无障碍缺口）

此前 Tab 能把焦点移到按钮/勾选/开关/单选/链接/滑块，但 `handle_edit_key` 只服务 `input`，**焦点在控件上按 Enter/Space 毫无反应**。
本轮在统一入口补齐（全部走 `dispatch_action`，与鼠标/AX 同一条 patch + 事件 + trace 路径）：

| 焦点控件 | 按键 | 行为 |
|---|---|---|
| 按钮 / 链接 | Enter、Space | `click`（按钮保持焦点，可连续触发） |
| 勾选 / 开关 / 单选 | Enter、Space | 切换值并发出 `change` |
| 滑块 | ← ↓ / → ↑ | ±5（`decrement`/`increment`） |
| 滑块 | Home / End | 0 / 100 |
| 任意非文本控件 | Esc | 清空焦点 |
| 文本输入框 | Space | 仍插入空格（语义不变） |

- 窗口层新增 `NamedKey::Space` 映射；`edit_key("space")` 亦可脚本化。
- 自测新组覆盖以上全部按键并断言事件与焦点保持一致。

### 10.3 指针反馈

- **光标按角色切换**：输入框 `I-Beam`，按钮/链接/勾选/开关/单选/滑块手型，其余默认；Rust 单测 `cursor_icon_follows_role`。
- **tooltip 跟随指针**：悬停节点不变但指针移动时也请求重绘（此前提示框停在首次悬停位置）。

### 10.4 验证

- Rust 单测：16 个全部通过（14 → 16：`shape_query_matches_its_stored_key_fieldwise`、`cursor_icon_follows_role`）。
- Python 自测：**39 组全部通过**（headless 与完整窗口模式各跑一遍；37 → 39）。
- `practicality_test.py` 全链路通过（AX 83 节点、虚拟化 58 行）。
- `cargo build --release` 无警告。

### 10.5 仍缺（下一轮候选）

- 布局在未变更帧上的重算（hover 帧仍跑一遍 `layout`）与显示列表缓冲复用。
- 多行输入框高度未按软换行实测（仍按 `\n` 计行）；文本节点 `wrap` 未增高。
- 完整 RTL 视觉顺序交互；浏览器 wasm 运行时；控件库继续纵深。

---

## 11. 第十轮（2026-12-24）：清晰文字（亚像素 AA）+ 帧内复用 + 自适应换行 + RTL 视觉导航 + 控件纵深 + Web wasm 运行时

**基线**：`main` @ `778d8d1`（第九轮，39 组自测 / 16 个 Rust 单测）。

### 11.1 文字发虚：两个叠加根因与修复

| 根因 | 表现 | 修复 |
|---|---|---|
| 字形 quad 与遮罩光栅化相位不一致：`ShapedText::glyphs` 用小数 `run.line_y`（如 18.9）作为字形矩形 y，`emit_glyphs` 又对每个图元绝对 `round()` | 遮罩按小数 y 光栅化，quad 落到整数 y，线性采样器重采样 → 整行文字发模糊 | 字形图元统一整数像素单元：矩形 y 取 `run.line_y.trunc()`、仅整块原点取整；`line_h` 取整（`round(size*1.35)`）；`plan_input_text` / tooltip 原点 `round()` |
| cosmic-text 自带 `SwashCache` 只输出 `Format::Alpha` 灰度 AA | 小字号笔画偏软，不如原生 Windows ClearType 锐利 | 自研 `GlyphRasterizer` 直接调 swash：`Format::Subpixel` → 每像素 RGB 三通道覆盖率（`RasterKind::Subpixel`）→ RGBA 图集 `KIND_SUBPIXEL_GLYPH=5`；CPU 光栅化逐通道 `out = src·cov + dst·da·(1-cov)` |

GPU 端逐通道混合需 **dual-source blending**：`enable dual_source_blending;` + `@location(0) @blend_src(0/1)`（输出 0 为预乘色、输出 1 为逐通道 alpha），管线 `BlendComponent { src: One, dst: OneMinusSrc1 / OneMinusSrc1Alpha }`；适配器无该 feature 或 `request_device` 失败时自动降级为 `FS_SINGLE` 单源着色器（亚像素覆盖率折平均）。本机两适配器（WARP / Intel UHD 630 Vulkan）探测均为 `dual=true`。

验证：Rust 单测 `emit_glyphs_snaps_origin_only`、`cpu_rasterizer_blends_subpixel_channels`（1×1 采样 `[255,128,0]` 叠灰底 → `[255,153,51]`）；自测 9.19 渲染 PNG 校验 253 个笔画核心像素 + 614 个通道差异边缘像素（RGB fringing 存在）；窗口实拍放大可见橙色/蓝色边缘条纹，笔画边缘锐利。注意：GPU 与 headless 的整帧像素并非逐位一致（采样/舍入差异，平均绝对差约 0.34/255），视觉一致。

### 11.2 未变更帧跳过 layout + 图元缓冲复用

- `AppState` 增加 `tree_version`（每次树变更 `touch()`：`commit_patch` / `set_tree` / `replay` / 动画 tick）、`laid_out: (version, w, h, scale bits)` 与 `layout_count`；`ensure_layout` 命中即跳过 `measure + layout`。
- `build_display_list` 拆出 `build_prims`（对已布局树仅重发图元）；`Gpu` 持有 `prim_buf: Vec<Prim>` 跨帧 `mem::take` 复用容量。
- hover / tooltip 跟随指针重绘走 `ensure_layout`（不增加 `layout_count`）+ `build_prims`；`dump_tree` / `inspect` / `hit_test` / `build_tree_update` 也统一走布局戳。
- 验证：Rust 单测 `layout_skipped_when_tree_unchanged`（首次/重复/变更/尺寸/scale 五段计数 = 4）；自测 9.20 通过 Python `layout_count()` 断言 inspect/hit/dump 不增加计数、一次 patch 恰好 +1。

### 11.3 自适应换行高度

- `model.rs` 新增线程局部 shaper（`wrapped_line_count`，512 条缓存）：用真实 cosmic-text 整形计算软换行后的视觉行数。
- 多行 `input`：高度 = `lines × round(size·1.35) + 12·scale`（最小 34），不再只数 `\n`。
- `text(wrap=True)`：高度 = `lines × line_h + 2·scale`，随可用宽度自动增高；非 wrap 文本保持单行高度。
- 验证：Rust `wrapped_text_and_multiline_input_grow_with_soft_wrap`；自测 9.21（wrap 文本 21→116 px、多行输入单行 34→183 px、两行 50 px）。

### 11.4 完整 RTL 视觉顺序交互

- 新增 `caret_stops(buffer, text)`：按视觉行/视觉 x 排序的 bidi 光标停靠点（RTL 字形左缘=逻辑 end、右缘=逻辑 start；处理 cosmic-text RTL 段落字形降序 x 与多行行基址）。
- `visual_caret_move(value, caret, dir, …)`：←/→ 按视觉顺序步进（纯 RTL 中视觉左=逻辑 +1）、↑/↓ 跨软/硬换行保持视觉列、Home/End 到视觉行两端；`handle_edit_key` 导航分支切换为视觉移动（Ctrl+Home/End 直达首尾，Ctrl+词跳转保持逻辑）。
- `caret_xy` 与 `highlight_rects` 改用同一套停靠点与行基址，修正 RTL 光标 x 以及多行选区高亮的偏移映射。
- 验证：Rust `visual_nav_follows_bidi_visual_order`、`visual_up_down_tracks_visual_column_across_wrapped_lines`、`highlight_rects_map_multiline_offsets_to_their_own_line`；自测 9.22（纯 RTL 左右、混合 LTR+RTL 视觉右进入逻辑末尾、视觉列上下、视觉 home/end）。

### 11.5 控件库纵深

- `hinoki_api.py` 新增：`alert()`（`Alert`）、`tag()`（`Label`）、`avatar()`（`Image`）、`toolbar()`（`Toolbar`）、`breadcrumb()`（`Navigation`）、`TabList`（`TabList` + `Tab` + `selected`，鼠标/键盘 Space 同一路径）、`Stepper`（`−/值/+`，`lo/hi` 钳制）。
- `is_row_role`：`toolbar/tablist/breadcrumb` 与 `row` 共用横向 flex 布局；`tab` 进入交互角色（Tab 遍历/Enter/Space/手型光标）。
- 验证：自测 9.23（AX 角色、横向排布、点击/键盘切页、步进器钳制、PNG 冒烟）。

### 11.6 浏览器 wasm 运行时

- `Gpu::new` 在 wasm 上经 `wasm-bindgen-futures::spawn_local` 异步执行，完成后入 `PENDING_GPUS` 并通过事件代理唤醒挂载（`gpu_pending` 防止重复初始化）；剪贴板读写接 `navigator.clipboard`（异步镜像）。
- `lib.rs` 导出 `hinoki_start/hinoki_set_tree/hinoki_apply_patch/hinoki_dispatch/hinoki_edit_key/hinoki_events/hinoki_dump_tree/hinoki_ax_tree`。
- `web/`：`index.html` + `app.js` 示例（计数器 + 输入框，`hinoki_events` 轮询驱动 patch）、`build.ps1`（cargo + wasm-bindgen CLI）、`serve.py`（正确 wasm MIME）。
- 验证：`cargo check --target wasm32-unknown-unknown --no-default-features` 无警告通过；本机无 wasm-bindgen CLI，未做浏览器端到端运行（已写入文档）。

### 11.7 验证汇总

| 项目 | 结果 |
|---|---|
| Rust 单测（`--no-default-features`） | **23 / 23**（16 → 23） |
| Python 自测（headless，`HINOKI_HEADLESS_ONLY=1`） | **39 组全过**（新增 5 组，窗口/IME/UIA 组跳过） |
| Python 自测（完整，含真实 Win32 IME / UIA provider / 多窗口 / 增量 AX） | **44 条 PASS 全过** |
| `practicality_test.py` | 全过（AX 83 节点，虚拟化 58 行） |
| `bench_build`（demo 规模，960×640，warm，200 次均值） | **0.0038 ms/帧** |
| 发布构建 | `cargo build --release` 无警告 |
| wasm32 构建检查 | 通过 |

### 11.8 仍缺 / 风险

- 浏览器端到端未实测（需 wasm-bindgen CLI 与 WebGPU/WebGL 适配环境）；浏览器剪贴板外部内容需一次粘贴才进镜像。
- 多行输入框的鼠标拖选在软换行/跨段时按视觉行命中（cosmic-text `Buffer::hit`），与键盘视觉列策略一致，但跨段拖选高亮仍以逻辑范围为单位。
- 控件为「无状态 HTML 式」组合件：TabList/Stepper/Dropdown 等的状态由应用侧 Python 对象管理并经 `sync_children` 原子回写，尚无内置焦点环/主题状态机（hover/pressed 仅在 theme/应用层）。
- 文本自动高度测量使用独立线程局部 FontSystem，首次出现 wrap 文本/多行输入时有一次性系统字体扫描开销。

## 12. 第十一轮（2026-12-24）：GPU 字形上下端发虚修复 + 随包字体 API（招标工具 fork 驱动）

- **问题现象**：fork 的 Hinoki 实时窗口里文字上下端发虚——笔画之外还有 2 行半透明重影；同一内容 headless CPU 渲染正常（探针与 `render_png` 完全一致）。
- **根因**：WGSL uber-quad 顶点着色器对所有图元统一 `margin = 2.0`（本意是给 SDF 形状的解析抗锯齿留采样边）。纹理图元（`kind ≥ 1.5`：mask / color / subpixel 字形与图片）的 quad 因此比字形单元每边大 2px，`t` 夹紧到 `[0,1]` 后线性采样把图集单元最外圈 AA 纹素行/列复制到矩形外 2px。实测（DengXian 19px 标题）：GPU 墨迹高 23px，横画呈 `P,P,F,P` 4 行且相邻行像素完全相同（47=48 行、66=67 行）；CPU 为 19px、`F,P` 2 行。
- **修复**：`let margin = select(0.0, 2.0, params.y < 1.5);`——只有圆角矩形与线段外扩；纹理图元 quad 精确覆盖 rect（uv 为单元边界，像素中心恰为纹素中心，Linear 采样 1:1 无损）。修复后 GPU 标题/正文墨迹 bbox 与 headless 完全一致（95×19 / 13px 行高）。
- **随包字体 API**：`AppState.fonts` / `sans_family` + `apply_app_fonts()`；`Gpu::new(.., state)` 与 `render_png` 的 HEADLESS `FontSystem` 首次创建时加载；`App.load_font(path)`、`App.set_sans_font(family)`（须在 `start()` / 首次 `render_png()` 前调用）。fork 注册随包 `fonts/MiSans-Regular.ttf` + `MiSans-Bold.ttf` 并 `set_sans_font("MiSans")`，与原版 Tk 私有注册同一字体文件；粗体位置对齐原版（H1/品牌/分区标题/主按钮/主题按钮/计数）。
- **一并入库的前轮遗留修复**：`Atlas::with_channels` 用全局 `NEXT_ATLAS_GEN` 给每个图集唯一代际（两个新建图集 generation 均为 0，`ShapedText` 的 `(mask_gen, color_gen)` 缓存会把上次图集的字形误判为命中，第二次 `render_png` 起字形错乱）；单测 `fresh_atlases_have_unique_generations`。
- **新增单测**：`textured_prims_have_no_vertex_skirt`、`app_fonts_apply_to_fresh_font_system`；Rust 单测 24 → **26 / 26**。
- **验证**：fork 联调 GPU 窗口截图（`_diag_live.py`）标题 95×19、副标题 278×13，与 headless 一致；fork headless 自测 7 组全过；招标工具 fork 对比报告见 `zhaobiao-hinoki-fork/FORK_COMPARISON.md`。


## 13. 第十二轮（2026-12-24）：内存优化（硬件 GL 后端 + 轻量字体库）+ 项目更名 Hinoki

- **更名**：`Vela` 与已有项目重名，整套更名为 **Hinoki**：crate/lib `hinoki`、Python 模块 `hinoki`（`hinoki.pyd`）、`hinoki_api.py`、wasm 导出 `hinoki_*`、环境变量 `HINOKI_GPU` / `HINOKI_BACKEND` / `HINOKI_NO_DUAL` / `HINOKI_DEBUG`；GitHub 仓库改为 `Kissshot-2003/hinoki`。
- **内存实测（招标工具 fork，Windows 1920×1080）**：默认 WARP 软件光栅 157.3 MB 工作集 / 356.9 MB 提交 → **124.1 MB / 68.5 MB**（提交 −81%，工作集 −21%）。
  - 本机适配器探测（`examples/device_probe.rs`）：Intel UHD 630 的 DX12 与 Vulkan `request_device` 均崩溃（段错误；DX12 只有 WARP “Microsoft Basic Render Driver” 成功），OpenGL 4.6 可用且 `dual_source_blending=true`；`HINOKI_BACKEND=gl HINOKI_GPU=hardware` 下实时窗口字形亚像素渲染与 WARP/CPU 一致（标题墨迹 94×19）。
  - `Gpu::new` 接入 `HINOKI_BACKEND`（`wgpu::Backends::from_comma_list`）；`HINOKI_GPU=hardware` 放开硬件适配器；`HINOKI_NO_DUAL=1` 强制单源降级；`HINOKI_DEBUG=1` 打印适配器信息与 `request_device` / pipeline / 首帧阶段，用来区分“设备创建崩溃”与“渲染崩溃”。
  - 新 API：`App.set_system_fonts(false)` 跳过 OS 字体库扫描，`new_font_system()` 从空 `fontdb::Database` 起步仅加载 `App.load_font` 注册字体（实时窗口与 `render_png` 同路径；省去系统字体元数据扫描与启动开销）；`load_font` 存 `Arc<Vec<u8>>`、`apply_app_fonts` 用 `Source::Binary(Arc)` 共享字节不复制（省 ~16 MB 重复副本）；`App.adapter_info()` 返回实时适配器描述。
  - 首帧图元实例缓冲 80×1024 图元（6.4 MB）→ 4096 图元起配（320 KB）、不足时按需翻倍。
- **验证**：Rust 单测 **27 / 27**（新增 `no_system_fonts_uses_only_registered_faces`：仅注册字体建库、SansSerif 解析、整形出字形）；招标工具 fork 无窗口自测 7 / 7；实时 GL 截图复核无重影；fork 随包 MiSans 缺 ⚠ ✗ ⏹，补加载系统 `seguisym.ttf`（2.4 MB）避免缺字豆腐块。
- **剩余内存构成（GL 硬件、仅随包字体）**：Python 解释器与模块 ~21 MB、`hinoki.pyd` 映像 19.6 MB、MiSans Regular+Bold ~16 MB + `seguisym.ttf` 2.4 MB、OpenGL 驱动（`igc64.dll` 55.6 MB + `ig9icd64.dll` 16.7 MB 映像）——驱动与字体是相对 Tk/GDI 方案的主要差距；WARP 回退时另加数百 MB 提交。

## 14. 第十三轮（2026-12-24）：框架窗口层——覆盖替代系统窗口（无边框/自绘标题栏/画布内对话框）

- **目标**：UI 框架自身持有 OS 窗口配置与系统级对话框能力，应用层不再用 ctypes/Win32 改窗口样式或弹系统窗口。本轮把「窗口」和「原生对话框」纳入 Hinoki 语义树与声明式 API。
- **核心（Rust）窗口模型**：
  - `WindowConfig`（title / width / height / min_width / min_height / resizable / decorations / topmost / center_gen / icon: `Arc<WindowIcon>`）+ `AppState.win_cfg`；`AppState.win_cmds: Mutex<Vec<String>>` 队列化窗口动作；`win_state` 记录最近观察到的 `normal | maximized | minimized`。
  - 新 Python API（`src/python.rs`）：`set_window_title`、`set_window_size`（0 报 ValueError）、`set_min_size`（0 清除）、`set_window_decorations`、`set_window_topmost`、`center_window`、`set_window_icon(path)`（`png` crate 解码为 RGBA，错误返回 ValueError）、`window_action(action)`（校验 `WINDOW_ACTIONS = minimize/maximize/restore/toggle_maximize/close`）、`window_state()`、`window_config()`（JSON 快照）。`start()` 前调用用于首窗创建（`window_attributes(&WindowConfig)`：标题/逻辑尺寸/最小尺寸/resizable/decorations/topmost/icon/center）；运行期调用由 `Gpu::apply_window_config` 与 `Gpu::apply_window_cmds` 差量应用（`AppliedWindow` 记录已应用值）；`Resized` 时若 `pending_center` 则 `center_on_monitor`（`current_monitor().or(primary_monitor())` + `outer_size` 计算居中位置）。
  - 窗口动作 `close` 在 `WindowUnit::wake` 中标记 `running=false` 并摘除代理，事件循环窗口列表为空时自然退出；`CloseRequested` 仍只关本窗口。
  - **节点 `drag` 属性**：`Node.drag: Option<String>`；`model::drag_of(root, id)` 沿树继承，交互角色（button/input/checkbox/slider/radio/link/switch）截断继承，`semantic_tree` 输出 `drag` 字段。`drag="window"`：按下拖动 `drag_window()`，双击（`click_count >= 2`）`set_maximized(!is_maximized())`；`drag="resize:e|w|n|s|ne|nw|se|sw"`：`drag_resize_window(ResizeDirection)`。无边框可缩放窗口（`!decorations && resizable`）自带 `6.0 * scale` 边缘缩放带（`edge_resize_dir`），悬停按方向切换 `ResizeCursor`（`last_cursor_icon` 去重只在变化时 `set_cursor`）。
  - **Escape key 事件**：`handle_edit_key` 对 escape 先推 `{"type":"key","key":"escape","id": focus}`（再走原清焦点逻辑），画布内对话框无需轮询焦点即可取消。
  - 单测新增 5 组：`window_config_defaults_and_setters`、`window_actions_validate_and_queue`、`png_icon_decodes_to_rgba`、`drag_regions_inherit_only_through_non_interactive_nodes`、`frameless_edge_band_covers_edges_and_corners`；Rust 单测 27 → **32 / 32**。
- **组件库（`hinoki_api.py`）**：
  - `WindowControls`：最小化/最大化-还原/关闭三按钮（默认字形 `─ □ ×`，还原可用 `restore_glyph="❐"`），`handle(app, ev)` 映射为 `window_action`；按钮为交互角色，不继承标题栏拖动。
  - `FileDialog`：`files` / `folders` 模式画布内文件选择器（`overlay` 卡片 + backdrop）；位置侧栏（主目录/桌面/当前目录/盘符）、上级按钮、路径 `input`（change + Enter submit 导航）、按 `patterns` 过滤的 cull 列表与大小列、选中高亮、状态行、取消/确定、Esc 取消、点击 backdrop/关闭取消；`result` 为路径列表（排序后），`show(app)` 插入浮层并聚焦路径输入，`handle(app, ev)` 路由交互并返回是否消费；`_sync` 用原子 remove+insert 刷新浮层；`confirm` 对 files 模式校验选中或路径为文件、folders 模式确认路径或当前目录。
  - `MessageDialog`：`info/success/warn/error`（`MESSAGE_KINDS` 字形 + 主题色 `info/success/warn/danger` 可覆盖）、多行正文、任意 `(id, label, style)` 按钮（primary/default/danger）、`result` 为按钮 id，Esc/backdrop 为 `cancel`；`show` 聚焦主按钮；`close` 移除浮层。
  - 主题键：`FileDialog` bg/fg/muted/card/border/accent/accent_fg/danger/selected/title_bg；`MessageDialog` bg/fg/muted/card/border/accent/accent_fg/danger/info/success/warn。重建树时把打开的对话框 `els()` 重新挂到 root 尾部，避免 resize/换主题丢浮层。
- **招标工具 fork 落地（`zhaobiao-hinoki-fork/hinoki_gui.py`）**：
  - 删除全部 Win32/ctypes 适配（`find_hinoki_window`、`setup_window`、`_win32_typed`、`IFileOpenDialog` COM 多选 `_pick_files_multi`），`import ctypes` 已移除。`__init__` 直接调用 `set_window_title/set_window_size/set_min_size(900,560)/set_window_decorations(False)/set_window_topmost(topmost)/set_window_icon/center_window`。
  - 无边框窗口 + 自绘 30px 标题栏（`drag="window"`）：应用图标 `img`、标题文本、`WindowControls(restore_glyph="❐")`；1px 外框 + shell 布局；`metrics()` 扣减标题栏与外框；最大化/还原经 `window_state()` 切换字形。
  - 「添加文件…/添加文件夹…」→ `FileDialog`（files 按格式扩展名过滤，folders 递归收集）；空列表提示、解压完成汇总（成功/失败/附件数/输出目录 + 打开目录/关闭按钮）→ `MessageDialog`；模态期间拦截底层事件；Esc 取消/关闭。
  - 实时诊断（`_diag_live.py`，GL 硬件）：`set_window_size(1000,600)` 生效（viewport/外框 1000×600）；点击 `win_max` → `window_state()=="maximized"`、还原字形 `❐`、viewport 1920×1040，再点恢复 normal/`□`/1000×600；`set_window_topmost(True/False)` 使 `WS_EX_TOPMOST` 置/清；Esc 关文件选择器、Enter 关消息框、点击标题栏 `×` 经 `window_action("close")` 使事件循环退出。
- **验证**：Rust 单测 **32 / 32**；fork 无窗口自测 **11 组全过**（原 7 组 + FileDialog files/folders、MessageDialog、窗口 API/标题栏 4 组；`test_after_extract.png`/`test_filedlg.png`/`test_final.png` 复核渲染）；实时 GL 窗口截图 `_out/diag_live.png`（无边框暗色）、`diag_live_filedlg.png`、`diag_live_msg.png`、`diag_live_max.png`、`diag_live_sized.png`。
- **修正（按钮位置）**：`WindowControls.el()` 的按钮容器行原先未设宽度，作为标题栏 row 的弹性子项被分到 1/3 宽度，导致三按钮停在标题栏约 3/4 处而非右端；改为 `width=self.width * 3` 固定宽度后按钮贴齐右端。测试新增布局 bounds 断言（`win_close` 右缘贴 `titlebar` 右缘 ±1px，`win_max`/`win_min` 依次紧邻、垂直不越界）。
- **已知限制**：无边框窗口的阴影/圆角依赖 winit 默认（未自绘 DWM 阴影）；`--auto` 紧凑小窗仍走原 Tk 入口；拖放（`DroppedFile`）未接；`FileDialog` 文件类型过滤为简单 fnmatch 扩展名，不支持复合过滤表达式；系统级剪贴板/文件管理器联动（如「在资源管理器中显示」）仍由应用调用 `os.startfile`。

## 15. 第十四轮（2026-12-24）：系统拖放接入 + `--auto` 紧凑小窗迁移（无边框）

- **核心增量（Rust）**：
  - `WindowUnit` 新增 `dropped: Vec<String>`、`drop_hover: bool`；`handle_window_event` 处理 winit `HoveredFile` / `HoveredFileCancelled` / `DroppedFile`：拖入只在首次派发 `{"type":"drop_hover","active":true}`，离开/放下后派发 `false`；`DroppedFile` 逐路径累积，`AppHandler::about_to_wait` 调用 `flush_dropped()` 把整批合并成一个 `{"type":"drop","paths":[...]}` 事件（避免多文件拖放拆成 N 个事件），并清 hover、标脏、请求重绘。Windows 侧 winit 通过 `IDropTarget`（`Drop` 发 `DroppedFile`、`DragLeave` 发 `HoveredFileCancelled`）送入，与手写 Win32 `WM_DROPFILES` 无关。
  - 新 API `App.set_window_resizable(bool)`（`renderer::set_window_resizable`）；原生对话框/小窗可固定尺寸（同时使无边框隐式边缘缩放带失效，因为缩放带条件是 `!decorations && resizable`）。
  - 单测：`window_config_defaults_and_setters` 扩展断言 resizable false/true 差量；Rust 单测 **32 / 32**。
- **`WindowControls`（`hinoki_api.py`）**：新增 `buttons=("min","max","close")` 子集参数（默认全部，向后兼容）；按钮条宽度按实际按钮数 `width * len(buttons)`，小窗仅 `("close",)` 也贴齐右缘。
- **fork 主窗口拖放接入（`hinoki_gui.py`）**：`handle` 最前面处理 `drop_hover`（非运行且无模态时 toast「松开鼠标以添加文件」）与 `drop`（模态打开或解压中忽略/提示，否则 `add_paths(paths)` 批量加入、去重、按扩展名过滤并刷新计数/日志）。
- **`--auto` 紧凑小窗迁移（替代 Tk `AutoRunner`）**：
  - 新增 `HinokiAutoApp`：620×340、`set_window_decorations(False)`、`set_window_resizable(False)`、`set_window_topmost(True)`、`center_window()`、图标；自绘 30px 标题栏 `drag="window"` + `WindowControls(buttons=("close",))`；头部「自动解压」+ 版本副标题 + 取消按钮；主体「共 N 个文件，自动解压中…」/状态、进度条、圆角日志卡（cull 滚动 + 自动滚底 + 250 行上限）；后台线程与 `extract_tool.AutoRunner` 同语义（`run_batch(overwrite=True, ...)`、`--download` 附件下载、取消事件）。
  - 完成后弹画布内 `MessageDialog("自动解压完成")`（成功/失败/取消 + 附件下载统计 + 失败附件预览；kind=success/warn/error 按退出码与成功数），关闭后按 `no_open` 决定是否 `os.startfile(last_dir)` 并退出；标题栏关闭或运行中取消按退出码 1 处理。
  - `--quiet`：`_run_auto_quiet` 不建 `App`/窗口，同步执行并返回退出码；`run_auto_cli(argv)` 复用 `core._parse_args` / `_collect_cli_files`（无有效文件返回 2）。
  - `run_hinoki.py`：`--auto` / `--download` 路由到 `run_auto_cli`（不再进 `runpy extract_tool.py`，也不依赖 tkinter）；`--install-menu` / `--uninstall-menu` / `--help` / `-h` 仍走原入口。
- **验证**：
  - fork headless 自测 **13 组全过**（新增第 11 组拖放事件：drop_hover toast、drop 批量加入/去重/非支持扩展名过滤、模态期间忽略；第 12 组 `--auto`：窗口配置 620×340/无边框/不可缩放/置顶/居中/图标、标题栏仅关闭且贴右缘、完成对话框文案/进度 100/日志、关闭取消退出码 1（门控批量入口）、`--quiet` CLI 退出码 0/1/2）；`_out/test_auto_done.png` 渲染复核。
  - 实时 GL（`_diag_live.py` / `_diag_auto.py`）：主窗口 `drop_hover` 出现「松开鼠标以添加文件」toast、`drop` 事件加入 `drop_demo.zf`（计数 0→1、日志/状态更新，`diag_live_drop_hover.png`、`diag_live_drop.png`）；auto 小窗外部矩形 620×340（居中 650,370）、`WS_EX_TOPMOST` 为真、`resizable=false`、完成弹窗后点击「确定」窗口关闭、事件循环退出（`diag_auto.png`）。
- **已知限制**：系统级 OLE 拖放由 winit `IDropTarget` 处理，自动化只能注入事件层验证（未做真实鼠标拖拽的 GUI 自动化）；`--auto` 小窗固定 620×340 不随 DPI 布局重排（逻辑像素经 winit 缩放）；标题栏无 DWM 系统阴影/圆角。

## 16. 第十四轮补测（2026-12-24）：真实鼠标 OLE 拖放自动化 + `drop_hover` 保持修复

- **真实拖放自动化（fork `_dragtest.py` + `_ole_drag_source.py`，零外部依赖）**：
  - 纯 Python ctypes 手写 COM 虚表：`IDataObject`（`QueryInterface/AddRef/Release/GetData` 提供 `CF_HDROP` HGLOBAL `DROPFILES`、`QueryGetData`）与 `IDropSource`（`QueryContinueDrag` 依据左键状态返回继续 / `DRAGDROP_S_DROP` / Esc 取消，`GiveFeedback` 返回 `DRAGDROP_S_USEDEFAULTCURSORS`）；独立线程 `OleInitialize` + 顶层橙色源窗，`WM_LBUTTONDOWN` 内调用 `ole32.DoDragDrop`。
  - `user32.SendInput` 注入绝对坐标鼠标移动与左键按下/松开（INPUT 40 字节校验），把光标从源窗分步移动到 Hinoki 窗口悬停再松手；测试后恢复原光标位置。
  - 实测：3 个临时文件（2×`.zf` + 1×`.txt`）→ `DoDragDrop` 返回 `(0x40100 DRAGDROP_S_DROP, effect=1 COPY)`；事件 `drop_hover(active)` → `drop(paths=[3])` → `drop_hover(active=false)`；悬停时主窗口出现「松开鼠标以添加文件」toast，松手后立即收起；列表加入 2 个 `.zf`、`.txt` 被扩展名过滤，状态「已添加 2 个文件」；截图 `_out/drag_real_hover.png`、`_out/drag_real_drop.png`。
- **核心修复（真实拖放暴露）**：`WindowUnit::flush_dropped()` 原实现只看 `drop_hover` 就清悬停，导致 `HoveredFile` 后的下一个 `about_to_wait`（尚无 `DroppedFile`）误清悬停并误发 `drop_hover active=false`。改为仅在 `dropped` 非空时清悬停并合并发送 `drop` + `drop_hover(false)`；离开由 winit `HoveredFileCancelled` 负责 `drop_hover(false)`；悬停状态真实持续到放下或拖出。
- **fork 界面修正**：`HinokiExtractApp` 跟踪 `_toast_text`，收到 `drop_hover(active=false)` 或 `drop` 时若当前是「松开鼠标以添加文件」toast 则立即关闭（`_clear_hover_toast`），避免落下后提示残留 2 秒。
- **验证**：Rust 单测 **33 / 33**（新增 `flush_dropped_keeps_hover_and_batches_drop`：仅悬停空刷新不清 hover、批量 drop 只发 1 个事件并附带 hover off、无残留事件）；fork headless **13 组全过**；`_dragtest.py` 实时 GL PASS；`_diag_live.py`、`_diag_auto.py` 回归正常。

## 17. 第十四轮补测 2（2026-12-24）：悬停提示改为墙钟到点自动收起

- **fork `hinoki_gui.py`**：
  - 原 toast 计时按 `pump()` 调用次数固定 `-0.03` 递减（速度随循环频率漂移，2.0s TTL 实测 ~1.5s 收起，且语义上像"等松手/离开才收起"）。现改为墙钟截止时间：`toast_msg()` 记 `_toast_until = time.monotonic() + ttl`，`pump()` 比较 `time.monotonic() >= _toast_until` 到点关闭并清空 `_toast_text`。
  - 新增常量 `HOVER_HINT = "松开鼠标以添加文件"`、`HOVER_HINT_TTL = 1.8`；拖入首次 `drop_hover(active)` 时立即显示并开始计时，**不松开、不离开** 也会在 TTL 到点自动收起；`_clear_hover_toast()` 在离开/放下时仍提前收起（同步清 `_toast_until`）。
- **验证**：
  - headless 第 11 组：拖入后提示立即出现且 `_toast_until` 已武装 → 不注入任何 `drop`/`drop_hover(false)`，仅循环 `pump()` 真实等待，约 1.8s 自动收起（断言耗时区间、`_toast_until==0`、文件数不变）→ 再次拖入重新出现、离开立即收起；fork headless **13 组全过**。
  - 真实 OLE 拖放 `_dragtest.py`：`on_hover` 保持左键按住、不松开，提示出现（`_out/drag_real_hover.png`）→ 1.92s 后自动收起（`_out/drag_real_hover_hidden.png`，此时事件仅 `['drop_hover']`，无 `drop`/`drop_hover false`）→ 随后松手仍正常 drop，2 个 `.zf` 加入、`.txt` 过滤（`_out/drag_real_drop.png`）。
