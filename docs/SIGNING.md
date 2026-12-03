# Windows Authenticode and distribution signing

Inspection on 2026-12-03 found no code-signing certificate in the current-user
or machine personal Windows stores, and no configured SignPath or Tauri signing
environment variables. The authorized publisher identity remains to be established.

Windows SDK SignTool is available at
`C:\Program Files (x86)\Windows Kits\10\bin\10.0.19041.0\x64\signtool.exe`.
The evaluation installer and application are **NotSigned**. Authenticode
establishes the Windows publisher and integrity of the PE. Tauri validates its
own signature over the final update package. SHA-256 is available for comparing
downloads with published checksums.

## SignPath Foundation setup

Use the [application dossier](../SIGNPATH-APPLICATION.md) and
[license audit](SIGNPATH-LICENSE-AUDIT.md) to apply. Run the workflow with
`sign` disabled to rehearse without SignPath. After approval, complete these steps.

1. Protect `master` on `acoro1/WinDrop` with mandatory code review. Enable
   MFA for signing roles. Create the `authenticode` GitHub environment, allow
   only protected `master`, add independent required reviewers, enable
   **Prevent self-review**, and disable **Allow administrators to bypass
   configured protection rules**. [GitHub environments](https://github.com/acoro1/WinDrop/settings/environments).
2. Connect SignPath's GitHub.com Trusted Build System. Configure Origin
   Verification for `https://github.com/acoro1/WinDrop` and restrict signing
   to `refs/heads/master` and the reviewed `.github/workflows/signpath.yml`
   workflow. Apply the [pipeline policy](../.github/signpath/pipeline-policy.yml)
   for GitHub-hosted runners and no reruns. Start a fresh dispatch if a run
   fails. [Official connector instructions](https://docs.signpath.io/trusted-build-systems/github).
3. Import the XML configurations with exact slugs
   [`windrop-app`](../.github/signpath/windrop-app.xml) and
   [`windrop-nsis`](../.github/signpath/windrop-nsis.xml). Each expects one PE
   in the GitHub artifact ZIP and checks the product and version. Associate
   the approved production certificate and require manual approval for each
   request. Create a submission-only CI token with no approval rights.
4. Configure the following values. Then dispatch **WinDrop Authenticode
   candidate** on `master` with `sign` enabled. Review the GitHub environment
   approvals and both independent SignPath requests.

| GitHub setting | Value |
| --- | --- |
| Repository variable `SIGNPATH_ORGANIZATION_ID` | Actual SignPath organization ID. |
| Repository variable `SIGNPATH_PROJECT_SLUG` | Approved project slug. |
| Repository variable `SIGNPATH_POLICY_SLUG` | Approved policy slug with manual approval. |
| Repository variable `WINDROP_CERTIFICATE_SUBJECT` | The exact certificate subject as reported by Windows, including every attribute and its order. Confirm it with SignPath. |
| Environment secret `SIGNPATH_API_TOKEN` | Submission-only token in the protected `authenticode` environment. |
| Repository variable `WINDROP_SIGNPATH_ENABLED` | `true` after the controls above are effective. |

### Eligibility evidence

| Requirement | Evidence or open item |
| --- | --- |
| Existing public open-source project and releases | GitHub API reports public, non-fork, MIT, default branch `master`. Public NSIS prereleases rc.1–rc.3 are downloadable anonymously. Use the source and release URLs in README. |
| Code origin and dependency licenses | The source history is visible along with a pinned Rust Git dependency and Cargo/npm lockfiles. Review the [dependency inventory](DEPENDENCIES.json), [license texts](../THIRD_PARTY_LICENSES.txt), application assets, and WebView2 bootstrapper/system-component treatment with the Foundation. The license inventory includes build/test tools as well as shipped dependencies. No complete IP ownership attestation has been made. |
| Maintainers and approvers | Provide repository maintainer, reviewers and independent signing approver identities with permission to list them. Configure repository branch protection and the `authenticode` environment with required reviewers, prevention of self-review and branch restriction. Provide/support the declared roles on the project and download pages. |
| Verifiable builds | Use GitHub-hosted Windows runners, protected source, locked dependencies, pinned actions and published build instructions. The Foundation terms require verifiable source-to-binary origin and manual release approval. A bit-for-bit reproducible Windows build has not been demonstrated. Save toolchain versions and compare two unsigned builds if the Foundation asks for reproducibility evidence. |
| Privacy and installer | Review the network behavior below, verify third-party terms and include the code signing policy and privacy link in release notes. The installer describes LAN permission and uses the user's confirmation before Windows firewall elevation in the app. |

Foundation signing is free for approved projects. Foundation approval and
identity review are pending. Apply after the maintainer
has confirmed the roles, code/artifact origin and dependency scope. The draft
policy covers work already staged in the repository. [Terms](https://signpath.org/terms)
· [Application](https://signpath.org/apply) · [Trusted GitHub builds](https://docs.signpath.io/trusted-build-systems/github).

### Candidate verification

Configure two PE Authenticode artifacts with exact names `windrop.exe` and
`WinDrop-Setup-x64.exe`. The connector receives each original GitHub artifact
ID so SignPath can verify its origin. The first signed EXE is packaged verbatim and
the second request signs the resulting NSIS. The workflow verifies publisher,
chain, timestamp and a deliberately modified copy of each file, then verifies
the installed EXE hash equals the signed input. It uploads a CI artifact for
review and has no GitHub release write permission. The workflow has yet to run
with real SignPath credentials. The embedded NSIS uninstaller and
`windrop-diag.exe` are separate unsigned payloads. CI also checks the installed
diagnostic executable against the SHA-256 from the build. The Tauri signing hook can sign the uninstaller when
using a provider that supports signing at bundle time. Verify installed PE
payloads, including the uninstaller when separately signed. [Artifact formats](https://docs.signpath.io/artifact-configuration/reference).

Local validation on 2026-12-03 built the locked x64 Release and bundled it
from a clean source snapshot with only the staged application and diagnostic
binaries. An NSIS variant with a separate product name and installation
identity successfully installed, launched the embedded UI and uninstalled.
Both installed executables matched their pre-bundle SHA-256 hashes. The
registered rc.4 installation kept the same version and executable hash.
SignTool returned “No signature found” for both unsigned release candidates.
The GitHub-hosted run, SignPath response and positive timestamp, chain and
tamper checks remain pending.

### Network privacy

Direct exchanges files with devices the operator approves. Local history and
diagnostic exports may include names, paths and network details. Review them
before sharing. The current-user installer may contact Microsoft for WebView2.
WinDrop's project links open on user request. This candidate ships with the
updater disabled. A future activated updater contacts the configured HTTPS
release source on schedule and asks before installation. Signing providers see
release binaries in CI. They have no role in user transfers.

## Prepared store-certificate integration

After obtaining a trusted code-signing certificate for the actual authorized
publisher, provision its private-key access in the restricted signing account.
Set only public metadata in `WINDROP_CERTIFICATE_THUMBPRINT` and
`WINDROP_CERTIFICATE_SUBJECT` (the exact certificate subject). Run:

```powershell
powershell -NoProfile -File scripts/prepare-authenticode.ps1
npm run build -- --ci --bundles nsis --config artifacts/tauri.authenticode.json
```

Tauri invokes `scripts/sign-windows.ps1` for executable/installer signing. The
hook checks dates, code-signing EKU, private-key access, exact publisher and
Windows chain validation, then signs with SHA-256/RFC3161. The reusable
`scripts/verify-authenticode.ps1` checks `signtool verify /pa /all /tw /v`,
the timestamp certificate and publisher. Its `-VerifyTamper` option changes a
PE section in a temporary copy and requires Windows to report a hash mismatch.
The success path requires a real authorized certificate.

The base configuration still builds an unsigned installer for local testing.
Do not describe it as signed or tell users to bypass Windows security controls.
Signing does not promise immediate SmartScreen reputation.

## Acquisition or existing cloud provider

Microsoft documents Azure Artifact Signing at approximately US$9.99/month.
Public Trust requires identity validation and is available for organizations
in the USA, Canada, EU and UK, and individuals in the USA and Canada.
Microsoft estimates conventional OV code-signing certificates at US$150–300/year,
with CA-specific verification, availability and HSM/token requirements. For an
individual outside the Azure-supported region, check whether a CA accepts the
publisher's actual legal identity before buying. SmartScreen reputation
can take time for SignPath, Artifact Signing and OV. Signing does not disable
SmartScreen, Defender or Smart App Control. [Microsoft signing options](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/code-signing-options)
· [Artifact Signing onboarding](https://learn.microsoft.com/en-us/azure/artifact-signing/quickstart).
An existing HSM/cloud signing provider can use Tauri's custom `signCommand`.
The release workflow accepts `WINDROP_SIGN_COMMAND` only from the signing
environment and checks the resulting publisher, timestamp and chain status.
That runner/provider must be securely provisioned first; no vendor-specific
credentials or unverified service configuration is invented here.

GitHub supports protected environments with required reviewers in public
repositories. Enforce review and environment protection before provisioning
the keys or enabling signing. [GitHub environment protection](https://docs.github.com/en/actions/reference/workflows-and-actions/deployments-and-environments).

Primary documentation: [Tauri Windows signing](https://v2.tauri.app/distribute/sign/windows/),
[Microsoft SignTool](https://learn.microsoft.com/en-us/windows/win32/seccrypto/signtool).
