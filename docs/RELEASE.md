# Release procedure and gates

Current candidate: 1.0.0-rc.1. This execution started at clean master c3f3530.
Repository: https://github.com/acoro1/WinDrop (private; created with owner authorization).
artifacts/before-finalization.bundle preserves the original Git history.
Do not change visibility without permission or force-push.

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

npm run build -- --ci --bundles nsis embeds the generated web resources and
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
Upload installer, SHA256SUMS, updater artifacts/signatures/manifest and notices
as Release assets, never normal Git history. Verify links/downloads. Private
distribution must not rely on tokens embedded in clients. Never publish stable
with unresolved critical/high findings. No missing-key release may claim updates.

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

The manual signing job is disabled until WINDROP_RELEASE_SIGNING_ENABLED is true
and its API preflight finds enforced environment reviewers. GitHub rejected
required reviewers for the current private-repository billing plan (422). The
created release environment currently has no enforced approval protection and
contains no uploaded distribution secrets. Do not enable signing or add keys
until the environment/account supports real protection or an approved isolated
signing runner/vault is configured. No subscription was purchased.
