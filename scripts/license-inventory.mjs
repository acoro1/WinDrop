// Capture dependency declarations and the actual license/notice texts shipped.
import {spawnSync} from 'node:child_process';
import {readFile,writeFile,readdir} from 'node:fs/promises';
import {dirname,join} from 'node:path';
const r=spawnSync('cargo',['metadata','--locked','--manifest-path','src-tauri/Cargo.toml','--format-version','1','--filter-platform','x86_64-pc-windows-msvc'],{encoding:'utf8',windowsHide:true,maxBuffer:32*1024*1024});
if(r.status!==0)throw Error(r.stderr);
const m=JSON.parse(r.stdout), ids=new Set(m.resolve.nodes.map(n=>n.id));
const inventory=[],texts=[],missing=[];
async function licenses(root,licenseFile){
  const names=(await readdir(root)).filter(n=>/^(license|licence|copying|copyright|notice)([-_.]|$)/i.test(n));
  if(licenseFile&&!names.includes(licenseFile))names.push(licenseFile);
  const out=[];
  for(const n of names){try{const body=await readFile(join(root,n),'utf8');if(body.length<250000&&!body.includes('\0'))out.push({name:n,body});}catch{/* Directories may contain multiple SPDX texts. */
    try{for(const child of await readdir(join(root,n))){const body=await readFile(join(root,n,child),'utf8');if(body.length<250000&&!body.includes('\0'))out.push({name:n+'/'+child,body});}}catch{}}}
  return out;
}
for(const p of m.packages.filter(p=>ids.has(p.id)).sort((a,b)=>a.name.localeCompare(b.name))){
  if(p.name==='windrop')continue;
  const documents=await licenses(dirname(p.manifest_path),p.license_file);
  if(!documents.length){try{documents.push({name:'upstream license (docs/licenses/provenance.json)',body:await readFile(`docs/licenses/${p.name}-${p.version}.txt`,'utf8')});}catch{/* Explicitly reported below. */}}
  inventory.push({ecosystem:'cargo',name:p.name,version:p.version,license:p.license,repository:p.repository,texts:documents.map(d=>d.name)});
  if(!documents.length)missing.push(p.name+' '+p.version);
  for(const d of documents)texts.push({heading:`${p.name} ${p.version} / ${d.name}`,body:d.body});
}
const root=JSON.parse(await readFile('package.json','utf8'));
for(const name of Object.keys(root.dependencies).sort()){
  const folder=join('node_modules',name),p=JSON.parse(await readFile(join(folder,'package.json'),'utf8')),documents=await licenses(folder);
  inventory.push({ecosystem:'npm',name,version:p.version,license:p.license,texts:documents.map(d=>d.name)});
  if(!documents.length)missing.push(name+' '+p.version);
  for(const d of documents)texts.push({heading:`${name} ${p.version} / ${d.name}`,body:d.body});
}
await writeFile('docs/DEPENDENCIES.json',JSON.stringify({scope:'Default-feature Windows graph, including build/test tooling; direct shipped npm dependencies',missingLicenseFiles:missing,packages:inventory},null,2)+'\n');
const grouped=new Map();
for(const name of ['nsis-3.13','nsisdl-3.13','nsis-tauri-utils-0.5.3']){
  const body=(await readFile(`docs/licenses/${name}.txt`,'utf8')).replace(/[ \t]+(?=\r?\n)/g,'');
  texts.push({heading:`${name} / installer runtime license`,body});
}
for(const text of texts){const body=text.body.replaceAll('\r\n','\n').trim();if(!grouped.has(body))grouped.set(body,[]);grouped.get(body).push(text.heading);}
const mpl=inventory.filter(p=>p.ecosystem==='cargo'&&p.license==='MPL-2.0')
  .map(p=>`${p.name} ${p.version}: https://crates.io/api/v1/crates/${p.name}/${p.version}/download`);
const sourceNotice=[
  'Unmodified MPL-2.0 covered source is available from the exact published packages:',
  ...mpl,
  'Owly source (MIT): https://github.com/t4t5/owly/tree/6f2e8ea99aed0687558d78a1dd49154ab3a5fa76',
  'Unmodified NSIS 3.13 installer engine, LZMA module and standard plugins source: https://sourceforge.net/projects/nsis/files/NSIS%203/3.13/nsis-3.13-src.tar.bz2',
  'Unmodified nsis-tauri-utils DLL source: https://github.com/tauri-apps/nsis-tauri-utils/tree/nsis_tauri_utils-v0.5.3',
  'No Npcap binaries or GPL OWL code are bundled.',
].join('\n');
await writeFile('THIRD_PARTY_LICENSES.txt','WinDrop dependency license texts. Identical texts are grouped; all copyright notices are retained.\n'+sourceNotice+'\n\n'+[...grouped].map(([body,headings])=>'===== '+headings.join('\n')+' =====\n'+body).join('\n\n'));
console.log(JSON.stringify({packages:inventory.length,licenseTexts:texts.length,missing}));
if(missing.length)process.exitCode=1;
