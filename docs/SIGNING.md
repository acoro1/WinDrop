# Windows Authenticode and distribution signing

Inspection on 2026-11-16 found zero code-signing certificates in
`Cert:\CurrentUser\My` and `Cert:\LocalMachine\My`. No configured signing/cloud
environment-variable names, Azure CLI/AzureSignTool command or Azure profile
directory were found. This is a check of conventional configured locations,
not proof no external hardware or account exists. No private-key files were searched,
exported or copied. The authorized publisher's legal identity is not established.

Windows SDK SignTool is available at
`C:\Program Files (x86)\Windows Kits\10\bin\10.0.19041.0\x64\signtool.exe`.
The installer and application are currently **NotSigned**. Authenticode is
separate from Tauri update signatures; a SHA-256 checksum replaces neither.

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
Windows chain validation, signs with SHA-256/RFC3161 using DigiCert's timestamp
service, and requires `signtool verify /pa /all /v`, a valid Authenticode status
and timestamp certificate. A failure stops signing. **The success path cannot
be tested until a real authorized certificate is available.** No self-signed
certificate was created for distribution. No private key is exported.

The base configuration still builds an unsigned installer for local testing.
Do not describe it as signed or tell users to bypass Windows security controls.
Signing does not promise immediate SmartScreen reputation.

## Acquisition or existing cloud provider

The publisher can obtain an OV/EV code-signing service from a trusted CA with
appropriate protected key storage, or configure a supported cloud provider,
such as Azure Artifact Signing, subject to its identity/eligibility requirements.
An existing HSM/cloud signing provider can use Tauri's custom `signCommand`.
The release workflow accepts `WINDROP_SIGN_COMMAND` only from the signing
environment and checks the resulting publisher, timestamp and chain status.
That runner/provider must be securely provisioned first; no vendor-specific
credentials or unverified service configuration is invented here.

No purchase or subscription was made. GitHub rejected enforced environment
reviewers for this private repository's plan, so signing is disabled and no
distribution secrets were uploaded. Establish supported environment protection
or an approved isolated signing system before enabling it.

Primary documentation: [Tauri Windows signing](https://v2.tauri.app/distribute/sign/windows/),
[Microsoft SignTool](https://learn.microsoft.com/en-us/windows/win32/seccrypto/signtool).
