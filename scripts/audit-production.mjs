// Keep the full RustSec report; fail on any advisory affecting the shipped graph.
import {spawnSync} from 'node:child_process';
import {mkdir,writeFile} from 'node:fs/promises';
function run(exe,args){const r=spawnSync(exe,args,{encoding:'utf8',windowsHide:true,maxBuffer:32*1024*1024});if(r.error)throw r.error;return r;}
const metadata=run('cargo',['metadata','--locked','--manifest-path','src-tauri/Cargo.toml','--format-version','1','--filter-platform','x86_64-pc-windows-msvc']);
if(metadata.status!==0)throw Error(metadata.stderr);
const m=JSON.parse(metadata.stdout),activeIds=new Set(m.resolve.nodes.map(n=>n.id)),packages=m.packages.filter(p=>activeIds.has(p.id));
const audit=run(process.env.WINDROP_CARGO_AUDIT||'cargo-audit',['audit','--file','src-tauri/Cargo.lock','--json']);
if(!audit.stdout)throw Error(audit.stderr||'RustSec audit failed before returning data');
const report=JSON.parse(audit.stdout);
if(!report.database||!report.vulnerabilities)throw Error('Invalid audit response');
const active=p=>packages.some(v=>v.name===p.name&&v.version===p.version);
const findings=(report.vulnerabilities.list||[]).map(v=>({id:v.advisory.id,name:v.package.name,version:v.package.version,title:v.advisory.title,shipped:active(v.package)}));
const warnings=Object.entries(report.warnings||{}).flatMap(([kind,items])=>items.map(v=>({kind,name:v.package.name,version:v.package.version,shipped:active(v.package)})));
await mkdir('artifacts',{recursive:true});await writeFile('artifacts/cargo-audit.json',JSON.stringify(report,null,2));
const summary={target:'x86_64-pc-windows-msvc',features:'default (Native TLS excluded)',findings,warnings,productionPackages:packages.length};
await writeFile('artifacts/audit-production.json',JSON.stringify(summary,null,2));
console.log(JSON.stringify(summary,null,2));
if(findings.some(v=>v.shipped)||warnings.some(v=>v.shipped&&v.kind==='unsound'))process.exitCode=1;
