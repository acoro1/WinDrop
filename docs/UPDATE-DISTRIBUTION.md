# Signed update distribution

The source repository remains private. An anonymous HEAD request for the rc.2 installer on its private Release returns HTTP 404. A normal installed client cannot use that address without authentication. No GitHub PAT may be embedded in WinDrop.

## Prepared distribution design — authorization required

Use a separate public binary-only repository, for example `acoro1/WinDrop-updates`, only after the owner explicitly authorizes publishing artifacts. Keep the source repository private. Public content would contain versioned NSIS installers, official Tauri signatures, SHA-256 checksums, release notes and channel manifests; never signing private keys, passwords, certificates with private keys, personal configuration or GitHub credentials.

Store an anonymous HTTPS preview manifest at `https://raw.githubusercontent.com/acoro1/WinDrop-updates/main/channels/preview.json`. Each manifest references immutable versioned Release assets in that distribution repository. Do not use `releases/latest` for prereleases: GitHub excludes them from that route. The manifest includes version, publication date, notes and `windows-x86_64` URL/signature. Retain `requireSignedVersion: true`; official signing binds each package to its announced version.

Before enabling a production build, verify the manifest and installer from a client with no credentials or GitHub session, require HTTPS on redirects, and check the signature against the protected distribution public key. This document is a prepared design, not authorization to publish public artifacts.

## Production key custody — operator prerequisite

No distribution key/public key or endpoint is configured in the base application. The disposable A → B validation identity is not a distribution identity and must never be activated as one.

Prepare production generation with the official `tauri signer generate --write-keys <protected path outside the repository>` command. Use a nonempty strong password entered interactively, retain it in an approved recoverable password vault, and restrict the directory ACL to the signing user and SYSTEM. Never put the password on a command line, in source, CI logs or the frontend.

Copy the encrypted private-key file and public key to an owner-approved protected external backup. Compare hashes and prove recovery by signing a disposable payload with the recovered key and verifying it against the public key. Keep the backup and vault recovery independent of this Windows account. Only then set the custody-confirmed release gate and build with `TAURI_SIGNING_PRIVATE_KEY` / `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` in the signing process environment. Clear these variables after signing.

The operator must provide the backup/vault arrangement. Until recovery and anonymous distribution are verified, production updates remain **BLOCKED**, even if a controlled signed A → B test succeeds. Authenticode is separate and is not supplied by a Tauri updater signature.

## Controlled A → B test

`scripts/prepare-updater-validation.ps1` creates a disposable official signing identity outside the repository in a new restricted ACL directory. Its random signing password is protected with DPAPI for the current user; it is intentionally not a recoverable production credential. The loopback TLS private key stays in the same protected directory. No OS root certificate is installed.

`scripts/build-updater-validation.ps1` builds versions A and B using a distinct product name, executable and application identifier. Only the `integration-harness` feature and exact validation identifier can include the pinned test CA. The default production feature set contains no certificate override. HTTPS and official updater signatures remain mandatory in both builds.

`scripts/updater-ab-integration.mjs` installs A separately, serves signed B over loopback HTTPS, tests signature/package/version-tamper rejection and the active-transfer installation gate, installs B, checks preferences and Direct HTTP, and verifies the main installation version was not changed. Its recorded result, rather than compilation alone, determines whether this validation passed.

References: [official Tauri updater documentation](https://v2.tauri.app/plugin/updater/), [GitHub REST Release assets](https://docs.github.com/en/rest/releases/assets).
