# Release procedure and gates

The [source and evaluation releases](https://github.com/acoro1/WinDrop/releases)
are public. [The current report](FINAL-REPORT.md) records the verified artifact
hashes, the working installation and the remaining acceptance checks.

## Validation

Run README checks plus npm audit --json, cargo audit, node
scripts/audit-production.mjs, default-feature cargo test, generated-client
freshness (node scripts/build-direct.mjs --check) and git diff --check.

Keep the complete RustSec report, including optional Native dependencies.
audit-production.mjs separately checks the actual default-feature Windows graph,
failing on vulnerabilities/unsoundness in shipped dependencies. Do not globally
ignore advisories. Native remains undistributable while crypto-bigint is affected.
Review informational maintenance notices and missing/nonstandard licenses.

The feature-gated loopback fixture tests 2/5/10/20 files in both directions in
independent Rust/Node processes over real TCP and disk. Rust tests parse streamed
ZIP contents. UI unit tests are separate from real WebView tests.

For real WebView2 tests, enable a single dev session with the environment value
WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS containing --remote-debugging-port=9223
--remote-debugging-address=127.0.0.1. Never expose CDP to the LAN or ship it.
Run npm run test:ui:integration and npm run test:direct. Browser integration
additionally requires a separate localhost browser test target on 9224. Tests
must use owned files and restore settings. These are Chromium, not Safari tests.

Before publication physically test Safari batch/ZIP transfers, originals, empty
and duplicate names, cancellation, reconnection and SHA-256. Measure memory under
large concurrent transfers. Complete clean install, uninstall and real signed
N → N+1 upgrade/reopen/preference-retention tests in a controlled Windows account/VM.

## Build and sign

npm run build -- --ci --bundles nsis remaps local Rust source paths, embeds the generated web resources and
outputs the installer under src-tauri/target/release/bundle/nsis. Old installers
are not evidence for the candidate. Record exact hash and commit. Normal builds
exclude native-experimental and integration-harness. Include full dependency
notices/licenses as bundle resources. Npcap and GPL OWL code are not bundled.

Follow [UPDATES.md](UPDATES.md). No fake keys, signatures or manifests. Private
keys belong only in secure external storage/protected CI, never in Git or logs.
The manual release workflow uses a protected release environment and creates a
draft for review; incomplete releases must never become public automatically.

## Existing GitHub repository

For acoro1/WinDrop, verify owner/name, authentication, visibility, branch
protection and remote history. Fetch before a normal push; preserve others' work.
Review staged secrets, .gitignore, licenses and large files. Verify the remote
branch SHA after pushing. Publish tags/Releases only once all gates pass.
Upload installer, SHA256SUMS, signed updater assets when configured, and notices
as Release assets. Verify anonymous downloads and check that build paths and
diagnostic data are absent from candidate artifacts. Stable publication
requires explicit approval and passed distribution checks.

## Repeatable production and installer verification

After the Release build, run `powershell -NoProfile -File scripts/validate-production.ps1 -Large`.
This starts only owned WinDrop/Edge test processes with separate browser profiles
and loopback debugging. It refuses to run alongside an existing WinDrop process;
settings are restored by the individual suites. Backend settings still belong
to the current Windows user; this is not a separate Windows account or VM.
It tests real QR expiry, UI, original audio, >2 GiB transfers and 20-file browser
batches/ZIP. Physical Safari is separate.

Copy the NSIS output to `artifacts/WinDrop-Setup-x64.exe`, then run
`powershell -NoProfile -File scripts/installer-smoke.ps1`. It refuses existing
WinDrop registrations/shortcuts, installs to a unique owned directory, validates
resources and installed startup with Vite blocked, uninstalls, and checks original
settings/history and a received-file sentinel. WebView2 is already installed, so
fresh bootstrap and interactive wizard testing remain manual acceptance items.

The draft updater job requires WINDROP_RELEASE_SIGNING_ENABLED, enforced
environment reviewers, recoverable signing-key custody and a validated public
A → B upgrade. The independently gated SignPath job prepares a review artifact
after provider approval. [Signing policy](SIGNING.md) and
[public update validation](UPDATE-DISTRIBUTION.md) describe their prerequisites.
