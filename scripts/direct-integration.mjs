// Independent Node HTTP client -> actual Tauri Rust server; optional Edge UI.
// Session secrets remain in memory. Only redacted assertions are printed.
import assert from 'node:assert/strict';
import { createReadStream } from 'node:fs';
import { mkdir,writeFile,readFile,stat,open,unlink } from 'node:fs/promises';
import { resolve,join } from 'node:path';
import { createHash } from 'node:crypto';
import { PNG } from 'pngjs';
import jsQR from 'jsqr';

const delay=ms=>new Promise(r=>setTimeout(r,ms));
async function until(fn,ms=30000){const end=Date.now()+ms;while(Date.now()<end){const v=await fn();if(v)return v;await delay(150);}throw new Error('Timeout waiting for real application');}
async function connect(port,match){
  const pages=await(await fetch(`http://127.0.0.1:${port}/json/list`)).json();const page=pages.find(match);assert(page,`No test page on CDP ${port}`);
  const socket=new WebSocket(page.webSocketDebuggerUrl);await new Promise((r,j)=>{socket.onopen=r;socket.onerror=j;});let seq=0;const pending=new Map();const errors=[];
  socket.onmessage=e=>{const m=JSON.parse(e.data);if(m.id){const p=pending.get(m.id);pending.delete(m.id);if(m.error)p?.reject(new Error(m.error.message));else p?.resolve(m.result);}if(m.method==='Runtime.exceptionThrown')errors.push(m.params.exceptionDetails.text);};
  function call(method,params={}){return new Promise((resolve,reject)=>{const id=++seq;const timer=setTimeout(()=>{pending.delete(id);reject(new Error(`CDP timeout ${method}`));},process.argv.includes('--large')?600000:45000);pending.set(id,{resolve:r=>{clearTimeout(timer);resolve(r);},reject:e=>{clearTimeout(timer);reject(e);}});socket.send(JSON.stringify({id,method,params}));});}
  async function evaluate(expression){const r=await call('Runtime.evaluate',{expression,awaitPromise:true,returnByValue:true,userGesture:true});if(r.exceptionDetails)throw new Error(r.exceptionDetails.exception?.description||r.exceptionDetails.text);return r.result.value;}
  await call('Runtime.enable');await call('Page.enable');
  return {call,evaluate,errors,close:()=>socket.close(),invoke:(name,args={})=>evaluate(`window.__TAURI_INTERNALS__.invoke(${JSON.stringify(name)},${JSON.stringify(args)})`)};
}
const desktop=await connect(Number(process.env.WINDROP_CDP_PORT||9223),p=>p.type==='page'&&p.url.startsWith(process.env.WINDROP_APP_ORIGIN||'http://localhost:1420/'));
const folder=resolve('artifacts/direct-integration');await mkdir(folder,{recursive:true});
const received=join(folder,`received-${Date.now()}`);await mkdir(received,{recursive:true});
let originalSettings;let browser;let started=false;
const sha=bytes=>createHash('sha256').update(bytes).digest('hex');
const output={http:false,resources:false,localProbe:false,qr:false,upload:false,download:false,sha256:false,browser:false,largeBytes:0};
const largeFiles=[];
try{
  const before=await desktop.invoke('direct_status');assert(!before.running,'A user Direct server is already running; leave it untouched');originalSettings=before.settings;
  await desktop.invoke('direct_configure',{settings:{...originalSettings,destination:received,tlsCert:null,tlsKey:null,hostname:'',quotaBytes:0}});
  const source=join(folder,'original-24bit-96khz.wav');const pcm=Buffer.alloc(288000);for(let i=0;i<pcm.length;i++)pcm[i]=i%251;
  const wav=Buffer.alloc(44);wav.write('RIFF');wav.writeUInt32LE(36+pcm.length,4);wav.write('WAVEfmt ',8);wav.writeUInt32LE(16,16);wav.writeUInt16LE(1,20);wav.writeUInt16LE(1,22);wav.writeUInt32LE(96000,24);wav.writeUInt32LE(288000,28);wav.writeUInt16LE(3,32);wav.writeUInt16LE(24,34);wav.write('data',36);wav.writeUInt32LE(pcm.length,40);
  const bytes=Buffer.concat([wav,pcm]);await writeFile(source,bytes);
  // MPEG-1 Layer III: independent 128 kbps stereo frames with zero spectral
  // coefficients (silence). No licensed recording or transcoder dependency.
  const mp3=Buffer.alloc(417*16);for(let i=0;i<16;i++)mp3.set([0xff,0xfb,0x90,0x00],i*417);
  const mp3source=join(folder,'generated-silence.mp3');await writeFile(mp3source,mp3);
  await desktop.invoke('direct_share',{paths:[source,mp3source]});
  let address='127.0.0.1';
  if(process.argv.includes('--lan')){const interfaces=await desktop.invoke('direct_interfaces');address=process.env.WINDROP_LAN_IP||interfaces.find(i=>/wi-fi|wifi|wireless|wlan/i.test(i.name))?.address;assert(interfaces.some(i=>i.address===address),'Set WINDROP_LAN_IP to the actual LAN interface; never guess a virtual adapter');}
  let state=await desktop.invoke('direct_start',{address,port:0,allowPlaintext:true});started=true;
  const parsed=new URL(state.url);const base=parsed.origin;const token=parsed.hash.slice(1);
  assert.equal(parsed.hostname,address);assert.equal(base,state.origin);assert.equal(state.listenAddress,`${address}:${parsed.port}`);
  for(const [path,type,marker] of [['/','text/html','id="uploads"'],['/client.js','text/javascript','/api/pair']]){
    const r=await fetch(`${base}${path}`);assert.equal(r.status,200);assert(r.headers.get('content-type').startsWith(type));assert.equal(r.headers.get('cache-control'),'no-store');assert((await r.text()).includes(marker));
  }
  output.resources=true;
  assert((await desktop.invoke('direct_probe')).includes('Safari pendiente'));output.localProbe=true;
  assert.equal(await(await fetch(`${base}/api/state`)).status,401);
  // Decode the actual QR rendered in the native WebView, not an encoded fixture.
  await until(()=>desktop.evaluate(`(()=>{const i=document.querySelector('#direct-qr img');return !!i?.complete&&i.naturalWidth>0&&decodeURIComponent(i.src.split(',')[1])===${JSON.stringify(state.qrSvg)};})()`));
  const clip=await desktop.evaluate(`(()=>{const e=document.querySelector('#direct-qr img');e.scrollIntoView({block:'center',behavior:'instant'});const r=e.getBoundingClientRect();return {x:r.x+scrollX,y:r.y+scrollY,width:r.width,height:r.height,scale:1};})()`);
  await delay(300);
  const shot=await desktop.call('Page.captureScreenshot',{format:'png',clip});await writeFile(join(folder,'qr-rendered.png'),Buffer.from(shot.data,'base64'));const png=PNG.sync.read(Buffer.from(shot.data,'base64'));const qr=jsQR(new Uint8ClampedArray(png.data),png.width,png.height);assert(qr,'Rendered QR could not be decoded');assert(qr.data===state.url,'Rendered QR does not match current invitation');output.qr=true;
  const paired=await fetch(`${base}/api/pair`,{method:'POST',headers:{'Content-Type':'application/json','X-WinDrop':'1'},body:JSON.stringify({token,name:'Independent Node client'})});assert.equal(paired.status,200);
  const cookie=paired.headers.get('set-cookie').split(';')[0];const device=await paired.json();
  async function api(path,method='GET',data){const r=await fetch(`${base}${path}`,{method,headers:{Cookie:cookie,'X-WinDrop':'1',...(data===undefined?{}:{'Content-Type':'application/json'})},body:data===undefined?undefined:JSON.stringify(data)});assert(r.ok,`HTTP ${r.status}: ${await(!r.ok?r.text():Promise.resolve(''))}`);return r.status===204?null:r.json();}
  const pending=await api('/api/state');assert.equal(pending.files.length,0);await desktop.invoke('direct_decide_pair',{peer:device.id,accept:true});output.http=true;
  const active=await api('/api/state');assert.equal(active.files.length,2);const file=active.files.find(f=>f.name==='original-24bit-96khz.wav');assert(file);
  const download=await api('/api/downloads','POST',{fileId:file.id});const response=await fetch(`${base}/download/${download.id}`,{headers:{Cookie:cookie}});assert.equal(response.status,200);
  const hash=createHash('sha256');let count=0;for await(const chunk of response.body){hash.update(chunk);count+=chunk.length;}const result=hash.digest('hex');assert.equal(result,sha(bytes));assert.equal(count,bytes.length);await api(`/api/downloads/${download.id}/verify`,'POST',{sha256:result});output.download=true;
  const incoming=await api('/api/uploads','POST',{name:'received-audio.mp3',size:mp3.length});await desktop.invoke('direct_receive',{id:incoming.id,accept:true});
  const block=await fetch(`${base}/api/uploads/${incoming.id}/block?offset=0`,{method:'PUT',headers:{Cookie:cookie,'X-WinDrop':'1','X-Block-Sha256':sha(mp3)},body:mp3});assert.equal(block.status,200);
  const done=await api(`/api/uploads/${incoming.id}/complete`,'POST',{sha256:sha(mp3)});assert.equal(done.phase,'completed');assert.deepEqual(await readFile(join(received,'received-audio.mp3')),mp3);output.upload=true;output.sha256=true;
  if(process.argv.includes('--large')){
    console.log('Testing >2 GiB: preparing a bounded-memory source.');
    // >2 GiB actually crosses HTTP in each direction, with <=4 MiB per block.
    const total=2*1024*1024*1024+17;const chunk=Buffer.alloc(4*1024*1024,0x57);const path=join(folder,'large-original.bin');const fileHandle=await open(path,'w');const h=createHash('sha256');
    largeFiles.push(path,join(received,'large-received.bin'));
    try{for(let offset=0;offset<total;offset+=chunk.length){const part=chunk.subarray(0,Math.min(chunk.length,total-offset));await fileHandle.write(part);h.update(part);}}finally{await fileHandle.close();}
    const expected=h.digest('hex');console.log('Testing >2 GiB: hashing the source in Rust.');await desktop.invoke('direct_share',{paths:[path]});const sf=(await api('/api/state')).files[0];assert.equal(sf.sha256,expected);
    const d=await api('/api/downloads','POST',{fileId:sf.id});const r=await fetch(`${base}/download/${d.id}`,{headers:{Cookie:cookie}});const dh=createHash('sha256');let length=0;for await(const b of r.body){dh.update(b);length+=b.length;}assert.equal(length,total);assert.equal(dh.digest('hex'),expected);await api(`/api/downloads/${d.id}/verify`,'POST',{sha256:expected});
    console.log('Testing >2 GiB: download verified; uploading verified blocks.');
    const up=await api('/api/uploads','POST',{name:'large-received.bin',size:total});await desktop.invoke('direct_receive',{id:up.id,accept:true});
    for(let offset=0;offset<total;offset+=chunk.length){const part=chunk.subarray(0,Math.min(chunk.length,total-offset));const r=await fetch(`${base}/api/uploads/${up.id}/block?offset=${offset}`,{method:'PUT',headers:{Cookie:cookie,'X-WinDrop':'1','X-Block-Sha256':sha(part)},body:part});assert.equal(r.status,200);await r.arrayBuffer();}
    console.log('Testing >2 GiB: verifying actual received disk bytes.');
    const largeReceipt=await api(`/api/uploads/${up.id}/complete`,'POST',{sha256:expected});
    assert.equal(largeReceipt.phase,'completed');
    assert.equal(largeReceipt.sha256,expected);
    const savedPath=join(received,'large-received.bin');
    assert.equal((await stat(savedPath)).size,total);
    const savedHash=createHash('sha256');
    for await(const part of createReadStream(savedPath,{highWaterMark:4*1024*1024}))savedHash.update(part);
    assert.equal(savedHash.digest('hex'),expected);
    output.largeBytes=total;
    await desktop.invoke('direct_share',{paths:[source,mp3source]});
  }
  if(process.argv.includes('--browser')){
    await desktop.invoke('direct_rotate');state=await desktop.invoke('direct_status');
    browser=await connect(Number(process.env.WINDROP_BROWSER_CDP_PORT||9224),p=>p.type==='page'&&!p.url.startsWith('http://localhost:1420/'));await browser.call('Emulation.setDeviceMetricsOverride',{width:390,height:844,deviceScaleFactor:1,mobile:true});
    const downloads=join(folder,`downloads-${Date.now()}`);await mkdir(downloads,{recursive:true});await browser.call('Page.setDownloadBehavior',{behavior:'allow',downloadPath:downloads});
    await browser.call('Page.navigate',{url:state.url});await until(()=>browser.evaluate(`document.readyState==='complete'&&!!document.getElementById('connect')`));
    await browser.evaluate(`document.querySelector('[data-language]').value='es';document.querySelector('[data-language]').dispatchEvent(new Event('change'))`);
    await browser.evaluate(`document.getElementById('device-name').value='Edge mobile viewport';document.getElementById('connect').click()`);
    const phone=await until(async()=>{const s=await desktop.invoke('direct_status');return s.devices.find(d=>d.name==='Edge mobile viewport');});
    await desktop.invoke('direct_decide_pair',{peer:phone.id,accept:true});await until(()=>browser.evaluate(`!document.getElementById('connected').hidden&&!!document.querySelector('#files button')`));
    const wavRow=`Array.from(document.querySelectorAll('#files article')).find(r=>r.querySelector('strong')?.textContent==='original-24bit-96khz.wav')`;
    await browser.evaluate(`${wavRow}.querySelector('button').click()`);await until(()=>browser.evaluate(`!!${wavRow}.querySelector('a.download')`));
    await browser.evaluate(`${wavRow}.querySelector('a.download').click()`);
    const saved=join(downloads,'original-24bit-96khz.wav');await until(async()=>{try{return (await stat(saved)).size===bytes.length;}catch{return false;}});assert.deepEqual(await readFile(saved),bytes);
    const document=await browser.call('DOM.getDocument');const uploadInput=await browser.call('DOM.querySelector',{nodeId:document.root.nodeId,selector:'#uploads'});await browser.call('DOM.setFileInputFiles',{nodeId:uploadInput.nodeId,files:[source,mp3source]});await browser.evaluate(`document.getElementById('send').click()`);
    const offer=await until(async()=>{const s=await desktop.invoke('direct_status');return s.transfers.find(t=>t.peerId===phone.id&&t.name==='original-24bit-96khz.wav'&&t.direction==='incoming'&&t.phase==='pending');});
    const rejected=await until(async()=>{const s=await desktop.invoke('direct_status');return s.transfers.find(t=>t.peerId===phone.id&&t.name==='generated-silence.mp3'&&t.direction==='incoming'&&t.phase==='pending');});
    await desktop.invoke('direct_receive',{id:rejected.id,accept:false});
    await desktop.invoke('direct_receive',{id:offer.id,accept:true});await until(async()=>{const s=await desktop.invoke('direct_status');return s.transfers.find(t=>t.id===offer.id)?.phase==='completed';});assert.deepEqual(await readFile(join(received,'original-24bit-96khz.wav')),bytes);
    const downloadTransfer=(await desktop.invoke('direct_status')).transfers.find(t=>t.peerId===phone.id&&t.direction==='outgoing');
    const verify=await browser.call('DOM.querySelector',{nodeId:document.root.nodeId,selector:`#transfer-${downloadTransfer.id} input[type=file]`});await browser.call('DOM.setFileInputFiles',{nodeId:verify.nodeId,files:[saved]});
    await until(async()=>{const s=await desktop.invoke('direct_status');return s.transfers.find(t=>t.id===downloadTransfer.id)?.phase==='completed';});
    const mp3Row=`Array.from(document.querySelectorAll('#files article')).find(r=>r.querySelector('strong')?.textContent==='generated-silence.mp3')`;
    await browser.evaluate(`${mp3Row}.querySelector('button').click()`);await until(()=>browser.evaluate(`Array.from(${mp3Row}.querySelectorAll('button')).some(b=>b.textContent==='Escuchar vista previa')`));
    await browser.evaluate(`Array.from(${mp3Row}.querySelectorAll('button')).find(b=>b.textContent==='Escuchar vista previa').click()`);
    // A test target in WebView2 can remain hidden and suspend media playback.
    // Exercise the real preview response and decoder without claiming playback.
    const preview=await browser.evaluate(`Promise.race([(async()=>{const a=${mp3Row}.querySelector('audio');const r=await fetch(a.src);if(!r.ok)return false;const context=new OfflineAudioContext(2,44100,44100);const decoded=await context.decodeAudioData(await r.arrayBuffer());return decoded.duration>0;})(),new Promise((_,reject)=>setTimeout(()=>reject(new Error('MP3 decode timeout')),15000))])`);assert(preview,'MP3 preview did not decode');
    // A cancelled mobile upload must end as Cancelada, not remain Pausada/running.
    await until(()=>browser.evaluate(`Array.from(document.querySelectorAll('#mobile-history-items article')).some(r=>r.textContent.includes('generated-silence.mp3')&&r.textContent.includes('Rechazada'))`));
    await browser.call('DOM.setFileInputFiles',{nodeId:uploadInput.nodeId,files:[source]});
    await browser.evaluate(`document.getElementById('send').click()`);
    const cancelled=await until(async()=>{const s=await desktop.invoke('direct_status');return s.transfers.find(t=>t.peerId===phone.id&&t.direction==='incoming'&&t.phase==='pending');});
    await browser.evaluate(`Array.from(document.querySelectorAll('#jobs button')).find(b=>!b.disabled&&b.textContent==='Cancelar y borrar temporal').click()`);
    await until(async()=>{const s=await desktop.invoke('direct_status');return s.transfers.find(t=>t.id===cancelled.id)?.phase==='cancelled';});
    await until(()=>browser.evaluate(`document.querySelector('#transfer-${cancelled.id}')?.dataset.phase==='cancelled'&&document.getElementById('jobs').children.length===0`));
    assert(await browser.evaluate(`!document.getElementById('mobile-history').open`));
    assert(await browser.evaluate(`document.querySelectorAll('#toast-stack .toast').length<=1`),'Compact screens must not be covered by stacked notices');
    assert(await browser.evaluate('document.documentElement.scrollWidth<=document.documentElement.clientWidth+1'));assert.equal(browser.errors.length,0);output.browser=true;
    const mobileShot=await browser.call('Page.captureScreenshot',{format:'png'});await writeFile(join(folder,'mobile.png'),Buffer.from(mobileShot.data,'base64'));
    for(const theme of ['light','dark']){
      await browser.evaluate(`document.getElementById('mobile-theme').value=${JSON.stringify(theme)};document.getElementById('mobile-theme').dispatchEvent(new Event('change'))`);
      assert.equal(await browser.evaluate('document.documentElement.dataset.theme'),theme);
      const themed=await browser.call('Page.captureScreenshot',{format:'png'});await writeFile(join(folder,`mobile-${theme}.png`),Buffer.from(themed.data,'base64'));
    }
    await browser.evaluate(`document.getElementById('mobile-theme').value='system';document.getElementById('mobile-theme').dispatchEvent(new Event('change'))`);
    await browser.evaluate(`document.querySelector('[data-language]').value='en';document.querySelector('[data-language]').dispatchEvent(new Event('change'))`);
    assert.equal(await browser.evaluate(`document.documentElement.lang`),'en');assert.equal(await browser.evaluate(`document.getElementById('send').textContent`),'Request sending');assert.equal(await browser.evaluate(`localStorage.getItem('windrop.language')`),'en');
    await browser.evaluate(`document.querySelector('[data-language]').value='es';document.querySelector('[data-language]').dispatchEvent(new Event('change'))`);assert.equal(await browser.evaluate(`document.getElementById('send').textContent`),'Solicitar envío');output.mobileLanguage=true;
  }
  assert(await desktop.evaluate('document.documentElement.scrollWidth<=document.documentElement.clientWidth+1'));assert.equal(desktop.errors.length,0);
  const report={result:'passed',...output,bind:process.argv.includes('--lan')?'LAN address on this host':'loopback',physicalIphoneTested:false};
  await writeFile(join(folder,`result-${output.largeBytes?'large':'standard'}-${process.argv.includes('--lan')?'lan':'loopback'}.json`),JSON.stringify(report,null,2));console.log(JSON.stringify(report,null,2));
}finally{
  if(started)await desktop.invoke('direct_stop');
  if(originalSettings)await until(async()=>{try{await desktop.invoke('direct_configure',{settings:originalSettings});return true;}catch{return false;}});
  for(const path of largeFiles)await unlink(path).catch(()=>{});
  browser?.close();desktop.close();
}
