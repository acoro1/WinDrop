# Changelog

## 1.0.0-rc.5 — Local security and distribution candidate

- Require a publicly trusted TLS chain, valid identity and matching key before
  starting Direct in HTTPS mode. Keep explicit HTTP consent on trusted networks.
- Explain the local network permission in interactive NSIS installations. Reuse
  Windows' valid permission without requesting elevation and retain previously
  authorized WinDrop scopes for other networks.
- Prepare an approval-gated Authenticode build and signature verification.
  Keep the production updater disabled pending public signed upgrade evidence.

## 1.0.0-rc.4 — Local evaluation

- Close each Direct upload batch from confirmed file results. Lost responses can
  be reconciled with the server's SHA-256 receipt, even after the live cache is
  pruned. Late progress cannot reopen completed files.
- Allow overlapping batches. Report rejected, cancelled and failed files
  alongside verified successes, and move finished files into history.
- Preserve explicit verification of files saved by the browser and add
  installed-Release regression coverage for delayed responses and mixed batches.

## 1.0.0-rc.3 — 2026-11-17

Evaluation candidate; external LAN/Safari acceptance and production update distribution remain pending.

- Demonstrate and correct the missing installed-executable permission: the original WinDrop rule targeted only target/debug while default inbound traffic was blocked.
- Inspect effective application/profile/port/subnet/interface and user-scoped firewall policy. Show the exact permission plan, require explicit consent and UAC, verify changes, and manage only reviewed WinDrop-owned rules. Include optional uninstall cleanup; never change network profiles or global security.
- Bind permission requests to the requesting app lifecycle, reject stale plans, avoid duplicate grants and preserve unrelated rules. Public networks and unknown/blocked policy have distinct connection states.
- Distinguish server startup from externally verified reachability; clarify browser network, TLS and expired-session errors in Spanish and English.
- Verify a genuine official Tauri signed A → B upgrade in a separate installed test product over HTTPS, including manipulated packages/signatures/versions, active-transfer protection and preference preservation. Keep the production updater disabled: private assets are not anonymous and recoverable production-key custody is not established.
- Validate the final installed NSIS payload, embedded resources, automatic LAN/QR, UI/preferences, >2 GiB transfer, 20-file browser batches, streamed ZIP and cancellation without a development server.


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
