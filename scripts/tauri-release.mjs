import { spawnSync } from 'node:child_process';
import { homedir } from 'node:os';
import { resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = fileURLToPath(new URL('../', import.meta.url));
const cli = fileURLToPath(new URL('../node_modules/@tauri-apps/cli/tauri.js', import.meta.url));
const flags = (process.env.CARGO_ENCODED_RUSTFLAGS?.split('\x1f') ??
  (process.env.RUSTFLAGS ?? '').split(/\s+/)).filter(Boolean);

for (const [source, replacement] of [
  [homedir(), '/build/home'],
  [process.env.CARGO_HOME, '/build/cargo'],
  [process.env.RUSTUP_HOME, '/build/rustup'],
  [root, '/build/windrop'],
]) {
  if (!source) continue;
  const nativePath = resolve(source);
  for (const prefix of new Set([nativePath, nativePath.replaceAll('\\', '/')])) {
    flags.push(`--remap-path-prefix=${prefix}=${replacement}`);
  }
}

const result = spawnSync(process.execPath, [cli, ...process.argv.slice(2)], {
  cwd: root,
  env: { ...process.env, CARGO_ENCODED_RUSTFLAGS: flags.join('\x1f') },
  stdio: 'inherit',
});
if (result.error) throw result.error;
process.exitCode = result.status ?? 1;
