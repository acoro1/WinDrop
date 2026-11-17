// Must be run only after the owner sees the exact scope and authorizes UAC testing.
import assert from 'node:assert/strict';
import {writeFile} from 'node:fs/promises';
import {connect} from './cdp.mjs';
const c=await connect(Number(process.env.WINDROP_CDP_PORT||9226),600000);
let started=false;
try{
 const before=await c.invoke('direct_status');assert(!before.running&&!before.transfers.some(t=>!['completed','failed','rejected','expired','cancelled'].includes(t.phase)));
 const interfaces=await c.invoke('direct_interfaces'),selected=interfaces.find(i=>i.recommended);assert(selected?.private);
 const s=await c.invoke('direct_start',{address:selected.address,port:29876,allowPlaintext:true});started=true;
 let permission=await c.invoke('direct_firewall_status');
 assert.equal(permission.scope.executable.toLowerCase(),process.env.WINDROP_INSTALLED_EXE.toLowerCase());assert.equal(permission.scope.port,29876);assert.equal(permission.scope.profile,'Private');assert.equal(permission.status,'allowed');
 assert(await c.invoke('direct_network_permission',{consent:false,planId:permission.planId}).then(()=>false,()=>true));
 assert(await c.invoke('direct_network_permission',{consent:true,planId:permission.planId+'invalid'}).then(()=>false,()=>true));
 const idempotent=await c.invoke('direct_network_permission',{consent:true,planId:permission.planId});assert.deepEqual(idempotent.ownedRules,permission.ownedRules);
 console.log('Installed rule scope verified; consent refusal, stale-plan refusal and no-duplicate repair passed. Waiting for UAC removal.');
 let removed;
 if(process.env.WINDROP_RESUME_REMOVAL==='true'){
   const deadline=Date.now()+600000;
   while(Date.now()<deadline){removed=await c.invoke('direct_firewall_status');if(!removed.ownedRules.length)break;await new Promise(r=>setTimeout(r,3000));}
 }else removed=await c.invoke('direct_network_permission',{consent:true,planId:permission.planId,remove:true});
 assert.equal(removed.ownedRules.length,0);assert.equal(removed.status,'permissionRequired');
 console.log('Owned permission removal verified. Waiting for UAC to recreate the reviewed production permission.');
 permission=await c.invoke('direct_network_permission',{consent:true,planId:removed.planId});assert.equal(permission.status,'allowed');assert.equal(permission.ownedRules.length,1);assert.match(permission.ownedRules[0].name,/^WinDrop\.Managed\./);assert.equal((await fetch(s.origin)).status,200);
 const report={passed:true,installedExecutable:permission.scope.executable,scope:permission.scope,ownedRule:permission.ownedRules[0],consentFalseRejected:true,stalePlanRejected:true,noDuplicate:true,removalVerified:true,recreationVerified:true,localLanHttp:200,externalDevice:false,physicalSafari:false};
 await writeFile('artifacts/rc3-diagnostics/firewall-installed-result.json',JSON.stringify(report,null,2));console.log(JSON.stringify(report,null,2));
}finally{if(started)await c.invoke('direct_stop').catch(()=>{});c.close();}
