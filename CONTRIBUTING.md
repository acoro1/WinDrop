# Contributing

Discuss substantial changes in an issue in [acoro1/WinDrop](https://github.com/acoro1/WinDrop)
if you have repository access. Keep changes focused and preserve Direct and the
explicitly experimental Native functionality. Security reports follow [SECURITY.md](SECURITY.md).

Use Node.js 22, Rust stable, Visual Studio C++ Build Tools, Windows SDK and WebView2.
Run the checks in [README.md](README.md) and [docs/RELEASE.md](docs/RELEASE.md).
Include regressions for reproduced defects, real-socket tests for networking
changes and original-byte/hash assertions for transfers. Distinguish automated
Chromium tests from physical Safari tests. Never commit received files, local
diagnostics, build products, private keys, passwords or tokens.

Keep dependency locks and third-party notices current with
`node scripts/license-inventory.mjs`; review upstream licenses before importing
code. Own-code contributions use the project's existing MIT license, while
third-party code retains its license. Do not incorporate GPL reference code
under an MIT-only claim. Do not redistribute Npcap without separate permission.
