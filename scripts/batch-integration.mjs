// Independent Rust server process + Node client + real disk and TCP sockets.
import {spawn} from 'node:child_process';
import {createInterface} from 'node:readline';
import {mkdtemp,writeFile,readFile,mkdir,rm,readdir,open} from 'node:fs/promises';
import {tmpdir} from 'node:os';
import {join,resolve} from 'node:path';
import {createHash} from 'node:crypto';
import {request as httpRequest} from 'node:http';
import {request as httpsRequest} from 'node:https';
import assert from 'node:assert/strict';
const hash=b=>createHash('sha256').update(b).digest('hex');
const tlsDirectory=process.env.WINDROP_TEST_TLS_DIRECTORY;
const server=spawn(resolve(process.env.WINDROP_TEST_SERVER||'src-tauri/target/debug/windrop-direct-test-server.exe'),tlsDirectory?[resolve(tlsDirectory)]:[],{stdio:['pipe','pipe','inherit'],windowsHide:true});
const lines=createInterface({input:server.stdout});const reader=lines[Symbol.asyncIterator]();
async function next(){const r=await reader.next();assert(!r.done,'Server exited unexpectedly');return JSON.parse(r.value);}
let chain=Promise.resolve();
function command(command,args={}){const r=chain.then(async()=>{server.stdin.write(JSON.stringify({command,...args})+'\n');const result=await next();if(result.Err)throw Error(result.Err);return result.Ok;});chain=r.catch(()=>{});return r;}
const evidence={fixture:'Independent Rust child process; Node HTTP client',profile:process.env.WINDROP_TEST_SERVER?.includes('/release/')?'release':'debug',physicalSafari:false,batches:[],security:[],passed:0};
const folder=await mkdtemp(join(tmpdir(),'windrop-batches-'));
try{
  const state=await next();const url=new URL(state.url),base=url.origin;
  const rawRequest=tlsDirectory?httpsRequest:httpRequest;
  if(tlsDirectory){
    assert.equal(url.protocol,'https:');assert(state.secure&&state.qrSvg);
    await assert.rejects(fetch(base.replace('https:','http:')+'/api/state'));
    const tls=await new Promise((resolve,reject)=>{
      const request=httpsRequest(base+'/client.js',{servername:'localhost'},res=>{
        resolve({encrypted:res.socket.encrypted,verified:res.socket.authorized,protocol:res.socket.getProtocol(),resource:res.statusCode});
        res.resume();
      });request.on('error',reject);request.end();
    });
    assert(tls.encrypted&&tls.verified&&tls.resource===200);evidence.tls=tls;
    await assert.rejects(new Promise((resolve,reject)=>{
      const request=httpsRequest(base+'/client.js',{servername:'wrong-name.invalid'},resolve);
      request.on('error',reject);request.end();
    }),{code:'ERR_TLS_CERT_ALTNAME_INVALID'});
    evidence.wrongHostnameRejected=true;
  }
  const pair=await fetch(base+'/api/pair',{method:'POST',headers:{'X-WinDrop':'1','Content-Type':'application/json'},body:JSON.stringify({token:url.hash.slice(1),name:'Node isolated integration'})});assert.equal(pair.status,200);
  const sessionHeader=pair.headers.get('set-cookie');
  if(tlsDirectory){
    assert.match(sessionHeader,/; Secure/i);
    const replay=await fetch(base+'/api/pair',{method:'POST',headers:{'X-WinDrop':'1','Content-Type':'application/json'},
      body:JSON.stringify({token:url.hash.slice(1),name:'TLS invitation replay'})});
    assert.equal(replay.status,401);await replay.arrayBuffer();
    evidence.usedInvitationRejected=true;
  }
  const cookie=sessionHeader.split(';')[0],peer=await pair.json();await command('pair',{id:peer.id});
  async function api(path,method='GET',body){
    for(let retry=0;;retry++){
      const r=await fetch(base+path,{method,headers:{Cookie:cookie,'X-WinDrop':'1',...(body===undefined?{}:{'Content-Type':'application/json'})},body:body===undefined?undefined:JSON.stringify(body)});
      if(r.status===429&&retry<20){await r.text();await new Promise(r=>setTimeout(r,40));continue;}
      assert(r.ok,path+': '+r.status+' '+(r.ok?'':await r.text()));return r.status===204?undefined:r.json();
    }
  }
  async function pool(items,fn){let cursor=0;await Promise.all([0,1].map(async()=>{for(;;){const i=cursor++;if(i>=items.length)return;await fn(items[i],i);}}));}
  for(const count of [1,2,5,6,10,20]){
    const paths=[], originals=[];
    for(let i=0;i<count;i++){const data=Buffer.alloc(i===0?0:65536+i,i);const path=join(folder,'batch-'+count+'-'+i+'.'+(['wav','mp3','flac','mp4','jpg','pdf','unknown'][i%7]));await writeFile(path,data);paths.push(path);originals.push(data);}
    await command('share',{paths});
    const files=(await api('/api/state')).files;
    await pool(files,async file=>{const t=await api('/api/downloads','POST',{fileId:file.id});const r=await fetch(base+'/download/'+t.id,{headers:{Cookie:cookie}});assert.equal(r.status,200);const data=Buffer.from(await r.arrayBuffer());assert.equal(hash(data),file.sha256);await api('/api/downloads/'+t.id+'/verify','POST',{sha256:hash(data)});evidence.passed++;});
    const incoming=[];
    for(let i=0;i<count;i++){const t=await api('/api/uploads','POST',{name:'received-'+count+'-'+i+'.bin',size:originals[i].length});await command('receive',{id:t.id});incoming.push(t);}
    await pool(incoming,async(t,i)=>{const data=originals[i];if(data.length){const r=await fetch(base+'/api/uploads/'+t.id+'/block?offset=0',{method:'PUT',headers:{Cookie:cookie,'X-WinDrop':'1','X-Block-Sha256':hash(data)},body:data});assert.equal(r.status,200);await r.arrayBuffer();}await api('/api/uploads/'+t.id+'/complete','POST',{sha256:hash(data)});assert.deepEqual(await readFile(join(state.settings.destination,t.name)),data);evidence.passed++;});
    evidence.batches.push({count,outgoing:count,incoming:count,concurrency:2,sha256:true,emptyFile:true});
  }
  // node:http lets the fixture set Host explicitly; fetch may normalize it.
  const hostile=await new Promise((resolve,reject)=>{const req=rawRequest(base+'/api/state',{...(tlsDirectory?{servername:'localhost'}:{}),headers:{Host:'evil.example',Cookie:cookie}},r=>{r.resume();r.on('end',()=>resolve(r.statusCode));});req.on('error',reject);req.end();});assert.equal(hostile,403);evidence.security.push({name:'malicious-host',status:hostile});evidence.passed++;
  for(const [name,headers,expected] of [['unauthorized',{},401],['cross-origin',{Cookie:cookie,Origin:'https://evil.example'},403],['forged-session',{Cookie:'wd_session='+'0'.repeat(64)},401]]){const r=await fetch(base+'/api/state',{headers});assert.equal(r.status,expected);evidence.security.push({name,status:r.status});evidence.passed++;}
  const active=await api('/api/uploads','POST',{name:'cancel.bin',size:100});await command('receive',{id:active.id});await api('/api/uploads/'+active.id,'DELETE');assert.equal((await api('/api/uploads/'+active.id)).transfer.phase,'cancelled');evidence.passed++;
  // Cancel a partially written member while two other real uploads continue.
  const bytes=Buffer.alloc(2*1024*1024+17,0x8d),part=bytes.subarray(0,1024*1024);
  const uploads=[];
  for(const name of ['cancel-active.flac','survivor.wav','survivor.mp4']){
    const t=await api('/api/uploads','POST',{name,size:bytes.length});await command('receive',{id:t.id});uploads.push(t);
  }
  async function block(t,offset,data,expected=200){const r=await fetch(base+'/api/uploads/'+t.id+'/block?offset='+offset,{method:'PUT',headers:{Cookie:cookie,'X-WinDrop':'1','X-Block-Sha256':hash(data)},body:data});assert.equal(r.status,expected);await r.arrayBuffer();}
  await block(uploads[0],0,part);
  await Promise.all([
    api('/api/uploads/'+uploads[0].id,'DELETE'),
    pool(uploads.slice(1),async t=>{
      await block(t,0,part);
      // A duplicate block is rejected; a reconnect can validate the stored prefix.
      await block(t,0,part,409);
      const progress=await api('/api/uploads/'+t.id);assert.equal(progress.prefixSha256,hash(part));assert.equal(progress.transfer.done,part.length);
      await block(t,part.length,bytes.subarray(part.length));
      await api('/api/uploads/'+t.id+'/complete','POST',{sha256:hash(bytes)});
      assert.deepEqual(await readFile(join(state.settings.destination,t.name)),bytes);
    })
  ]);
  assert.equal((await api('/api/uploads/'+uploads[0].id)).transfer.phase,'cancelled');
  assert(!(await readdir(state.settings.destination)).includes('cancel-active.flac'));
  const duplicate=await api('/api/uploads','POST',{name:'survivor.wav',size:0});
  await assert.rejects(()=>command('receive',{id:duplicate.id}));await api('/api/uploads/'+duplicate.id,'DELETE');
  assert.deepEqual(await readFile(join(state.settings.destination,'survivor.wav')),bytes);
  assert.equal((await api('/api/uploads/'+duplicate.id)).transfer.phase,'failed');
  const corrupt=await api('/api/uploads','POST',{name:'bad-final.wav',size:part.length});
  await command('receive',{id:corrupt.id});
  await block(corrupt,0,part);
  await assert.rejects(()=>api('/api/uploads/'+corrupt.id+'/complete','POST',{sha256:hash(bytes)}),/SHA-256/);
  const failure=(await api('/api/uploads/'+corrupt.id)).transfer;
  assert.equal(failure.phase,'failed');
  assert.match(failure.error,/SHA-256/);
  assert(!(await readdir(state.settings.destination)).includes(corrupt.name));
  evidence.finalHashMismatch=true;evidence.passed++;
  assert((await readdir(state.settings.destination)).every(name=>!name.startsWith('.tmp')),'No upload temporary may remain');
  evidence.concurrentCancellation={cancelled:1,unaffected:2,partialUpload:true,duplicateBlockRejected:true,prefixResume:true,noClobber:true,temporaryCleanup:true};evidence.passed+=8;
  // Hold one actual download unread to retain backpressure while its sibling streams.
  const largePath=join(folder,'outgoing-cancellation.bin'),file=await open(largePath,'w');
  await file.truncate(32*1024*1024);await file.close();await command('share',{paths:[largePath]});
  const source=(await api('/api/state')).files[0];
  const abandoned=await api('/api/downloads','POST',{fileId:source.id});
  const survivor=await api('/api/downloads','POST',{fileId:source.id});
  const held=await fetch(base+'/download/'+abandoned.id,{headers:{Cookie:cookie}});assert.equal(held.status,200);
  const outgoing=await fetch(base+'/download/'+survivor.id,{headers:{Cookie:cookie}});assert.equal(outgoing.status,200);
  await api('/api/downloads/'+abandoned.id,'DELETE');await held.body.cancel();
  const digest=createHash('sha256');let total=0;
  for await(const bytes of outgoing.body){digest.update(bytes);total+=bytes.length;}
  assert.equal(total,source.size);assert.equal(digest.digest('hex'),source.sha256);
  await api('/api/downloads/'+survivor.id+'/verify','POST',{sha256:source.sha256});
  const final=(await api('/api/state')).transfers;
  assert.equal(final.find(t=>t.id===abandoned.id).phase,'cancelled');assert.equal(final.find(t=>t.id===survivor.id).phase,'completed');
  evidence.outgoingCancellation={cancelled:1,unaffected:1,bytes:total,sha256:true};evidence.passed+=3;
  if(tlsDirectory&&process.env.WINDROP_TEST_TLS_LARGE==='1'){
    const size=2**31+17,path=join(folder,'tls-large.bin');
    const disk=await open(path,'w');await disk.truncate(size);await disk.close();
    await command('share',{paths:[path]});
    const source=(await api('/api/state')).files[0];
    const download=await api('/api/downloads','POST',{fileId:source.id});
    const stream=await fetch(base+'/download/'+download.id,{headers:{Cookie:cookie}});
    const received=createHash('sha256');let count=0;
    for await(const data of stream.body){received.update(data);count+=data.length;}
    assert.equal(count,size);
    const checksum=received.digest('hex');assert.equal(checksum,source.sha256);
    await api('/api/downloads/'+download.id+'/verify','POST',{sha256:checksum});

    const target=await api('/api/uploads','POST',{name:'tls-large-received.bin',size});
    await command('receive',{id:target.id});
    const chunk=Buffer.alloc(1024*1024);
    await block(target,0,chunk);
    const interrupted=base+'/api/uploads/'+target.id+'/block?offset='+chunk.length;
    await new Promise(resolve=>{
      const req=httpsRequest(interrupted,{method:'PUT',headers:{Cookie:cookie,'X-WinDrop':'1','X-Block-Sha256':hash(chunk),'Content-Length':chunk.length}});
      req.once('error',resolve);
      req.once('socket',socket=>{
        const abort=()=>req.write(chunk.subarray(0,512),()=>req.destroy());
        if(socket.connecting)socket.once('secureConnect',abort);else abort();
      });
    });
    const resumed=await api('/api/uploads/'+target.id);
    assert.equal(resumed.transfer.done,chunk.length);assert.equal(resumed.prefixSha256,hash(chunk));
    for(let offset=chunk.length;offset<size;offset+=chunk.length)
      await block(target,offset,chunk.subarray(0,Math.min(chunk.length,size-offset)));
    await api('/api/uploads/'+target.id+'/complete','POST',{sha256:checksum});
    const file=await open(join(state.settings.destination,target.name),'r');
    const onDisk=createHash('sha256');
    try {for await(const data of file.createReadStream({autoClose:false}))onDisk.update(data);} finally {await file.close();}
    assert.equal(onDisk.digest('hex'),checksum);
    assert.equal((await api('/api/uploads/'+target.id)).transfer.phase,'completed');
    const done=(await api('/api/state')).transfers;
    assert.equal(done.find(t=>t.id===download.id).phase,'completed');
    evidence.large={bytesEachWay:size,sha256:true,interruptedTlsUploadResumed:true};
  }
}finally{
  try{await command('stop');}finally{server.stdin.end();lines.close();}
  await mkdir('artifacts',{recursive:true});await writeFile(tlsDirectory?'artifacts/https-batch-integration.json':'artifacts/batch-integration.json',JSON.stringify(evidence,null,2));
  await rm(folder,{recursive:true,force:true}); // Only the mkdtemp-owned fixture directory.
}
console.log(JSON.stringify(evidence,null,2));
