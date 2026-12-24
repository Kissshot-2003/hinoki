# Hinoki 评审报告（v0.2.0）

- **日期**：2026-12-24
- **对象**：`Kissshot-2003/hinoki` @ `0.2.0`（`review/p0-hardening` 分支，含 2026-12-23 的 Round 14 之后的安全/协议/工程化整改）
- **方法**：通读 `src/`（约 7k 行 Rust，`renderer` 已拆分为 6 个子模块）与 Python 侧脚本；本机（Windows 11 / Rust 1.100 GNU 工具链 / 8 GB 内存）执行 fmt、clippy、Rust 单测、headless 集成自测、`cargo package`；不包含真实 GPU 窗口、IME、UIA 的人工实测（本机只跑 `HINOKI_HEADLESS_ONLY=1`，相关分组交给 `windows-live` CI job）。
- **数据说明**：凡标注“本机”的数字均为单机实测；性能历史数字（0.42 ms/帧、约 6×、约 egui 的 1/23）来自 2026-12-23 的记录，**未纳入 CI 基准**，请用 `App.bench_build()` 复测。

---

## 0. 摘要

Hinoki 是一个「**单语义树 → 三投影**」的 GUI 框架：同一棵 `Node` 树同时生成 GPU 显示列表、AI 语义树（token 预算 / 差分 / 事务 patch / 确定性回放）和 AccessKit(UIA) 无障碍树；Rust 内核通过 PyO3 暴露给 Python，另有 wasm 运行时与 MCP server。

一句话判断：**架构自洽、差异化极强，2026-12-24 的整改把“原型级”最尖锐的安全与数据契约缺口补上了；当前是“可以给早期用户与外部贡献者看”的 0.2 版本，但离 1.0 还差真实跨平台验证、持久幂等与发布自动化。**

### 评分（10 分制，主观）

| 维度 | 分 | 依据 |
|---|---|---|
| 架构清晰度 | 9 | 单树三投影、统一输入路径、事务化提交；`renderer` 已拆为 `gpu/wndcfg/ime/editkeys/textedit/clipboard` 六个子模块 |
| AI 可操作接口 | 9 | `inspect`/`diff_tree`/`apply_patch`（带 `version` 守卫与 `idempotency_key`）/`trace`/`replay`/`hit_test` + MCP server；密码字段全链路脱敏 |
| 渲染与文本内核 | 8 | 80B Prim、单 draw call SDF uber-quad、亚像素 AA、IME、bidi、AccessKit；跨平台仅编译级验证 |
| 安全与数据契约 | 7.5 | 密码脱敏（事件/IME/trace/diff/AX）、树 id 唯一性、op 上限、insert 重复校验、版本守卫、幂等键；幂等窗口为内存态，重启即失忆 |
| 工程质量 | 7 | `cargo fmt --check` + 两套 `clippy -D warnings` 清零；`renderer.rs` 从 ~3.7k 行降到 ~2k 行；锁中毒仍靠 `.unwrap()` |
| 测试与证据 | 6 | 39 个 Rust 单测、42 组 headless 自测（另有 5 组 live 窗口/IME/UIA）；无 fuzz/property 测试、无 criterion 基准、无跨平台运行期测试 |
| 文档与开源成熟度 | 7 | MIT LICENSE、`pyproject.toml`(maturin)、Cargo 元数据、README 重构、`docs/FEATURES.md`、`cargo package` 通过（23 文件 / 507 KiB）；缺 CHANGELOG、发布 workflow、英文 README |
| **综合（0.2 原型→早期采用）** | **7.6** | 方向与内核都值得投入；下一步是“外部贡献者体验”与“运行期证据面” |

### 相对 2026-12-23 快照的变化

| 旧问题 | 状态 |
|---|---|
| 密码值经 events / IME / trace / diff 泄漏 | 已修复：等长 `•` 掩码 + `diff_tree.redacted` 列表 + `App.secret_value(id)` |
| 无数据契约：重复 id、超大 patch、未知字段静默通过 | 已修复：`validate_tree`、`insert` 重复校验、`MAX_PATCH_OPS=4096`、`PATCH_VERSION=1` 守卫 |
| Patch 无幂等 | 已修复：`idempotency_key` + 256 条 FIFO 窗口；失败不消耗 key |
| MCP 无权限模型 | 改进：`--read-only`、`--screenshot-dir`；仍未做路径白名单之外的沙箱 |
| 无 LICENSE / 打包元数据 / 文档结构 | 已修复：LICENSE、`pyproject.toml`、Cargo 元数据与 `exclude`、README 重写、FEATURES/REVIEW 迁移 `docs/` |
| `renderer.rs` 2700+ 行巨石 | 已拆分：`renderer.rs` ~2.0k 行 + `src/renderer/*.rs` 六个子模块（纯移动，无行为变化） |
| 31 条 clippy 警告 | 已清零，CI 以 `-D warnings` 强制（纯 Rust 与默认 feature 两套） |
| CI 只跑 headless（窗口/IME/UIA 全跳过） | 新增 `windows-live` job：非 PR、push 上 informational、nightly 强制；含截图回归对比 |
| `cargo fmt` 未启用 | 已格式化，CI 检查 |

---

## 1. 结构与规模（本机 `0.2.0`）

| 模块 | 行数（约） | 职责 |
|---|---|---|
| `src/model.rs` | 2.2k | `Node`、`PatchOp`/`PatchEnvelope`、布局、语义树/diff、校验与脱敏、单测（模型层测试最多） |
| `src/display.rs` | 2.4k | DisplayList、图集、shaping 缓存、headless 光栅化 |
| `src/renderer.rs` | 2.0k | `AppState`、提交/幂等协议、输入分发、多窗口事件循环、`render_png`、测试 |
| `src/renderer/gpu.rs` | 0.75k | wgpu 表面/管线/着色器/每帧提交 |
| `src/renderer/editkeys.rs` | 0.42k | `handle_edit_key`、撤销/重做、Tab 遍历 |
| `src/renderer/wndcfg.rs` | 0.25k | `WindowConfig`、无边框拖拽/缩放、窗口属性、图标 |
| `src/renderer/ime.rs` | 0.19k | IME preedit/commit、候选窗光标、密码脱敏 |
| `src/renderer/textedit.rs` | 0.12k | 字形簇/词/行边界与按选区插入删除（纯函数） |
| `src/renderer/clipboard.rs` | 0.08k | 桌面 arboard + 内存兜底；wasm 镜像 |
| `src/access.rs` / `src/python.rs` / `src/lib.rs` | 0.36k / 0.5k / 0.1k | AccessKit 投影 / PyO3 绑定 / crate 入口与 wasm 导出 |
| Python 侧（`hinoki_api.py`、`selftest.py`、`mcp_server.py` 等） | ~2.7k | 声明式构造、组合控件、自测、MCP |
| `tools/screenshot_diff.py` | 0.15k | 截图回归对比（CI 用） |

依赖面克制：`wgpu 30`、`winit 0.30`、`cosmic-text 0.12`、`accesskit 0.25`、`pyo3 0.29 (abi3-py39)`、`arboard`、`png`、`serde`、`unicode-segmentation`、`bytemuck`；`unsafe` 计数为 0。

---

## 2. 本机验证记录（2026-12-24）

| 命令 | 结果 |
|---|---|
| `cargo fmt --all -- --check` | 通过 |
| `cargo clippy --release --no-default-features --lib --tests -- -D warnings` | 通过（0 警告） |
| `cargo clippy --release --lib --tests -- -D warnings` | 通过（0 警告） |
| `cargo test --release --no-default-features --lib` | **39 passed, 0 failed** |
| `HINOKI_HEADLESS_ONLY=1 python -u selftest.py` | **42 组 [PASS]，ALL PASS** |
| `cargo package --list --allow-dirty` / `--no-verify` | 通过：23 文件，507 KiB（压缩 140 KiB） |
| `python tools/screenshot_diff.py`（headless 截图 vs 仓库基线） | 通过：最大差异 `ime_preedit.png` 0.885% 像素 / mean 1.211（阈值 5% / 3.0） |
| 真实窗口 / Win32 IME / UIA / 多窗口 / 增量 AX（5 组） | **未在本机实跑**；交给 `windows-live` CI job 验证 |

本机环境限制（如实记录）：8 GB 内存、GNU 工具链；debug cdylib 链接会触发 `export ordinal too large`，统一用 `--release` 构建；实时窗口默认 WARP。

---

## 3. 仍存在的问题与风险（按优先级）

### P1（建议 0.3 前处理）

1. **幂等窗口不持久**：`idem_seen` 在内存里，进程重启或换一个进程后重放同一个 key 会再次执行；如果 agent 侧在“已提交但未收到响应”时重试并重启了 UI 进程，会重复插入。建议把 key 作为 trace 的一部分或提供 `App.persist_idempotency(path)`。
2. **错误处理与锁约定**：`AppState` 字段全部 `pub`、`renderer` 仍有约百处 `.unwrap()`（多为锁获取）；锁中毒会连锁 panic；锁顺序只靠注释（`dump_tree` 的注释说明了一个反序场景）。建议引入 `parking_lot` 或统一 `lock_or_recover`，并逐步收紧可见性。
3. **跨平台运行期证据不足**：ubuntu/macOS 只有 `cargo check` + 单测；wasm 只有编译级 + 示例页；`windows-live` 依赖 GitHub runner 的桌面会话与字体，nightly 若因环境噪声失败需要人工分辨。建议给 `windows-live` 加 runner 环境探测输出（字体列表、adapter 信息、UIA 断言细节）。
4. **无 fuzz / property 测试**：`apply_ops` 的撤销日志、`diff_nodes_checked`、`semantic_tree` 的密码/掩码不变式适合 proptest；目前只有例子级单测。
5. **依赖表述**：直接依赖全部 `=` 精确锁定且无 `rust-version`；安全补丁升级需要手工改。建议放宽到 `~`/caret 或加 `[workspace.lints]` 与 Dependabot/Renovate。
6. **性能结论未入 CI**：历史“37× / 6× / 约 egui 1/23”仍是单机记录；建议加 criterion 基准与 `bench_build` 对比阈值（哪怕只做趋势告警）。

### P2（体验与发布）

7. **发布流程缺失**：没有 CHANGELOG、git tag / GitHub Release workflow、PyPI（maturin）与 crates.io 发布脚本；`pyproject.toml` 已就绪但未在 CI 验证 `maturin build`。
8. **README 为中文**：面向国际贡献者建议提供英文 README（或双语切换）；`docs/REVIEW.md` 是中文。
9. **`renderer.rs` 仍有 ~2.0k 行**：`AppState`（38 个 `pub` 字段）与多窗口事件循环仍重；后续可把 `AppState`/协议层与事件循环再分。
10. **截图对比的基线来自开发机**：不同字体回退的机器（如 CI runner）可能超出 5%/3.0 默认阈值；脚本已提供 `--update` 刷新基线，若 nightly 频繁噪声需改为“同 job 内与上一次构建对比”或固定字体（`set_sans_font` + 随仓库字体）后再对比。仓库本身不带字体文件，README 也如实说明。
11. **运行时细节**：winit 事件循环退出后不能再开新窗（winit 限制，已文档化）；wasm 只验证到编译 + 示例页。
12. **clippy 误报的模块级 allow**：`display.rs` / `model.rs` 顶部为 `missing_const_for_thread_local` 加了 allow，待 clippy 修复后可移除。

### 已确认做对、值得保留的设计

- 单树三投影与“统一输入路径”（鼠标 / 键盘 / IME / UIA / AI patch / MCP 全部汇入 `commit_patch`/`dispatch_action`）。
- 密码脱敏“默认安全、显式取原值”（`secret_value` 只在 Python/Rust 宿主层，不进 MCP）。
- patch 协议的三个不变量：版本守卫先于执行、失败不消耗幂等 key、掩码保持字符长度所以 replay 后语义视图一致。
- 失败原子回滚用撤销日志而非整树克隆；掩码后的 trace 与 `replay` 可重放。

---

## 4. 路线图建议（0.3 → 1.0）

- **0.3**：persist idempotency / CHANGELOG / 英文 README / `maturin build` 进 CI / proptest 覆盖 patch 回滚与掩码不变式 / criterion 基准。
- **0.5**：收紧 `AppState` 可见性与锁处理；事件循环与协议层再拆一层；`windows-live` 转 blocking；ubuntu 加 Xvfb 窗口 smoke。
- **1.0 门槛**：至少 3 个独立外部应用（其中 1 个非 Windows 实机运行）；公开 API 稳定性承诺（`semver` 检查）；`cargo doc` 无缺文档警告；完整 UIA 屏幕阅读器人工验收记录。

---

## 5. 复现命令（Windows）

```powershell
cargo fmt --all -- --check
cargo clippy --release --no-default-features --lib --tests -- -D warnings
cargo clippy --release --lib --tests -- -D warnings
cargo test --release --no-default-features --lib
cargo build --release; Copy-Item target\release\hinoki.dll hinoki.pyd -Force
$env:HINOKI_HEADLESS_ONLY="1"; python -u selftest.py

# 截图对比（先备份基线再做 headless 渲染）
New-Item -ItemType Directory -Force screenshot-baseline | Out-Null
Copy-Item screenshot.png,ime_preedit.png,scroll_top.png,scroll_bottom.png,selection_initial.png screenshot-baseline
python -u selftest.py
python -u tools/screenshot_diff.py screenshot-baseline . --diff-dir screenshot-diff

# 打包检查
cargo package --list --allow-dirty
cargo package --no-verify --allow-dirty
```

> 历史快照（2026-12-23 的 3.x 自评）已由本文件取代；如需回溯，可在 git 历史中查看旧版 `REVIEW.md`（`git show 3f9f43c:REVIEW.md`）。
