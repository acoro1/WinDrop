# Changelog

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
