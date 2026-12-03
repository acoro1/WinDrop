// Inventory source inputs separately from the resources distributed in Windows.
import { spawnSync } from 'node:child_process';
import { mkdir, readFile, writeFile } from 'node:fs/promises';
import { dirname } from 'node:path';

const output = process.argv[2] ?? 'artifacts/signpath/LICENSE-SCOPE.json';
const metadata = spawnSync('cargo', [
  'metadata', '--locked', '--all-features', '--format-version', '1',
  '--manifest-path', 'src-tauri/Cargo.toml',
], { encoding: 'utf8', windowsHide: true, maxBuffer: 64 * 1024 * 1024 });
if (metadata.status !== 0) throw new Error(metadata.stderr || 'Cargo metadata failed');
const json = async file => JSON.parse(await readFile(file, 'utf8'));
const shipped = await json('docs/DEPENDENCIES.json');
const lock = await json('package-lock.json');
const { packages } = JSON.parse(metadata.stdout);
const windowsEntries = new Set(shipped.packages.map(p => `${p.ecosystem}:${p.name}@${p.version}`));
const cargo = packages
  .filter(p => p.source)
  .map(({name,version,license,license_file,source,repository}) => ({
    name, version, license, licenseFileDeclared: !!license_file, source, repository,
    inDefaultWindowsInventory: windowsEntries.has(`cargo:${name}@${version}`),
  }))
  .sort((a,b) => a.name.localeCompare(b.name) || a.version.localeCompare(b.version));
const npm = Object.entries(lock.packages).filter(([path]) => path)
  .map(([path,p]) => ({
    path, version:p.version, license:p.license ?? null, dev:!!p.dev, optional:!!p.optional,
    inShippedNpmInventory:windowsEntries.has(`npm:${path.split('node_modules/').at(-1)}@${p.version}`),
  }));
const report = {
  projectLicense: 'MIT (LICENSE)',
  defaultWindowsInventoryEntries: shipped.packages.length,
  missingLicenseTexts: shipped.missingLicenseFiles,
  cargo,
  npm,
  packagesRequiringDeclarationReview: [
    ...cargo.filter(p => !p.license),
    ...npm.filter(p => !p.license),
  ],
};
await mkdir(dirname(output), { recursive:true });
await writeFile(output, JSON.stringify(report,null,2)+'\n');
console.log(JSON.stringify({
  npmLockedEntries:npm.length, cargoAllFeaturesAllTargets:cargo.length,
  defaultWindowsInventoryEntries:shipped.packages.length, missingLicenseTexts:shipped.missingLicenseFiles,
  packagesRequiringDeclarationReview:report.packagesRequiringDeclarationReview.length,
}));
if (shipped.missingLicenseFiles.length) process.exitCode = 1;
