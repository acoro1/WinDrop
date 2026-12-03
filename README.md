# WinDrop

Transfer original files between Windows and a browser on your local network.
Scan a QR code, compare the pairing code and approve the device on Windows.
**WinDrop Direct uses ordinary LAN networking, not Apple's AirDrop protocol.**
No account or cloud storage is needed.

**1.0.0-rc.3 is an evaluation candidate, not a verified stable release.**
The installed executable now has a verified, narrowly scoped production firewall permission.
Physical Safari access remains pending. A real signed A → B upgrade passed in a
separate test installation; production updates remain disabled until recoverable
signing custody and anonymous artifact distribution are established.
Read [the final report](docs/FINAL-REPORT.md) for exact verification results.

## Actual application screenshots

![WinDrop Direct on Windows](docs/images/windows-direct.png)

![Browser client in Edge mobile viewport](docs/images/browser-client.png)

Captured from the Release WebView2 application and the real Edge test client.
The desktop receive path is hidden for privacy. The mobile image is a Chromium
viewport, not a physical Safari screenshot.

## Features

- Temporary single-use QR invitations, manual approval and revocation.
- Multiple selection and drag-and-drop on Windows; multiple selection in browsers.
- Upload queue, individual and aggregate progress, individual and global cancellation.
- Windows controls to accept/cancel pending files; errors remain isolated per file.
- Download individually or as one streamed ZIP64 containing originals and SHA256SUMS.txt.
- Duplicate ZIP names are numbered. Existing received files are never overwritten.
- SHA-256 block/prefix verification, received-disk verification and saved-download verification.
- Configurable concurrency (1–4 streams), quota and destination folder.
- Spanish/English/automatic language on desktop and mobile, changed live and persisted.
- Automatic selection of physical private Wi-Fi or Ethernet; virtual/VPN adapters are not recommended.
- General settings separated from collapsed advanced controls; dedicated Updates navigation.
- Connection troubleshooting and explicit, narrowly scoped Windows network permission with UAC.
- Light/dark/automatic themes, hidden history and in-app notifications.
- Optional compatible audio preview. Files are never transcoded or filtered by extension.

Any regular binary file is supported: MP3, WAV, FLAC, AIFF, AAC, M4A, ALAC,
OGG, OPUS, MIDI; FLP, ALS, presets, samples and libraries; JPG, PNG, HEIC, TIFF,
RAW, GIF; MP4, MOV, MKV, AVI, WEBM; PDF, DOCX, XLSX, TXT; ZIP, RAR, 7Z and TAR.
A 24-bit/96 kHz WAV retains its original bytes. Unsafe Windows names/directories
are rejected. Duplicate received names fail safely rather than overwrite.

## Compatibility and installation

Windows 10/11 x64 and WebView2. Installed WinDrop needs no Node.js, Rust, Vite,
editor or Npcap. Use a private LAN that permits communication between devices.
The browser client is designed for modern Safari and Chromium/Firefox; this
execution verifies Edge/WebView2 on Windows 11 x64. Windows 10 and other
browsers remain compatibility targets, not new physical verification results.
The owner verified rc.4 on iPhone/iPad with QR pairing, both transfer directions,
multiple files and completed progress. Physical Safari HTTPS acceptance for
rc.5 remains pending.

The [source repository](https://github.com/acoro1/WinDrop) and
[rc.3 evaluation prerelease](https://github.com/acoro1/WinDrop/releases/tag/v1.0.0-rc.3)
are public. rc.4 is the known working installation and rc.5 is a local candidate.
The published installer is unsigned, with automatic updates disabled.
[The rc.3 Windows CI run passed](https://github.com/acoro1/WinDrop/actions/runs/44130424185).
The exact publication state, local installer and hash are recorded in
[FINAL-REPORT.md](docs/FINAL-REPORT.md).
Run the NSIS installer as the current user; it includes shortcuts, uninstaller
and a WebView2 bootstrapper. This candidate lacks Authenticode signing. Do not
disable SmartScreen, Defender or the firewall. See [installation](docs/INSTALLATION.md).

## Code signing policy

The published candidate is unsigned. The proposed release process verifies
Windows publisher, signature and timestamp for each signed build before release.
SmartScreen uses reputation and may still warn for a validly signed release.
See the [Code signing policy and privacy statement](CODE-SIGNING-POLICY.md),
the [SignPath application dossier](SIGNPATH-APPLICATION.md) and the
[signing setup](docs/SIGNING.md).

## Usage

1. Open WinDrop on a trusted private network. WinDrop selects a physical LAN automatically; Ethernet works with phones on Wi-Fi too.
2. Enable the connection. Configure trusted HTTPS, or explicitly accept the unencrypted HTTP warning for this private network. Authorized networks can reconnect automatically.
3. If shown, choose **Allow connections on this network**, review the exact scope,
   authorize Windows UAC, then scan the QR, compare both codes and approve on Windows.
4. Windows → browser: select/drop several originals; prepare individual downloads
   or choose **Preparar todos como ZIP**, then **Descargar ZIP**.
5. Browser → Windows: select several files, request the batch, then accept on
   Windows individually or with **Aceptar pendientes**.
6. Follow progress. Pause/resume an upload by validating the original's prefix;
   cancel a file or pending batch without discarding completed files.

After downloading, select the saved file/ZIP under Activity to verify SHA-256.
Bytes sent do not prove Safari saved them. ZIP also includes per-file hashes
for checking after extraction. Upload batches allow 64 files; ZIP selections
allow 256. Individual downloads support ranges; interrupted ZIPs restart.
Keep Safari open while uploading. Preview depends on browser/codec support.

## Security

**HTTP does not encrypt or authenticate the channel.** A network attacker may
read/alter files, replace the client and hashes, or steal a session. QR approval
and SHA-256 do not defeat an active HTTP intermediary. Sensitive files require
HTTPS with a certificate already trusted by the browser and valid for the
selected IP/DNS name. rc.5 preflights the public chain and name before issuing a
TLS invitation. Public certificate provisioning and physical browser validation
are described in [HTTPS for Direct](docs/TLS.md).

Direct binds one selected local IPv4, validates subnet/Host/Origin/mutation
headers, uses HttpOnly/SameSite cookies, bounds metadata and streams, and
commits approved temporary files without overwrite. The browser has no Tauri
IPC privileges. Read [the scoped security audit](docs/SECURITY-AUDIT.md), which
does not guarantee invulnerability.

## Updates

Sidebar → **Updates / Actualizaciones** → **Check for updates / Buscar actualizaciones** integrates the official Tauri v2
updater. Configured builds check after startup and every six hours, serialize
checks, throttle failures, show notes/progress, require consent and refuse
installation during pending/active transfers. Only newer SemVer packages with
valid signatures are accepted. Preferences live outside the installation.

Public GitHub Releases can serve update assets anonymously. The updater remains
disabled until recoverable production key custody and an installed, signed
upgrade through public artifacts have both been validated. See
[update distribution](docs/UPDATE-DISTRIBUTION.md).

## Build, tests and contribution

Development requires Node.js 22+, Rust stable (at least 1.88), Visual Studio
C++ Build Tools, Windows SDK and WebView2.

~~~powershell
npm ci
npm run dev
npm run check
npm run web:build
npm run test:ui
cargo fmt --manifest-path src-tauri/Cargo.toml -- --check
cargo check --locked --manifest-path src-tauri/Cargo.toml
cargo clippy --locked --manifest-path src-tauri/Cargo.toml --all-targets --all-features -- -D warnings
cargo test --locked --manifest-path src-tauri/Cargo.toml --features native-experimental
cargo build --locked --manifest-path src-tauri/Cargo.toml --features integration-harness --bin windrop-direct-test-server
npm run test:batches
npm run build -- --ci --bundles nsis
~~~

The feature-gated integration fixture runs on loopback in a separate process
and is excluded from the installer. Real WebView2 tests are available separately;
see [release checks](docs/RELEASE.md). They are not physical Safari tests.
Contribute focused changes with reproductions/tests. Report security issues
following [SECURITY.md](SECURITY.md). See [CONTRIBUTING.md](CONTRIBUTING.md). Never
publish tokens, keys or personal diagnostic logs in issues.

## Experimental Native and licenses

Passive Npcap/WLAN diagnostics, pinned MIT Owly cores and AWDL research remain.
The experimental TLS engine is preserved behind native-experimental and is
excluded from normal builds because of an upstream crypto timing advisory.
Do not distribute that feature until fixed. Local TLS/IPv6 tests do not prove
AWDL radio interoperability. No functional AWDL TX/IPv6 path was demonstrated
on Intel Wireless-AC 9462/current driver. **Native AirDrop is not advertised.**
See [architecture](docs/ARCHITECTURE.md) and [radio evidence](docs/WINDOWS-AWDL.md).

Own code: [MIT](LICENSE). See [third-party notices](THIRD_PARTY_NOTICES.md), the
dependency inventory and bundled license texts. Npcap is not redistributed.
Apple/AirDrop are Apple trademarks; WinDrop is independent and unaffiliated.

## Español

Instala, abre WinDrop y activa la conexión en tu red privada. Confirma el aviso si usas HTTP sin cifrado. Escanea el QR con la cámara del móvil, compara el código y aprueba en Windows. El PC puede usar Ethernet y el móvil Wi-Fi en la misma LAN. No necesitas introducir IP, puerto ni máscara.

Si no conecta, abre **Solucionar conexión**. El firewall solo se configura después de marcar la autorización y aceptar UAC. Un resultado correcto desde Windows no verifica Safari. Idioma, apariencia y conexión automática están en Ajustes generales; los parámetros técnicos están en Ajustes avanzados.

Guía completa en [español e inglés](docs/USAGE.md). La prueba física de Safari de rc.2 sigue pendiente; no se declara una versión estable.

## Author and credits / Autor y créditos

WinDrop by [acoro1](https://github.com/acoro1). Autor: **Álvaro C. Gualda**.
The original MIT copyright and contributor credits remain in LICENSE. Required dependency attributions and full license texts remain in THIRD_PARTY_NOTICES.md and THIRD_PARTY_LICENSES.txt.
