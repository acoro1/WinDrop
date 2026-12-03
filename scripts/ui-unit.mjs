import { test } from 'node:test';
import assert from 'node:assert/strict';
import { build } from 'esbuild';
const compiled=await build({entryPoints:['shared/ui.ts'],bundle:true,write:false,format:'esm',platform:'node'});
const {presentation,TransferTracker,readTheme,saveTheme,themeKey,invitationState,formatBytes}=await import(`data:text/javascript;base64,${Buffer.from(compiled.outputFiles[0].text).toString('base64')}`);
const file=(phase,id='one')=>({id,phase,name:'audio.wav',direction:'incoming',done:50,size:100});
const batchCompiled=await build({entryPoints:['shared/batch.ts'],bundle:true,write:false,format:'esm',platform:'node'});
const {BatchQueue,batchProgress,mergeTransfer}=await import(`data:text/javascript;base64,${Buffer.from(batchCompiled.outputFiles[0].text).toString('base64')}`);
test('Un fallo síncrono libera la plaza de la cola',async()=>{
  const q=new BatchQueue(()=>1);
  const failed=q.run(()=>{throw Error('file failed');});
  const next=q.run(async()=>42);
  await assert.rejects(failed,/file failed/);
  assert.equal(await next,42);
});
test('La confirmación y la verificación sobreviven a eventos repetidos y fuera de orden',()=>{
  let current=file('receiving');
  for (const event of [{...file('receiving'),done:30},file('ready'),file('verifying'),file('receiving')])
    current=mergeTransfer(current,event);
  assert.equal(current.phase,'verifying');
  assert.equal(current.done,50);
  assert.equal(batchProgress([current]).finished,false);
  const receipt={...file('completed'),done:100};
  for(const event of [receipt,file('verifying'),file('failed'),receipt])
    current=mergeTransfer(current,event);
  assert.equal(current,receipt);
  assert.equal(batchProgress([current]).finished,true);
});
test('Lotes 2, 5, 10 y 20: cola acotada y continuación tras fallo',async()=>{
  for(const count of [2,5,10,20]){let active=0,peak=0,finished=0;const q=new BatchQueue(()=>2);const results=await Promise.allSettled(Array.from({length:count},(_,i)=>q.run(async()=>{active++;peak=Math.max(peak,active);try{await new Promise(r=>setTimeout(r,2));if(i===1)throw Error('file failed');finished++;}finally{active--;}})));assert.equal(peak,2);assert.equal(finished,count-1);assert.equal(results.filter(r=>r.status==='rejected').length,1);}
});
test('Progreso global no acredita verificación pendiente como finalización',()=>{
  const pending=batchProgress([file('completed'),file('awaiting_verification')]);assert.equal(pending.finished,false);assert.equal(pending.completed,1);
  const ended=batchProgress([file('completed'),file('failed')]);assert.equal(ended.finished,true);assert.equal(ended.failed,1);
  assert.equal(batchProgress([{...file('completed'),size:0,done:0}]).percent,100);
});
test('Los archivos pequeños no se presentan como cero KB',()=>{assert.equal(formatBytes(37),'37 B');assert.equal(formatBytes(0),'0 B');assert.equal(formatBytes(1024),'1 KiB');assert.equal(formatBytes(2*1024**3),'2 GiB');});
test('Los estados pendientes no se presentan como completados',()=>{
  for(const phase of ['pending','ready','sending','receiving','verifying','interrupted','partial','accepted','awaiting_verification'])assert.equal(presentation(file(phase)).terminal,false,phase);
  for(const phase of ['completed','cancelled','rejected','expired','failed']){assert.equal(presentation(file(phase)).terminal,true);assert.equal(presentation(file(phase)).busy,false);}
  assert.equal(presentation({...file('completed'),size:0,done:0}).percent,100);
  assert.equal(presentation(file('awaiting_verification')).busy,false);
  assert.equal(presentation(file('verifying')).busy,true);
});
test('Una notificación por transferencia, sin repetir el historial al abrir',()=>{
  const tracker=new TransferTracker();assert.deepEqual(tracker.update([file('completed','old')]),[]);
  assert.deepEqual(tracker.update([file('receiving')]),[]);
  assert.deepEqual(tracker.update([file('verifying')]),[]);
  assert.equal(tracker.update([file('completed'),file('completed')]).length,1);
  assert.equal(tracker.update([file('completed')]).length,0);
  assert.equal(tracker.update([file('cancelled','two')]).length,1);
  assert.equal(tracker.update([file('cancelled','two')]).length,0);
  assert.equal(tracker.update([file('completed','fast')]).length,1);
});
test('Tema persistente, automático y tolerancia a almacenamiento bloqueado',()=>{
  const values=new Map();const storage={getItem:k=>values.get(k)??null,setItem:(k,v)=>values.set(k,v)};
  assert.equal(readTheme(storage),'system');
  for(const theme of ['dark','light','system']){saveTheme(storage,theme);assert.equal(readTheme(storage),theme);}
  values.set(themeKey,'unknown');assert.equal(readTheme(storage),'system');
  assert.equal(readTheme({getItem(){throw Error('denied')}}),'system');
  assert.doesNotThrow(()=>saveTheme({setItem(){throw Error('denied')}},'dark'));
});
test('Una invitación caducada o consumida no permanece válida',()=>{
  assert.equal(invitationState(true,'http://lan/#token',200,199).valid,true);
  const expired=invitationState(true,'http://lan/#token',200,200);assert.equal(expired.valid,false);assert.equal(expired.seconds,0);
  assert.equal(invitationState(true,null,200,199).valid,false);
  assert.equal(invitationState(false,'http://lan/#token',200,199).valid,false);
});

const languageCompiled=await build({entryPoints:['shared/i18n.ts'],bundle:true,write:false,format:'esm',platform:'node'});
const {readLanguage,resolveLanguage,t}=await import(`data:text/javascript;base64,${Buffer.from(languageCompiled.outputFiles[0].text).toString('base64')}`);
test('Idioma automático y preferencia persistida; idioma desconocido y almacenamiento bloqueado',()=>{
  assert.equal(readLanguage({getItem:()=>null}),'auto');
  for(const value of ['es','en','auto'])assert.equal(readLanguage({getItem:()=>value}),value);
  assert.equal(readLanguage({getItem:()=> 'fr'}),'auto');
  assert.equal(readLanguage({getItem(){throw Error('denied');}}),'auto');
  assert.equal(resolveLanguage('auto',['es-ES']),'es');
  assert.equal(resolveLanguage('auto',['en-US']),'en');
  assert.equal(resolveLanguage('es',['en-US']),'es');
  assert.equal(resolveLanguage('en',['es-ES']),'en');
  assert.equal(t('Progreso de {0}','original.wav'),resolveLanguage('auto',globalThis.navigator?.languages||['es'])==='en'?'Progress for original.wav':'Progreso de original.wav');
});

const networkCompiled=await build({entryPoints:['shared/network.ts'],bundle:true,write:false,format:'esm',platform:'node'});
const {networkChange}=await import(`data:text/javascript;base64,${Buffer.from(networkCompiled.outputFiles[0].text).toString('base64')}`);
test('Cambio de red: conserva transferencias, oculta invitación antigua y espera antes de reiniciar',()=>{
  const previous={address:'192.168.1.2',networkId:'wifi-private'};
  const same={...previous,private:true};
  const ethernet={address:'192.168.2.2',networkId:'ethernet-private',private:true};
  assert.equal(networkChange(true,previous,[same],false),'keep');
  assert.equal(networkChange(true,previous,[ethernet],true),'wait');
  assert.equal(networkChange(true,previous,[ethernet],false),'stop');
  assert.equal(networkChange(true,previous,[{...same,networkId:'different-network'}],true),'wait');
  assert.equal(networkChange(true,previous,[{...same,private:false}],false),'stop');
  assert.equal(networkChange(false,previous,[],false),'keep');
  assert.equal(networkChange(true,previous,[],false,'127.0.0.1'),'keep','A later listener must not inherit an earlier managed network identity');
});

const connectionCompiled=await build({entryPoints:['shared/connection.ts'],bundle:true,write:false,format:'esm',platform:'node'});
const {connectionLabel}=await import(`data:text/javascript;base64,${Buffer.from(connectionCompiled.outputFiles[0].text).toString('base64')}`);
test('No anuncia disponibilidad cuando el servidor está detenido o falta permiso',()=>{
  assert.equal(connectionLabel(false,false,'allowed',0),'○ Conexión desactivada');
  assert.equal(connectionLabel(true,false,'permissionRequired',0),'Se necesita permiso de red');
  for(const status of ['blocked','policyBlocked','public'])assert.equal(connectionLabel(true,false,status,0),'No se puede conectar');
  assert.equal(connectionLabel(true,false,'allowed',0),'Esperando dispositivo');
  assert.equal(connectionLabel(true,false,'allowed',1),'Dispositivo conectado');
  assert.equal(connectionLabel(false,true,undefined,0),'Preparando conexión');
});
