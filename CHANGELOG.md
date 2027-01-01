# Changelog

> **发布状态**：0.1.0 / 0.1.1 / 0.1.2 曾发布到 crates.io，因整体尚不完善已于 2026-12-24 全部撤回（yank）
> 并删除对应 Release/标签；同日完成一轮完善后发布 `v0.2.0`。0.2.0 之后又落地了窗口图标的矢量渲染、
> Windows 硬件适配器默认优先与流式布局修复，于 2026-12-25 作为 **0.2.1** 发布到 crates.io（GitHub Release `v0.2.1`）。
> 同日稍后发布 **0.2.2**：`README.md` 改为英文主版本（GitHub 与 crates.io 展示），中文原版保留为 `README.zh-CN.md`。
> 2026-12-29 发布 **0.2.3**：crates.io 描述更新为纯 Rust 优先定位，并同步 CI 加固与陈旧分支清理（详见下方 0.2.3 条目）。
> 2026-12-30 发布 **0.3.0**：1.0 前的一次次版本发布，包含两项破坏性变更（收敛公共 API 边界、以结构化 `Error` 取代 `Result<T, String>`），并落地 SemVer 门禁、proptest/fuzz、真实窗口与 Linux AT-SPI 冒烟、`cargo-deny` 与覆盖率门禁（详见下方 0.3.0 条目）。

## Unreleased

### 分发：manylinux / arm64 wheel、sdist 与发布附件

- **可复用 wheel 工作流**：新增 `.github/workflows/wheels.yml`（`workflow_call`），构建 sdist 与 5 类 wheel：Windows x64、Linux x86_64/aarch64（`manylinux_2_28`，容器构建）、macOS x86_64/arm64（在 `macos-15-intel` 上交叉编译 arm64）。宿主架构 wheel 在源码树外安装并按原方式冒烟（`site-packages` 导入、元数据版本、`hinoki-mcp` 入口、建树/补丁/`render_png`）；交叉编译的 aarch64/arm64 wheel 校验平台 tag、`hinoki.abi3.so` 扩展、`hinoki_api.py`/`mcp_server.py` 与 `METADATA`；sdist 校验包含 `Cargo.toml`/`Cargo.lock`/`pyproject.toml`/`src/lib.rs` 等构建所需文件。
- **CI**：`ci.yml` 的 `wheel` job 改为调用该可复用工作流（artifact 名 `wheels-<platform>`）；其余 job 不变。
- **Release**：`release.yml` 在发布 crate 后调用 `wheels.yml` 构建 sdist + wheel，并在创建 GitHub Release 时作为附件上传（`actions/download-artifact` 固定到 v8.0.2 提交 SHA）；需要等校验、crate 发布和 wheel 构建全部成功才创建 Release。
- **发布解耦**：`github-release` 不再依赖 `publish-pypi`，只等待 `verify`、`publish-crate` 与 `wheels`；PyPI 发布失败只让 `publish-pypi` job 自身报错，不再阻塞 GitHub Release 及其 sdist/wheel 附件，之后可用 `workflow_dispatch` 单独重试 PyPI 上传。
- **手动补传**：新增 `.github/workflows/dist.yml`（`workflow_dispatch`，输入已存在的 tag），基于该 tag 重建 sdist + wheel 并 `gh release upload --clobber` 到对应 GitHub Release，用于给旧 release（例如 `v0.3.0`）补传或替换附件。
- **PyPI 发行包名**：PyPI 上的 `hinoki` 已被其他项目占用，发行包改名为 **`hinoki-gui`**（`pyproject.toml` 的 `[project].name`；import 模块名保持 `hinoki`，`[tool.maturin] module-name = "hinoki"` 不变）。wheel/sdist 文件名归一化为 `hinoki_gui-*`，wheel `METADATA` 与 sdist `PKG-INFO` 的 `Name` 为 `hinoki-gui`；`wheels.yml` 的宿主冒烟、交叉编译检查与 sdist 检查全部改为按新发行包名校验。
- **PyPI Trusted Publishing**：`release.yml` 新增 `publish-pypi` job（environment `pypi`、`id-token: write`，固定 `pypa/gh-action-pypi-publish` v1.14.3 提交 SHA），在 `wheels` 构建完成后校验 5 个 wheel 与 sdist 的名称/元数据/版本与 tag 一致，再上传 PyPI；`github-release` 改为依赖 `publish-crate`、`publish-pypi` 与 `wheels` 全部成功后才创建。`release.yml` 同时支持 `workflow_dispatch`（输入 `tag` 与可选 `ref`），用于只对已有版本执行「校验 → 构建 → 发布 PyPI」（不重复发布 crate、不重建 GitHub Release），便于首次接入或重试（例如从 `main` 发布改名后的 0.3.0 包）。
- **仓库环境**：新增 `pypi` deployment environment（与 `crates-io` 并列）；PyPI 侧需一次性配置 Trusted Publisher：项目 `hinoki-gui`、Owner `Kissshot-2003`、仓库 `hinoki`、workflow `release.yml`、environment `pypi`。
- **文档**：README（中英）Python 安装改为 `pip install hinoki-gui`（保留 maturin 源码构建），更新平台矩阵与「尚未完成」清单；`CONTRIBUTING.md` 更新包名/构建命令、PyPI Trusted Publishing 说明、CI 列表、发布步骤、手动补传（`dist.yml` 支持可选 `ref`）与 PyPI-only 重跑方式；同时把 README 里写死的 CI job 数量改为不计数描述。

## 0.3.0 — 2026-12-30

本次发布是 1.0 前的一次**次版本**更新。升级前请先看以下要点：

- **公共 API 收敛（破坏性）**：`access` / `app` / `build` / `display` / `model` / `renderer` 模块改为私有，稳定入口只保留 crate 根与 `prelude` 导出；`AppState` 字段不再是公开字段，改用 `AppState::set_tree(node)`。迁移对照见「公共 API 收敛」小节。
- **统一错误类型（破坏性）**：`App` 的 17 个可失败方法由 `Result<T, String>` 改为 `Result<T, hinoki::Error>`；`Error` 为 `#[non_exhaustive]`，实现 `Display` / `std::error::Error`，`source()` 暴露底层 IO / JSON 错误。迁移见「统一错误类型」小节。
- **MSRV 1.90**：`Cargo.toml` 声明 `rust-version = "1.90"`，CI `msrv` job 用 1.90 验证纯 Rust 与 `python` feature；edition 仍为 2021。
- **SemVer 门禁**：CI 新增 `semver` job（`cargo-semver-checks`），以 crates.io 最新正式版为基线检查公开 Rust API；0.x 期间破坏性变更必须伴随次版本号提升，补丁版本只允许修复与新增。
- **质量与平台**：pytest / 截图回归 / 性能预算进入 CI，proptest 属性测试与 cargo-fuzz 目标（并修复了补丁事务回滚缺陷），maturin wheel 三平台构建，Linux（Xvfb + Mesa）与 macOS（Metal）真实窗口冒烟，wasm 浏览器端到端测试，以及 Linux AT-SPI 无障碍适配器与真实桥接冒烟。

### 工程与发布基线

- **版本号单一来源**：Python 模块 `hinoki` 新增 `__version__`（编译期取自 `Cargo.toml` 的 `CARGO_PKG_VERSION`），`mcp_server.py` 的 `serverInfo.version` 改为读取它，修复此前停留在 `0.2.1` 的漂移。
- **MSRV**：`Cargo.toml` 声明 `rust-version = "1.90"`（`Cargo.lock` 中依赖的最高 MSRV 来自 `ordered-float 5.5.1`）；CI 新增 `msrv` job，用 1.90 执行 `cargo check --locked`（纯 Rust 与 `python` feature）。
- **供应链与安全门禁**：新增 `deny.toml` 与 CI `supply-chain` job（cargo-deny：advisories / licenses / bans / sources）；新增 Dependabot 配置，每周分组更新 Cargo 与 GitHub Actions 依赖；所有 actions 固定到提交 SHA。
- **依赖安全修复**：`cargo-deny` 门禁发现 `serde_json 1.0.149` 受 RUSTSEC-2026-0649 / RUSTSEC-2026-0650 / RUSTSEC-2026-0659 影响，已把依赖下限提升到 `1.0.157` 并更新 `Cargo.lock`（`cargo update -p serde_json --precise 1.0.157`）。
- **覆盖率门禁**：CI 新增 `coverage` job（`cargo llvm-cov`，纯 Rust 测试）；首次实测行覆盖率约 57.7%，门禁先设为 55% 作为只升不降的棘轮。
- **CI 其它**：`workflow_dispatch` 可手动触发；纯 Rust 的 `cargo check` / 单测 / wasm 检查改用 `--locked`；Windows job 增加 `cargo doc --features python` 文档构建检查。
- **发布自动化**：新增 `.github/workflows/release.yml`。推送 `vX.Y.Z` 标签后自动校验「标签 = `Cargo.toml` 版本 = CHANGELOG 条目」，通过 crates.io Trusted Publishing（OIDC 短期令牌，取代个人令牌手工发布）发布 crate，并创建带自动生成说明的 GitHub Release。首次使用前需在 crates.io 配置 Trusted Publisher（仓库 `Kissshot-2003/hinoki`、workflow `release.yml`、环境 `crates-io`），详见 `CONTRIBUTING.md`。
- **仓库治理**：新增 `CONTRIBUTING.md`、`SECURITY.md`、`CODE_OF_CONDUCT.md`、Issue 表单（bug / feature）、PR 模板与 `CODEOWNERS`；`README.md` / `README.zh-CN.md` 增加 CI 状态徽章。
- 仅仓库维护用的新文件（`CONTRIBUTING.md`、`SECURITY.md`、`CODE_OF_CONDUCT.md`、`deny.toml`）已加入 `Cargo.toml` 的 `exclude`，不会进入 crates.io 包。

### 公共 API 收敛（破坏性变更）

- 内部模块（`access`、`app`、`build`、`display`、`model`、`renderer`）改为私有；稳定 API 仅通过 crate 根与 `prelude` 导出：`App`、`Node` 及其链式构造器、`PatchOp`、`PatchRequest`、`TextSpan`、`WindowConfig`、`hex_color`、`rgba`，以及低层宿主入口 `AppState`、`run_loop`、`default_tree`、`WindowIcon`。
- `AppState` 的字段由 `pub` 收窄为 `pub(crate)`；需要用低层状态整树替换的宿主改用新增的 `AppState::set_tree(node)`（`examples/native.rs` 已同步）。
- 迁移对照：`hinoki::model::{default_tree, layout}` 改为 `hinoki::default_tree`（`layout` 不再对外导出，`run_loop` 会自动布局）；`hinoki::renderer::{run_loop, AppState, WindowConfig, WindowIcon}` 改为从 crate 根导入；`hinoki::model::{Node, PatchRequest, PatchOp, TextSpan}` 改为从 crate 根或 `prelude` 导入；其余 `model` / `display` / `renderer` / `access` 内部辅助函数不再属于对外契约。

### 统一错误类型（破坏性变更）

- 新增公开类型 `hinoki::Error`（`#[non_exhaustive]`，实现 `Display` 与 `std::error::Error`，`source()` 暴露底层 IO / JSON 错误），取代此前各方法返回的 `Result<T, String>`。变体：`InvalidInput(String)`、`Patch(String)`、`Io { path: Option<PathBuf>, source: std::io::Error }`、`Json { context: &'static str, source: serde_json::Error }`、`Resource(String)`、`Window(String)`。
- `App` 的 17 个可失败方法改为返回 `Result<T, Error>`：`apply_patch`、`apply_patch_json`、`simulate_ime`、`simulate_ax_action`、`set_selection`、`scroll_to`、`scroll_by`、`ensure_visible`、`render_png`、`load_font`、`animate`、`animate_with`、`set_window_size`、`set_window_icon`、`window_action`、`start_trace`、`replay`。`Error` 从 crate 根导出；错误消息仍由 `Display` 提供，`source()` 可接入 `anyhow` / `thiserror` 等错误链。
- 迁移：把 `Result<T, String>` 类型标注改为 `Result<T, hinoki::Error>`；需要字符串时用 `err.to_string()`。
- 新增集成测试 `fallible_methods_return_structured_errors`，覆盖 `Patch`（含事务回滚）/ `Json` / `InvalidInput` / `Io` 四类错误与 `source()` 链。

### 健壮性测试

- 新增 dev-dependency `proptest`（仅测试构建使用，不进入发布包）与 `tests/patch_props.rs` 属性测试（仅用公开 API）：
  - `rejected_patch_rolls_back_the_tree`：随机树 × 随机操作序列，失败的补丁必须让树逐字节保持不变，成功的补丁必须仍可序列化与 `dump_tree`；
  - `patch_json_matches_typed_patch`：同一 `PatchRequest` 走类型化 API 与 JSON API 的结果（Ok/Err 与最终树）必须一致；
  - `arbitrary_json_is_rejected_safely`：任意字符串输入 `apply_patch_json` 不 panic，拒绝时不改动树；
  - `node_json_roundtrip`：随机 `Node` 树的 JSON 往返不变。
- 新增 `fuzz/`（cargo-fuzz）fuzz 目标 `apply_patch_json`，对 AI/MCP 输入的 JSON 补丁路径做覆盖率引导模糊测试：`cargo +nightly fuzz run apply_patch_json`；`fuzz/` 已从发布包排除。
- **修复事务回滚缺陷**（由 `rejected_patch_rolls_back_the_tree` 发现）：`insert` 的新节点与已有节点同 `id`（尤其是作为同名父节点的子节点）并随后遇到失败操作时，旧回滚按 `id` 删除「第一个匹配节点」，会误删原节点。现在 `insert` / `remove` 的回滚改为按从根出发的子索引路径记录与恢复，重复 `id` 下也能精确回滚；新增回归测试 `rollback_restores_subtree_when_inserted_node_reuses_an_id`。删除不再使用的内部辅助函数 `remove_child`、`parent_id_of`、`remove_child_at`。

### Python 测试迁移到 pytest、截图回归与性能预算

- **pytest 套件**：原 1000+ 行的单体脚本 `selftest.py` 与 `test_hinoki_regressions.py` 迁移为 `tests_py/` 下的 pytest 用例（`pytest.ini` 配置 `testpaths`），覆盖语义树/token 预算/diff 闭环/原子回滚/控件与事件队列、轨迹回放、MCP stdio 往返、控件与主题、弹簧动画、Tab 焦点与键盘操作、IME/UTF-8 选区钳制、多行编辑/选区/剪贴板/撤销重做/AX 文本动作、RTL、自动换行高度、滚动容器/虚拟化/弹层、彩色 emoji/图片/sparkline/密码框/富文本/子像素抗锯齿等像素检查、AccessKit 投影与动作路径、9 项 P0/P1 回归。真实窗口、Win32 IME 与 UIA 用例带 `live` 标记，`HINOKI_HEADLESS_ONLY=1` 时自动跳过；旧的 `selftest.py`、`test_hinoki_regressions.py` 已删除。
- **截图回归进 CI**：`tests_py/test_screenshots.py` 按与原自测完全相同的状态 headless 重新生成 `screenshot.png`、`ime_preedit.png`、`scroll_top.png`、`scroll_bottom.png`、`selection_initial.png`（输出到 `HINOKI_SHOT_DIR`，不再覆盖仓库文件），并与仓库根部的基准图逐像素对比：通道差 > 16 记为变化像素，超过 5% 或平均通道差 > 3 即失败，失败时把放大的差异图与并排对比图写入 `screenshot-diff/`。新增 `tools/screenshot_diff.py`（CI 日志汇总表 + `--update` 刷新基准），CI 失败时上传 `screenshot-diff/` 与 `build/shots/` 工件。
- **性能预算进 CI**：`tests_py/test_perf.py` 对 `App.bench_build`（960×640，5 次取均值）设每帧显示列表构建耗时上限并打印 `[perf] … ms/build`，另加「50 次只读 `dump_tree`/`hit_test` 不触发重排」的不变量测试。GitHub `windows-latest` 实测约 0.03 ms/build（run #50），预算设为 2 ms/build（约 70 倍余量，用于拦住数量级回退）。
- **CI / 文档**：Windows job 安装 `pytest`，设置 `HINOKI_SHOT_DIR=build/shots`，运行 `python -m pytest tests_py -q -s` 与 `tools/screenshot_diff.py`（两者是独立步骤，避免 PowerShell 下后一条命令的成功退出码掩盖 pytest 失败；`-s` 让 `[perf]` 实测行出现在 CI 日志）；当前 headless 结果：52 passed / 4 skipped（`live` 标记），5 张截图全部在容差内；`run.bat selftest` 改为运行 pytest；

### Python wheel（maturin）

- 新增 `pyproject.toml`（`build-backend = "maturin"`，`requires = ["maturin>=1.7,<2.0"]`）：版本动态取自 `Cargo.toml`；`[tool.maturin]` 启用 `python` feature、`module-name = "hinoki"`、顶层扩展布局（`extension-layout = "top-level"`），并把仓库根部的 `hinoki_api.py`、`mcp_server.py` 以顶层模块打进 wheel/sdist；注册控制台脚本 `hinoki-mcp = mcp_server:main`；`requires-python = ">=3.9"`，无额外运行时依赖（仅测试/示例需要 Pillow）。
- CI 新增 `wheel` job（`windows-latest`、`ubuntu-latest`、`macos-15-intel` 矩阵；`PyO3/maturin-action@v1.51.0` 固定 SHA，`maturin v1.17.3`）：执行 `maturin build --release --locked --out dist`（Linux 使用原生 wheel，不启用 manylinux 容器），随后在源码树之外 `pip install dist/*.whl` 做冒烟测试——`hinoki.__version__` 与 metadata 版本一致、`hinoki` / `hinoki_api` / `mcp_server` 均从 `site-packages` 导入、`hinoki-mcp` 入口点已注册、建树/补丁/dump/`render_png` 正常；wheel 以 `wheel-<os>` 工件上传。
- 文档：`CONTRIBUTING.md` 增加「Python wheel（maturin）」章节与本地构建命令，`README.md` / `README.zh-CN.md` 测试矩阵补充 `maturin build` 一行。PyPI 发布尚未接入（后续可配置 PyPI Trusted Publishing 与 tag 触发）。

### 真实窗口冒烟与 wasm 端到端（P1-5）

- **真实窗口冒烟**：`tests_py/test_live_window.py` 新增 `test_live_window_smoke_draws_and_reacts`（带 `live` 标记）：等待 GPU 适配器就绪、记录 `adapter_info()`、首帧绘制（`draw_count ≥ 1`、`prim_count > 20`）、两次补丁各触发新帧、`stop()` 后干净退出；对额外帧宽容，适合 Xvfb/软件渲染环境。
- CI 新增 `window-smoke` job（`ubuntu-latest` + `macos-15-intel` 矩阵，`HINOKI_DEBUG=1`）：Linux 安装 `xvfb`、Mesa DRI/EGL/GLES、`mesa-vulkan-drivers`（lavapipe）并以 `LIBGL_ALWAYS_SOFTWARE=1` 在 `xvfb-run` 下运行；macOS 直接用 Metal 运行。构建 Python 扩展后仅执行该 smoke 用例并打印 `[window-smoke] adapter: … | prims: … | draws: a -> b -> c`。
- **浏览器 wasm 端到端**：`web/app.js` 暴露 `window.hinokiTest`（`dumpTree / axTree / stats / events / applyPatch / setTree`，均包装现有的 wasm 导出）供自动化测试使用；新增 `web/e2e.py`（Playwright + 无头 Chromium，WebGPU on SwiftShader）：校验页面启动且 canvas 尺寸有效、通过 wasm `hinoki_stats()` 确认 WebGPU 后端确实提交了帧（draws ≥ 1、prims > 20；`canvas.toDataURL()` 可用时再核对蓝色 “+1” 按钮像素，headless SwiftShader 下合成截图/快照可能为空白，此时以帧统计为准）、用鼠标点击 “+1” 按钮经 `requestAnimationFrame` 轮询产生 `set_label` 补丁更新 `count` 标签、直接 `applyPatch` 将 `title` 改为 `wasm e2e ok`、`axTree()` 含预期节点；失败时写出 `web/e2e-screenshot.png` 与 `web/e2e-log.txt`。为此在 wasm 端新增 `hinoki_stats()` 导出（draws / prims / layouts / running / adapter）。
- CI 新增 `wasm-e2e` job（`ubuntu-latest`）：安装 `wasm32-unknown-unknown` 目标与 `wasm-bindgen` CLI 0.2.130 官方 Linux 预编译包，`cargo build --release --locked --target wasm32-unknown-unknown --no-default-features` + `wasm-bindgen --target web --out-dir web/pkg`，安装 Playwright Chromium 后运行 `python -u web/e2e.py`，失败时上传日志与截图工件。
- **wasm 运行时时间修复**：`std::time::Instant/SystemTime` 在 `wasm32-unknown-unknown` 上运行即 panic（`time not implemented on this platform`），浏览器 demo 首次启动便崩溃。引入 `web-time = "1.1"`（原生平台直接重导出 `std::time`，wasm 上用 `Performance.now()` / `Date.now()`），`renderer.rs` 的帧间隔、点击计时与 trace 时间戳改用 `web_time::{Instant, SystemTime, UNIX_EPOCH}`。同时加入仅 wasm32 的 `console_error_panic_hook` 并在 `hinoki_start` 调用 `set_once()`，让浏览器端 panic 输出可读消息而不是 `RuntimeError: unreachable`。`web/e2e.py` 在加载应用前探测 `navigator.gpu` / `requestAdapter()` 并记录到日志。
- **macOS 真实窗口支持（主线程事件循环）**：winit 在 macOS 上要求事件循环位于进程主线程，原先 `run_loop` 也在工作线程创建事件循环，导致 `App::run()` / `examples/window_smoke.rs` 在 macOS 上 panic。现在 `renderer::run_loop` 在 macOS 上直接在调用线程（主线程）驱动事件循环；`App::run()` 可在 macOS 主线程使用。`App::start()`（工作线程事件循环）在 macOS 上仍不受支持，已在文档注释中注明，macOS 请使用 `App::run()`。
- **wasm canvas 挂载**：winit web 默认 `append: false`，创建的 `<canvas>` 不会插入页面（页面里根本没有 canvas）。`window_attributes` 在 `wasm32` 上调用 `WindowAttributesExtWebSys::with_append(true)`，让 canvas 自动挂到 `<body>`。
- **WGSL 兼容 WebGPU**：Chromium/Dawn/Tint 校验 `fs` 中位于非一致控制流（按 varying 的 `kind` 分支）里的 `textureSample` 时报错 `'textureSample' must only be called from uniform control flow`，导致渲染管线创建失败、画布不出图。着色器中 7 处 `textureSample(tex, samp, uv)` 改为 `textureSampleLevel(tex, samp, uv, 0.0)`（显式 LOD 0，不受一致性约束，原生后端输出不变）。
- **wasm 字体注册**：浏览器没有系统字体目录，cosmic-text 在零字体时 shaping 直接 panic（`no default font found`）。新增 wasm 导出 `hinoki_load_font(bytes)` 把字体字节注册进 `AppState.fonts`；`web/app.js` 在启动前 `fetch("./fonts/Roboto-Regular.ttf")`（Apache-2.0，附带 `web/fonts/LICENSE.txt`）并调用它。内置 Roboto 覆盖拉丁字符，中文等 CJK 字符需按同样方式注册 CJK 字体；`web/e2e.py` 的 Chromium 参数增加 `--use-webgpu-adapter=swiftshader`，探测中对 `requestAdapter()` 重试以避开 SwiftShader 适配器偶发返回 null。
- **真实窗口冒烟 CI 实现**：Linux leg 用 maturin 构建并安装 wheel（macOS 上 `cargo build --features python` 因 PyO3 扩展模块需要 `-undefined dynamic_lookup` 会链接失败，maturin 会传该参数），再在 Xvfb + Mesa 软件渲染下跑 pytest live smoke（run #54 已通过，断言补丁后重绘）；macOS leg 运行 `cargo run --release --locked --example window_smoke`（主线程 `App::run()`，辅助线程施加两次补丁并 `stop()`）。macOS 托管 runner 上窗口通常不可见/被遮挡，AppKit 首帧后可能不再派发 `RedrawRequested`，因此 macOS 上补丁后的重绘等待为 best-effort（仍断言 GPU 适配器、首帧、图元数量、补丁成功与干净退出），Linux 仍严格要求补丁后重绘。
- 文档：`README.md` / `README.zh-CN.md` 的功能列表、平台说明、浏览器 wasm 章节、路线图与测试矩阵更新（wasm 从「编译级验证」改为「构建 + headless Chromium 端到端」）；`CONTRIBUTING.md` 增加 `window-smoke` / `wasm-e2e` job 说明、macOS 主线程说明与「Browser (wasm) end-to-end」本地运行步骤；`.gitignore` 忽略 e2e 产物；`Cargo.toml` 排除 `/web/e2e.py`。`Cargo.toml` 的 `exclude` 更新（排除 `tests_py/`、`tools/`、`pytest.ini`，移除已删除的 `selftest.py`）；`README.md` / `README.zh-CN.md` 的安装验证、项目结构、测试矩阵与 `CONTRIBUTING.md` 的 Python 测试说明同步更新。

### 无障碍扩展：Linux AT-SPI（P2）

- **启用 Linux AT-SPI 适配器**：`accesskit_winit` 此前关闭默认特性、只开了 `rwh_06`，因此 Linux 上没有任何无障碍适配器。现在启用 `accesskit_unix` + `async-io` 特性（Windows UIA 与 macOS NSAccessibility 适配器原本已随目标平台编入）；`Cargo.lock` 新增 `accesskit_unix`、`accesskit_atspi_common`、`atspi`、`zbus` 等约 49 个依赖，均为既有许可证白名单内的宽松许可，MSRV 仍为 1.90（最高仍来自 `ordered-float 5.5.1`）。
- **文档与 rustdoc**：`docs/tutorial.md` / `docs/tutorial.zh-CN.md` 的无障碍章节与平台表、crate/模块/`App` 的公开文档注释从「AccessKit → Windows UIA」更新为 UIA / AT-SPI / NSAccessibility 三平台表述，并补充 Linux 激活条件与 `accesskit_unix` feature 说明。
- **窗口事件转发给 AccessKit**：`WindowUnit::handle_window_event` 在处理每个 winit 窗口事件前调用 `accesskit_winit::Adapter::process_event`，使移动/缩放/焦点事件同步到无障碍适配器（此前完全未调用，AT-SPI 窗口边界与焦点状态停留在默认值）。
- **真实 AT-SPI 冒烟**：新增 `tools/linux_atspi_smoke.sh`，在 `xvfb-run` + `dbus-run-session` 中启动 `at-spi-bus-launcher` 与 `at-spi2-registryd`，运行 pytest live 窗口冒烟与 Rust `examples/window_smoke.rs`。`accesskit_unix` 只在观察到 `org.a11y.Status.IsEnabled` **属性变化**时激活适配器（且只在值真正改变时才发信号），所以脚本先把 `IsEnabled` 写为 `false` 并用 `Properties.Get` 读回确认；示例启动后 5 秒，若属性已为 `true` 先翻回 `false`，再写入 `true`，保证监听建立后必有一次 `false -> true` 信号（run #63/#64 的失败即源于启动前已为 `true` 或写 `true` 未产生变化）。`window_smoke` 在 `HINOKI_ATSPI_SMOKE=1` 时额外断言：AccessKit 应答 `InitialTreeRequested`（`ax_active()` 在 15 秒内变为 `true`）、`ax_update_stats()` 显示整棵树已推送且补丁带来增量更新（`nodes >= 3` 且 `sent_total > nodes`）、施加补丁后仍保持激活。脚本全部使用 `dbus-send --print-reply` 并配合 `dbus-monitor` 捕获 `/org/a11y/bus` 的 `PropertiesChanged`；失败时输出 `IsEnabled` 当前值、捕获到的信号、无障碍总线地址、相关进程与 service 文件。CI 的 `window-smoke (ubuntu-latest)` 安装 `at-spi2-core dbus dbus-x11` 并改用该脚本。

### 文档产品化（P2 起步）

- `README.md` / `README.zh-CN.md` 精简为项目门面：定位一句话、三投影表、能力概览、Rust 与 Python 的最小可运行示例、文档索引、质量与 CI 摘要、平台验证矩阵、项目状态与已知限制、许可证；文档与文件链接统一使用绝对 GitHub 地址，在 crates.io 页面上也能正常打开。
- 原 1400+ 行的 15 章教程移至 `docs/tutorial.md`（英文主版本）与 `docs/tutorial.zh-CN.md`（中文），相对链接（`screenshot.png`、`CHANGELOG.md`、`LICENSE`）改为 `../` 前缀，顶部语言切换增加返回 README 的链接。
- `CONTRIBUTING.md` 项目结构表补充 `docs/` 教程条目。

### 发布与 SemVer 门禁

- **版本与发布**：`Cargo.toml` / `Cargo.lock` 升至 `0.3.0`；CHANGELOG 定稿并打标签 `v0.3.0`，由 `release.yml` 经 crates.io Trusted Publishing 发布 crate 并创建 GitHub Release。
- **SemVer 门禁**：CI 新增 `semver` job（ubuntu-latest），运行 `obi1kenobi/cargo-semver-checks-action`（v2.10，固定提交 SHA）并锁定 `cargo-semver-checks 0.52.0`，只检查默认特性（纯 Rust）的公开 API。基线为 crates.io 上不大于当前版本的最新正式版：0.3.0 发布前是 0.2.3（0.2 → 0.3 在 Cargo 规则下属于 major 级变更，本次两项破坏性改动因此通过），发布后是 0.3.0；之后版本号不变时破坏/删除公开项会直接失败。`semver` 已加入 `main` 分支保护的必需检查。
- **版本引用同步**：`README.md` / `README.zh-CN.md` 当前版本说明、`SECURITY.md` 支持版本线（`0.3.x`）、Issue 模板占位符（`0.3.0`）、`docs/tutorial*.md` 版本提示与依赖示例（`hinoki = "0.3"`）、crate 文档示例同步到 0.3.0；`CONTRIBUTING.md` 补充 semver 门禁说明与本地命令。

## 0.2.3 — 2026-12-29

### 元数据与发布

- **crates.io 描述**：`Cargo.toml` 的 `description` 从旧的「Python declarative API」定位改为
  `Rust-native wgpu GUI core with a declarative node tree, AI semantic tree and AccessKit accessibility (Python bindings optional)`，
  与 README 的「纯 Rust 优先、Python 绑定可选」一致；crates.io 描述只在发布时从 `Cargo.toml` 读取、不可单独修改，因此以 0.2.3 补丁版本发布。
- 同步更新 `README.md` / `README.zh-CN.md` 中的当前版本号。

### CI 与仓库维护

- **CI**：macOS 检查从 `macos-latest`（arm64 容量不足，run #28/#29 排队 15 分钟后被取消）改为同档免费的 `macos-15-intel`；
  新增 `permissions: contents: read`、job 级 `timeout-minutes: 30` 与 PR 并发取消（run #30 起三平台全绿）。
- **分支清理**：删除已完全落后的 `rust-library-api` 与陈旧的 `review/p0-hardening`；后者未合入的 4 个提交保留在标签 `archive/review-p0-hardening`。

## 0.2.2 — 2026-12-25

### 文档

- **英文 README**：`README.md` 改为英文主版本（crates.io 与 GitHub 首页展示），中文原版保留为 `README.zh-CN.md`，两个版本顶部互相提供语言切换链接；
- 更新 README 中的版本号与依赖说明（0.2.2 已发布，0.1.x 已撤回）。

## 0.2.1 — 2026-12-25

### 窗口层

- **WindowControls 矢量图标**：最小化/最大化-还原/关闭不再用 Unicode 字形 `─ □ ×`（随字体回退出现大小、粗细与基线漂移），
  改为内置 SDF 矢量图标（`Node.icon = "min" | "max" | "restore" | "close"`），精确居中于按钮且与字体无关；
  `label` 保留为可访问名称（最小化/最大化/还原/关闭），工具提示不变。
- **按钮分隔与悬停**：`gap=2` 分隔按钮命中区、`inset` 在标题栏内上下留白、`radius=6` 圆角；悬停叠加块按底色明暗自适应
  （旧实现白色 7% 在浅色标题栏几乎不可见），并新增节点属性 `hover_bg` / `hover_fg`；关闭按钮悬停为红底白图标
  （`close_hover_bg="#E81123"`、`close_hover_fg="#FFFFFF"`）。

### 修复与性能（自 0.2.0 发布）

- overlay 节点不再参与流式布局（行 flex gap、换行自然高度、列间距、grid 单元格）；
- `render_png` 直接布局活树，`dump_tree` / `inspect` / 渲染像素共享同一视口与 bounds；
- 点击事件携带 `count`（单击/双击/三击），补丁 `click` 可指定 `count`；
- 新增 `padding_x` / `padding_y` 轴内边距（回退到 `padding`），Rust builder 同步提供；
- Windows 默认优先 GL 硬件适配器（不再强制 WARP 软件回退），浅色主题下悬停反馈可见；FileDialog 最多渲染 300 行并提示截断。
- 集成测试 `rust_api` 的点击事件断言补齐 `count` 字段（修复 CI 三平台失败）；`mcp_server.py` 协议版本号同步 0.2.1。

## 0.2.0 — 2026-12-24

在 0.1.2 基础上继续完善后重新发布：

### 修复

- **Linux CI 编译失败**：`ab_glyph` 0.2.32 与 `owned_ttf_parser` 0.25.3 不兼容（`PreParsedSubtables.face` 已私有），
  导致 Wayland 依赖链 `winit → sctk-adwaita → ab_glyph` 在 Linux 上编译失败；升级 `ab_glyph` 到 0.2.33 修复。
- **MCP stdio 中文损坏**：`mcp_server.py` 在 Windows 非 UTF-8 代码页（cp1252/cp936）下读取 UTF-8 输入会产生 surrogate
  并触发 `UnicodeEncodeError`；现强制 stdin/stdout 为 UTF-8，协议版本号同步为 0.2.0。

### Rust API（与 Python `App` 能力对齐）

- 新增：`set_selection` / `selection_state`、`scroll_to` / `scroll_by` / `ensure_visible`、
  `simulate_ime` / `ime_state`、`simulate_ax_action` / `ax_active` / `ax_update_stats`、
  `window_config`、`start_trace` / `stop_trace` / `replay`、`bench_build`。

### 测试与示例

- 新增 `tests/rust_api.rs`：9 个下游视角集成测试（仅用公开 API），覆盖语义/AX 投影、事件与补丁回滚、
  选区/键盘/IME/AX 动作、滚动裁剪与命中、动画、窗口配置、headless PNG、trace 回放与 bench。
- 新增 `examples/todo.rs`：完整纯 Rust 待办应用（输入 + Enter 提交、复选框、删除、清空、`cull` 滚动列表），
  `HINOKI_HEADLESS=1` 时脚本驱动同一事件路径并渲染 `todo_headless*.png`。
- CI：新增 `cargo clippy -D warnings`（纯 Rust / `python`）与 `cargo fmt --check` 门禁、todo 示例无窗口脚本步骤。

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
