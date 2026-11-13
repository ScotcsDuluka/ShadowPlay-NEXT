/* Run against a test Launcher with --no-supervise and DevTools port 59357.
 * Pass the byte size of launcher-cef.log captured before starting it. */
'use strict';
const fs = require('node:fs');
const path = require('node:path');
const crypto = require('node:crypto');
const sleep = ms => new Promise(resolve => setTimeout(resolve, ms));
const root = path.resolve(__dirname, '../../..');
const product = path.join(root, 'build', 'NVIDIA ShadowPlay');
const log = path.join(product, 'Logs', 'launcher-cef.log');
const original = require('./intro-media-source.cjs');
const deployed = path.join(product, 'NVIDIA Launcher', 'Cef', 'Resources', 'launcher', 'media', 'Loading.mp4');
const offset = Number(process.argv[2]);
if (!process.argv[2] || !Number.isSafeInteger(offset) || offset < 0) throw Error('Provide pre-launch log byte offset');
const hash = file => crypto.createHash('sha256').update(fs.readFileSync(file)).digest('hex');
if (hash(original) !== hash(deployed)) throw Error('Deployed MP4 differs from original');
async function getPage() {
  try {
    const response = await fetch('http://127.0.0.1:59357/json', {signal: AbortSignal.timeout(1000)});
    if (!response.ok) return null;
    return (await response.json()).find(page => page.type === 'page' && /127\.0\.0\.1/.test(page.url)) || null;
  } catch { return null; }
}
(async () => {
  let target;
  for (let i = 0; i < 80 && !target; i++) { target = await getPage(); if (!target) await sleep(150); }
  if (!target) throw Error('Launcher CEF debugging target unavailable');
  const ws = new WebSocket(target.webSocketDebuggerUrl);
  await new Promise((resolve, reject) => { ws.addEventListener('open', resolve, {once:true}); ws.addEventListener('error', reject, {once:true}); });
  let seq = 0;
  const pending = new Map();
  ws.addEventListener('message', event => { const message = JSON.parse(event.data); const cb = pending.get(message.id); if (cb) { pending.delete(message.id); cb(message); } });
  function send(method, params) {
    return new Promise((resolve, reject) => {
      const id = ++seq; const timer = setTimeout(() => { pending.delete(id); reject(Error('CDP timeout')); }, 3000);
      pending.set(id, result => { clearTimeout(timer); resolve(result); }); ws.send(JSON.stringify({id, method, params}));
    });
  }
  let entries = '', dashboard = null;
  for (let i = 0; i < 100; i++) {
    const raw = fs.readFileSync(log);
    if (raw.length < offset) throw Error('Log was truncated during test');
    entries = raw.subarray(offset).toString('utf8');
    const result = await send('Runtime.evaluate', {expression: `(function(){return {ready:document.readyState,quick:!!document.getElementById('quickPowerToggle'),duplicateIntro:!!document.getElementById('launcherIntroVideo')}})()`, returnByValue:true});
    dashboard = result.result && result.result.result && result.result.result.value;
    if (entries.includes('native intro finish: ended') && dashboard && dashboard.quick) break;
    if (/native intro finish: (media-error|operation-error|startup-timeout|stalled-timeout|slide-error|frame-error)/.test(entries)) break;
    await sleep(150);
  }
  ws.close();
  const relevant = entries.split(/\r?\n/).filter(line => line.includes('native intro'));
  console.log('MP4 SHA256', hash(deployed));
  console.log('NATIVE EVENTS', JSON.stringify(relevant));
  console.log('DASHBOARD', JSON.stringify(dashboard));
  if (!entries.toLowerCase().includes(('native intro opening original MP4: ' + deployed).toLowerCase())) throw Error('Original deployed MP4 path was not opened');
  if (!entries.includes('native intro playing original MP4') || !entries.includes('native intro finish: ended')) throw Error('Native MP4 did not play through');
  const videoEnded = entries.indexOf('native intro video-ended');
  const frameReady = entries.indexOf('native intro final-frame ready');
  const slideStarted = entries.indexOf('native intro slide-start');
  const slideCompleted = entries.indexOf('native intro slide-complete');
  const introFinished = entries.indexOf('native intro finish: ended');
  if (!(videoEnded >= 0 && videoEnded < frameReady && frameReady < slideStarted && slideStarted < slideCompleted && slideCompleted < introFinished)) throw Error('Slide transition did not complete with the final frame');
  if (!dashboard || !dashboard.quick || dashboard.duplicateIntro) throw Error('Dashboard unavailable or duplicate intro present');
  console.log('LAUNCHER_NATIVE_MP4_RUNTIME_PASS');
})().catch(error => { console.error('LAUNCHER_NATIVE_MP4_RUNTIME_FAIL', error.stack || error.message); process.exitCode = 1; });
