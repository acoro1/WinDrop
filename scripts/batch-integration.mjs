// Independent Rust server process + Node client + real disk and TCP sockets.
import {spawn} from 'node:child_process';
import {createInterface} from 'node:readline';
import {mkdtemp,writeFile,readFile,mkdir} from 'node:fs/promises';
import {tmpdir} from 'node:os';
import {join,resolve} from 'node:path';
import {createHash} from 'node:crypto';
import {request as httpRequest} from 'node:http';
import assert from 'node:assert/strict';
const hash=b=>createHash('sha256').update(b).digest('hex');
const server=spawn(resolve('src-tauri/target/debug/windrop-direct-test-server.exe'),[],{stdio:['pipe','pipe','inherit'],windowsHide:true});
const lines=createInterface({input:server.stdout});const reader=lines[Symbol.asyncIterator]();
async function next(){const r=await reader.next();assert(!r.done,'Server exited unexpectedly');return JSON.parse(r.value);}
let chain=Promise.resolve();
function command(command,args={}){const r=chain.then(async()=>{server.stdin.write(JSON.stringify({command,...args})+'\n');const result=await next();if(result.Err)throw Error(result.Err);return result.Ok;});chain=r.catch(()=>{});return r;}
const evidence={fixture:'Independent Rust child process; Node HTTP client',physicalSafari:false,batches:[],security:[],passed:0};
const folder=await mkdtemp(join(tmpdir(),'windrop-batches-'));
try{
  const state=await next();const url=new URL(state.url),base=url.origin;
  const pair=await fetch(base+'/api/pair',{method:'POST',headers:{'X-WinDrop':'1','Content-Type':'application/json'},body:JSON.stringify({token:url.hash.slice(1),name:'Node isolated integration'})});assert.equal(pair.status,200);
  const cookie=pair.headers.get('set-cookie').split(';')[0],peer=await pair.json();await command('pair',{id:peer.id});
  async function api(path,method='GET',body){
    for(let retry=0;;retry++){
      const r=await fetch(base+path,{method,headers:{Cookie:cookie,'X-WinDrop':'1',...(body===undefined?{}:{'Content-Type':'application/json'})},body:body===undefined?undefined:JSON.stringify(body)});
      if(r.status===429&&retry<20){await r.text();await new Promise(r=>setTimeout(r,40));continue;}
      assert(r.ok,path+': '+r.status+' '+(r.ok?'':await r.text()));return r.status===204?undefined:r.json();
    }
  }
  async function pool(items,fn){let cursor=0;await Promise.all([0,1].map(async()=>{for(;;){const i=cursor++;if(i>=items.length)return;await fn(items[i],i);}}));}
  for(const count of [2,5,10,20]){
    const paths=[], originals=[];
    for(let i=0;i<count;i++){const data=Buffer.alloc(i===0?0:65536+i,i);const path=join(folder,'batch-'+count+'-'+i+'.'+(['wav','mp3','flp','HEIC','unknown'][i%5]));await writeFile(path,data);paths.push(path);originals.push(data);}
    await command('share',{paths});
    const files=(await api('/api/state')).files;
    await pool(files,async file=>{const t=await api('/api/downloads','POST',{fileId:file.id});const r=await fetch(base+'/download/'+t.id,{headers:{Cookie:cookie}});assert.equal(r.status,200);const data=Buffer.from(await r.arrayBuffer());assert.equal(hash(data),file.sha256);await api('/api/downloads/'+t.id+'/verify','POST',{sha256:hash(data)});evidence.passed++;});
    const incoming=[];
    for(let i=0;i<count;i++){const t=await api('/api/uploads','POST',{name:'received-'+count+'-'+i+'.bin',size:originals[i].length});await command('receive',{id:t.id});incoming.push(t);}
    await pool(incoming,async(t,i)=>{const data=originals[i];if(data.length){const r=await fetch(base+'/api/uploads/'+t.id+'/block?offset=0',{method:'PUT',headers:{Cookie:cookie,'X-WinDrop':'1','X-Block-Sha256':hash(data)},body:data});assert.equal(r.status,200);await r.arrayBuffer();}await api('/api/uploads/'+t.id+'/complete','POST',{sha256:hash(data)});assert.deepEqual(await readFile(join(state.settings.destination,t.name)),data);evidence.passed++;});
    evidence.batches.push({count,outgoing:count,incoming:count,concurrency:2,sha256:true,emptyFile:true});
  }
  // node:http lets the fixture set Host explicitly; fetch may normalize it.
  const hostile=await new Promise((resolve,reject)=>{const req=httpRequest(base+'/api/state',{headers:{Host:'evil.example',Cookie:cookie}},r=>{r.resume();r.on('end',()=>resolve(r.statusCode));});req.on('error',reject);req.end();});assert.equal(hostile,403);evidence.security.push({name:'malicious-host',status:hostile});evidence.passed++;
  for(const [name,headers,expected] of [['unauthorized',{},401],['cross-origin',{Cookie:cookie,Origin:'https://evil.example'},403],['forged-session',{Cookie:'wd_session='+'0'.repeat(64)},401]]){const r=await fetch(base+'/api/state',{headers});assert.equal(r.status,expected);evidence.security.push({name,status:r.status});evidence.passed++;}
  const active=await api('/api/uploads','POST',{name:'cancel.bin',size:100});await command('receive',{id:active.id});await api('/api/uploads/'+active.id,'DELETE');assert.equal((await api('/api/uploads/'+active.id)).transfer.phase,'cancelled');evidence.passed++;
}finally{
  try{await command('stop');}finally{server.stdin.end();lines.close();}
  await mkdir('artifacts',{recursive:true});await writeFile('artifacts/batch-integration.json',JSON.stringify(evidence,null,2));
}
console.log(JSON.stringify(evidence,null,2));
