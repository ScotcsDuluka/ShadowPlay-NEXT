'use strict';
// Bounded offline tests for the OPEN OVERLAY boot-timing contract:
// user-visible command state when OSC/NEXT Container are NOT ready, the
// disabled-overlay render, ok:false/timeout handling and the
// one-command-per-click invariant. No network: window.cefQuery is a fake,
// LAUNCHER_OPEN_OVERLAY never reaches a real :59015/:59013 service and no
// OSC/NEXT Container process is started. Mirror of the
// command-center-ui.test.cjs harness style plus a manually advanced clock
// so the 35s OPEN window is testable without real waiting.
//
// The native OPEN command is a bounded Container control-pipe request. The
// separate asynchronous engine-chain readiness waits must not block Alt+Z.
const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');
const root = path.join(__dirname, '..', 'ui');
const html = fs.readFileSync(path.join(root, 'index.html'), 'utf8');
const code = fs.readFileSync(path.join(root, 'app.js'), 'utf8');

const READY_STATE = {
  overlayApi: { running: true, ready: true },
  notifierApi: { running: false }, nvApi: { running: true },
  lanes: { container: true, cefOverlay: true },
  overlayEnabled: true, engineOverlay: true
};
const BOOT_STATE = {
  // Engine chain still booting: Web Helper/OSC ports not open yet, power on.
  overlayApi: { running: false, ready: false },
  notifierApi: { running: false }, nvApi: { running: false },
  lanes: { container: false, cefOverlay: false },
  overlayEnabled: true, engineOverlay: true
};
const DISABLED_STATE = {
  overlayApi: { running: false, ready: false },
  notifierApi: { running: false }, nvApi: { running: false },
  lanes: { container: false, cefOverlay: false },
  overlayEnabled: false, engineOverlay: false
};

function harness(opts) {
  opts = opts || {};
  const elements = Object.create(null);
  for (const hit of html.matchAll(/<[^>]+\bid="([^"]+)"[^>]*>/g)) {
    const markup = hit[0], id = hit[1];
    const active = /class="[^"]*\bactive\b/.test(markup);
    const classes = new Set(active ? ['active'] : []);
    const handlers = Object.create(null);
    const element = {
      id, dataset: {}, className: '', textContent: '',
      attrs: Object.create(null),
      classList: {
        add(c) { classes.add(c); }, remove(c) { classes.delete(c); },
        toggle(c, state) {
          if (state === undefined) { if (classes.has(c)) classes.delete(c); else classes.add(c); }
          else if (state) classes.add(c); else classes.delete(c);
        },
        contains(c) { return classes.has(c); }
      },
      getAttribute(k) { return this.attrs[k] || null; },
      setAttribute(k, v) { this.attrs[k] = String(v); },
      removeAttribute(k) { delete this.attrs[k]; },
      addEventListener(type, cb) { handlers[type] = cb; },
      click() { if (handlers.click) handlers.click.call(this, { button: 0 }); },
      dispatch(type) { if (handlers[type]) handlers[type].call(this, { button: 0 }); }
    };
    elements[id] = element;
  }

  const calls = [];
  const cancels = [];
  const errors = [];
  const pending = new Map();
  let querySeq = 0;
  const silentCommands = new Set(opts.silentCommands || []);
  const state = opts.state || READY_STATE;
  const otherResponse = opts.otherResponse || '{"ok":true}';
  let push = null;

  const document = { getElementById: id => elements[id] || null };

  // Manually advanced clock: timers run only when advance() is called.
  let now = 0;
  let timerSeq = 0;
  const timers = new Map();
  function setTimeout(fn, ms) {
    const id = ++timerSeq;
    timers.set(id, { fn, at: now + (ms || 0) });
    return id;
  }
  function clearTimeout(id) { timers.delete(id); }
  function advance(ms) {
    const end = now + ms;
    for (;;) {
      let best = null;
      for (const [id, t] of timers) {
        if (t.at <= end && (best === null || t.at < best.t.at)) best = { id, t };
      }
      if (best === null) break;
      timers.delete(best.id);
      now = Math.max(now, best.t.at);
      best.t.fn();
    }
    now = end;
  }

  const win = {
    LauncherI18n: { apply() {}, t: key => key, getLanguage: () => 'en-US', setLanguage: v => v },
    cefQuery({ request, onSuccess }) {
      const id = ++querySeq;
      const cmd = JSON.parse(request);
      calls.push(cmd);
      pending.set(id, { cmd: cmd.command, onSuccess });
      if (!silentCommands.has(cmd.command)) {
        const response = cmd.command === 'LAUNCHER_GET_STATE'
          ? JSON.stringify(state) : otherResponse;
        setTimeout(() => {
          const entry = pending.get(id);
          if (!entry) return;
          pending.delete(id);
          entry.onSuccess(response);
        }, 0);
      }
      return id;
    },
    cefQueryCancel(id) {
      const entry = pending.get(id);
      cancels.push({ id, cmd: entry ? entry.cmd : null });
      if (entry) pending.delete(id);
    },
    console: { warn() {}, error(...a) { errors.push(a.map(String).join(' ')); } }
  };
  win.__onLauncherState = fn => { push = fn; fn(state); };
  vm.runInNewContext(code, { window: win, document, console: win.console,
    Date, Promise, JSON, setTimeout, clearTimeout }, { filename: 'app.js' });
  return { elements, calls, cancels, errors, pending, push, advance };
}

async function flush(h) {
  h.advance(0);
  await drain();
}

// Yield a macrotask so every pending microtask (promise chains inside
// app.js, e.g. rpc().then().catch()) has fully drained before assertions.
function drain() {
  return new Promise(resolve => setImmediate(resolve));
}

test('ready service: OPEN OVERLAY runs sending -> sent and restores the idle label after 1200ms', async () => {
  const h = harness();
  await flush(h);
  h.elements.btnOpenOverlay.click();
  assert.equal(h.elements.btnOpenOverlay.textContent, 'sending');
  assert.equal(h.calls.filter(x => x.command === 'LAUNCHER_OPEN_OVERLAY').length, 1);
  // Second click during the busy cycle must NOT issue a second command
  // (overlayBusy guard; the dashboard proxy reuses the same click path).
  h.elements.btnOpenOverlay.click();
  h.elements.btnCaptureOverlay.click();
  assert.equal(h.calls.filter(x => x.command === 'LAUNCHER_OPEN_OVERLAY').length, 1,
    'one command per feedback cycle');
  await flush(h);
  assert.equal(h.elements.btnOpenOverlay.textContent, 'sent');
  assert.equal(h.elements.actionStatus.textContent, 'overlayRequestSent');
  assert.ok(!h.elements.actionStatus.className.includes('error'));
  h.advance(1200);
  assert.equal(h.elements.btnOpenOverlay.textContent, 'openOverlay');
  h.advance(2500); // announce() self-clear timer for non-failed messages
  assert.equal(h.elements.actionStatus.textContent, '');
});

test('service reports failure (ok:false): hubOffline + overlayServiceOffline, then idle', async () => {
  // Native false return path: "OPEN OVERLAY rejected: system disabled or
  // stopping" (launcher_supervisor.cpp:371-375) or the 500ms re-check
  // failure (:383-389). The page must show a concrete offline state, not
  // hang the button.
  const h = harness({ otherResponse: '{"ok":false}' });
  await flush(h);
  h.elements.btnOpenOverlay.click();
  assert.equal(h.elements.btnOpenOverlay.textContent, 'sending');
  await flush(h);
  assert.equal(h.elements.btnOpenOverlay.textContent, 'hubOffline');
  assert.equal(h.elements.actionStatus.textContent, 'overlayServiceOffline');
  assert.ok(h.elements.actionStatus.className.includes('error'));
  h.advance(1200);
  assert.equal(h.elements.btnOpenOverlay.textContent, 'openOverlay');
  h.elements.btnOpenOverlay.click();
  assert.equal(h.calls.filter(x => x.command === 'LAUNCHER_OPEN_OVERLAY').length, 2,
    'a deliberate re-click after failure issues exactly one new command');
});

test('boot-not-ready state: systemPartial + stopped presenter, OPEN stays available, one command per proxy click', async () => {
  const h = harness({ state: BOOT_STATE });
  await flush(h);
  assert.equal(h.elements.systemHealth.textContent, 'systemPartial');
  assert.equal(h.elements.stateOverlay.textContent, 'stopped');
  assert.ok(!h.elements.chipCef.className.includes('on'), 'presenter chip off');
  assert.ok(h.elements.sidebarLed.classList.contains('off'),
    'LED off is set via classList (render() toggle)');
  assert.equal(h.elements.tglOverlay.getAttribute('aria-checked'), 'true',
    'power stays ON while the chain boots (overlayEnabled:true)');
  assert.equal(h.elements.btnOpenOverlay.getAttribute('disabled'), null,
    'command stays available; native fail-closed chain decides readiness');
  h.elements.btnCaptureOverlay.click();
  assert.equal(h.calls.filter(x => x.command === 'LAUNCHER_OPEN_OVERLAY').length, 1,
    'dashboard proxy issues exactly one OPEN command per click');
  assert.equal(h.elements.btnOpenOverlay.textContent, 'sending');
});

test('disabled overlay state: switch renders off; clicking it issues SET_OVERLAY value:true', async () => {
  const h = harness({ state: DISABLED_STATE });
  await flush(h);
  assert.equal(h.elements.tglOverlay.getAttribute('aria-checked'), 'false');
  assert.ok(!h.elements.tglOverlay.classList.contains('on'));
  assert.equal(h.elements.systemHealth.textContent, 'systemPartial');
  h.elements.tglOverlay.click();
  await flush(h);
  const set = h.calls.filter(x => x.command === 'LAUNCHER_SET_OVERLAY');
  assert.equal(set.length, 1);
  assert.equal(set[0].value, true, 'toggling from the off state requests power ON');
});

test('ready state renders systemOnline + running overlay dot', async () => {
  const h = harness({ state: READY_STATE });
  await flush(h);
  assert.equal(h.elements.systemHealth.textContent, 'systemOnline');
  assert.equal(h.elements.stateOverlay.textContent, 'running');
  assert.ok(h.elements.chipCef.className.includes('on'));
  assert.equal(h.elements.tglOverlay.getAttribute('aria-checked'), 'true');
});

test('OPEN OVERLAY times out at 35s: cefQueryCancel fires once, UI restores idle immediately, no auto-retry', async () => {
  const h = harness({ silentCommands: ['LAUNCHER_OPEN_OVERLAY'] });
  await flush(h);
  h.elements.btnOpenOverlay.click();
  assert.equal(h.elements.btnOpenOverlay.textContent, 'sending');
  h.advance(34999);
  assert.equal(h.cancels.length, 0, 'no cancel before the window expires');
  h.advance(1);
  await drain(); // drain the rpc().then().catch() chain before asserting
  assert.equal(h.cancels.filter(x => x.cmd === 'LAUNCHER_OPEN_OVERLAY').length, 1,
    'exactly one cefQueryCancel at 35000ms');
  assert.equal(h.elements.btnOpenOverlay.textContent, 'openOverlay',
    'catch path restores the label without the 1200ms feedback wait');
  assert.equal(h.elements.actionStatus.textContent, 'overlayRequestFailed');
  assert.ok(h.elements.actionStatus.className.includes('error'));
  assert.ok(h.errors.some(x => x.includes('overlayRequestFailed')));
  h.advance(60000);
  assert.equal(h.calls.filter(x => x.command === 'LAUNCHER_OPEN_OVERLAY').length, 1,
    'no automatic retry after timeout');
  h.elements.btnOpenOverlay.click();
  assert.equal(h.calls.filter(x => x.command === 'LAUNCHER_OPEN_OVERLAY').length, 2,
    'a deliberate re-click issues exactly one new command');
});

test('non-OPEN commands stay bound to the 8s window while OPEN keeps its 35s window', async () => {
  const h = harness({ silentCommands: ['LAUNCHER_SET_LANGUAGE', 'LAUNCHER_OPEN_OVERLAY'] });
  await flush(h); // SET_LANGUAGE is published at load; silent -> stays pending
  h.elements.btnOpenOverlay.click();
  h.advance(8000);
  assert.equal(h.cancels.filter(x => x.cmd === 'LAUNCHER_SET_LANGUAGE').length, 1,
    'default RPCs cancel at 8000ms');
  assert.equal(h.cancels.filter(x => x.cmd === 'LAUNCHER_OPEN_OVERLAY').length, 0,
    'OPEN window must not cancel at 8s');
  h.advance(27000);
  assert.equal(h.cancels.filter(x => x.cmd === 'LAUNCHER_OPEN_OVERLAY').length, 1,
    'OPEN cancels exactly at 35000ms');
});

test('static contract: Alt+Z OPEN uses Container directly, not the async chain wait', () => {
  assert.match(code, /command === 'LAUNCHER_OPEN_OVERLAY' \? 35000 : 8000/,
    'app.js OPEN window is 35000ms and default is 8000ms');
  const supervisor = fs.readFileSync(
    path.join(__dirname, '..', 'src', 'launcher_supervisor.cpp'), 'utf8');
  const chainStart = supervisor.indexOf('void LauncherSupervisor::StartEngineOverlayChain()');
  const chainEnd = supervisor.indexOf('void LauncherSupervisor::StartEngineOverlayChainAsync', chainStart);
  const chain = supervisor.slice(chainStart, chainEnd);
  assert.match(chain, /WaitForTcpPort\(LegacyUi\(\) \? 59011 : 59015, 15000\)/);
  assert.match(chain, /WaitForTcpPort\(59013, 15000\)/);
  assert.ok(chain.includes('LegacyUi() ? 59011 : 59015'),'readiness selects one matching backend');
  const openStart = supervisor.indexOf('bool LauncherSupervisor::SendOpenOverlay()');
  const openEnd = supervisor.indexOf('void LauncherSupervisor::InstallerExit()', openStart);
  const openBody = supervisor.slice(openStart, openEnd);
  assert.ok(openBody.includes('overlay_control::Send("overlay.open")'));
  assert.doesNotMatch(openBody, /WaitForTcpPort|StartEngineOverlayChain/,
    'Alt+Z must not wait for engine-chain readiness');
});

test('native OPEN rejects a disabled overlay before sending to Container', () => {
  const supervisor = fs.readFileSync(
    path.join(__dirname, '..', 'src', 'launcher_supervisor.cpp'), 'utf8');
  const start = supervisor.indexOf('bool LauncherSupervisor::SendOpenOverlay()');
  const end = supervisor.indexOf('void LauncherSupervisor::InstallerExit()', start);
  assert.ok(start >= 0 && end > start, 'native OPEN method found');
  const openBody = supervisor.slice(start, end);
  assert.match(openBody,
    /if \(stop_ \|\| !launcherutil::ReadConfigBool\(L"OSC", L"Enabled", false\)\) \{[\s\S]*?return false;\s*\}/,
    'power OFF still wins');
  assert.match(openBody, /overlay_control::Send\("overlay\.open"\)/,
    'open is sent as an idempotent Container intent');
});
