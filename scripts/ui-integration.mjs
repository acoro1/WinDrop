// Actual Tauri WebView2, TCP requests and disk. Does not assert Safari validation.
import assert from 'node:assert/strict';
import { mkdir,writeFile,readFile } from 'node:fs/promises';
import { resolve,join } from 'node:path';
import { createHash } from 'node:crypto';
const delay=ms=>new Promise(r=>setTimeout(r,ms));
async function until(fn,ms=15000){const deadline=Date.now()+ms;while(Date.now()<deadline){try{const value=await fn();if(value)return value;}catch(e){if(!/context|navigat/i.test(String(e)))throw e;}await delay(200);}throw Error('UI condition timeout');}
const origin=process.env.WINDROP_APP_ORIGIN||'http://localhost:1420/';
const port=Number(process.env.WINDROP_CDP_PORT||9223);
const pages=await until(async()=>{try{const pages=await(await fetch(`http://127.0.0.1:${port}/json/list`)).json();return pages.some(p=>p.type==='page'&&p.url.startsWith(origin))?pages:false;}catch{return false;}},120000),page=pages.find(p=>p.type==='page'&&p.url.startsWith(origin));assert(page);
const ws=new WebSocket(page.webSocketDebuggerUrl);await new Promise((r,j)=>{ws.onopen=r;ws.onerror=j});let seq=0;const pending=new Map(),errors=[];
ws.onmessage=e=>{const m=JSON.parse(e.data);if(m.id){const p=pending.get(m.id);pending.delete(m.id);if(m.error)p?.reject(Error(m.error.message));else p?.resolve(m.result);}if(m.method==='Runtime.exceptionThrown')errors.push(m.params.exceptionDetails.text);};
function call(method,params={}){return new Promise((resolve,reject)=>{const id=++seq;const timer=setTimeout(()=>{pending.delete(id);reject(Error(`CDP timeout: ${method}`));},30000);pending.set(id,{resolve:r=>{clearTimeout(timer);resolve(r);},reject:e=>{clearTimeout(timer);reject(e);}});ws.send(JSON.stringify({id,method,params}));});}
async function evaluate(expression){const r=await call('Runtime.evaluate',{expression,awaitPromise:true,returnByValue:true,userGesture:true});if(r.exceptionDetails)throw Error(r.exceptionDetails.exception?.description||r.exceptionDetails.text);return r.result.value;}
const invoke=(name,args={})=>evaluate(`window.__TAURI_INTERNALS__.invoke(${JSON.stringify(name)},${JSON.stringify(args)})`);
const folder=resolve(`artifacts/ui-integration/${Date.now()}`);await mkdir(folder,{recursive:true});let original,started=false;
const theme=value=>evaluate(`document.getElementById('appearance').value=${JSON.stringify(value)};document.getElementById('appearance').dispatchEvent(new Event('change'));`);
async function shot(name){const r=await call('Page.captureScreenshot',{format:'png'});await writeFile(join(folder,`${name}.png`),Buffer.from(r.data,'base64'));}
try{
  await call('Runtime.enable');await call('Page.enable');await until(()=>evaluate(`!!document.getElementById('direct-theme')`));
  await evaluate(`document.getElementById('direct-language').value='es';document.getElementById('direct-language').dispatchEvent(new Event('change'))`);
  const before=await invoke('direct_status');assert(!before.running&&!before.starting,'Leave an existing Direct server untouched');original=before.settings;
  assert(await evaluate(`!document.getElementById('direct-history-dialog').open&&!document.getElementById('direct-settings-dialog').open&&document.getElementById('direct-active-section').hidden`));
  await theme('dark');assert.equal(await evaluate('document.documentElement.dataset.theme'),'dark');await shot('desktop-dark');
  const navigation=String(Date.now());const injected=await call('Page.addScriptToEvaluateOnNewDocument',{source:`window.__uiTestNavigation=${JSON.stringify(navigation)}`});
  await call('Page.reload');await until(()=>evaluate(`window.__uiTestNavigation===${JSON.stringify(navigation)}&&!!document.getElementById('appearance')&&document.documentElement.dataset.theme==='dark'`));
  await call('Page.removeScriptToEvaluateOnNewDocument',{identifier:injected.identifier});
  assert.equal(await evaluate(`document.getElementById('appearance').value`),'dark');
  await theme('light');await shot('desktop-light');assert(await evaluate(`document.documentElement.scrollWidth<=document.documentElement.clientWidth+1`));
  await theme('system');await call('Emulation.setEmulatedMedia',{features:[{name:'prefers-color-scheme',value:'dark'}]});await until(()=>evaluate(`document.documentElement.dataset.theme==='dark'`));
  await call('Emulation.setEmulatedMedia',{features:[{name:'prefers-color-scheme',value:'light'}]});await until(()=>evaluate(`document.documentElement.dataset.theme==='light'`));
  await theme('light');await evaluate(`document.getElementById('direct-settings-open').click()`);assert(await evaluate(`document.getElementById('direct-settings-dialog').open`));await shot('settings-light');
  await call('Input.dispatchKeyEvent',{type:'keyDown',key:'Escape',code:'Escape'});await call('Input.dispatchKeyEvent',{type:'keyUp',key:'Escape',code:'Escape'});
  await until(()=>evaluate(`!document.getElementById('direct-settings-dialog').open`));
  const first=join(folder,'first'),next=join(folder,'next');await mkdir(first,{recursive:true});await mkdir(next,{recursive:true});
  await invoke('direct_configure',{settings:{...original,destination:first,tlsCert:null,tlsKey:null,hostname:''}});
  const interfaces=await invoke('direct_interfaces');
  const address=process.env.WINDROP_LAN_IP||interfaces.find(i=>i.recommended)?.address||'127.0.0.1';
  await until(()=>evaluate(`Array.from(document.getElementById('direct-interface').options).some(o=>o.value===${JSON.stringify(address)})`));
  await until(()=>evaluate(`document.getElementById('direct-destination').value.includes('first')`));
  await evaluate(`document.getElementById('direct-interface').value=${JSON.stringify(address)};document.getElementById('direct-interface').dispatchEvent(new Event('change'));document.getElementById('direct-port').value='29876'`);
  await until(()=>evaluate(`!document.getElementById('direct-start').disabled`));await evaluate(`document.getElementById('direct-start').click()`);
  assert(await evaluate(`document.getElementById('direct-consent-dialog').open&&!document.getElementById('direct-plaintext').checked`));
  await evaluate(`document.getElementById('direct-confirm-start').click()`);assert(!(await invoke('direct_status')).running,'HTTP must require consent');
  await evaluate(`document.getElementById('direct-plaintext').checked=true;document.getElementById('direct-confirm-start').click()`);
  const state=await until(async()=>{const state=await invoke('direct_status');return state.running?state:false;});started=true;
  const url=new URL(state.url),base=url.origin;
  const paired=await fetch(`${base}/api/pair`,{method:'POST',headers:{'Content-Type':'application/json','X-WinDrop':'1'},body:JSON.stringify({token:url.hash.slice(1),name:'UI integration device'})});assert.equal(paired.status,200);const cookie=paired.headers.get('set-cookie').split(';')[0],device=await paired.json();
  await invoke('direct_decide_pair',{peer:device.id,accept:true});
  async function api(path,method='GET',body){const r=await fetch(`${base}${path}`,{method,headers:{Cookie:cookie,'X-WinDrop':'1',...(body===undefined?{}:{'Content-Type':'application/json'})},body:body===undefined?undefined:JSON.stringify(body)});assert(r.ok,`HTTP ${r.status}`);return r.status===204?null:r.json();}
  const bytes=Buffer.from('WAV original bytes: safe folder change'),hash=createHash('sha256').update(bytes).digest('hex');
  const offer=await api('/api/uploads','POST',{name:'folder-test.wav',size:bytes.length});
  await until(()=>evaluate(`!!Array.from(document.querySelectorAll('#direct-transfers button')).find(b=>b.textContent==='Aceptar archivo')`));
  await evaluate(`Array.from(document.querySelectorAll('#direct-transfers button')).find(b=>b.textContent==='Aceptar archivo').click()`);
  await until(async()=> (await invoke('direct_status')).transfers.find(t=>t.id===offer.id)?.phase==='ready');
  await invoke('direct_destination',{destination:next});await until(()=>evaluate(`document.getElementById('direct-folder-path').textContent.includes('next')`));
  const block=await fetch(`${base}/api/uploads/${offer.id}/block?offset=0`,{method:'PUT',headers:{Cookie:cookie,'X-WinDrop':'1','X-Block-Sha256':hash},body:bytes});assert.equal(block.status,200);
  await api(`/api/uploads/${offer.id}/complete`,'POST',{sha256:hash});assert.deepEqual(await readFile(join(first,'folder-test.wav')),bytes);
  const count=()=>evaluate(`Array.from(document.querySelectorAll('#toast-stack strong')).filter(e=>e.textContent==='Archivo recibido').length`);
  await until(async()=>await count()===1);await delay(2400);assert.equal(await count(),1);await shot('received-toast-light');
  await until(()=>evaluate(`document.getElementById('direct-active-section').hidden`));
  await evaluate(`document.getElementById('direct-history-open').click()`);assert(await evaluate(`document.getElementById('direct-history').textContent.includes('UI integration device')&&document.getElementById('direct-history').textContent.includes('folder-test.wav')`));await shot('history-light');await evaluate(`document.getElementById('direct-history-dialog').close()`);
  await invoke('direct_rotate');await until(()=>evaluate(`!!document.querySelector('#direct-qr img')`));await shot('connected-light');await theme('dark');await shot('connected-dark');await theme('light');
  const priorInvitation=(await invoke('direct_status')).url;
  console.log('Waiting for real 120-second invitation expiry and automatic replacement; no clock simulation.');
  await until(async()=>{const current=await invoke('direct_status');return !!current.url&&current.url!==priorInvitation;},135000);
  const expired=await fetch(base+'/api/pair',{method:'POST',headers:{'X-WinDrop':'1','Content-Type':'application/json'},body:JSON.stringify({token:new URL(priorInvitation).hash.slice(1),name:'Expired invitation test'})});assert.equal(expired.status,401);
  await until(()=>evaluate(`!!document.querySelector('#direct-qr img')&&!document.getElementById('direct-copy').disabled`));await shot('qr-renewed-light');
  for(const [width,height] of [[760,570],[1280,800]]){await call('Emulation.setDeviceMetricsOverride',{width,height,deviceScaleFactor:1,mobile:false});assert(await evaluate('document.documentElement.scrollWidth<=document.documentElement.clientWidth+1'));await shot(`desktop-${width}`);}
  await call('Emulation.clearDeviceMetricsOverride');
  await evaluate(`document.querySelector('a[href="#native-mode"]').click()`);assert(await evaluate(`!document.getElementById('native-mode').hidden&&!!document.getElementById('capture')`));await shot('native-neutral');await evaluate(`document.querySelector('a[href="#direct-mode"]').click()`);
  assert.equal(errors.length,0);assert(await evaluate('document.documentElement.scrollWidth<=document.documentElement.clientWidth+1'));
  const result={passed:true,historyInitiallyHidden:true,themePersistence:true,systemTheme:true,httpConsent:true,responsive:true,nativePreserved:true,safeDestinationChange:true,singleCompletionToast:true,completedRemovedFromActive:true,realQrExpiry:true,physicalIphoneTested:false};await writeFile(join(folder,'result.json'),JSON.stringify(result,null,2));console.log(JSON.stringify({folder,...result},null,2));
}finally{
  await evaluate(`localStorage.setItem('windrop.autoConnect','false');Object.keys(localStorage).filter(k=>k.startsWith('windrop.trustedHttp.')).forEach(k=>localStorage.removeItem(k));`).catch(()=>{});if(started)await invoke('direct_stop');if(original)await invoke('direct_configure',{settings:original});await evaluate(`document.querySelectorAll('dialog[open]').forEach(d=>d.close())`).catch(()=>{});await theme('system').catch(()=>{});ws.close();
}
