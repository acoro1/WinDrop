// Run an already-built, uninstalled WinDrop with temporary application data.
import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { mkdir, mkdtemp, rm, writeFile } from 'node:fs/promises';
import { createServer } from 'node:net';
import { dirname, join, resolve } from 'node:path';
import { setTimeout as delay } from 'node:timers/promises';

const executable = resolve(process.env.WINDROP_HTTPS_DESKTOP);
const fixture = resolve(process.env.WINDROP_TEST_TLS_DIRECTORY);
const folder = await mkdtemp(resolve('artifacts/https-desktop-'));
const probe = createServer();
await new Promise((start, reject) => probe.listen(0, '127.0.0.1', start).once('error', reject));
const port = probe.address().port;
await new Promise((close, reject) => probe.close(error => error ? reject(error) : close()));
const app = spawn(executable, ['--isolated-validation'], {
  windowsHide: true, stdio: 'ignore',
  env: { ...process.env, WEBVIEW2_USER_DATA_FOLDER: join(folder, 'webview'),
    WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: '--remote-debugging-address=127.0.0.1 --remote-debugging-port='+port },
});
let browser;
try {
  let page;
  for (let i=0;i<100&&!page;i++) {
    try { page=(await (await fetch('http://127.0.0.1:'+port+'/json/list')).json())
      .find(entry=>entry.url==='http://tauri.localhost/'); } catch {}
    if (!page) await delay(250);
  }
  assert(page, 'Embedded Release webview did not start');
  browser = new WebSocket(page.webSocketDebuggerUrl);
  await new Promise((open, reject) => { browser.onopen=open; browser.onerror=reject; });
  let sequence = 0;
  const evaluate = expression => new Promise((done, reject) => {
    const id = ++sequence;
    const timeout = setTimeout(()=>reject(Error('WebView result timed out')), 10000);
    const response = event => {
      const message = JSON.parse(event.data);
      if (message.id !== id) return;
      clearTimeout(timeout);
      browser.removeEventListener('message', response);
      if (message.error || message.result.exceptionDetails) reject(Error(JSON.stringify(message.error || message.result.exceptionDetails)));
      else done(message.result.result.value);
    };
    browser.addEventListener('message', response);
    browser.send(JSON.stringify({id,method:'Runtime.evaluate',params:{expression,awaitPromise:true,returnByValue:true}}));
  });
  for(let i=0;i<75;i++){
    if(await evaluate("typeof window.__TAURI_INTERNALS__?.invoke === 'function' && !!document.querySelector('#direct-start')")) break;
    await delay(200);
  }
  const invoke = (command,args={}) => evaluate(
    `window.__TAURI_INTERNALS__.invoke(${JSON.stringify(command)},${JSON.stringify(args)}).then(value=>({value}),error=>({error:String(error)}))`);
  const initial = (await invoke('direct_status')).value;
  assert(initial && !initial.running);
  const options = { ...initial.settings, tlsCert:join(fixture,'chain.pem'), tlsKey:join(fixture,'key.pem'), hostname:'' };
  assert(!(await invoke('direct_configure',{settings:options})).error);
  // Even HTTP consent may not downgrade an explicitly configured TLS identity.
  const denied = await invoke('direct_start',{address:'127.0.0.1',port:0,allowPlaintext:true});
  assert.match(denied.error,/Certificado HTTPS no verificable/);
  const stopped = (await invoke('direct_status')).value;
  assert(!stopped.running && !stopped.url && !stopped.listenAddress);
  assert(!(await invoke('direct_configure',{settings:initial.settings})).error);
  const plain = (await invoke('direct_start',{address:'127.0.0.1',port:0,allowPlaintext:true})).value;
  assert(plain.running && plain.url.startsWith('http:') && !plain.secure);
  await invoke('direct_stop');
  await mkdir('artifacts', {recursive:true});
  await writeFile('artifacts/https-desktop-result.json', JSON.stringify({
    passed:true, isolatedProfile:true, packagedWebView:true, localUntrustedCARejected:true,
    noListenerOrQrOnTlsFailure:true, explicitHttpStillAvailable:true,
  },null,2));
  console.log('Release WebView: untrusted TLS rejected without a QR or listener; opt-in HTTP still works.');
} finally {
  if(browser)browser.close();
  if(app.exitCode===null){
    const exited=new Promise(done=>app.once('exit',done));
    app.kill();
    await exited;
  }
  assert(dirname(folder)===resolve('artifacts'));
  await rm(folder,{recursive:true,force:true,maxRetries:10,retryDelay:300});
}
