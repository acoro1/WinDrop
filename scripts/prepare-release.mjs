// Public configuration only. The signing private key belongs in an external secret store.
import {mkdir,writeFile,readFile} from 'node:fs/promises';
const repository=process.env.GITHUB_REPOSITORY, pubkey=process.env.WINDROP_UPDATE_PUBLIC_KEY;
if(!repository||!/^[-\w.]+\/[-\w.]+$/.test(repository))throw Error('Set GITHUB_REPOSITORY to the verified EXISTING owner/repository.');
if(!pubkey||!Buffer.from(pubkey,'base64').toString().includes('untrusted comment: minisign public key:'))throw Error('A real Tauri minisign public key is required. No placeholder keys are accepted.');
if(!process.env.TAURI_SIGNING_PRIVATE_KEY)throw Error('Configure TAURI_SIGNING_PRIVATE_KEY securely; never commit it.');
const config=JSON.parse(await readFile('src-tauri/tauri.conf.json','utf8'));
if(!config.version.match(/^\d+\.\d+\.\d+(?:-[\w.]+)?$/))throw Error('Invalid version.');
await mkdir('artifacts',{recursive:true});
await writeFile('artifacts/tauri.release.json',JSON.stringify({bundle:{createUpdaterArtifacts:true},plugins:{updater:{pubkey,requireSignedVersion:true,endpoints:[`https://github.com/${repository}/releases/latest/download/latest.json`],windows:{installMode:'basicUi'}}}},null,2));
console.log('Public release configuration prepared. Build with --config artifacts/tauri.release.json. Distribution still requires audit, signatures and installation validation.');
