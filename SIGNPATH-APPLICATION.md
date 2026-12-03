# WinDrop — SignPath Foundation application dossier

Prepared for submission by the maintainer. The technical workflow and policy are in this worktree. Signing activation and provider eligibility are pending.

## Copy-ready English project description

> WinDrop is an open-source Windows application for transferring original files between a PC and a web browser on the same local network. The user opens a temporary invitation via QR, compares a pairing code and approves the connection in Windows. The browser can then send or receive files without a separate mobile app. The project includes integrity verification with SHA-256, streaming for large files and cancellable transfers.
>
> WinDrop is built with Rust, Tauri and TypeScript under the MIT license. The repository and Windows NSIS evaluation releases are public. We are applying for Authenticode signing for our Windows x64 application and NSIS installer. Our GitHub Actions workflow builds from the reviewed source and locked dependencies on GitHub-hosted Windows runners, submits the application and installer as two separate signing requests and verifies the returned artifacts with Microsoft SignTool. The NSIS package contains the signed application byte for byte.
>
> Direct is the public file-transfer feature. The installer also includes a separate, unsigned WinDrop diagnostic CLI for local wireless interoperability. It can observe AWDL frames when Npcap is installed separately, and its explicit monitor-mode option may interrupt Wi-Fi. We are not requesting a signature for the diagnostic CLI. The Windows package does not redistribute Npcap. Its standard build uses the Windows WebView2 runtime and can download Microsoft’s bootstrapper when the runtime is missing. The dependency audit separately identifies the public CCADB data incorporated through webpki-roots, open-source dependencies and build-only inputs. Please confirm whether these aspects of the distributed candidate fit the Foundation’s policy.

## Form data and evidence

| Field | Answer or action |
| --- | --- |
| Project | WinDrop |
| Maintainer / applicant | Álvaro C. Gualda, GitHub `acoro1`. Enter your own contact email and account details directly in the form. |
| Source and project homepage | [github.com/acoro1/WinDrop](https://github.com/acoro1/WinDrop) |
| License | [MIT for WinDrop](https://github.com/acoro1/WinDrop/blob/master/LICENSE). Attach the [license and origin audit](docs/SIGNPATH-LICENSE-AUDIT.md) and disclose the dependency exceptions in it. |
| Existing binary releases | [GitHub Releases](https://github.com/acoro1/WinDrop/releases). Use [rc.3, the latest public NSIS evaluation release](https://github.com/acoro1/WinDrop/releases/tag/v1.0.0-rc.3) to show the distribution format. Local rc.4 and rc.5 are not public release evidence. |
| Project reputation and control | You own the public repository. Point to commit history, release notes, public test reports and any genuine community or user evidence you can verify. The Foundation assesses project reputation and publishes no guaranteed acceptance threshold. |
| Requested certificate and format | SignPath Foundation OSS Authenticode for Windows x64, `windrop.exe` and `WinDrop-Setup-x64.exe`. The two ZIP artifact configurations carry one WinDrop PE each. The bundled `windrop-diag.exe` and NSIS uninstaller are separate unsigned payloads in this design. |
| Trusted build system | GitHub.com and GitHub-hosted Windows runners. Repository `acoro1/WinDrop`, protected branch `master`, workflow `.github/workflows/signpath.yml`. Share a successful unsigned rehearsal run URL after it is available. |
| Signing and privacy policy | [Code signing policy](CODE-SIGNING-POLICY.md). After you push the reviewed files, use its public GitHub URL and link it on the download page. |
| Signing roles | Confirm submitter, committers, reviewers and independent approvers with genuine GitHub/SignPath accounts. Enable MFA. The repository currently identifies the maintainer. No other identity or approval is assumed. |

## Submit the application

1. Review the [eligibility audit](docs/SIGNPATH-LICENSE-AUDIT.md). Confirm authorship and distribution rights for project assets, the responsible team members and their MFA. Include the open questions about CCADB data, WebView2 and the optional AWDL diagnostics in the application.
2. Push a reviewed commit containing the dossier, code signing policy and workflow to the public repository. Protect `master`. Run **Actions → WinDrop Authenticode candidate → Run workflow** with `sign` disabled, and keep the run URL. Add a **Code signing policy** link to the public release/download page. Correct the historical private-repository wording if you update the existing release notes.
3. Open the [official Foundation application](https://signpath.org/apply). Enter your contact details, paste the description and supply the source, license, public release and CI links above. Confirm the [current Foundation terms](https://signpath.org/terms) yourself and submit.
4. After the Foundation responds and confirms scope, follow [the post-approval setup](docs/SIGNING.md). Use the issued organization ID, project and policy slugs, and the scoped submission token. Import the XML configurations and activate signing only after repository and provider approval controls are in place.

### Release/download-page text

Before approval, add a section headed **Code signing policy** and link to the GitHub-hosted `CODE-SIGNING-POLICY.md`. Describe existing unsigned releases as such.

After confirming the first real signature and approval, use the Foundation’s required attribution in the policy and signed release notes: “Free code signing provided by [SignPath.io](https://about.signpath.io/), certificate by [SignPath Foundation](https://signpath.org/)”. Include the confirmed role list and privacy link in the policy, and attach the verified artifact checksums to the specific signed release.
