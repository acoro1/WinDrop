# Security policy

WinDrop is in prerelease evaluation. The default Windows build excludes
experimental Native TLS, which has a known upstream crypto timing advisory.
Distributable builds use the default features.

The repository is public. Use the private vulnerability reporting option on
the repository Security tab when available. Otherwise, use contact information
published by the [maintainer](https://github.com/acoro1) to arrange a private
channel before sharing sensitive details.
Do not disclose an exploit, personal files, tokens or certificate keys in public issues.

Include the version/commit, Windows version, affected component, minimal
reproduction with test-owned files, impact and redacted logs. Coordinate disclosure
with the maintainer after a fix and affected-version assessment.

HTTP is plaintext and explicitly opt-in. A network attacker can observe or alter
transfers and the delivered browser client. For sensitive data, use HTTPS with
a valid public chain and a name that the other device can resolve to WinDrop.
rc.5 checks the name, dates, chain and key before presenting a TLS invitation.
Browser trust and connection checks still apply. Keep Defender, SmartScreen and
the firewall active. [Direct HTTPS](docs/TLS.md).

Pairing invitations expire after two minutes or one use. Desktop approval and
the matching code precede transfer access. Session cookies are HttpOnly and
SameSite, with Secure over TLS. Exact Host/Origin checks and subnet scoping
constrain requests. Downloads and accepted uploads verify SHA-256. A dedicated
user-consented helper applies the WinDrop firewall grant, limited to a Private
profile, application path, TCP port, interface, local address and remote subnet.

Logs and histories can contain file names, peer labels, local paths and network
addresses. Review and redact diagnostics before sharing. Omit keys, QR URLs and
session material. The published packages use SHA-256 checksums. Authenticode
and Tauri updater signatures have distinct checks and the public updater is
currently disabled. [Signing status](docs/SIGNING.md).

See [the security audit](docs/SECURITY-AUDIT.md) for scope, findings and limits.
