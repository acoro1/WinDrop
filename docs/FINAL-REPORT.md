# WinDrop 1.0.0-rc.1 — final engineering report

Date: 2026-11-15. **A tested local release candidate was produced. The complete
stable-release acceptance criteria are not met; nothing was published.**

## Repository and distribution

| Item | Verified result |
| --- | --- |
| Branch | master |
| Starting commit | f2170ca; working tree initially clean |
| Final implementation commit | 7db72cd694a0b37a1373b25168909be85d9218ca |
| Report/delivery commit | This report is committed after the implementation. Resolve its exact SHA with git log -1 --format=%H -- docs/FINAL-REPORT.md; it cannot contain its own content-dependent SHA. |
| GitHub repository | Unknown: git remote -v returned no configured remotes, checked before and after implementation. URL requested from owner but not supplied during this execution. |
| Authentication / visibility | Not verified: no identified repository; GitHub CLI was not available on PATH. No tokens were searched for or embedded. |
| Push / tag / Release | None. No push was attempted, no release tag created, no GitHub Release published. No visibility changes or force push. |
| Version | 1.0.0-rc.1 in npm, Cargo and Tauri |
| Recovery | Original history preserved in ignored artifacts/before-finalization.bundle; implementation and report are normal commits. |

Local NSIS x64 installer:

- Delivery copy: **artifacts/WinDrop-Setup-x64.exe**.
- Original: src-tauri/target/release/bundle/nsis/WinDrop_1.0.0-rc.1_x64-setup.exe.
- Size: **4,439,921 bytes**. Both copies have the same SHA-256:

~~~text
DFCBD2F07F07B515B2A381744B001F8076B10433DC0F9F4F5A404BB90FC99C31
~~~

Authenticode status: **NotSigned**, verified with Get-AuthenticodeSignature.
Tauri updater signing: **not configured for distribution**, no signed updater
artifact or manifest published. These are separate signing systems.

## Changes and functional evidence

Direct retains QR approval, binary-preserving streaming, SHA-256, history,
safe destination changes, themes, optional previews and existing Native research.
Added browser upload admission/queue, aggregate progress, batch notification,
individual/global cancellation, desktop accept/cancel-pending controls and a
persisted 1–4 concurrency setting. Pending-operation admission increased from
16 to 64 so a 20-file batch is possible. A per-file error/rejection does not
intentionally terminate other jobs; safe resume validates the original prefix.
Offer failures are shown per file, although the aggregate counter covers
successfully created requests rather than failed-to-create requests.

The new authenticated ZIP64 endpoint streams Stored originals through bounded
128 KiB chunks/four-item channel, resolves duplicate/reserved names, includes
SHA256SUMS.txt, checks source hashes and computes the ZIP's own SHA-256. Selecting
the saved ZIP confirms receipt. Interrupted ZIPs restart; ranges remain available
for individual downloads. Windows receipt collisions fail safely, never overwrite.
Desktop aggregate progress covers the current server transfer records; it is
not a durable, independently persisted batch object spanning application restarts.

### Final checks

| Check | Result |
| --- | --- |
| cargo check | Passed |
| cargo test, default features | **35 passed, 0 failed** |
| cargo test with native-experimental | **41 passed, 0 failed** (includes the 35; do not add them together) |
| cargo clippy, all targets/features, -D warnings | Passed |
| cargo fmt --check | Passed |
| TypeScript check and web production build | Passed |
| UI unit tests | **7 passed, 0 failed**, including bounded queues/failure isolation for 2/5/10/20 jobs |
| Independent Rust server + Node batch client | **79 successful checks**: 74 file transfers over TCP/disk (2/5/10/20 each direction), plus 5 security/cancellation checks |
| Rust ZIP parsing tests | 2/5/10/20 originals, empty files, duplicate names and reserved manifest-name collision; passed |
| Real WebView2 UI integration | Passed: theme persistence/system theme, HTTP consent, responsive layout, history, notifications, safe destination change, real 120-second QR expiry and Native preservation |
| Real Direct integration, development and Release | Passed: actual rendered/decoded QR, bidirectional audio, disk hashes, browser upload/rejection/cancellation, saved download verification and MP3 decoding |
| Real Release + Edge batch UI | **20 incoming originals and 20 ZIP-contained outgoing originals**, saved ZIP extraction/disk hashes, manifest, ZIP SHA-256 verification, global progress, individual cancellation and 5-file global cancellation; passed |
| Large-file Release transfer | **2,147,483,665 bytes each direction**, SHA-256 verified against actual disk contents; passed |
| Observed Release Rust memory | PeakWorkingSet64 **39,940,096 bytes** during the large-file session. Excludes WebView2 children; not an exhaustive memory bound or concurrent-large-file benchmark. |
| Embedded Release UI | Passed from http://tauri.localhost/ with Vite URLs blocked; installed version and fail-closed unconfigured updater checked |
| NSIS build | Passed, current-user x64 |
| Actual install/start/uninstall | Passed in a test-owned directory: 6 resources, 2 shortcuts, registry registration, installed application startup without Vite. Uninstall removed that copy; hashes of 3 existing settings/history files and a test received file were preserved. |
| WebView2 first-time bootstrap / interactive wizard | Not exercised; runtime already present; install test used silent mode |
| npm audit | Zero known vulnerabilities reported during execution |
| RustSec, complete lockfile | Still reports crypto-bigint advisory in optional Native; informational maintenance/Linux notices retained |
| RustSec, default Windows graph | No reported vulnerability/unsoundness in resolved graph; rustls-pemfile unmaintained notice remains |
| Licenses | 339 packages inventoried, 599 collected license texts, no missing files; full notices bundled; MPL source availability identified |
| Secret/large-file gate | No matches for the focused private-key/GitHub-token/AWS-key patterns; no staged/tracked file over 5 MiB. This is not an exhaustive secret scan. |
| Generated-client freshness / git diff --check | Passed |

The 41 Rust and 7 UI unit cases are **48 passing unit/test cases**. The 79
independent-process checks and the UI/Release/installation suites are additional
evidence, not another count of unique unit tests. No unresolved final automated
test failure remains among the executed checks. Signed-update scenarios and
physical-device tests below were not run and must not be counted as passed.

Recovered failures during the execution:

- npm/esbuild and registry/network calls needed the environment's approved
  execution permissions; their successful reruns are the recorded checks.
- Application startup reproduced missing updater configuration; corrected and
  both development/Release/installed startup then passed.
- Parallel use of the same Direct UI fixture was refused by its safety guard;
  subsequent UI suites ran sequentially.
- Browser batch test originally counted earlier sessions/clicked before UI
  polling displayed all offers. Scoped to its peer and waited for the 20 visible
  requests, then passed twice, including the later cancellation assertions.
- Release startup initially conflicted with the existing WebView2 development
  profile. A separate test profile resolved it; no production debug/profile
  override is baked into the executable.
- General registry enumeration failed on an unrelated entry; exact WinDrop-key
  checks established there was no existing installation before the install test.

## Security, encryption and updates

See [SECURITY-AUDIT.md](SECURITY-AUDIT.md) for severity, evidence and residual risks.
Tokio's upstream memory-safety advisory was removed with 1.54.1. Owly's affected
crypto-bigint path is excluded from the normal build, preserved behind the
explicit native-experimental feature, and still blocks distribution of that
feature. Disk verification now respects stream admission; stalled readers are
bounded/cancellable. Source handles and destination reparse checks are hardened.
Update admission is atomic with transfer registration; pending files block install.

**HTTP is still plaintext, explicitly opt-in.** Files and sessions can be observed
or altered on a hostile network; SHA-256 is not encryption or authenticated
transport. Trusted-certificate HTTPS works in local explicit-trust/rejection
tests; a physically trusted Safari HTTPS deployment was not established. No
custom cryptography, TLS bypass, trust-root installation or private key bundling.
Local namespace TOCTOU and connection-level DoS remain limitations; this is not
a strong sandbox against a malicious local user or an invulnerability claim.

The official updater is integrated with startup/manual/six-hour checks, query
serialization/throttling, notes, progress, user consent, mandatory signatures,
strictly-newer versions and signed-version binding. Unconfigured checks work;
unconfigured/unauthorized installation is refused. **Distribution activation and
a real signed upgrade remain incomplete.** No key, fake signature or insecure
fallback was used. Private GitHub clients must never contain a PAT.

## Product status and remaining interventions

| Acceptance area | Status |
| --- | --- |
| WinDrop Direct | Operational in real local automated tests; prior single-file physical iPhone success was owner-provided context |
| Multiple files / original audio / SHA-256 | Implemented and tested as described; new physical Safari validation pending |
| Release and installer | Generated, launched, installed and uninstalled in a controlled directory |
| Updater integration | Implemented; signed distribution and real upgrade not verified |
| GitHub synchronization / Release | Blocked by missing existing repository URL and distribution keys; not published |
| WinDrop Native | Preserved experimental research; no verified AWDL TX/IPv6 route or advertised native AirDrop compatibility |

Required owner/distributor actions:

1. Supply the **existing GitHub repository URL**. Verify authentication,
   visibility, remote branch history and permissions before a normal push.
   This task did not create a repository or change visibility.
2. Establish secure custody of a real Tauri private signing key/password and
   public key; configure the protected release environment and HTTPS endpoint.
   Authenticode signing remains a separate distribution decision.
3. Run real signed N → N+1 installation/reopen/preferences tests, current/newer/
   older-version checks, unreachable GitHub, interrupted download, wrong-key and
   modified-package rejection. No simulated result substitutes for these tests.
4. Physically verify the new 20-file and ZIP workflows on iPhone Safari, plus
   desired iPad/Mac/other-browser combinations and trusted HTTPS deployment.
5. Validate first-time WebView2 bootstrap and interactive installer UX; review
   action pins/licenses and any residual risks before stable publication.
6. Apply a Private/subnet-bound installed firewall rule only with explicit
   authorization. Preview/removal tooling is prepared; no rule was changed.
7. Fix the upstream Native crypto advisory before distributing that feature;
   physically establish AWDL transport before claiming native AirDrop support.

## Saved evidence and final environment

Ignored local evidence is retained under artifacts: batch-integration.json,
browser-batch-integration.json, cargo-audit.json, audit-production.json,
release-smoke.json, installed-smoke.json, installation-validation.json, actual
UI screenshots/results and Direct large/standard integration reports. Screenshots
were not published because they may contain local paths. All large generated
transfer files were removed by the test's own cleanup; no personal files deleted.

Only agent-started WinDrop test windows, its development servers and the isolated
headless test browser were closed to retire local debugging. VS Code and unrelated
applications were not closed. **Windows was not shut down, restarted, suspended,
hibernated or logged out.** No firmware, driver, antivirus, firewall, router or
general Windows-security policy was changed. The repository is committed and
recoverable; confirm the final delivery SHA and clean tree using git log/status.
