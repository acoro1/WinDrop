// Actual Release WebView2 + Edge, 20 selected originals each way, saved ZIP checked on disk.
import assert from 'node:assert/strict';
import {mkdir,writeFile,readFile,stat} from 'node:fs/promises';
import {join,resolve} from 'node:path';
import {spawnSync} from 'node:child_process';
import {createHash} from 'node:crypto';
const sha=b=>createHash('sha256').update(b).digest('hex');
const delay=ms=>new Promise(r=>setTimeout(r,ms));
async function until(fn){for(let i=0;i<200;i++){const r=await fn();if(r)return r;await delay(100);}throw Error('Browser batch condition timeout');}
async function connect(port,origin){const pages=await(await fetch(`http://127.0.0.1:${port}/json/list`)).json(),page=pages.find(p=>p.type==='page'&&(!origin||p.url.startsWith(origin)));assert(page);const ws=new WebSocket(page.webSocketDebuggerUrl);await new Promise((r,j)=>{ws.onopen=r;ws.onerror=j;});let seq=0;const pending=new Map();ws.onmessage=e=>{const m=JSON.parse(e.data);if(m.id){const p=pending.get(m.id);if(!p)return;pending.delete(m.id);m.error?p.reject(Error(m.error.message)):p.resolve(m.result);}else if(m.method==='Page.javascriptDialogOpening'&&m.params.type==='beforeunload'){void call('Page.handleJavaScriptDialog',{accept:true});}};
const call=(method,params={})=>new Promise((resolve,reject)=>{const id=++seq;const timer=setTimeout(()=>{pending.delete(id);reject(Error('CDP timeout: '+method));},30000);pending.set(id,{resolve:r=>{clearTimeout(timer);resolve(r);},reject:e=>{clearTimeout(timer);reject(e);}});ws.send(JSON.stringify({id,method,params}));});
async function evaluate(expression){const r=await call('Runtime.evaluate',{expression,awaitPromise:true,returnByValue:true,userGesture:true});if(r.exceptionDetails)throw Error(r.exceptionDetails.exception?.description||r.exceptionDetails.text);return r.result.value;}
return{call,evaluate,close:()=>ws.close(),invoke:(name,args={})=>evaluate(`window.__TAURI_INTERNALS__.invoke(${JSON.stringify(name)},${JSON.stringify(args)})`)};}
const desktop=await connect(9225,'http://tauri.localhost/'),browser=await connect(9224);
const original=(await desktop.invoke('direct_status')).settings;
assert(!(await desktop.invoke('direct_status')).running,'Do not interrupt an existing server');
const folder=resolve('artifacts/browser-batches',String(Date.now())),received=join(folder,'received'),downloads=join(folder,'downloads');await mkdir(received,{recursive:true});await mkdir(downloads,{recursive:true});
let started=false;
try{
  const paths=[],contents=[];for(let i=0;i<20;i++){const bytes=Buffer.alloc(i?1024*i:0,i),path=join(folder,'original-'+i+'.'+(['wav','mp3','flp','HEIC','bin'][i%5]));await writeFile(path,bytes);paths.push(path);contents.push(bytes);}
  await desktop.invoke('direct_configure',{settings:{...original,destination:received,tlsCert:null,tlsKey:null,hostname:'',concurrency:2}});
  await desktop.invoke('direct_share',{paths});const state=await desktop.invoke('direct_start',{address:'127.0.0.1',port:0,allowPlaintext:true});started=true;
  await browser.call('Page.enable');await browser.call('Page.setDownloadBehavior',{behavior:'allow',downloadPath:downloads});await browser.call('Page.navigate',{url:state.url});
  await until(()=>browser.evaluate("!!document.getElementById('connect')&&document.readyState==='complete'"));
  await browser.evaluate("document.querySelector('[data-language]').value='es';document.querySelector('[data-language]').dispatchEvent(new Event('change'))");
  await browser.evaluate("document.getElementById('device-name').value='Batch test browser';document.getElementById('connect').click()");
  const peer=await until(async()=>{const s=await desktop.invoke('direct_status');return s.devices.find(d=>d.name==='Batch test browser');});await desktop.invoke('direct_decide_pair',{peer:peer.id,accept:true});
  await until(()=>browser.evaluate("!document.getElementById('connected').hidden"));
  let doc=await browser.call('DOM.getDocument');let input=await browser.call('DOM.querySelector',{nodeId:doc.root.nodeId,selector:'#uploads'});await browser.call('DOM.setFileInputFiles',{nodeId:input.nodeId,files:paths});await browser.evaluate("document.getElementById('send').click()");
  await until(async()=>{const s=await desktop.invoke('direct_status');return s.transfers.filter(t=>t.peerId===peer.id&&t.direction==='incoming'&&t.phase==='pending').length===20;});
  await until(()=>desktop.evaluate("document.querySelectorAll('#direct-transfers article[data-phase=pending]').length===20"));
  await desktop.evaluate("document.getElementById('direct-accept-all').click()");
  await until(async()=>{const s=await desktop.invoke('direct_status');return s.transfers.filter(t=>t.peerId===peer.id&&t.direction==='incoming'&&t.phase==='completed').length===20;});
  for(let i=0;i<20;i++)assert.deepEqual(await readFile(join(received,paths[i].split(/[\\/]/).at(-1))),contents[i]);
  await until(()=>browser.evaluate("document.getElementById('batch-status').textContent.includes('20 completados')&&document.getElementById('batch-progress').value===100"));
  await browser.evaluate("document.getElementById('zip-prepare').click()");await until(()=>browser.evaluate("!document.getElementById('zip-download').hidden"));await browser.evaluate("document.getElementById('zip-download').click()");
  const zipPath=join(downloads,'WinDrop-files.zip');const zipTransfer=await until(async()=>{const s=await desktop.invoke('direct_status');return s.transfers.find(t=>t.name==='WinDrop-files.zip'&&t.phase==='awaiting_verification');});
  await until(async()=>{try{return(await stat(zipPath)).size===zipTransfer.size;}catch{return false;}});
  const extracted=join(folder,'extracted');const result=spawnSync('powershell.exe',['-NoProfile','-NonInteractive','-Command','Expand-Archive -LiteralPath $env:WINDROP_ZIP_TEST_PATH -DestinationPath $env:WINDROP_EXTRACT_TEST_PATH'],{encoding:'utf8',windowsHide:true,env:{...process.env,WINDROP_ZIP_TEST_PATH:zipPath,WINDROP_EXTRACT_TEST_PATH:extracted}});assert.equal(result.status,0,result.stderr);
  for(let i=0;i<20;i++){const name=paths[i].split(/[\\/]/).at(-1);assert.equal(sha(await readFile(join(extracted,name))),sha(contents[i]));}
  const manifest=await readFile(join(extracted,'SHA256SUMS.txt'),'utf8');assert.equal(manifest.trim().split('\n').length,20);
  await until(()=>browser.evaluate(`!!document.querySelector('#transfer-${zipTransfer.id} input[type=file]')`));doc=await browser.call('DOM.getDocument');input=await browser.call('DOM.querySelector',{nodeId:doc.root.nodeId,selector:`#transfer-${zipTransfer.id} input[type=file]`});await browser.call('DOM.setFileInputFiles',{nodeId:input.nodeId,files:[zipPath]});
  await until(async()=>{const s=await desktop.invoke('direct_status');return s.transfers.find(t=>t.id===zipTransfer.id)?.phase==='completed';});
  doc=await browser.call('DOM.getDocument');input=await browser.call('DOM.querySelector',{nodeId:doc.root.nodeId,selector:'#uploads'});await browser.call('DOM.setFileInputFiles',{nodeId:input.nodeId,files:paths.slice(0,5)});await browser.evaluate("document.getElementById('send').click()");
  await until(async()=>{const s=await desktop.invoke('direct_status');return s.transfers.filter(t=>t.peerId===peer.id&&t.phase==='pending').length===5;});
  await browser.evaluate("Array.from(document.querySelectorAll('#jobs button')).find(b=>!b.disabled&&b.textContent==='Cancelar y borrar temporal').click()");
  await until(async()=>{const s=await desktop.invoke('direct_status');return s.transfers.some(t=>t.peerId===peer.id&&t.phase==='cancelled');});
  await browser.evaluate("document.getElementById('batch-cancel').click()");
  await until(async()=>{const s=await desktop.invoke('direct_status');return s.transfers.filter(t=>t.peerId===peer.id&&t.phase==='cancelled').length===5;});
  const report={passed:true,release:true,browser:'Edge headless',physicalSafari:false,incoming:20,outgoingZipOriginals:20,zipDiskHashes:true,zipSavedVerification:true,aggregateProgress:true,individualCancel:true,batchCancel:5};await writeFile('artifacts/browser-batch-integration.json',JSON.stringify(report,null,2));console.log(JSON.stringify(report,null,2));
}catch(e){const s=await desktop.invoke('direct_status');const diagnostics={error:String(e),phases:s.transfers.map(t=>({name:t.name,phase:t.phase,done:t.done,size:t.size})),mobile:await browser.evaluate("({status:document.getElementById('status')?.textContent,jobs:Array.from(document.querySelectorAll('#jobs small')).map(e=>e.textContent)})")};await writeFile('artifacts/browser-batch-failure.json',JSON.stringify(diagnostics,null,2));console.log(JSON.stringify(diagnostics,null,2));throw e;
}finally{if(started)await desktop.invoke('direct_stop');await desktop.invoke('direct_configure',{settings:original});desktop.close();browser.close();}
