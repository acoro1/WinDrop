// Public configuration only. The signing private key belongs in an external secret store.
import {mkdir,writeFile,readFile} from 'node:fs/promises';
const repository=process.env.GITHUB_REPOSITORY, pubkey=process.env.WINDROP_UPDATE_PUBLIC_KEY;
if(!repository||!/^[-\w.]+\/[-\w.]+$/.test(repository))throw Error('Set GITHUB_REPOSITORY to the verified EXISTING owner/repository.');
if(!pubkey||!Buffer.from(pubkey,'base64').toString().includes('untrusted comment: minisign public key:'))throw Error('A real Tauri minisign public key is required. No placeholder keys are accepted.');
if(!process.env.TAURI_SIGNING_PRIVATE_KEY)throw Error('Configure TAURI_SIGNING_PRIVATE_KEY securely; never commit it.');
if(process.env.WINDROP_UPDATE_CUSTODY_CONFIRMED!=='true')throw Error('Protected key custody and a recoverable encrypted backup must be established before activation.');
if(process.env.WINDROP_PUBLIC_UPGRADE_VALIDATED!=='true')throw Error('Validate a signed installed A → B upgrade through anonymous public assets before enabling the release updater.');
const endpoint=process.env.WINDROP_UPDATE_ENDPOINT;
let url;try{url=new URL(endpoint);}catch{throw Error('Set the verified HTTPS update endpoint explicitly, including for prereleases and private repositories.');}
if(url.protocol!=='https:'||url.username||url.password||url.hash||url.search)throw Error('Update endpoint must be HTTPS without credentials, query secrets or fragments.');
const config=JSON.parse(await readFile('src-tauri/tauri.conf.json','utf8'));
if(!config.version.match(/^\d+\.\d+\.\d+(?:-[\w.]+)?$/))throw Error('Invalid version.');
await mkdir('artifacts',{recursive:true});
await writeFile('artifacts/tauri.release.json',JSON.stringify({bundle:{createUpdaterArtifacts:true},plugins:{updater:{pubkey,requireSignedVersion:true,endpoints:[url.href],windows:{installMode:'basicUi'}}}},null,2));
console.log('Public release configuration prepared. Build with --config artifacts/tauri.release.json. Distribution still requires audit, signatures and installation validation.');
