# Installation and removal

Target: Windows 10/11 x64 with WebView2. NSIS installs for the current user and
bootstraps WebView2 when missing; Microsoft's bootstrapper may need Internet.
Direct requires no Npcap, drivers, Node.js, Rust, Vite or VS Code after installation.

The [private evaluation prerelease](https://github.com/acoro1/WinDrop/releases/tag/v1.0.0-rc.2)
is published for authorized repository users, with no stable release. Obtain the installer/hash from
[FINAL-REPORT.md](FINAL-REPORT.md), and verify with Get-FileHash -Algorithm SHA256.
It lacks Authenticode signing. Do not disable SmartScreen or Defender.
Launch the installer, follow its wizard, then run WinDrop without administrator
privileges. Settings/history live in Tauri's per-user application data directory
under org.windrop.desktop; received files live in the selected destination
(initially Downloads/WinDrop). They are separate from application binaries.

Uninstall through Windows Settings → Apps. Received personal files must remain.
The reproducible `scripts/installer-smoke.ps1` installs into a unique test-owned
artifacts directory. The current executed result is in FINAL-REPORT.md. Prior validation
checked six payload/resources and two shortcuts, opened the installed executable
with Vite blocked, and uninstalled that copy. Three existing configuration/history
files retained their hashes and a test received file remained unchanged. No
previous registered installation or shortcut was replaced. The interactive
wizard and first-time WebView2 download still need validation. The rc.2 follow-up
upgraded the existing idle rc.1 installation and checked normal startup, embedded
resources, languages and installed LAN HTTP. Original binaries were backed up;
see FINAL-REPORT.md for exact scope and remaining physical acceptance. Back up configuration before testing upgrades.

## Firewall

No rule is modified automatically. Development and installed executables have
different paths and may need separate permissions. The rc.2 inspection returned
no WinDrop-specific application rule, but some firewall filters denied read access;
it does not conclusively establish effective policy or the cause of the Safari failure.
Use **Troubleshoot connection → Windows network permission** in the installed app.
Review the executable, tick explicit consent, then accept UAC if appropriate.
The helper only creates a new rule for the current listener: Private profile,
exact executable, TCP port, local address/interface and its RFC1918 subnet,
with edge traversal blocked. It refuses to replace existing named rules.
The application normally runs without administrator privileges. scripts/installed-firewall.ps1 previews a
rule for an explicitly supplied installed windrop.exe, actual local IPv4 and
fixed port. It limits TCP to Private, selected interface/address and local subnet,
blocks edge traversal and derives an executable-specific WinDrop rule name.

~~~powershell
# Read-only preview. Substitute real installed exe and actual LAN IPv4.
.\scripts\installed-firewall.ps1 -Executable '<installed windrop.exe>' -Address '<LAN IPv4>'
~~~

Only after explicit owner authorization may an elevated PowerShell repeat with
-Apply. Use -Remove -Apply to remove the matching WinDrop-owned rule. Existing
rules are never overwritten; removal verifies its executable/ownership. Network
profiles, unrelated rules, router ports and firewall state are never changed.
No installed firewall rule was applied during rc.2 engineering validation. A real
permission grant/UAC and physical Safari connection remain manual acceptance steps.

## HTTPS

Stop Direct, configure PEM certificate/key and optionally its DNS hostname, then
start it. The certificate must already be trusted by Safari and cover the IP/name.
DNS must resolve only to the chosen IPv4. Do not publish certificate private
keys. WinDrop never installs roots or disables TLS checks. HTTP requires explicit
consent and remains vulnerable to network interception and modification.

## Signing status

See [SIGNING.md](SIGNING.md) for the actual certificate-store inspection and
prepared Authenticode hook. Current test installers have neither Authenticode
nor updater signatures and do not advertise working automatic updates. A private
GitHub prerelease, if listed in the final report, requires repository access.
Always compare the exact SHA-256 against the report and Release asset checksum.
