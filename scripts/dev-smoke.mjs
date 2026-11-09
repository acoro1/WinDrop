// Optional real-WebView smoke test. Requires a temporary, localhost-only CDP
// port on the already running Tauri dev process. Never enabled by npm run dev.
import assert from 'node:assert/strict';
import { mkdir, writeFile } from 'node:fs/promises';

const port = Number(process.env.WINDROP_CDP_PORT || 9223);
const pages = await (await fetch(`http://127.0.0.1:${port}/json/list`)).json();
const page = pages.find(item => item.type === 'page' && item.url === 'http://localhost:1420/');
assert(page, 'No WinDrop dev WebView at localhost:1420');
const socket = new WebSocket(page.webSocketDebuggerUrl);
await new Promise((resolve, reject) => { socket.addEventListener('open', resolve, { once: true }); socket.addEventListener('error', reject, { once: true }); });
let sequence = 0;
const pending = new Map();
const errors = [];
socket.addEventListener('message', event => {
  const response = JSON.parse(event.data);
  if (response.id) {
    const waiter = pending.get(response.id); pending.delete(response.id);
    if (response.error) waiter?.reject(new Error(response.error.message)); else waiter?.resolve(response.result);
  }
  if (response.method === 'Runtime.exceptionThrown') errors.push(response.params.exceptionDetails.exception?.description || response.params.exceptionDetails.text);
  if (response.method === 'Log.entryAdded' && response.params.entry.level === 'error') errors.push(response.params.entry.text);
});
function call(method, params = {}) {
  return new Promise((resolve, reject) => {
    const id = ++sequence;
    const timer = setTimeout(() => { pending.delete(id); reject(new Error(`CDP timeout: ${method}`)); }, 20000);
    pending.set(id, { resolve: value => { clearTimeout(timer); resolve(value); }, reject: error => { clearTimeout(timer); reject(error); } });
    socket.send(JSON.stringify({ id, method, params }));
  });
}
async function evaluate(expression) {
  const result = await call('Runtime.evaluate', { expression, awaitPromise: true, returnByValue: true });
  if (result.exceptionDetails) throw new Error(result.exceptionDetails.exception?.description || result.exceptionDetails.exception?.value || result.exceptionDetails.text);
  return result.result.value;
}
const invoke = (name, args = {}) => evaluate(`window.__TAURI_INTERNALS__.invoke(${JSON.stringify(name)}, ${JSON.stringify(args)})`);
async function until(predicate, milliseconds = 12000) {
  const deadline = Date.now() + milliseconds;
  while (Date.now() < deadline) {
    try { const value = await predicate(); if (value) return value; }
    catch (error) { if (!/context|navigat/i.test(String(error))) throw error; }
    await new Promise(resolve => setTimeout(resolve, 100));
  }
  throw new Error('Timed out waiting for the real dev application');
}
let ownedSessionId = null;
try {
  await call('Runtime.enable'); await call('Log.enable'); await call('Page.enable');
  if (!process.argv.includes('--inspect') && !process.argv.includes('--export-dialog')) {
    const running = await invoke('discovery_status');
    assert(!['starting','running','stopping'].includes(running.phase), 'An existing user session must not be interrupted');
    await call('Log.clear'); await call('Runtime.discardConsoleEntries'); errors.length = 0;
    const navigation = String(Date.now());
    const script = await call('Page.addScriptToEvaluateOnNewDocument', { source: `window.__windropSmokeNavigation=${JSON.stringify(navigation)}` });
    await call('Page.reload');
    await until(() => evaluate(`document.readyState==='complete' && window.__windropSmokeNavigation===${JSON.stringify(navigation)} && !!document.getElementById('startdiscovery') && !!window.__TAURI_INTERNALS__`));
    await call('Page.removeScriptToEvaluateOnNewDocument', { identifier: script.identifier });
  }
  const ui = await evaluate(`({ title:document.title, body:document.body.innerText.slice(0,4000), testPane:!!document.getElementById('link-test'), start:!!document.getElementById('startdiscovery'), interface:document.getElementById('testinterface')?.selectedOptions[0]?.textContent })`);
  assert(ui.testPane && ui.start, JSON.stringify(ui));
  if (process.argv.includes('--inspect')) { console.log(JSON.stringify({ ui, errors }, null, 2)); }
  else if (process.argv.includes('--export-dialog')) {
    assert((await invoke('discovery_status')).sessionId, 'Run the session smoke test first');
    await evaluate(`document.getElementById('exportdiscovery').click()`);
    console.log('Native Save dialog requested; select a local output file.');
  } else {
    const before = await invoke('discovery_status');
    assert(!['starting', 'running', 'stopping'].includes(before.phase), 'A user discovery is already running; leaving it untouched');
    await evaluate(`document.getElementById('scan').click()`);
    const diagnostic = await until(async () => { const s = await invoke('discovery_status'); return s.diagnostic?.npcapOptions ? s.diagnostic : null; });
    const selected = await until(() => evaluate(`document.getElementById('testinterface')?.value || null`));
    await evaluate(`document.getElementById('testseconds').value='15'; document.getElementById('startdiscovery').click()`);
    const running = await until(async () => { const s = await invoke('discovery_status'); return s.phase === 'running' && s.capture?.elapsedMs >= 750 ? s : null; });
    ownedSessionId = running.sessionId;
    assert(await evaluate(`document.getElementById('startdiscovery').disabled`));
    assert(await evaluate(`document.getElementById('send').disabled`));
    let rejected = false;
    try { await invoke('start_discovery', { interface: selected, seconds: 1, applePrepared: false }); }
    catch (error) { rejected = /curso/.test(String(error)); }
    assert(rejected, 'A second concurrent session was not rejected');
    await evaluate(`document.getElementById('stopdiscovery').click()`);
    const session = await until(async () => { const s = await invoke('discovery_status'); return s.phase === 'stopped' ? s : null; });
    await until(() => evaluate(`!document.getElementById('startdiscovery').disabled && document.getElementById('stopdiscovery').disabled`));
    assert.equal(session.transportReady, false); assert.equal(session.txVerified, false);
    assert.equal(session.applePreparedByUser, false); assert(session.logs.length > 2);
    if (![105, 127].includes(session.capture.linkType)) assert.equal(session.linkState, 'capture_unavailable');
    await mkdir('artifacts', { recursive: true });
    await writeFile('artifacts/dev-smoke-session.json', JSON.stringify({ mode: 'real_dev_webview_smoke', appleDevicePrepared: false, session }, null, 2));
    assert(await evaluate(`document.documentElement.scrollWidth <= document.documentElement.clientWidth + 1`), 'The native app has horizontal overflow');
    await evaluate(`document.getElementById('link-test').scrollIntoView({block:'start',behavior:'instant'})`);
    const screenshot = await call('Page.captureScreenshot', { format: 'png' });
    await writeFile('artifacts/dev-smoke.png', Buffer.from(screenshot.data, 'base64'));
    assert.equal(errors.length, 0, errors.join('\n'));
    console.log(JSON.stringify({ result: 'passed', phase: session.phase, linkState: session.linkState, linkType: session.capture.linkType, packets: session.capture.packets, elapsedMs: session.capture.elapsedMs, awdlActionFrames: session.capture.awdlActionFrames, transportReady: session.transportReady, dot11Support: diagnostic.npcapOptions.dot11Support, consoleErrors: errors.length }, null, 2));
  }
} finally {
  if (ownedSessionId !== null && socket.readyState === WebSocket.OPEN) {
    const snapshot = await invoke('discovery_status').catch(() => null);
    if (snapshot?.sessionId === ownedSessionId && ['starting','running','stopping'].includes(snapshot.phase)) await invoke('stop_discovery');
  }
  socket.close();
}
