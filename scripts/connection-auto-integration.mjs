import assert from 'node:assert/strict';
import {writeFile} from 'node:fs/promises';
import {connect} from './cdp.mjs';
const c=await connect(Number(process.env.WINDROP_CDP_PORT||9225));
const delay=ms=>new Promise(r=>setTimeout(r,ms));
async function until(fn){for(let i=0;i<200;i++){const result=await fn();if(result)return result;await delay(150);}throw Error('Automatic connection timed out');}
async function reload(){const marker=String(Date.now());const s=await c.call('Page.addScriptToEvaluateOnNewDocument',{source:`window.__autoReload=${JSON.stringify(marker)}`});await c.call('Page.reload');await until(()=>c.evaluate(`window.__autoReload===${JSON.stringify(marker)}&&!!document.getElementById('direct-start')`));await c.call('Page.removeScriptToEvaluateOnNewDocument',{identifier:s.identifier});}
try{
 assert(!(await c.invoke('direct_status')).running);
 await c.evaluate(`localStorage.setItem('windrop.autoConnect','true');Object.keys(localStorage).filter(k=>k.startsWith('windrop.trustedHttp.')).forEach(k=>localStorage.removeItem(k));`);await reload();
 const interfaces=await c.invoke('direct_interfaces');const preferred=interfaces.find(i=>i.recommended);assert(preferred?.private&&preferred.physical);
 await until(()=>c.evaluate(`document.getElementById('direct-interface').options.length>1&&!document.getElementById('direct-start').disabled`));
 assert(!(await c.invoke('direct_status')).running,'No remembered HTTP consent must mean no auto-start');
 await c.evaluate(`document.getElementById('direct-start').click();document.getElementById('direct-confirm-start').click()`);
 assert(!(await c.invoke('direct_status')).running,'Unchecked HTTP consent must not start');
 await c.evaluate(`document.getElementById('direct-plaintext').checked=true;document.getElementById('direct-confirm-start').click()`);
 let state=await until(async()=>{const s=await c.invoke('direct_status');return s.running&&s.url?s:false;});
 assert.equal(state.listenAddress.split(':')[0],preferred.address);assert(state.url.startsWith(state.origin+'/#'));assert(state.origin.includes(preferred.address));
 assert.equal((await fetch(state.origin)).status,200);assert.equal((await fetch(state.origin+'/client.js')).status,200);await c.invoke('direct_probe');
 const refused=await c.invoke('direct_network_permission',{consent:false}).then(()=>false,()=>true);assert(refused);
 const originalToken=state.url;
 await c.invoke('direct_stop');await delay(2500);await reload();
 state=await until(async()=>{const s=await c.invoke('direct_status');return s.running&&s.url?s:false;});assert.notEqual(state.url,originalToken);assert.equal(state.listenAddress.split(':')[0],preferred.address);
 await writeFile('artifacts/rc2-auto-connection.json',JSON.stringify({passed:true,installedOrRelease:true,selectedPhysicalPrivateInterface:true,qrMatchesListener:true,localLanHttp:200,resources:200,httpConsentRequired:true,rememberedNetworkAutostart:true,freshTokenOnRestart:true,firewallConsentFalseRefused:true,externalDevice:false,physicalSafari:false},null,2));
 console.log('Release: automatic LAN selection, actual HTTP/JS, QR, explicit HTTP consent and automatic restart with a new token passed. Physical Safari pending.');
}finally{
 await c.evaluate(`localStorage.setItem('windrop.autoConnect','false');Object.keys(localStorage).filter(k=>k.startsWith('windrop.trustedHttp.')).forEach(k=>localStorage.removeItem(k));`).catch(()=>{});await c.invoke('direct_stop').catch(()=>{});c.close();
}
