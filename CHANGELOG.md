# Changelog

## 1.0.0-rc.2 — 2026-11-17

Evaluation prerelease; physical Safari acceptance remains pending.

- Inspect physical Windows adapters, Private profiles, default routes and network identities; automatically recommend Wi-Fi or Ethernet and exclude virtual/VPN adapters.
- Remember explicit HTTP consent per private network and address, reconnect when authorized, regenerate expired QR invitations, and defer network migration while transfers remain unfinished.
- Provide simple connection troubleshooting and a separate explicit-consent/UAC firewall helper scoped to the current executable, local address/interface, TCP port and private subnet. No automatic firewall changes.
- Split general/advanced settings and move signed updates into dedicated sidebar navigation with a persistent automatic-check preference. Unconfigured update controls are disabled.
- Add centralized Spanish/English/automatic translations, live language changes, persistent language/theme preferences and author credits.
- Add isolated Release validation profiles so integration tests do not write personal settings or history. Preserve the existing transfer engine and security gates.

## 1.0.0-rc.1

Release candidate; not a fully verified stable release.

- Direct browser pairing using temporary QR invitations and Windows approval.
- Original-byte bidirectional batches, bounded concurrency, per-file/global
  progress and cancellation, safe retries and SHA-256 verification.
- Streaming ZIP64 downloads with originals, collision-safe names and hash manifest.
- Persistent settings/history, destination changes, themes and notifications.
- Official Tauri updater integration; distribution remains disabled until key
  custody, signed packages and an actual version-to-version upgrade are verified.
- Enforce HTTPS on every updater redirect, with a real TLS-to-HTTP regression.
- Wait for stream state publication before validating fast/empty download receipts,
  with a deterministic real-HTTP regression for the hosted-CI failure.
- Windows CI and protected manual release draft preparation, dependency/license
  checks and optional Authenticode signing configuration.
- Native/AWDL research retained as experimental; no working native AirDrop claim.

See [FINAL-REPORT.md](docs/FINAL-REPORT.md) for the current installer, hashes,
executed checks and remaining acceptance requirements.
