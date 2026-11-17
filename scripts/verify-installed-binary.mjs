// Tauri bundles NSS into NSIS, then restores UNK in target/release after bundling.
// Require exact byte equality after this single, known three-byte marker change.
import {readFile} from 'node:fs/promises';
import assert from 'node:assert/strict';
const [sourcePath,installedPath]=process.argv.slice(2);
const source=await readFile(sourcePath),installed=await readFile(installedPath);
if(!source.equals(installed)){
 const marker=Buffer.from('BUNDLE_TYPE_VAR_UNK'),index=source.indexOf(marker);
 assert(index>=0&&source.indexOf(marker,index+1)===-1,'Expected one unbundled Tauri marker');
 Buffer.from('NSS').copy(source,index+marker.length-3);
 assert(source.equals(installed),'Installed binary differs beyond the expected Tauri NSIS bundle marker');
}
console.log('Installed executable matches Release code/resources (expected Tauri NSIS marker accepted).');
