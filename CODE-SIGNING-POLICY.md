# Code signing policy

WinDrop is preparing a request to SignPath Foundation. The current public evaluation installers are unsigned. The Foundation must approve the project before it can use the certificate. If approved, SignPath Foundation is the certificate publisher.

## Who can sign

The WinDrop project and repository are maintained by [Álvaro C. Gualda (@acoro1)](https://github.com/acoro1). The maintainer must publish the confirmed list of committers, reviewers and signing approvers before activation. Each proposed external change receives a maintainer review. Each signing request receives independent approval. Team members use MFA for GitHub and SignPath.

## What can be signed

Only WinDrop's own Windows executable and outer NSIS installer are submitted. The source must come from the protected `master` branch of [acoro1/WinDrop](https://github.com/acoro1/WinDrop) using the reviewed GitHub Actions workflow and GitHub-hosted Windows runners. SignPath verifies the origin of each request against that repository and the authorized branch. Both PEs must carry product name `WinDrop` and the same exact product version.

The installer embeds the signed application without modification. The included diagnostic CLI and the NSIS uninstaller are separate unsigned payloads. Verification checks the Windows trust chain, timestamp, publisher, and integrity. The published SHA-256 manifest identifies the reviewed files. Changes to package scope, build logic or dependencies require review before a signing request. The workflow retains an unsigned rehearsal mode and signed candidates are review artifacts.

## Privacy policy

Direct exchanges files with devices the operator explicitly pairs and authorizes. WinDrop keeps transfer history, settings and optional diagnostics on the PC. An exported diagnostic may contain names, file paths and network information. Review these exports before sharing them.

The NSIS installer may download Microsoft’s WebView2 Evergreen bootstrapper if Windows lacks the runtime. An operator-enrolled HTTPS pilot sends the selected private IP address and public certificate request to the configured certificate service. The private key remains on the PC. This service is inactive in unenrolled installations. GitHub hosts the source and build artifacts. SignPath receives publication binaries and build provenance after activation. Those services do not handle user files sent through Direct. [Microsoft Privacy Statement](https://privacy.microsoft.com/privacystatement) · [GitHub Privacy Statement](https://docs.github.com/en/site-policy/privacy-policies/github-general-privacy-statement) · [SignPath Privacy Policy](https://about.signpath.io/privacy-policy).

Use the [security reporting instructions](SECURITY.md) for a suspected source or signing compromise. The maintainer pauses distribution and coordinates review or revocation with SignPath. [Signing setup](docs/SIGNING.md) · [Foundation terms](https://signpath.org/terms).
