# Security Policy

## Supported versions

Only the latest `0.2.x` release published on crates.io receives security fixes.
Older releases (including all yanked `0.1.x` versions) are not supported.

## Reporting a vulnerability

Please **do not** open a public issue, discussion or pull request for a security
problem. Report it privately through GitHub's private vulnerability reporting:

<https://github.com/Kissshot-2003/hinoki/security/advisories/new>

Include the affected version, the platform, a reproduction or proof of concept, and
the impact you believe it has. You can expect an acknowledgement within 7 days and a
best-effort assessment of severity and a fix timeline after that. Please give the
maintainer a reasonable window to ship a fix before any public disclosure.

## Scope

Hinoki processes untrusted or semi-trusted input in several places; reports about
any of them are in scope:

- `Node` trees, `PatchRequest`s, traces and other JSON loaded through `App`,
  `apply_patch`, the Python bindings or the MCP server;
- image and font files decoded by the renderer (`png`, `cosmic-text`, `swash`);
- the MCP stdio server (`mcp_server.py`) when exposed to an agent;
- the Python extension module (`python` feature).

Vulnerabilities in dependencies should be reported upstream; Dependabot and
`cargo-deny` in CI track them for this repository.

## Hardening in place

- CI runs `cargo-deny` (advisories, licenses, bans, sources) on every push.
- Dependabot monitors Cargo and GitHub Actions dependencies weekly.
- GitHub Actions are pinned to commit SHAs and run with least-privilege `permissions`.
- The crate is published with Trusted Publishing from `release.yml`; no long-lived
  crates.io token is stored in the repository or its secrets.
