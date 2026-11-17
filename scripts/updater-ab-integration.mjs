// Real installed A, HTTPS, official Tauri signature verification and NSIS B installation.
// Disposable validation identity; no production trust exceptions or root certificates.
import assert from 'node:assert/strict';
import https from 'node:https';
import {readFile,writeFile,mkdir} from 'node:fs/promises';
import {resolve,join} from 'node:path';
import {spawnSync,spawn} from 'node:child_process';
import {createHash} from 'node:crypto';
import {connect} from './cdp.mjs';
const root=resolve('artifacts/updater-validation'),identity=JSON.parse((await readFile(join(root,'identity.json'),'utf8')).replace(/^\uFEFF/,''));
assert.equal(identity.testOnly,true);
const versionA='1.0.0-rc.3.test.1',versionB='1.0.0-rc.3.test.2';
const install=join(root,'installed'),exe=join(install,'windrop-updater-validation.exe');
await mkdir(install,{recursive:true});
const bytes=await readFile(join(root,versionB+'.exe')),signature=(await readFile(join(root,versionB+'.exe.sig'),'utf8')).trim();
let mode='valid',packageHits=0;
const manifest=()=>({version:mode==='versionMismatch'?'1.0.0-rc.3.test.99':versionB,notes:'Signed A to B validation',pub_date:new Date().toISOString(),platforms:{'windows-x86_64':{url:'https://127.0.0.1:39451/package.exe',signature:mode==='invalidSignature'?'not-a-valid-signature':signature}}});
const server=https.createServer({key:await readFile(join(identity.keyDirectory,'tls.key')),cert:await readFile(join(identity.keyDirectory,'tls.crt'))},(req,res)=>{
 if(req.url==='/latest.json'){res.setHeader('Content-Type','application/json');res.end(JSON.stringify(manifest()));}
 else if(req.url==='/package.exe'){packageHits++;res.setHeader('Content-Type','application/octet-stream');const body=Buffer.from(bytes);if(mode==='tampered')body[body.length-20]^=1;res.end(body);}
 else{res.statusCode=404;res.end();}
});
await new Promise((r,j)=>{server.once('error',j);server.listen(39451,'127.0.0.1',r);});
const delay=ms=>new Promise(r=>setTimeout(r,ms));
async function until(fn,timeout=45000){const end=Date.now()+timeout;while(Date.now()<end){try{const result=await fn();if(result)return result;}catch{}await delay(200);}throw Error('Update validation timeout');}
function ps(code){const r=spawnSync('powershell',['-NoProfile','-NonInteractive','-Command',code],{encoding:'utf8',windowsHide:true});if(r.status!==0)throw Error('Validation PowerShell failed: '+r.stderr);return r.stdout.trim();}
const q=s=>s.replaceAll("'","''");
// Refuse an unrelated existing validation installation or data profile.
assert.equal(ps("[bool](Get-ItemProperty HKCU:/Software/Microsoft/Windows/CurrentVersion/Uninstall/WinDropUpdaterValidation -ErrorAction SilentlyContinue)"),'False');
const primaryBefore=ps("(Get-ItemProperty HKCU:/Software/Microsoft/Windows/CurrentVersion/Uninstall/WinDrop).DisplayVersion");
const installerA=join(root,versionA+'.exe');
ps(`$p=Start-Process -FilePath '${q(installerA)}' -WindowStyle Hidden -ArgumentList @('/S','/D=${q(install)}') -Wait -PassThru;if($p.ExitCode -ne 0){throw 'NSIS A failed'}`);
let app,client;const events=[];
const env={...process.env,WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS:'--remote-debugging-port=9228 --remote-debugging-address=127.0.0.1'};
delete env.WEBVIEW2_USER_DATA_FOLDER;
async function start(){app=spawn(exe,[],{env,windowsHide:true,stdio:'ignore'});client=await until(async()=>connect(9228));await until(()=>client.evaluate(`!!document.getElementById('direct-start')`));}
async function check(){await delay(2200);return client.invoke('updates_check',{checkRemote:true,manual:true});}
try{
 await start();let status=await check();assert.equal(status.installed,versionA);assert.equal(status.configured,true);assert.equal(status.version,versionB);events.push('installedA_detectedSignedB_overHttps');
 const destination=join(root,'received');await mkdir(destination,{recursive:true});const settings=(await client.invoke('direct_status')).settings;await client.invoke('direct_configure',{settings:{...settings,destination,concurrency:3,quotaBytes:1024*1024*1024}});
 await client.evaluate(`document.getElementById('direct-language').value='en';document.getElementById('direct-language').dispatchEvent(new Event('change'));localStorage.setItem('windrop.appearance','dark')`);
 const state=await client.invoke('direct_start',{address:'127.0.0.1',port:0,allowPlaintext:true});
 const invite=new URL(state.url),pair=await fetch(invite.origin+'/api/pair',{method:'POST',headers:{'X-WinDrop':'1','Content-Type':'application/json'},body:JSON.stringify({token:invite.hash.slice(1),name:'Updater gate validation'})});assert.equal(pair.status,200);
 const device=await pair.json(),cookie=pair.headers.get('set-cookie').split(';')[0];await client.invoke('direct_decide_pair',{peer:device.id,accept:true});
 const offered=await fetch(invite.origin+'/api/uploads',{method:'POST',headers:{'X-WinDrop':'1','Content-Type':'application/json',Cookie:cookie},body:JSON.stringify({name:'validation-only.bin',size:10})});const transfer=await offered.json();assert(offered.ok);
 const hitsBefore=packageHits;assert(await client.invoke('updates_install',{consent:true}).then(()=>false,()=>true));assert.equal(packageHits,hitsBefore);events.push('activeTransferBlocksInstallationBeforeDownload');await client.invoke('direct_cancel',{id:transfer.id});await client.invoke('direct_stop');
 for(const bad of ['tampered','invalidSignature','versionMismatch']){mode=bad;await check();assert(await client.invoke('updates_install',{consent:true}).then(()=>false,()=>true),bad+' must refuse install');assert.equal((await client.invoke('updates_check',{checkRemote:false})).installed,versionA);events.push(bad+'_rejected_A_unchanged');}
 mode='valid';await check();
 const dataDir=ps("Join-Path ([Environment]::GetFolderPath('ApplicationData')) 'org.windrop.updater-validation'");
 const settingsBefore=await readFile(join(dataDir,'direct-settings.json'));const sha=createHash('sha256').update(settingsBefore).digest('hex');
 // An installer may close A before its IPC promise resolves. Verify B independently.
 void client.invoke('updates_install',{consent:true}).catch(()=>{});
 await until(()=>ps("(Get-ItemProperty HKCU:/Software/Microsoft/Windows/CurrentVersion/Uninstall/WinDropUpdaterValidation).DisplayVersion")===versionB,90000);client.close();client=undefined;
 // Close only this validation executable if the updater relaunched it without CDP.
 ps(`Get-CimInstance Win32_Process | Where-Object ExecutablePath -eq '${q(exe)}' | ForEach-Object {$p=Get-Process -Id $_.ProcessId;[void]$p.CloseMainWindow();[void]$p.WaitForExit(10000)}`);
 await start();status=await client.invoke('updates_check',{checkRemote:false});assert.equal(status.installed,versionB);
 assert.equal(createHash('sha256').update(await readFile(join(dataDir,'direct-settings.json'))).digest('hex'),sha);
 const after=await client.invoke('direct_status');assert.equal(after.settings.concurrency,3);assert.equal(after.settings.destination,destination);assert.equal(await client.evaluate(`localStorage.getItem('windrop.language')`),'en');
 const served=await client.invoke('direct_start',{address:'127.0.0.1',port:0,allowPlaintext:true});assert.equal((await fetch(served.origin)).status,200);await client.invoke('direct_stop');events.push('signedB_installed_preferencesPreserved_DirectWorks');
 assert.equal(ps("(Get-ItemProperty HKCU:/Software/Microsoft/Windows/CurrentVersion/Uninstall/WinDrop).DisplayVersion"),primaryBefore);
 const report={passed:true,installedA:versionA,installedB:versionB,officialUpdater:true,https:true,testKeyOnly:true,productionUpdaterVerified:false,productionInstallationUntouched:true,noRootCertificatesInstalled:true,events};await writeFile(join(root,'result.json'),JSON.stringify(report,null,2));console.log(JSON.stringify(report,null,2));
}finally{
 client?.close();if(app&&!app.killed)ps(`Get-CimInstance Win32_Process | Where-Object ExecutablePath -eq '${q(exe)}' | ForEach-Object {$p=Get-Process -Id $_.ProcessId;[void]$p.CloseMainWindow();[void]$p.WaitForExit(10000)}`);server.closeAllConnections();await new Promise(r=>server.close(r));
}
