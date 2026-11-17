// Focused accidental-secret/large-file gate. It is not a complete secret scanner.
import {spawnSync} from 'node:child_process';
import {readFile,stat} from 'node:fs/promises';
import {realpathSync} from 'node:fs';
const r=spawnSync('git',['-c',`safe.directory=${realpathSync.native(process.cwd()).replaceAll('\\','/')}`,'ls-files','--cached','--others','--exclude-standard','-z'],{encoding:'utf8',windowsHide:true});
if(r.status!==0)throw Error(r.stderr);
const patterns=[/-----BEGIN (?:RSA |EC |OPENSSH |ENCRYPTED )?PRIVATE KEY-----/,/\bgh[pousr]_[A-Za-z0-9]{30,}\b/,/\bgithub_pat_[A-Za-z0-9_]{40,}\b/,/\bAKIA[A-Z0-9]{16}\b/];
const findings=[],large=[];
for(const path of new Set(r.stdout.split('\0').filter(Boolean))){let info;try{info=await stat(path);}catch(error){if(error.code==='ENOENT')continue;throw error;}if(info.size>5*1024*1024)large.push({path,bytes:info.size});const bytes=await readFile(path);if(bytes.includes(0))continue;const text=bytes.toString('utf8');if(patterns.some(p=>p.test(text)))findings.push(path);}
console.log(JSON.stringify({secretPatternFiles:findings,filesOver5MiB:large},null,2));if(findings.length||large.length)process.exitCode=1;
if(process.argv.includes('--history')){
  const run=(args,input)=>{const result=spawnSync('git',args,{input,windowsHide:true,maxBuffer:128*1024*1024});if(result.status!==0)throw Error('Git history scan failed');return result.stdout;};
  const objects=run(['rev-list','--objects','--all']).toString().trim().split('\n');
  const names=new Map(objects.map(line=>{const [id,...parts]=line.split(' ');return [id,parts.join(' ')];}));
  const info=run(['cat-file','--batch-check=%(objectname) %(objecttype) %(objectsize)'],[...names.keys()].join('\n')+'\n').toString().trim().split('\n').map(line=>line.split(' '));
  const oversized=info.filter(([,type,size])=>type==='blob'&&Number(size)>5*1024*1024).map(([id,,size])=>({id,path:names.get(id),bytes:Number(size)}));
  const ids=info.filter(([,type,size])=>type==='blob'&&Number(size)<=5*1024*1024).map(([id])=>id);
  const data=run(['cat-file','--batch'],ids.join('\n')+'\n');let offset=0;const secrets=[];
  for(const id of ids){const end=data.indexOf(10,offset);const size=Number(data.subarray(offset,end).toString().split(' ')[2]);const blob=data.subarray(end+1,end+1+size);offset=end+size+2;if(!blob.includes(0)&&patterns.some(pattern=>pattern.test(blob.toString('utf8'))))secrets.push({id,path:names.get(id)});}
  console.log(JSON.stringify({historyBlobsScanned:ids.length,historySecretMatches:secrets,historyFilesOver5MiB:oversized},null,2));
  if(secrets.length||oversized.length)process.exitCode=1;
}
