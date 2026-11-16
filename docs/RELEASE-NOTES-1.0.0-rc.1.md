# WinDrop 1.0.0-rc.1 — private evaluation prerelease

Original-file transfers between Windows and a browser on the same LAN. Direct
uses ordinary networking and does not implement Apple's original AirDrop protocol.
Native/AWDL remains experimental and is not an operational AirDrop transport.

## Evaluation installer

`WinDrop-Setup-x64.exe` is a current-user NSIS x64 installer with embedded desktop
and mobile web resources. WebView2 is required; its bootstrapper needs network
access if the runtime is missing. Rust, Node.js, Vite and Npcap are not required
on the receiving PC. Compare its checksum with the attached `SHA256SUMS.txt`.

**The application and installer are not Authenticode-signed. Automatic updates
are disabled: no Tauri signature or latest.json is supplied, and no real signed
upgrade has been verified.** Do not disable Windows security controls. This is
a private prerelease for evaluation, not a fully verified stable release.

## Included

- QR invitation, code comparison, explicit Windows approval and session revocation.
- Multiple originals in both directions, bounded concurrency, progress and cancellation.
- Streaming ZIP64, duplicate-name handling, original-file and archive SHA-256 checks.
- Settings/history persistence, receive-folder changes and light/dark/system themes.
- HTTPS-only updater redirects, with a reproduced transport-policy regression fix.
- Bounded synchronization for fast/empty download receipt verification, with a
  deterministic regression for the hosted-CI race.

## Evidence and limits

See [the engineering report](FINAL-REPORT.md) for exact results and build identity.
Local validation includes Rust/TypeScript/UI checks, real separate-process
2/5/10/20-file batches, cancellation isolation, real WebView2/Edge interactions,
ZIP extraction/disk hashes, >2 GiB transfers and NSIS install/start/uninstall.
The full hosted Windows Server 2022 workflow passed:
https://github.com/acoro1/WinDrop/actions/runs/43958244711 .
The delivered installer also passed an independent downloaded-package test on
that hosted image, in addition to the local Windows 11 validation.
Mixed generated binary fixtures test byte preservation, not decoding of every
listed media format. Actual WAV/MP3 tests are separate. No physical Safari test
was performed in this execution. WebView2 first-time bootstrap, interactive
installer and real signed upgrades remain pending.

**HTTP is plaintext and explicitly opt-in. A network attacker can read or
modify data and the delivered client. QR pairing and SHA-256 do not provide
confidentiality against a LAN attacker.** Use already-trusted HTTPS for sensitive
files. No trust roots, firewall rules or antivirus exceptions are installed.

The shipped default Windows dependency graph has no reported vulnerability or
unsoundness in the recorded audit. The complete lockfile retains a known
Native-only crypto-bigint advisory; do not distribute Native-feature builds.
Own code keeps its MIT license, with bundled third-party notices/licenses.

The repository remains private. No public-visibility change is authorized by
this prerelease. Distribution signing requires an authorized publisher
certificate and protected, recoverable Tauri-key custody.
