// The downloaded Firefox installation and both browser profiles are test-owned.
import assert from 'node:assert/strict';
import { execFileSync, spawn } from 'node:child_process';
import { createHash } from 'node:crypto';
import { mkdtemp, readFile, rm, writeFile } from 'node:fs/promises';
import { createRequire } from 'node:module';
import { dirname, join, resolve } from 'node:path';
import { createInterface } from 'node:readline';

const requireTools = createRequire(resolve('artifacts/https-tools/package.json'));
const { firefox } = requireTools('playwright');
const fixture = resolve(process.env.WINDROP_TEST_TLS_DIRECTORY);
const expectedBrowserRoot = resolve('artifacts/https-tools/browsers');
const executable = firefox.executablePath();
assert(executable.toLowerCase().startsWith(expectedBrowserRoot.toLowerCase() + '\\'),
  'Use a Firefox installation downloaded only for this test');
const folder = await mkdtemp(resolve('artifacts/https-browser-'));
const server = spawn(resolve(process.env.WINDROP_TEST_SERVER), [fixture], {
  stdio: ['pipe', 'pipe', 'inherit'], windowsHide: true,
});
const lines = createInterface({ input: server.stdout });
const reader = lines[Symbol.asyncIterator]();
async function next() {
  const { value, done } = await reader.next();
  assert(!done, 'HTTPS fixture exited');
  return JSON.parse(value);
}
async function command(command, args = {}) {
  server.stdin.write(JSON.stringify({ command, ...args }) + '\n');
  const result = await next();
  assert(!result.Err, result.Err);
  return result.Ok;
}

let browser;
try {
  const snapshot = await next();
  const origin = new URL(snapshot.url).origin;
  assert(snapshot.qrSvg && origin.startsWith('https://'));
  browser = await firefox.launchPersistentContext(join(folder, 'unknown'), { headless: true });
  await assert.rejects(browser.pages()[0].goto(origin), /SEC_ERROR_UNKNOWN_ISSUER|SEC_ERROR_UNTRUSTED_ISSUER/);
  await browser.close();
  browser = undefined;

  const trusted = join(folder, 'trusted');
  execFileSync('python', ['scripts/https-firefox-trust.py', executable, trusted, join(fixture, 'ca.pem')], { windowsHide: true });
  browser = await firefox.launchPersistentContext(trusted, {
    headless: true, viewport: { width: 390, height: 844 },
    firefoxUserPrefs: { 'security.enterprise_roots.enabled':false },
  });
  const page = browser.pages()[0];
  const requests = [];
  page.on('request', request => requests.push(new URL(request.url())));
  await page.goto(origin);
  assert.equal(await page.title(), 'WinDrop Direct');
  assert(await page.evaluate(() => isSecureContext));
  // Reload the actual invitation only after trust has been verified without it.
  await page.goto(snapshot.url);
  await page.reload();
  const pending = page.waitForResponse('**/api/pair');
  await page.locator('#connect').click();
  const pair = await pending;
  assert.equal(pair.status(), 200);
  const device = await pair.json();
  assert((await browser.cookies(origin)).some(cookie => cookie.secure && cookie.httpOnly));
  await command('pair', { id: device.id });
  const payload = Buffer.from('WinDrop Direct isolated Firefox TLS test');
  const digest = createHash('sha256').update(payload).digest('hex');
  const source = join(folder, 'browser-source.bin');
  await writeFile(source, payload);
  await command('share', { paths: [source] });
  const operation = info => page.evaluate(async ({ path, method, json, bytes, headers }) => {
    const response = await fetch(path, {
      method, headers: { 'X-WinDrop': '1', ...headers, ...(json ? { 'Content-Type': 'application/json' } : {}) },
      body: json ? JSON.stringify(json) : bytes ? new Uint8Array(bytes) : undefined,
    });
    const body = await response.arrayBuffer();
    const text = response.headers.get('Content-Type')?.includes('json')
      ? JSON.parse(new TextDecoder().decode(body)) : undefined;
    return { status: response.status, text,
      hash: Array.from(new Uint8Array(await crypto.subtle.digest('SHA-256', body)), b => b.toString(16).padStart(2, '0')).join('') };
  }, info);
  const state = await operation({ path: '/api/state' });
  assert.equal(state.status, 200);
  const download = await operation({path:'/api/downloads',method:'POST',json:{fileId:state.text.files[0].id}});
  const received = await operation({path:'/download/'+download.text.id});
  assert.equal(received.status, 200);
  assert.equal(received.hash, digest);
  assert.equal((await operation({path:'/api/downloads/'+download.text.id+'/verify',method:'POST',json:{sha256:digest}})).status,200);
  const upload = await operation({path:'/api/uploads',method:'POST',json:{name:'from-browser.bin',size:payload.length}});
  await command('receive', { id: upload.text.id });
  assert.equal((await operation({path:'/api/uploads/'+upload.text.id+'/block?offset=0',method:'PUT',
    bytes:[...payload],headers:{'X-Block-Sha256':digest}})).status,200);
  assert.equal((await operation({path:'/api/uploads/'+upload.text.id+'/complete',method:'POST',json:{sha256:digest}})).status,200);
  assert.deepEqual(await readFile(join(snapshot.settings.destination, 'from-browser.bin')), payload);
  assert(requests.some(url => url.pathname === '/client.js'));
  assert(requests.every(url => url.origin === origin));
  const result = { passed:true, browser:'Firefox with an isolated NSS trust store', unknownIssuerRejected:true,
    secureCookie:true, sameHttpsOrigin:true, qr:true, pairing:true, bothDirections:true, sha256:true, physicalSafari:false };
  await writeFile('artifacts/https-browser-result.json', JSON.stringify(result, null, 2));
  console.log(result);
} finally {
  try { if (browser) await browser.close(); } finally {
    if (server.exitCode === null) {
      try { await command('stop'); } catch { server.kill(); }
      server.stdin.end();
    }
    lines.close();
    assert(dirname(folder) === resolve('artifacts'));
    await rm(folder, { recursive:true, force:true });
  }
}
