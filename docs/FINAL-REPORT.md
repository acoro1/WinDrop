# WinDrop 1.0.0-rc.1 — final engineering report

Date: 2026-11-16. Local and hosted Windows Server 2022 engineering validation is complete for the
default Windows candidate. **This is not a fully verified stable release.** Authenticode, protected
Tauri key custody, a real signed upgrade and physical Safari acceptance remain
incomplete. No claim of invulnerability or original AirDrop interoperability.

## Identity and publication

| Item | Result |
| --- | --- |
| Starting state | Clean master at c3f3530; no remotes; existing history preserved |
| Runtime implementation commit | a4690c6e506d4fdd88dd12beddae2401d147dc2f |
| Verified engineering/tooling commit | e8f5d59f5cad7ba0e8a168151cfb0f425d4ecedd |
| Final delivery commit | This report's documentation commit follows the engineering commit. Resolve its exact SHA with git log -1 --format=%H -- docs/FINAL-REPORT.md. A file cannot contain the SHA of its own content-dependent commit. The final chat also supplies the delivery SHA. The release tag stays on the verified pre-publication commit; subsequent documentation commits record the actual publication receipt without rewriting that tag. |
| Branch | master, tracking origin/master |
| GitHub | https://github.com/acoro1/WinDrop |
| Visibility | PRIVATE, checked through authenticated GitHub API; not changed to public |
| Repository creation | Authorized acoro1 account verified through existing Git Credential Manager; no WinDrop repository was returned by authenticated lookup/list; private repository created and reused thereafter |
| Source push | PROBADO: normal push and matching remote master SHA; no force push, reset or history replacement |
| Version | 1.0.0-rc.1 in Cargo, npm, Tauri and visible desktop UI |
| Release / tag | IMPLEMENTADO / PROBADO: published private prerelease v1.0.0-rc.1; isDraft=false, isPrerelease=true; published 2026-11-16T21:31:54Z. No stable release. |
| Release URL | https://github.com/acoro1/WinDrop/releases/tag/v1.0.0-rc.1 (PRIVATE; authenticated access verified) |
| Release tag commit | bb97a8f1eb0be0c05bbab3b35626999c523da960; normal annotated Git tag push, no retag/force push |

The original main MIT license remains unchanged. The published private prerelease has five uploaded assets: installer, SHA256SUMS.txt, dependency inventory,
third-party notices and license texts. The four payload assets were downloaded
again after publication through authenticated GitHub access and all hashes matched
SHA256SUMS.txt, including the installer hash below. GitHub metadata confirms the
published prerelease state and unchanged private visibility. No latest.json or
updater signature is attached, and no automatic updates are advertised.

No generated installer, target,
node_modules, private key or local evidence was added to normal Git history.
Focused secret/large-file scanning covered the worktree and historical blobs;
no matches were found. This is not an exhaustive secret scan.

## Final installer

- Path: **C:\Users\amcor\Desktop\Windrop\artifacts\WinDrop-Setup-x64.exe**.
- NSIS source output: src-tauri/target/release/bundle/nsis/WinDrop_1.0.0-rc.1_x64-setup.exe.
- Windows x64, current-user install, **4,450,259 bytes**.
- SHA-256:

```text
FF63B774083F417F50A0207BCF2F818FEE09E0892B3F4B5655C4CBF94B43B12A
```

**Authenticode: NotSigned for both windrop.exe and the installer**, verified with
Get-AuthenticodeSignature. SignTool is installed, but no accessible code-signing
certificate was found in CurrentUser/My or LocalMachine/My. No configured cloud
signing provider was established. No certificates/private keys were exported,
root certificates installed, signing services purchased or SmartScreen bypassed.
Prepared signing/verification hooks are documented in [SIGNING.md](SIGNING.md).
Their real successful signing path is BLOQUEADO until the publisher has a valid,
trusted, authorized certificate and private-key access.

**Tauri updater signature: absent.** No distribution key, updater artifact
signature or latest.json was created/uploaded. The installed candidate has empty
updater key/endpoints and refuses update installation. Private-key generation
and activation were stopped because protected, recoverable custody could not be
established. No example key or forged signature was used. Authenticode and Tauri
signatures are separate mechanisms; a checksum substitutes for neither.

## Executed local checks

Host: Windows 11 Home x64 10.0.22631; Rust/Cargo 1.99.1, Node 22.23.2, npm 10.8.0.
Windows 10 is a target requirement, not a new physical verification result.
The local WindowsPrincipal administrator-elevation check returned false; the
local application/installer tests ran in this unelevated session. UI tests used
owned directories and separate browser profiles, but the Rust backend used the
current Windows account; this was not a separate Windows-account/VM test.

| Check | Result |
| --- | --- |
| cargo check --locked | PROBADO: passed |
| cargo test, default features | PROBADO: 37 passed, 0 failed |
| cargo test, all features | PROBADO: 43 passed, 0 failed; includes the 37 |
| cargo clippy, all targets/features, -D warnings | PROBADO: passed |
| cargo fmt --check | PROBADO: passed |
| TypeScript check / production web build | PROBADO: passed |
| UI unit tests | PROBADO: 7 passed, 0 failed |
| Generated-client freshness | PROBADO: passed, including a controlled Windows CRLF fixture and fresh npm dependency installation |
| npm audit | PROBADO: zero reported vulnerabilities |
| Full RustSec lockfile audit | Known Native-only crypto-bigint advisory remains; not a clean full-graph audit |
| Default Windows dependency graph | PROBADO: no reported vulnerability/unsoundness; rustls-pemfile unmaintained notice remains |
| License inventory | PROBADO: 339 packages, 599 collected license texts, no missing files |
| Release-profile Rust server + independent Node TCP/disk client | PROBADO: 90 checks, including 2/5/10/20 files each direction and cancellation isolation |
| Real Release WebView2 / Edge UI | PROBADO: theme persistence/system theme, consent, history, destination pinning, responsive layout, real 120-second invitation expiry and Native UI preservation |
| Mixed actual-format suite | PROBADO: nine WAV/MP3/FLAC/M4V/JPEG/PNG/PDF/binary/empty originals each way, plus ZIP extraction and per-original SHA-256 |
| Hosted Windows CI | PROBADO: full run 43958244711 passed on Windows Server 2022, including Rust/UI/socket/audit/NSIS/actual install and production UI flows |
| Actual rendered QR | PROBADO: screen capture decoded and compared to the real invitation |
| Standard original audio / browser transfers | PROBADO: actual WAV/MP3 transfers, saved-byte hashes, browser verification, rejection, cancellation and MP3 decoding |
| Final Release browser batch/ZIP | PROBADO: 20 uploads, 20 outgoing originals in ZIP, extraction/disk SHA-256, ZIP verification, aggregate progress, individual and five-file global cancellation |
| >2 GiB transfer | PROBADO: 2,147,483,665 bytes each direction, streamed hashing and actual received-disk verification |
| Embedded resources / no Vite | PROBADO: real Release and installed startup at http://tauri.localhost/ with development URLs blocked |
| Visible installed version | PROBADO: UI version matches backend 1.0.0-rc.1; stale 0.5.0 footer corrected |
| NSIS installation/start/uninstallation | PROBADO for final installer hash: six payload/resources, two shortcuts, registration, installed startup and removal |
| Personal data preservation | PROBADO: three preexisting settings/history/receipt files retained hashes; test received original preserved |
| Fresh WebView2 bootstrap / interactive installer | PENDIENTE: runtime already installed; installation test used silent mode |
| Real signed A → B upgrade | BLOQUEADO: no verified distribution key custody/endpoint; not executed |
| Physical iPhone Safari / iPad / Mac | PENDIENTE: not exercised in this execution |

The final backend was rebuilt after correcting REL-01. The final installer hash
above passed the repeated real UI, audio/browser, 20-file ZIP, >2 GiB bidirectional
transfer and complete install/start/uninstall validation. Earlier installer hashes
D3DA3A973D32AD2DBEE414B1D0D5B588113AE518BA6B379F3CF88D9FF1F7C874 and
698E61DA3AAEEBF9ED5FBDA9AFFB73043A90FA0AD7D1751D2EFCB093662AC053 are
superseded evaluation builds.

Observed Rust PeakWorkingSet64 in the final large-file/production session:
**40,923,136 bytes**. This excludes WebView2 children and is an observation, not
a universal memory bound or concurrent-large-file benchmark. PE import inspection
found Windows system/UCRT libraries, with no Rust/Node/Vite/Npcap import requirement.

## Multiple transfers and resource behavior

IMPLEMENTADO / PROBADO: original bytes in both directions, multiple selection,
bounded queues/concurrency, per-file/global progress, safe prefix-based resume,
block replay rejection, no-overwrite reception, empty files and streamed ZIP64.
Generated fixtures mix WAV, MP3, FLAC, MP4, JPG, PDF and unknown extensions. Those
buffers test opaque-byte preservation, not validity/decoding of every media
format. Separate valid WAV/MP3 fixtures exercise audio handling without conversion.
An additional nine-file real-format suite used the WAV/MP3 fixtures, an official
IETF CELLAR mono FLAC test vector (CC0), a Blender Big Buck Bunny M4V trailer
(CC BY 3.0), generated JPEG/PDF, an actual PNG capture, binary and empty file.
It passed 34 scenario checks including all nine originals each way and all nine
ZIP-extracted hashes. These include repeated security/cancellation checks and
are not 34 new unique unit tests. No input was transcoded or altered.
External media remain local ignored fixtures, not release/source/installer assets.
FLAC provenance: https://github.com/ietf-wg-cellar/flac-test-files . Video
attribution: (c) copyright 2008, Blender Foundation / www.bigbuckbunny.org ;
license: https://peach.blender.org/about/ . Evidence: mixed-media-integration.json.

A partially written upload is cancelled while two sibling uploads finish with
identical disk contents. One stalled download is cancelled while a second
32 MiB download finishes with a matching SHA-256. Completed files survive global
cancellation; duplicate received names fail safely; ZIP collision names are
numbered and originals/manifest hashes are checked. Temporary cleanup is checked
for normal cancellation/disconnection. Forced-termination orphan recovery remains
a limitation, as do path-based TOCTOU defenses against a malicious local account.

Independent-process 2/5/10/20 batches run with concurrency two. Configurable 1–4
admission and saturation/retry behavior also have Rust/UI coverage; not every
physical device or size/concurrency combination was exhaustively benchmarked.

## Security and licensing

See [SECURITY-AUDIT.md](SECURITY-AUDIT.md) for complete scope and prior findings.

- **UPD-02 corrected:** a real TLS server redirecting to local HTTP reproduced
  the previous client's plaintext fallback. The rejection test failed before
  the change and passed after applying https_only(true) to both official-plugin
  clients. This is a medium transport-policy defect, not a demonstrated signature
  bypass. Mandatory signatures and signed-version binding remain enabled.
- **REL-01 corrected:** real HTTP verification could arrive before the stream
  worker published its final state, especially for an empty download. A controlled
  regression occupying the only blocking worker failed on the old code and passes
  after bounded asynchronous waiting. Integrity checks remain mandatory; a still-
  unfinished stream returns a retryable conflict rather than false completion.
- No new critical/high vulnerability was reproduced in the shipped Direct build.
  This is not proof none exists. Auth, QR consumption/expiry, approval, sessions,
  revocation, Host/Origin/CORS/CSRF controls, paths, reparse points, no-clobber
  writes, resource admission, cancellation, disk hashes, TLS rejection and
  Tauri capability boundaries are reviewed/tested within the documented scope.
- RUSTSEC-2026-0387 still affects crypto-bigint 0.5.5 in Native TLS. The advisory
  requires >=0.7.6; no compatible 0.5.x patch is available. The vulnerable path
  remains excluded from the default Windows build. Native-enabled distribution
  is BLOQUEADO; no advisory was globally ignored. Native functionality is preserved.
- HTTP remains explicitly opt-in plaintext with high-impact LAN interception
  and alteration risk. QR and SHA-256 do not provide confidentiality or defeat
  a network attacker replacing HTTP-delivered JavaScript. Sensitive files require
  already-trusted HTTPS. No custom crypto or certificate-validation bypass.
- Main license remains MIT. Pinned Owly root LICENSE was retrieved and checked
  as MIT. No GPL/AGPL declaration appears in the Windows inventory and no GPL
  OWL source was identified in project code. Third-party notices/license texts
  and MPL source-availability instructions are bundled. Npcap is optional and
  not redistributed. This scoped provenance review is not a legal certification.

## CI/CD, failures and signing restrictions

Windows validation and manual draft-release workflows use pinned action commits,
minimal permissions and no PR signing secrets. Branch CI cancels superseded
runs and skips documentation-only changes. It builds/tests/audits, generates
NSIS, exercises production UI/transfers/installation and prints installer hashes.
The separate manual startup-diagnosis workflow uses only the current private
draft and no distribution keys. GitHub requires push-level repository access
to read draft releases, so its single trusted-master job has contents:write;
checkout credentials are not persisted and the token is scoped only to the
download step. Normal PR validation retains contents:read and no signing keys.
The manual signed-release job is disabled until actual custody and protection
exist, and checks for enforced environment reviewers before receiving key material.

GitHub environment release exists, but required reviewers were rejected with
HTTP 422 because the current private-repository plan does not support that
protection. Repository and environment distribution-secret counts were checked
as zero. No subscription was purchased. Private vulnerability reporting could
not be enabled (404); SECURITY.md describes the available private collaborator
route without inventing an email address.

Executed failures are not hidden:

1. Initial local cargo-audit invocation was unavailable on PATH. Rerunning with
   the existing ignored audit-tools executable completed the actual audit.
2. The new HTTPS redirect regression failed on the old behavior, then passed
   after the fix. This was an intentional reproduction, not an unresolved test.
3. GitHub run 43916821692 failed generated-client freshness due to CRLF checkout.
   Controlled reproduction and the normalization fix passed locally. Runs
   43917331417 and 43918257666 were superseded/cancelled after follow-up harness
   changes; cancelled runs are not successful validation.
4. A repeated local Edge run stalled on a reused media/download renderer. The
   owned Node test was inspected, its exact original settings recovered/restored,
   then only owned test processes were retired. Fresh browser process/profile
   isolation and bounded CDP requests corrected the harness. The final full
   local rerun and final installer smoke passed.
5. Run 43918327647 then exposed REL-01 in the repeated Rust roundtrip test:
   one premature HTTP 400. The deterministic regression and correction are
   documented above. The next run passed all Rust suites and 90 independent-
   process checks, dependency audits and NSIS build. Its real UI stage failed
   before the app debug endpoint appeared. Startup stderr was not captured by that
   run. The new sequence installs first to execute the packaged WebView2 prerequisite,
   reports early process exit, bounds readiness checks and saves startup diagnostics.
   Later diagnosis confirmed an interactive session, the WinDrop window, WebView2
   processes and installed runtime 156.0.4314.58. Missing runtime was ruled out.
   The same final installer passed actual installation/startup/uninstallation on
   hosted Windows Server 2022 in run 43957668082. Its hash was verified as the
   final FF63B774... candidate. The unresolved Server 2025 CDP automation issue
   is retained as a limitation; no sandbox or security policy was disabled.
6. The first final local installed-app smoke reloaded before the initial WebView2
   bootstrap completed. Normal startup served all resources successfully and the
   later smoke passed. The test now waits for initial DOM readiness before its
   controlled reload and uses bounded CDP calls. A fresh full install/start/uninstall
   then passed for the final hash with preferences/history/received sentinel preserved.
7. Previous hosted run: https://github.com/acoro1/WinDrop/actions/runs/43945989159
   (failed UI startup). Current corrected hosted run:
   https://github.com/acoro1/WinDrop/actions/runs/43953510367 (failed hosted CDP
   readiness). The Windows Server 2022 packaged-installer run passed:
   https://github.com/acoro1/WinDrop/actions/runs/43957668082 . Current full CI:
   https://github.com/acoro1/WinDrop/actions/runs/43958244711 (**PROBADO: success**).
   CI now pins windows-2022 for repeatable GUI validation. Superseded or
   diagnostic-only main runs were cancelled to avoid unnecessary rebuilds; they
   are not counted as passed. Local checks do not substitute for hosted results.
   The independently built CI installer hash was
   9AB09ED053E4E138AB83BD71DFBD04BDFD7396601ABCF66F1D79662A7D2353A0.
   It is separate from the delivered local FF63B774... artifact; both were
   installed/tested, and the delivered artifact also passed its own downloaded
   packaged-installer run on Server 2022. Builds are not claimed byte-reproducible.

## Acceptance and manual interventions

| Area | Status |
| --- | --- |
| Direct desktop/browser original-file transport | IMPLEMENTADO / PROBADO locally on Windows/Edge |
| Batches/ZIP/cancellation/integrity | IMPLEMENTADO / PROBADO as scoped above |
| Windows Release / NSIS | IMPLEMENTADO / PROBADO; unsigned evaluation installer |
| GitHub source, private visibility and normal push | IMPLEMENTADO / PROBADO |
| Evaluation prerelease/tag/assets/downloaded hashes | IMPLEMENTADO / PROBADO; private, unsigned, updater disabled |
| Authenticode trust/publisher/timestamp | BLOQUEADO by missing authorized certificate/provider |
| Tauri distribution key and auto-updates | BLOQUEADO by missing protected recoverable custody; disabled |
| Real signed upgrade, wrong-key/tampering rejection and restart/settings retention | BLOQUEADO; not replaced by parser/transport tests |
| Physical Safari batch/ZIP and trusted HTTPS deployment | PENDIENTE |
| Native AWDL transport | Experimental, preserved; no verified radio TX/IPv6 AirDrop path |
| Stable release | BLOQUEADO until outstanding acceptance/signing requirements are resolved |

Required interventions:

1. Establish the authorized publisher identity and provision a trusted
   code-signing certificate/HSM/cloud account; no key export is required by
   the prepared store signing hook. Verify executable and installer signatures,
   timestamp, publisher and chain with SignTool before claiming Authenticode.
2. Establish protected Tauri private-key custody and an encrypted recovery copy;
   configure a genuinely protected signing environment or approved isolated
   signing system. Only then generate the official key pair outside Git and
   configure the HTTPS distribution endpoint. Never embed a GitHub PAT in clients.
3. Execute the disposable-account/VM A → B, wrong-key, altered-package, version,
   interrupted-download and active-transfer acceptance procedure in UPDATES.md.
4. On a physical iPhone Safari, pair by actual QR/code and approve on Windows;
   transfer 2/5/10/20 mixed originals both ways, including empty/duplicate files
   and large audio/video; cancel one active member and then a whole batch;
   disconnect/reconnect and resume; save/extract the ZIP in Files and compare
   returned original hashes on Windows. Keep conversion out of the workflow.
   Repeat using already-trusted HTTPS. Record iOS/device/browser versions.
5. In a clean disposable Windows environment, exercise first-time WebView2
   bootstrap, interactive installer, normal-user startup and uninstall retention.
   Installed LAN reachability/firewall behavior still needs an actual remote
   device check. No firewall rule may be applied without explicit authorization.
6. Fix the Native upstream crypto chain before Native-enabled distribution;
   physically demonstrate AWDL radio transport before any native AirDrop claim.

## Evidence and final environment

Ignored artifacts retain batch-integration.json, cargo-audit.json,
audit-production.json, npm-audit-current.json, production-validation.json,
production-validation-large.json, real UI/QR/transfer reports, ZIP/browser
reports, installation-validation.json and installed-smoke.json. Published README
images are actual Release WebView2/Edge captures, with the local receive path
hidden. They do not claim physical Safari validation.

Test-owned multi-GiB originals/temporaries were cleaned by the tests. Only owned
WinDrop, Edge and test-client processes were stopped; existing settings were
restored and no personal files were deleted. No firewall/Defender/router/driver
or trust-root changes were made. **Windows was not shut down, restarted,
suspended, logged out or closed; VS Code and unrelated applications were left open.**
