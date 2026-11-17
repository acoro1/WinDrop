// Runs against the actual Release WebView. No firewall changes and no simulated Safari.
import assert from 'node:assert/strict';
import {mkdir,writeFile} from 'node:fs/promises';
import {connect} from './cdp.mjs';
const c=await connect(Number(process.env.WINDROP_CDP_PORT||9225));
const delay=ms=>new Promise(r=>setTimeout(r,ms));
async function until(fn,ms=20000){const stop=Date.now()+ms;while(Date.now()<stop){if(await fn())return;await delay(150);}throw Error('Experience condition timed out');}
const folder='artifacts/experience-rc2';await mkdir(folder,{recursive:true});
const language=value=>c.evaluate(`document.getElementById('direct-language').value=${JSON.stringify(value)};document.getElementById('direct-language').dispatchEvent(new Event('change'))`);
async function shot(name){const r=await c.call('Page.captureScreenshot',{format:'png'});await writeFile(`${folder}/${name}.png`,Buffer.from(r.data,'base64'));}
try{
 await until(()=>c.evaluate(`!!document.getElementById('direct-language')`));
 const networks=await c.invoke('direct_interfaces');const recommended=networks.find(i=>i.recommended);assert(recommended?.physical&&recommended.private);assert(!/virtual|vpn/i.test(recommended.description));
 await language('en');await until(()=>c.evaluate(`document.getElementById('direct-start').textContent==='Enable connection'`));
 assert.equal(await c.evaluate(`document.documentElement.lang`),'en');
 await c.evaluate(`document.querySelector('a[href="#updates"]').click()`);await until(()=>c.evaluate(`!document.getElementById('direct-updates').hidden&&document.getElementById('update-status').textContent.includes('unavailable')`));
 assert(await c.evaluate(`document.getElementById('update-check').disabled&&document.getElementById('update-now').disabled&&document.getElementById('update-release').hidden`));await shot('updates-en');
 await language('es');assert(await c.evaluate(`document.querySelector('a[href="#updates"]').textContent==='Actualizaciones'`));
 await c.evaluate(`document.querySelector('a[href="#settings"]').click()`);assert(await c.evaluate(`document.getElementById('direct-settings-dialog').open&&!document.getElementById('direct-interface').closest('details').open&&!document.getElementById('direct-settings-dialog').contains(document.getElementById('update-check'))`));await shot('settings-es');
 await c.evaluate(`document.getElementById('direct-settings-dialog').close()`);
 await language('en');const marker=String(Date.now());const injection=await c.call('Page.addScriptToEvaluateOnNewDocument',{source:`window.__experienceReload=${JSON.stringify(marker)}`});await c.call('Page.reload');await until(()=>c.evaluate(`window.__experienceReload===${JSON.stringify(marker)}&&document.documentElement.lang==='en'&&document.getElementById('direct-language')?.value==='en'`));await c.call('Page.removeScriptToEvaluateOnNewDocument',{identifier:injection.identifier});
 const permissionBefore=await c.invoke('direct_firewall_status');
 await c.evaluate(`document.getElementById('direct-help-open').click()`);assert(await c.evaluate(`document.getElementById('direct-help-dialog').open`));
 await until(()=>c.evaluate(`!!document.getElementById('direct-firewall-scope').textContent`));
 assert(await c.evaluate(`document.getElementById('direct-firewall-apply').disabled`),'No creation action while Direct is stopped');
 const refused=await c.invoke('direct_network_permission',{consent:false}).then(()=>false,()=>true);assert(refused);
 assert.deepEqual((await c.invoke('direct_firewall_status')).ownedRules,permissionBefore.ownedRules);
 await c.evaluate(`document.getElementById('direct-help-dialog').close()`);
 await language('es');
 await writeFile(folder+'/result.json',JSON.stringify({passed:true,release:true,networkRecommendation:true,languageLiveChange:true,languagePersistence:true,separateUpdates:true,disabledUpdater:true,advancedSettingsCollapsed:true,firewallWithoutConsentRefused:true,physicalSafari:false},null,2));
 console.log('Release experience, network selection, language persistence, advanced settings and disabled updater: passed');
}finally{c.close();}
