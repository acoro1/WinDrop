# Signed updates

The Rust backend registers tauri-plugin-updater 2.14.1. Two application commands
own checks/installations; no arbitrary URL is accepted from the frontend.
The LAN browser has no Tauri privileges. Official plugin signature verification
remains mandatory. WinDrop requires HTTPS endpoints and advertised package URLs,
explicitly compares SemVer using a strictly-newer comparator, and enables
requireSignedVersion to reject an older signed artifact advertised as newer.

The dedicated Updates sidebar view is separate from general Settings. A persistent
"Check for updates automatically" preference defaults to enabled. Local configuration
is read three seconds after startup; remote checks run only when authorized by this
preference or requested manually, then at six-hour intervals. Unconfigured builds
disable check/install and explain the missing distribution signatures. An async backend mutex serializes checks/installs. Queries,
including failures, are throttled for 15 minutes per process for automatic checks;
manual retries have a two-second minimum interval. Network errors
never prevent transfers. Notes render as text. UI shows installed version, release notes, bytes, signature
verification and installation/error states. The download-finished event occurs
before signature verification; installation is shown only after verification.

Installation requires a user click and explicit confirmation. Under Direct's
state lock, begin_update refuses all nonterminal transfers and marks installation
in progress. Handlers recheck this gate under the lock when inserting offers.
After verified download, Direct stops and revokes sessions. Errors release the
gate. Official Windows installation may close/reopen WinDrop; Windows itself is
never restarted. The official plugin buffers the installer in memory, separately
from the bounded streaming used for transferred files.

## Current state and key custody

Base configuration disables updater artifacts and supplies no endpoint/fake key.
This is fail-closed preparation, not a verified updatable release. The verified
repository is acoro1/WinDrop (private). No signing-key environment variables,
managed distribution vault or verified recoverable backup were established.
No production distribution private key was generated: this execution cannot guarantee the
required protected custody and future recovery. No private keys were searched
for or printed. Update activation remains BLOCKED pending that intervention.

In rc.3, a real signed installation A → B **passed** using a disposable official
Tauri identity, separate application ID/product/install directory and pinned
loopback HTTPS test CA. Tampered packages, invalid signatures and mismatched
signed versions were rejected; an unfinished transfer blocked installation;
preferences and Direct worked after the successful upgrade. No Windows trust
roots were installed. This verifies the integration, not a production update
feed. The shipped default executable contains no test CA or endpoint override.
See [UPDATE-DISTRIBUTION.md](UPDATE-DISTRIBUTION.md) for reproduction, key recovery
requirements and the prepared public-artifact/private-source strategy. Public
artifact publication requires separate authorization and has not occurred.

1. The maintainer generates a real key with npx tauri signer generate, using an
   output path OUTSIDE this repository/artifacts/installer. Protect its password
   and keep an encrypted offline recovery copy.
2. Protect TAURI_SIGNING_PRIVATE_KEY and TAURI_SIGNING_PRIVATE_KEY_PASSWORD in
   a restricted CI release environment. Never expose them to pull-request jobs.
3. Set WINDROP_UPDATE_PUBLIC_KEY to the real public key and GITHUB_REPOSITORY
   to acoro1/WinDrop. Set WINDROP_UPDATE_ENDPOINT to a verified HTTPS manifest
   endpoint suitable for the intended release channel; never embed credentials.
   Set WINDROP_UPDATE_CUSTODY_CONFIRMED=true only after protection and encrypted
   recovery have actually been established.
4. Run node scripts/prepare-release.mjs. It refuses missing key configuration
   and writes public-only artifacts/tauri.release.json.
5. Build with npm run build -- --ci --bundles nsis --config artifacts/tauri.release.json.
6. Attach the real installer/signature and latest.json generated from the actual
   version, date, notes, windows-x86_64 target, HTTPS asset URL and Tauri signature.
   Verify the signature using the public key and download links anonymously.

Tauri update signatures and Windows Authenticode are distinct. The former
authenticate updates, while the latter identify the executable publisher.
Losing/changing a key can strand installed clients; plan a signed rotation.
Never weaken verification to recover from missing keys.

The updater now applies `https_only(true)` to both official-plugin HTTP clients,
covering every redirect as well as the initially advertised URL. A local real
TLS-to-HTTP test reproduced plaintext fallback before the correction, failed
as expected, then passed after the fix. This transport regression is **not** a
signed package verification or a real application upgrade test.

The private repository's release environment exists but its plan rejected
required-reviewer protection (HTTP 422). No signing secrets were uploaded. The
manual signing job remains disabled; it also checks for enforced reviewers
before the step receiving key material. Do not treat an environment name as
protection. See [SIGNING.md](SIGNING.md).

GitHub releases/latest excludes prereleases. Test rc builds with an explicit
test manifest endpoint before promoting a stable version. A private repository
requires authenticated assets: never embed a GitHub PAT in installed clients.
Use an appropriate public signed distribution endpoint or separately designed
authentication. Do not change repository visibility to bypass this requirement.

## Validation still required

Direct's active-transfer gate and rejection of new offers are regression-tested.
The plugin compiles and its unconfigured state is visible. Still pending:
signed N → N+1 install/reopen, current/newer/older server fixtures, unreachable
GitHub, interrupted download, wrong signature, modified package, installed
endpoint detection and preference retention. No real update was installed here.

For isolated acceptance, use a disposable Windows account/VM with WebView2 and
an HTTPS test endpoint. Build versions A and B with the same protected signing
key/public key; install A, set a receive folder/theme/concurrency, start a real
transfer, publish B's real signed installer and manifest. Check detection and
notes, consent, refusal while transfers are pending/active, then finish transfers
and install B. Reopen and verify version/settings/history/originals. Repeat with
a package byte changed, a signature from a different test key, a version/signature
mismatch, older/equal versions, disconnected HTTPS and an interrupted download.
Each invalid case must refuse installation and leave A working. Keep these
fixtures separate from the real distribution channel and retain redacted logs.
