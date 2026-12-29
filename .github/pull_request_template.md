## Summary

<!-- What does this PR change and why? Link related issues with "Fixes #123". -->

## Type of change

- [ ] Bug fix
- [ ] New feature or public API change (describe the semver impact below)
- [ ] Documentation
- [ ] CI, release or repository tooling

## Checklist

- [ ] `cargo fmt --check` passes
- [ ] `cargo clippy --no-default-features --all-targets -- -D warnings` passes
- [ ] `cargo clippy --features python --all-targets -- -D warnings` passes (when Python bindings are touched)
- [ ] `cargo test --release --no-default-features` passes
- [ ] Python tests pass (`HINOKI_HEADLESS_ONLY=1 python -m pytest tests_py -q`) when Python bindings are touched; refresh screenshot baselines with `tools/screenshot_diff.py --update` if the visual change is intentional
- [ ] `CHANGELOG.md` is updated under `Unreleased` (unless this is the release PR)
- [ ] User-facing docs (README / rustdoc) are updated
- [ ] Version numbers in `Cargo.toml` are left unchanged (the maintainer bumps them in the release PR)

## Semver and API impact

<!-- Breaking changes to public items? Which release should carry them? -->
