# Installation and removal

Target: Windows 10/11 x64 with WebView2. NSIS installs for the current user and
bootstraps WebView2 when missing; Microsoft's bootstrapper may need Internet.
Direct requires no Npcap, drivers, Node.js, Rust, Vite or VS Code after installation.

Private evaluation packages are for authorized repository users, with no stable release. Obtain the installer/hash from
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
wizard and first-time WebView2 download still need validation. The rc.3 follow-up
upgraded the existing idle registered installation and checked normal startup, embedded
resources, languages, installed LAN HTTP and actual transfer flows. Original binaries were backed up;
see FINAL-REPORT.md for exact scope and remaining physical acceptance. Back up configuration before testing upgrades.

## Firewall

No rule is modified automatically. Development and installed executables have
different paths and need distinct permissions. The rc.3 investigation proved
that the existing rule allowed only the debug executable, while default inbound
traffic was blocked. The installed executable now has its own reviewed UAC grant;
this local policy verification does not prove a physical phone can reach it.

In the installed application, select **Allow connections on this network**
(**Permitir conexiones en esta red**) or **Troubleshoot connection**. Review the
displayed executable, actual TCP port, Private profile, exact local address,
interface and RFC1918 remote subnet. Tick consent and approve Windows UAC.
Only this helper is elevated; ordinary WinDrop runs without administrator rights.
Public profiles are reported and never changed automatically. Edge traversal is
blocked; no router ports or global firewall settings are modified.

Existing valid permissions are reused. Changed port/subnet/interface requires
review of a new plan; stale plans are refused. Only verified WinDrop-owned rules
for the current executable can be repaired or removed. Other applications' rules
and debug permissions are untouched. A changed installation path requires a new
exact-path grant; permissions for an old executable are reported, never reused
as proof of access to the new path. The app offers **Remove WinDrop permission**.
Interactive uninstallation offers optional cleanup with explicit confirmation
and UAC; updates and silent uninstall do not remove permissions automatically.

The legacy developer diagnostic script is optional; normal users never need
PowerShell, netsh, or manually entered IP addresses. Read-only preview:

~~~powershell
# Read-only preview. Substitute real installed exe and actual LAN IPv4.
.\scripts\installed-firewall.ps1 -Executable '<installed windrop.exe>' -Address '<LAN IPv4>'
~~~

Only after explicit owner authorization may an elevated PowerShell repeat with
-Apply. Use -Remove -Apply to remove the matching WinDrop-owned rule. Existing
rules are never overwritten; removal verifies its executable/ownership. Network
profiles, unrelated rules, router ports and firewall state are never changed.
The rc.3 installed grant was applied and verified. Real elevated deletion and
recreation remain pending because their UAC test did not complete. Physical
Safari and remote LAN acceptance remain pending too; localhost or own-LAN HTTP
200 must not be interpreted as an external-device test.

## HTTPS

Stop Direct, configure PEM certificate/key and optionally its DNS hostname, then
start it. The certificate must already be trusted by Safari and cover the IP/name.
DNS must resolve only to the chosen IPv4. Do not publish certificate private
keys. WinDrop never installs roots or disables TLS checks. HTTP requires explicit
consent and remains vulnerable to network interception and modification.

## Signing status

See [SIGNING.md](SIGNING.md) for the actual certificate-store inspection and
prepared Authenticode hook. The rc.3 production candidate has no Authenticode
or production updater signature and does not advertise working automatic updates.
A separate disposable signed A → B validation passed; it is not a production feed.
A private
GitHub prerelease, if listed in the final report, requires repository access.
Always compare the exact SHA-256 against the report and Release asset checksum.
