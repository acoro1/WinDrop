# Signed update distribution

The source repository and published prereleases are public. An anonymous GET of the rc.3 installer returned the same SHA-256 as its published checksum. GitHub Releases is viable for anonymous downloads. Existing public releases lack a production Tauri manifest and signed update assets.

## Prepared distribution design — authorization required

Use releases in `acoro1/WinDrop` with versioned HTTPS installer URLs and a separately protected preview channel manifest, such as a channel branch containing `channels/preview.json`. The branch and manifest are proposed and have yet to be provisioned. The manifest includes version, publication date, notes and `windows-x86_64` URL/signature. Use a fixed test tag or channel for prereleases. GitHub's `releases/latest` route excludes prereleases. Retain `requireSignedVersion: true`, which binds each package to its announced version, and permit only HTTPS redirects. Use signatures over the final Authenticode-signed NSIS bytes if both systems are enabled.

Before enabling a production build, verify the manifest and installer from a client with no credentials or GitHub session, require HTTPS on redirects, and check the signature against the protected distribution public key. This document is a prepared design, not authorization to publish public artifacts.

## Production key custody — operator prerequisite

No distribution key/public key or endpoint is configured in the base application. The disposable A → B validation identity is not a distribution identity and must never be activated as one.

Prepare production generation with the official `tauri signer generate --write-keys <protected path outside the repository>` command. Use a nonempty strong password entered interactively, retain it in an approved recoverable password vault, and restrict the directory ACL to the signing user and SYSTEM. Never put the password on a command line, in source, CI logs or the frontend.

Copy the encrypted private-key file and public key to an owner-approved protected external backup. Compare hashes and prove recovery by signing a disposable payload with the recovered key and verifying it against the public key. Keep the backup and vault recovery independent of this Windows account. Only then set the custody-confirmed release gate and build with `TAURI_SIGNING_PRIVATE_KEY` / `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` in the signing process environment. Clear these variables after signing.

The operator must provide the backup/vault arrangement. Before setting `WINDROP_PUBLIC_UPGRADE_VALIDATED`, publish isolated signed test A/B artifacts with a disposable identity and explicit owner authorization. An anonymous Windows client must download the public A installer, read the public HTTPS manifest, reject altered B, refuse installation during active/pending transfers, install signed B after consent and preserve preferences. Archive URLs, hashes and results without secrets. Set the custody gate separately after proving encrypted backup recovery on a trusted host. Keep a documented revocation/rekey plan. A lost Tauri key may require distributing a fresh installer with a new trust key because existing clients pin the old public key.

## Controlled A → B test

`scripts/prepare-updater-validation.ps1` creates a disposable official signing identity outside the repository in a new restricted ACL directory. Its random signing password is protected with DPAPI for the current user; it is intentionally not a recoverable production credential. The loopback TLS private key stays in the same protected directory. No OS root certificate is installed.

`scripts/build-updater-validation.ps1` builds versions A and B using a distinct product name, executable and application identifier. Only the `integration-harness` feature and exact validation identifier can include the pinned test CA. The default production feature set contains no certificate override. HTTPS and official updater signatures remain mandatory in both builds.

`scripts/updater-ab-integration.mjs` installs A separately, serves signed B over loopback HTTPS, tests signature/package/version-tamper rejection and the active-transfer installation gate, installs B, checks preferences and Direct HTTP, and verifies the main installation version was not changed. Its recorded result, rather than compilation alone, determines whether this validation passed.

References: [official Tauri updater documentation](https://v2.tauri.app/plugin/updater/), [GitHub REST Release assets](https://docs.github.com/en/rest/releases/assets).
