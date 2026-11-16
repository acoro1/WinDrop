// Verify embedded Release UI without permitting a Vite dependency.
import assert from 'node:assert/strict';
import {writeFile} from 'node:fs/promises';
const pages=await(await fetch(`http://127.0.0.1:${Number(process.env.WINDROP_CDP_PORT||9225)}/json/list`)).json();
const page=pages.find(p=>p.type==='page'&&p.url==='http://tauri.localhost/');assert(page);
const ws=new WebSocket(page.webSocketDebuggerUrl);await new Promise((r,j)=>{ws.onopen=r;ws.onerror=j;});
let seq=0;const pending=new Map();ws.onmessage=e=>{const m=JSON.parse(e.data);if(m.id){const p=pending.get(m.id);pending.delete(m.id);m.error?p.reject(Error(m.error.message)):p.resolve(m.result);}};
function call(method,params={}){return new Promise((resolve,reject)=>{const id=++seq;pending.set(id,{resolve,reject});ws.send(JSON.stringify({id,method,params}));});}
async function evaluate(expression){const r=await call('Runtime.evaluate',{expression,awaitPromise:true,returnByValue:true});if(r.exceptionDetails)throw Error(r.exceptionDetails.exception?.description||r.exceptionDetails.text);return r.result.value;}
try{
  await call('Network.enable');await call('Network.setBlockedURLs',{urls:['http://localhost:1420/*','http://127.0.0.1:1420/*']});await call('Page.enable');
  const token=String(Date.now());await call('Page.addScriptToEvaluateOnNewDocument',{source:`window.__releaseSmokeNav=${JSON.stringify(token)}`});await call('Page.reload');
  for(let i=0;i<150;i++){try{if(await evaluate(`window.__releaseSmokeNav===${JSON.stringify(token)}&&!!document.getElementById('direct-choose')`))break;}catch(e){if(!/context|navigat/i.test(String(e)))throw e;}await new Promise(r=>setTimeout(r,100));}
  assert(await evaluate("!!document.getElementById('direct-choose')"));
  assert(!(await evaluate("performance.getEntriesByType('resource').some(r=>r.name.includes(':1420'))")));
  const status=await evaluate("window.__TAURI_INTERNALS__.invoke('updates_check')");assert.equal(status.installed,'1.0.0-rc.1');assert.equal(status.configured,false);assert.equal(status.version,null);
  assert(await evaluate(`document.querySelector('.sidebar-foot').textContent.includes(${JSON.stringify(status.installed)})`),'Visible UI version must match installed backend');
  for(const consent of [false,true]){const result=await evaluate(`window.__TAURI_INTERNALS__.invoke('updates_install',{consent:${consent}}).then(()=>false,()=>true)`);assert(result,'Unconfigured/unauthorized install must fail');}
  await writeFile(process.env.WINDROP_SMOKE_REPORT||'artifacts/release-smoke.json',JSON.stringify({passed:true,embeddedOrigin:page.url,viteBlocked:true,installed:status.installed,updaterConfigured:false,unconfiguredInstallRefused:true},null,2));
  console.log('Release embedded UI, Vite isolation, version and fail-closed updater: passed');
}finally{ws.close();}
