# Contributing to Hinoki

Thanks for your interest in Hinoki! Bug reports, documentation fixes, tests and
focused pull requests are all welcome. For anything larger than a small fix,
please open an issue first so the design can be agreed on before you write code.

By participating you agree to follow the [Code of Conduct](CODE_OF_CONDUCT.md).
Security issues must **not** be reported in public issues — see [SECURITY.md](SECURITY.md).

## Repository layout

| Path | What it is |
|---|---|
| `src/` | The Rust crate: `model` (node tree), `display` (layout + display list), `renderer` (wgpu), `access` (AccessKit projection), `app` (high-level `App`), `build` (node builders), `python` (PyO3 bindings, `python` feature) |
| `tests/rust_api.rs` | Integration tests that only use the public Rust API |
| `hinoki_api.py`, `mcp_server.py`, `demo*.py` | Python-side builder, MCP stdio server and demos |
| `tests_py/`, `tools/screenshot_diff.py`, `pytest.ini` | pytest suite (incl. screenshot baselines and performance budget) and screenshot-diff CLI |
| `docs/tutorial.md`, `docs/tutorial.zh-CN.md` | Full 15-chapter tutorial (English primary, Chinese); `README.md` is the concise project landing page |
| `examples/` | `native`, `counter`, `todo` (pure Rust) and `device_probe` |
| `web/` | `wasm32-unknown-unknown` sample page and build scripts |
| `.github/workflows/` | `ci.yml` (gates) and `release.yml` (tag-driven release) |

## Prerequisites

- **Rust**: the crate's MSRV is declared as `rust-version` in `Cargo.toml`
  (currently **1.90**). Stable is recommended for development.
- **Python 3.9+** (CI uses 3.12) and `pillow` only if you work on the Python bindings.
- Desktop builds use `wgpu`; on Linux the X11/Wayland and Vulkan development
  packages required by `winit`/`wgpu` must be installed.

## Build and test

| What | Command |
|---|---|
| Format check | `cargo fmt --check` |
| Lint (pure Rust) | `cargo clippy --no-default-features --all-targets -- -D warnings` |
| Lint (Python feature) | `cargo clippy --features python --all-targets -- -D warnings` |
| Unit + integration tests (incl. proptest properties) | `cargo test --release --no-default-features` |
| Fuzz the JSON patch entry point (nightly, optional) | `cargo install cargo-fuzz && cargo +nightly fuzz run apply_patch_json` (from the repo root; seeds live in `fuzz/corpus/`, crashes in `fuzz/artifacts/`) |
| Examples | `cargo build --release --example native --example counter --example todo` |
| Headless todo flow | `HINOKI_HEADLESS=1 cargo run --release --example todo` |
| Docs | `cargo doc --no-deps --no-default-features` |
| wasm compile check | `rustup target add wasm32-unknown-unknown && cargo check --target wasm32-unknown-unknown --no-default-features` |
| Supply chain (advisories / licenses / bans / sources) | `cargo install cargo-deny && cargo deny check` |
| Public API semver (against the latest crates.io release) | `cargo install cargo-semver-checks --locked --version 0.52.0 && cargo semver-checks` (requires Rust 1.93+) |

### Python bindings

The Python module is the `hinoki` cdylib built with the `python` feature:

```powershell
cargo build --release --features python
Copy-Item target\release\hinoki.dll hinoki.pyd   # hinoki.so / hinoki.dylib on Linux / macOS
python -m pip install pillow pytest
$env:HINOKI_HEADLESS_ONLY = "1"; python -m pytest tests_py -q   # headless subset (what CI runs)
python -m pytest tests_py -q                                    # full suite, incl. live window/Win32 IME/UIA tests
```

- Tests live in `tests_py/` (pytest; `pytest.ini` sets `testpaths`). Real-window,
  Win32 IME and UIA tests are marked `live` and skipped when `HINOKI_HEADLESS_ONLY`
  is set; run them locally on Windows (`-m live`) when touching the renderer,
  window layer, IME or accessibility code.
- The cross-platform real-window smoke is
  `test_live_window_smoke_draws_and_reacts` in `tests_py/test_live_window.py`
  (GPU adapter reported, first frame drawn, redraw after two patches, clean stop,
  tolerant of extra frames). CI's `window-smoke` job runs it under Xvfb + Mesa
  software rendering on Linux (`LIBGL_ALWAYS_SOFTWARE=1`, after installing the
  maturin-built wheel). The Linux leg runs `tools/linux_atspi_smoke.sh` inside
  `dbus-run-session`: it starts `at-spi-bus-launcher` + `at-spi2-registryd`,
  forces `org.a11y.Status.IsEnabled=false` (verified by reading it back), runs
  the pytest smoke and then
  `HINOKI_ATSPI_SMOKE=1 cargo run --release --example window_smoke`, flipping
  `IsEnabled` through a `false -> true` transition five seconds after launch
  (AccessKit only reacts to property changes observed while it is listening).
  The example requires AccessKit's Linux AT-SPI adapter (`accesskit_unix` +
  `async-io` features of `accesskit_winit`) to answer `InitialTreeRequested`
  (`ax_active()` becomes true, the tree is pushed: `ax_update_stats()` shows
  `nodes >= 3` and `sent_total > nodes`, and activation survives a patch). On
  failure the script dumps the current property value, the `dbus-monitor`
  capture of `/org/a11y/bus`, the accessibility bus address and the running
  AT-SPI processes. Locally on Linux:
  `xvfb-run -a python -m pytest tests_py/test_live_window.py -q -k live_window_smoke -s`,
  and with the accessibility bridge:
  `xvfb-run -a dbus-run-session -- bash tools/linux_atspi_smoke.sh`.
- **macOS note**: AppKit only allows the winit event loop on the process main
  thread, so `App::start()` (worker-thread loop) is not supported on macOS. Use
  the blocking `App::run()` from `main` there. The `window-smoke` macOS leg
  therefore runs `cargo run --release --locked --example window_smoke`, which
  drives `App::run()` on the main thread while a helper thread applies patches
  and calls `stop()` once frames and redraws are observed. The hosted macOS
  runner usually keeps the window occluded, so AppKit may not deliver another
  frame after the first; there the post-patch redraw wait is best-effort (the
  adapter, first frame, primitive count, patches and clean exit are still
  asserted), while Linux requires the redraws.
- `tests_py/test_screenshots.py` renders the canonical screenshots into
  `HINOKI_SHOT_DIR` (default: pytest temp dir) and compares them with the committed
  baselines in the repository root (`screenshot.png`, `ime_preedit.png`,
  `scroll_top.png`, `scroll_bottom.png`, `selection_initial.png`). Thresholds:
  pixel delta > 16 counts as changed, at most 5% changed pixels and mean channel
  delta <= 3. After an intentional visual change, render into a directory and run
  `python tools/screenshot_diff.py . <dir> --update` to refresh the baselines.
- `tests_py/test_perf.py` enforces the `App.bench_build` budget (prints
  `[perf] ... ms/build`; budget = `MAX_MS_PER_BUILD` in that file). Tighten it only
  with measurements from a CI run.
- `hinoki.__version__` is injected from `Cargo.toml` at compile time; never
  hard-code the version in Python files. `mcp_server.py` reads it from the module.

### Python wheel (maturin)

`pyproject.toml` configures maturin to build an installable wheel containing the
compiled `hinoki` extension module (abi3, CPython >= 3.9), `hinoki_api.py` and
`mcp_server.py` at the wheel root, and the `hinoki-mcp` console script. The wheel
version is read from `Cargo.toml` (single source of truth).

```bash
python -m pip install maturin
maturin build --release --locked --out dist
python -m pip install --force-reinstall dist/hinoki-*.whl
python -c "import hinoki, hinoki_api, mcp_server; print(hinoki.__version__)"
```

CI's `wheel` job builds a wheel on Windows, Ubuntu and macOS (Intel), installs it
outside the source tree and smoke-tests the installed package (metadata version
matches `hinoki.__version__`, modules and console script resolve from
`site-packages`, tree/patch/dump/`render_png` work); the wheels are uploaded as
build artifacts. Publishing to PyPI is not configured yet.

## Continuous integration

Every push to `main` and every pull request runs `ci.yml`:

- `windows` — fmt, clippy (both feature sets), unit + integration tests, examples,
  headless todo flow, docs (both feature sets), Python extension build, the headless
  pytest suite (`tests_py/`), screenshot baseline diff and the performance budget.
- `cross-platform-check` — `cargo check` + tests on Ubuntu and `macos-15-intel`
  (the arm64 `macos-latest` label is avoided on purpose; see the comment in `ci.yml`),
  plus the `wasm32-unknown-unknown` compile check on Ubuntu.
- `msrv` — `cargo check --locked` with the `rust-version` toolchain, pure Rust and
  `python` feature. Bump `rust-version` in `Cargo.toml` and the job together, and
  say so in `CHANGELOG.md`.
- `supply-chain` — `cargo-deny` with [`deny.toml`](deny.toml).
- `coverage` — `cargo llvm-cov` over the pure-Rust test suite with a line-coverage
  ratchet. Raise the threshold as coverage improves; never lower it to make a PR pass.
- `wheel` — builds the Python wheel with maturin on Windows, Ubuntu and macOS
  (Intel), smoke-tests the installed wheel outside the source tree and uploads it
  as a build artifact.
- `window-smoke` — real window through the GPU path on Ubuntu (Xvfb + Mesa software
  GL/Vulkan) and `macos-15-intel` (Metal), running the tolerant live smoke test.
- `wasm-e2e` — builds the wasm bundle (`wasm32-unknown-unknown` + wasm-bindgen CLI
  0.2.130) and runs `web/e2e.py` in headless Chromium with WebGPU on SwiftShader
  (renders pixels, mouse click → patch loop, direct patch, AccessKit projection).

### Browser (wasm) end-to-end

`web/e2e.py` serves `web/` locally and drives `index.html` with Playwright's
headless Chromium. `web/app.js` exposes `window.hinokiTest` (`dumpTree`, `axTree`,
`events`, `applyPatch`, `setTree`) for the test. To run it locally on Linux:

```bash
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.130      # or download the release binary
cargo build --release --locked --target wasm32-unknown-unknown --no-default-features
wasm-bindgen target/wasm32-unknown-unknown/release/hinoki.wasm \
    --target web --out-dir web/pkg --out-name hinoki
python -m pip install pillow playwright && python -m playwright install --with-deps chromium
python web/e2e.py
```

On failure the script writes `web/e2e-screenshot.png` and `web/e2e-log.txt` (CI
uploads both). The browser demo needs WebGPU; headless Chromium uses SwiftShader
with `--enable-unsafe-webgpu --use-webgpu-adapter=swiftshader
--enable-features=Vulkan --use-angle=vulkan --use-vulkan=swiftshader
--disable-vulkan-surface --enable-unsafe-swiftshader`.

Browsers have no system font directory, so `web/app.js` fetches
`web/fonts/Roboto-Regular.ttf` and registers it through the `hinoki_load_font`
wasm export before calling `hinoki_start` (without any font cosmic-text panics
with "no default font found"). The bundled Roboto covers Latin text; register a
CJK font the same way to render Chinese/Japanese/Korean glyphs.

All GitHub Actions are pinned to commit SHAs. Dependabot (`.github/dependabot.yml`)
opens weekly grouped PRs for Cargo and Actions updates; let CI validate them.

## Pull requests

- Branch from `main` and keep the change focused; unrelated refactors belong in a
  separate PR.
- Fill in the pull-request template, including the semver/API impact section.
- Add tests for behaviour changes. Bug fixes should come with a regression test.
- Update `CHANGELOG.md` under `## Unreleased` for user-visible changes.
- Do **not** bump the version or edit existing `CHANGELOG.md` release sections in a
  feature/fix PR; releases are prepared separately.
- Commits: short imperative subject, optionally prefixed with `feat:`, `fix:`,
  `docs:`, `test:`, `ci:`, `chore:`.
- CI must be green. The `main` branch is protected: linear history, no force pushes
  or deletions, and the CI jobs above are required on pull requests.

## Versioning and public API

- Hinoki follows SemVer. While the major version is `0.x`, a **minor** bump may
  contain breaking changes and a **patch** bump contains only fixes and additions.
- The public API is what the crate root and `hinoki::prelude` export: `App`,
  `Node` and its builders, `PatchRequest`/`PatchOp`/`TextSpan`, `WindowConfig`/
  `WindowIcon`, the color helpers, and the low-level host hooks `AppState`,
  `run_loop` and `default_tree`. All other modules are private — keep new
  internals `pub(crate)`. Breaking changes to public items must be listed in
  `CHANGELOG.md`.
- CI enforces this with the `semver` job (`cargo-semver-checks`, pinned version,
  default features): it compares the crate against the latest non-prerelease
  version on crates.io that is not newer than `Cargo.toml` (the previous release
  before a release is published, the current release afterwards). A breaking
  change without the required version bump fails the gate; additions always pass.
  Run it locally with `cargo semver-checks` (see the table above).

## Releasing (maintainers)

Releases are driven by a version tag; the `Release` workflow does the rest.

1. Make sure `main` is green, then prepare the release PR:
   - rename `## Unreleased` in `CHANGELOG.md` to `## x.y.z — YYYY-MM-DD` (and
     leave a fresh empty `## Unreleased` section above it);
   - bump `version` in `Cargo.toml` (and `Cargo.lock`, e.g. via `cargo check`);
   - update the "current version" lines in `README.md`, `README.zh-CN.md`,
     `SECURITY.md`, `docs/tutorial*.md`, the issue-template placeholder and the
     doc example in `src/lib.rs`;
   - the `semver` job re-checks the public API against the previous release once
     the new version is in `Cargo.toml` (breaking changes must match the bump).
2. Merge the release PR and wait for CI on `main` to pass.
3. Tag the release commit and push the tag:

   ```bash
   git tag vX.Y.Z
   git push origin vX.Y.Z
   ```

4. `.github/workflows/release.yml` then:
   - verifies that the tag equals `v` + `Cargo.toml`'s `version` and that
     `CHANGELOG.md` has a `## X.Y.Z ` section;
   - publishes the crate with `cargo publish --locked` using **crates.io Trusted
     Publishing** (OIDC, no long-lived crates.io token). One-time setup on
     crates.io → *Trusted Publishing*: repository `Kissshot-2003/hinoki`, workflow
     `release.yml`, environment `crates-io`;
   - creates the GitHub Release with generated notes.
5. Verify the crates.io page and the docs.rs build afterwards.
