// Focused accidental-secret/large-file gate. It is not a complete secret scanner.
import {spawnSync} from 'node:child_process';
import {readFile,stat} from 'node:fs/promises';
import {realpathSync} from 'node:fs';
const r=spawnSync('git',['-c',`safe.directory=${realpathSync.native(process.cwd()).replaceAll('\\','/')}`,'ls-files','--cached','--others','--exclude-standard','-z'],{encoding:'utf8',windowsHide:true});
if(r.status!==0)throw Error(r.stderr);
const patterns=[/-----BEGIN (?:RSA |EC |OPENSSH |ENCRYPTED )?PRIVATE KEY-----/,/\bgh[pousr]_[A-Za-z0-9]{30,}\b/,/\bgithub_pat_[A-Za-z0-9_]{40,}\b/,/\bAKIA[A-Z0-9]{16}\b/];
const findings=[],large=[];
for(const path of new Set(r.stdout.split('\0').filter(Boolean))){const info=await stat(path);if(info.size>5*1024*1024)large.push({path,bytes:info.size});const bytes=await readFile(path);if(bytes.includes(0))continue;const text=bytes.toString('utf8');if(patterns.some(p=>p.test(text)))findings.push(path);}
console.log(JSON.stringify({secretPatternFiles:findings,filesOver5MiB:large},null,2));if(findings.length||large.length)process.exitCode=1;
