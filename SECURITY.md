# Security policy

WinDrop 1.0.0-rc.1 is a prerelease under evaluation. There is no supported stable
version yet. The default Windows build excludes experimental Native TLS, which
has a known upstream crypto timing advisory. Do not distribute Native-enabled builds.

The repository is currently private. Authorized collaborators can contact the
maintainer through an existing private repository discussion or issue. Other
reporters should use contact information the maintainer chooses to publish on
their [GitHub profile](https://github.com/acoro1) to arrange a private channel
before sharing sensitive details. GitHub private vulnerability reporting could
not be enabled for this private repository (API returned 404). No dedicated
email or response-time guarantee is established.
Do not disclose an exploit, personal files, tokens or certificate keys in public issues.

Include the version/commit, Windows version, affected component, minimal
reproduction with test-owned files, impact and redacted logs. Coordinate disclosure
with the maintainer after a fix and affected-version assessment.

HTTP is plaintext and explicitly opt-in. A network attacker can observe or alter
transfers and the delivered browser client. QR pairing and SHA-256 do not provide
confidentiality or protection against an active HTTP intermediary. Use HTTPS with
an already-trusted certificate for sensitive data. Never disable Defender,
SmartScreen or the firewall to install or use WinDrop.

See [the security audit](docs/SECURITY-AUDIT.md) for scope, findings and limits.
