# rc.2 security follow-up — 2026-11-17

The earlier rc.1 audit follows unchanged below. No new runtime dependency was added and the original MIT/third-party attribution files are preserved.

- Automatic recommendations require a physical adapter, RFC1918 IPv4 and an already-Private Windows profile. Default routes are preferred; Wi-Fi is not required when Ethernet shares the LAN. No claim of mobile reachability follows from this heuristic.
- A consent-gated helper obtains its executable from current_exe and listener from backend state. Elevation executes fixed embedded code, not a writable script file. It rechecks listener ownership, current profile and private subnet, creates an exact executable/interface/address/port Private inbound TCP rule, blocks edge traversal, and never edits existing rules. Consent refusal is tested without mutations. A real UAC grant, cancellation and policy-denial scenario still require manual testing.
- Windows network inspection is read-only. Missing or inaccessible policy is not evidence of firewall acceptance. No rules, profiles, router mappings, firewall state or trust stores were changed by engineering tests.
- HTTP consent is remembered only for the selected private network identity/address/adapter. Local storage is a per-user preference, not a secret vault or network authentication. It can be revoked by disabling automatic connection or clearing application preferences. A compromised local user session remains outside this boundary.
- Network loss hides stale invitations and surfaces a warning. Unfinished transfers defer migration. QR replacement uses a new random token and retains TTL, one-use validation, session cookies and Windows approval.
- The signed updater keeps its HTTPS/signature gates and transfer installation lock. Disabled automatic remote checks still allow local configuration inspection. No keys, signatures or trust claims were fabricated.
- --isolated-validation creates a new temporary backend profile for explicitly requested diagnostic launches. It adds no IPC bypass and uses the same Release networking/authentication code. Normal launches use the original persistent profile.
- Existing CSP, Tauri permissions, path validation, no-clobber writes, quotas, rate limits and SHA-256 are retained. Ordinary logs are technical source text, not translated protocol data. This is a bounded engineering review, not a penetration-test certificate.

# Security audit — 1.0.0-rc.1

Scope: local source, Rust HTTP/TLS sockets and disk tests, Tauri/WebView2,
TypeScript clients, dependency locks, build scripts, NSIS configuration,
updater integration and proposed GitHub workflows. This is an engineering
review with bounded regression tests, not a penetration-test certification.
No third-party systems were attacked. No firewall/Defender/policy changes,
drivers or trust roots were installed. No distribution private key was created. The follow-up audit on 2026-11-16
is recorded below; prior execution evidence remains distinguished.

## Architecture and trust boundaries

Direct binds one explicitly chosen local IPv4. An interface/subnet check is
an additional boundary, never authentication. A 256-bit OS-random QR token
expires after 120 seconds and is consumed on pairing. A separate random
HttpOnly/SameSite=Strict cookie is hashed in memory, bound to the peer IP,
expires after approval and can be revoked. Windows approval is required.
Stopping Direct revokes sessions; inactive transfers/sessions are cleaned up.
The short comparison code is not an authenticated key exchange over HTTP.

Host must equal the configured literal authority, Origin must match if present,
cross-site fetches are refused, and mutations need X-WinDrop. No CORS wildcard
is enabled. CSP forbids frames, objects and external scripts; names/notes use
textContent. The QR token is in the fragment and removed from browser history.
Request logs omit query strings, cookies and bodies. Tokens never persist.

Only the locally loaded main Tauri window has core/dialog capability. The
Safari client is a separate HTTP application, without a remote capability or
filesystem/shell/updater plugin permissions. Custom IPC commands are reviewed
local-UI entry points; filesystem paths come from explicit desktop selections.
Fixed process invocations pass arguments without interpolating browser input.

Uploads use Windows-safe single-component names, desktop approval, free-space
reservation, a private temporary file and final no-clobber persistence. Blocks
and disk bytes are independently hashed. Offsets prevent replayed blocks from
being appended twice. Sources stay open with writes/deletes denied on Windows.
No preview conversion is performed. ZIP uses the maintained zip crate in Stored
mode, ZIP64, 128 KiB reads and a four-item channel; its manifest holds original
SHA-256 values and its own streamed bytes are hashed for saved-ZIP verification.

## Findings, treatment and limits of evidence

| ID | Severity / type | Evidence and treatment |
| --- | --- | --- |
| DEP-01 | High, upstream memory-safety advisory | RustSec RUSTSEC-2026-0384 / CVE-2026-115567 identified Tokio 1.54.0 in the initial dependency graph. Updated only Tokio to patched 1.54.1. The later audit no longer reports it; all socket/runtime tests pass. No local memory-corruption exploit was attempted. |
| DEP-02 | High conservative release blocker for Native; upstream crypto timing advisory | RUSTSEC-2026-0387 affects crypto-bigint 0.5.5 via Owly → p256. Preserved Native TLS behind native-experimental; normal Windows graph contains no crypto-bigint. Full audit still reports it. Do not distribute experimental-feature builds until upstream is fixed. No claim of demonstrated secret recovery. |
| RES-01 | Medium, authenticated resource-exhaustion risk from code review | Final disk verification previously bypassed stream admission. It now needs the same semaphore before entering the blocking worker. Regression exhausts permits and observes HTTP 429 without moving the file into verifying; retry succeeds after permits return. Baseline exploit was not separately executed. |
| RES-02 | Medium, stalled-reader cancellation risk from code review | Unbounded blocking_send could retain a stream/worker when a peer stopped consuming. Individual and ZIP writers now select cancellation and a 30-second send deadline. Real-socket regression holds an unread 32 MiB response, cancels it and obtains all permits within two seconds. |
| FS-01 | Medium, local namespace-race hardening; not a demonstrated remote exploit | Sources use OPEN_REPARSE_POINT and validate the opened handle. Destinations/ancestors reject symlinks/junction/reparse attributes at configuration, start, acceptance and commit. No-clobber race tests preserve the first file. These checks do not provide a fully handle-relative sandbox against a hostile local user changing directory ancestors between checks. |
| APP-01 | Reliability defect, reproduced on application startup | Official updater registration without a configuration object caused startup panic. Added explicit disabled configuration (empty key/endpoints); application opens, reports unconfigured and refuses installation. No signature verification bypass was introduced. |
| UPD-01 | Downgrade defense, preventive configuration | Strictly-newer SemVer comparator plus requireSignedVersion=true bind signed artifact version to the advertised version. Real signed upgrade/adversarial-package tests are pending. New CLI signatures must include the version trusted comment. |

No critical remotely exploitable vulnerability was reproduced in Direct.
This is not proof none exists. Code-review risks above are distinguished from
confirmed upstream advisories and reproduced functional defects.

## Regression evidence

Rust tests cover unauthorized access, forged/expired/revoked sessions, consumed
invitations, approval/rejection, cross-device transfer IDs, malicious Host and
Origin, filename traversal/ADS/reserved names, no-clobber races, corrupt/replayed
blocks, verified resume, cancellation, empty files, ranges, disconnects, storage
limits, operation admission, streaming, TLS trust rejection and explicit trust.
Additional cases cover 2/5/10/20-file ZIPs, duplicate/reserved ZIP names, final
verification admission, stalled-reader cancellation and update/offer exclusion.

Independent Rust-server/Node-client processes verify 74 bidirectional file
transfers across 2/5/10/20-file batches, SHA-256 and actual disk bytes, plus five
authorization/Host/Origin/cancellation checks. Host manipulation uses node:http
explicitly because fetch may normalize Host. Real WebView2/Edge integration
tests cover the generated QR, saved originals, upload/rejection/cancellation,
audio decoder, themes, notifications and actual invitation expiry. They do not
establish physical Safari compatibility. See FINAL-REPORT for final counts.

## Dependencies, licenses and build pipeline

The full RustSec report retains the Native advisory and Linux-only glib
unsoundness notice. Default Windows metadata excludes both. The informational
rustls-pemfile unmaintained notice remains through axum-server; it is not a
confirmed vulnerability. proc-macro-error is outside the Windows graph. No
advisory was globally ignored. audit-production.mjs fails on vulnerability or
unsoundness in the resolved Windows default graph, including build/test tooling.
npm audit reported zero known vulnerabilities during this execution.

DEPENDENCIES.json inventories 339 Rust/direct-NPM packages. License generation
collected 599 texts with no missing files, deduplicating identical texts while
retaining notices. Nine missing packaged notices were recovered from upstream
revisions or Mozilla; provenance is committed. MIT/Apache/BSD/ISC/Zlib/Unicode
and other notices are retained. MPL-covered dependencies remain unmodified and
their exact-version source downloads are identified in the bundled notices.
This inventory is not a legal opinion or a complete binary SBOM.

Owly is pinned to MIT revision 6f2e8ea99aed0687558d78a1dd49154ab3a5fa76. GPL OWL
reference code is not copied/linked. Npcap is optional and not redistributed.
Actions have minimal permissions; signing secrets appear only in the manual
protected release job, not PR validation. It creates a draft. Actions are now pinned to immutable commits resolved from upstream refs on
2026-11-16. Actual GitHub run status is recorded in FINAL-REPORT.md.

## Residual risks and unverified areas

- **HTTP interception/modification remains high impact** on a hostile LAN.
  HTTP is explicitly opt-in, with prominent warnings. QR and SHA-256 cannot
  authenticate the downloaded HTTP JavaScript. Use trusted HTTPS for sensitive
  data. No home-grown cryptography or certificate-check bypass was added.
- HTTPS is supported with a caller-provided, already-trusted certificate; local
  TLS tests do not establish a trusted Safari deployment. Web Crypto needs a
  secure context, so it is not a solution for untrusted HTTP-delivered code.
- Request admission is 32, stream admission is configurable 1–4, metadata has
  caps and uploads use 4 MiB blocks. This is not a general connection-level DoS
  firewall. An on-subnet attacker can consume sockets, request bodies or quotas;
  no exhaustive sustained-flood or system-wide memory/disk exhaustion was run.
- Destination checks are path based. A malicious local account controlling
  destination ancestors or application data is outside a strong sandbox claim.
  Incomplete-file cleanup after forced process termination needs further work;
  normal cancellation/disconnection cleanup is tested.
- Signed-package corruption/wrong-key/download-interruption and real N → N+1
  tests are pending. No signed distribution or stable publication is approved.
- A current-user NSIS install/uninstall and installed-app startup were tested in
  a test-owned directory, with preferences and a received sentinel preserved.
  First-time WebView2 bootstrap, interactive wizard, signed upgrade and installed
  firewall rule application remain unverified. Authenticode is absent.
- Physical Safari batch/ZIP and Native AWDL radio transfers remain unverified.

## Primary references

- [Official Tauri updater and signing](https://v2.tauri.app/plugin/updater/)
- [Updater implementation](https://github.com/tauri-apps/plugins-workspace/tree/v2/plugins/updater)
- [Tokio advisory fix](https://github.com/tokio-rs/tokio/pull/8692)
- [RustCrypto advisory fix](https://github.com/RustCrypto/crypto-bigint/pull/1365)
- [Web Crypto secure-context requirement](https://developer.mozilla.org/en-US/docs/Web/API/Crypto/subtle)
- [Apple: ZIP files on iPhone/iPad](https://support.apple.com/en-gb/102532)
- [Apple: Safari downloads](https://support.apple.com/guide/iphone/find-your-downloaded-files-on-iphone-iphc9cd7266c/ios)

Apple documents file downloads and ZIP extraction, but does not guarantee a
web application's automatic multi-download flow. This implementation uses one
explicit ZIP download; its physical Safari behavior still requires testing.

## Follow-up audit: 2026-11-16

**UPD-02 ? Medium, HTTPS policy bypass through redirect, reproduced and fixed.**
The official plugin used a default reqwest client that followed HTTPS-to-HTTP
redirects. Checking only the initial endpoint and advertised package URL did
not enforce HTTPS for every hop. The local real-socket regression starts a TLS
server trusted only by that test client, redirects to a loopback HTTP server
and proves the old behavior reaches plaintext. Its rejection assertion failed
before the fix. Both plugin clients now use `https_only(true)` through
`configure_client`; the patched test passes and no second plaintext request
reaches the fixture. Mandatory package signatures were never disabled, so
this is not a demonstrated signature bypass or code-execution exploit. The
updater is still disabled for distribution. Plugin minor version is constrained
because the client customization API exposes its reqwest dependency.

The repeated default Windows audit reports no vulnerable or unsound package
in the resolved graph. The complete lockfile still reports Native-only
RUSTSEC-2026-0387; rustls-pemfile remains an unmaintained informational notice.
No advisory was suppressed. npm audit reports zero findings. The current audit
database revision/count are retained in ignored artifacts/cargo-audit.json.

Release-profile independent-process tests now additionally cancel a partially
written file while two other uploads finish with exact disk bytes, cancel one
stalled download while a second 32 MiB download completes with SHA-256, reject
duplicate blocks, validate resume prefixes and existing-name protection, and
check temporary cleanup. Mixed extensions include WAV, MP3, FLAC, MP4, JPG,
PDF and unknown binary; these generated buffers verify opaque-byte transport,
not media decoding. The separate real WAV/MP3 suite exercises media handling.

The main MIT license is unchanged. Rechecked 339 inventoried packages and 599
license texts with no missing files; the pinned Owly root LICENSE was also
retrieved from upstream and is MIT. No GPL/AGPL declaration appears in the
Windows inventory, and no GPL OWL source was identified in project sources.
This remains a scoped provenance review, not a legal certification.

The focused secret scan covered the working tree and 235 historical Git blobs
before publication, with no matching private-key/token patterns or blobs over
5 MiB. It is not exhaustive. No private signing material was generated or uploaded.
The new GitHub repository is private. Required environment reviewers were
rejected by the account plan, so the signing job is disabled. Private vulnerability
reporting could not be enabled (404); SECURITY.md documents the available private
collaborator reporting route without inventing a contact address.

## Build and test infrastructure corrections

The first GitHub run failed the generated-client freshness gate because Windows
checkout converted tracked text to CRLF. A controlled CRLF fixture reproduced
the failure; generation/checks now normalize line endings, and .gitattributes
requests LF for text. A fresh dependency install matched the lockfile.

A repeated local browser suite stalled when a prior media/download tab was
reused. The owned test process was inspected, its original settings recovered
and restored exactly, and only that test process/browser were retired. The
runner now starts a separate Edge process/profile for batches, and raw CDP
requests have a 30-second deadline. This is a harness failure, not a passed
second run. The corrected rerun status is recorded in FINAL-REPORT.md.

## REL-01: receipt publication race, reproduced and corrected

Hosted run 43918327647 passed the normal Rust suite but failed the repeated
original-file roundtrip test under native-experimental: download verification
returned HTTP 400 before the stream worker published awaiting_verification.
A deterministic real-HTTP regression holds the only blocking worker, downloads
a zero-byte file and immediately verifies its hash. It failed on the old code.
The handler now waits asynchronously, without holding the global state lock,
for accepted/sending publication, with a five-second bound and HTTP 409 for a
still-unfinished stream. It never manufactures a completed state, and the
existing hash, ownership, cancellation and phase checks still apply. Both the
new regression and full normal/experimental suites pass locally (37/43 cases).
This is a reproduced reliability race, not evidence of a checksum bypass.
The application/installer are rebuilt and retested before replacing draft assets.

## Hosted UI environment evidence

The Windows Server 2025 hosted image passed compile/Rust/socket/dependency
checks but did not expose the expected CDP endpoint. Diagnosis confirmed an
interactive session, the app window and WebView2 processes/runtime present.
The same downloaded final installer (FF63B774... SHA-256) passed installed
startup and uninstall on Windows Server 2022 in run 43957668082. The full CI
is therefore pinned to windows-2022; the Server 2025 automation issue remains
unresolved. No sandbox, Defender, firewall or developer policy was disabled.
Manual draft-download diagnosis requires contents:write because GitHub restricts
draft visibility to push-level access; the job is restricted to trusted master,
does not persist checkout credentials and exposes its token only to download.
It does not receive Tauri/Authenticode keys.

## rc.3 follow-up — 2026-11-17

The installed production path originally lacked its own inbound permission;
only the debug executable was allowed. A reviewed, UAC-authorized exact-path
Private/TCP/local-subnet/interface rule is now verified. The inspector accounts
for rule user scope: an unrelated user's block must not be attributed to this
listener. Global firewall, network profiles and unrelated rules remain intact.
Mutation rechecks ownership, current scope and caller lifetime. Removal is
implemented but the elevated removal/recreation test did not complete UAC and
is not claimed as passed. Physical remote/Safari reachability remains unverified.

A genuine signed A → B test passed in a separate installation, including
tampered payload, invalid signature and signed-version rejection. Production
updating remains fail-closed pending anonymous distribution and recoverable key
custody. No test keys, private TLS keys or credentials are shipped. The current
audit finds no advisory in shipped production dependencies; chrono and
rustls-pemfile retain unmaintained notices. See the current final report.

## Historical rc.1 final delivery receipt

Full Windows Server 2022 CI run 43958244711 passed, including the independently
built installer and real production UI/transfer flows. The exact delivered
FF63B774... installer separately passed downloaded-package installation/startup/
uninstallation on that hosted image and the complete local Windows 11 suite.
The v1.0.0-rc.1 private evaluation prerelease is published with Authenticode absent
and auto-updates disabled; its assets were downloaded again and their hashes
verified after publication. This is not stable-release approval or an assertion
of signed-update/physical-Safari validation.
