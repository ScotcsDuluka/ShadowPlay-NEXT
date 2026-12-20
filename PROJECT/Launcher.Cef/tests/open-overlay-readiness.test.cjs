'use strict';
// Bounded offline tests for the OPEN OVERLAY boot-timing contract:
// user-visible command state when OSC/NEXT Container are NOT ready, the
// disabled-overlay render, ok:false/timeout handling and the
// one-command-per-click invariant. No network: window.cefQuery is a fake,
// LAUNCHER_OPEN_OVERLAY never reaches a real :59011/:59013 service and no
// OSC/NEXT Container process is started. Mirror of the
// command-center-ui.test.cjs harness style plus a manually advanced clock
// so the 35s OPEN window is testable without real waiting.
//
// Native budget pinned from src/launcher_supervisor.cpp SendOpenOverlay
// (lines 369-398): CEF lane = optional synchronous StartEngineOverlayChain
// (two bounded 15s readiness waits) + WaitForTcpPort(59013, 500) re-check +
// one bounded loopback POST. The UI window must remain larger than that
// budget (see the static contract test at the bottom).
const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');
const root = path.join(__dirname, '..', 'ui');
const html = fs.readFileSync(path.join(root, 'index.html'), 'utf8');
const code = fs.readFileSync(path.join(root, 'app.js'), 'utf8');

const CHAIN_WAIT_MS = 15000;         // launcher_supervisor.cpp:323,328
const OPEN_RECHECK_MS = 500;         // launcher_supervisor.cpp:383
const NATIVE_BUDGET_MS = CHAIN_WAIT_MS + CHAIN_WAIT_MS + OPEN_RECHECK_MS + 1000;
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

test('static timing contract: UI OPEN window (35s) exceeds the native worst-case budget', () => {
  // Native budget (launcher_supervisor.cpp:369-398): sync chain wait 15s on
  // :59011 + 15s on :59013 + 500ms :59013 re-check + bounded POST margin.
  assert.ok(NATIVE_BUDGET_MS < 35000,
    'native worst case ' + NATIVE_BUDGET_MS + 'ms must fit the 35s UI window');
  assert.match(code, /command === 'LAUNCHER_OPEN_OVERLAY' \? 35000 : 8000/,
    'app.js OPEN window is 35000ms and default is 8000ms');
  // Lock the native side too: if these waits change, revisit the UI window.
  const supervisor = fs.readFileSync(
    path.join(__dirname, '..', 'src', 'launcher_supervisor.cpp'), 'utf8');
  assert.match(supervisor, /WaitForTcpPort\(59011, 15000\)/);
  assert.match(supervisor, /WaitForTcpPort\(59013, 15000\)/);
  assert.match(supervisor, /WaitForTcpPort\(59013, 500\)/);
  const uiWindow = Number((code.match(/\? (\d+) : 8000/) || [])[1]);
  assert.equal(uiWindow, 35000);
});

test('native CEF OPEN rejects a stale OSC host when the API backend is down', () => {
  // Static source gate: no real service startup or POST. The post-start
  // guard must inspect BOTH :59011 and :59013 and return false before
  // /show, even when :59013 happens to remain alive.
  const supervisor = fs.readFileSync(
    path.join(__dirname, '..', 'src', 'launcher_supervisor.cpp'), 'utf8');
  const start = supervisor.indexOf('bool LauncherSupervisor::SendOpenOverlay()');
  const end = supervisor.indexOf('void LauncherSupervisor::InstallerExit()', start);
  assert.ok(start >= 0 && end > start, 'native OPEN method found');
  const openBody = supervisor.slice(start, end);
  const chain = openBody.indexOf('StartEngineOverlayChain();');
  const afterChain = openBody.slice(chain + 'StartEngineOverlayChain();'.length);
  const backendRecheck = afterChain.indexOf('launcherutil::IsTcpPortOpen(59011)');
  const presenterRecheck = afterChain.indexOf('launcherutil::WaitForTcpPort(59013, 500)');
  const show = afterChain.indexOf('launcherutil::HttpPostLocal(59013, L"/show")');
  assert.ok(chain >= 0 && backendRecheck >= 0 && presenterRecheck >= 0,
    'post-start backend + presenter rechecks must exist');
  assert.ok(show > backendRecheck && show > presenterRecheck,
    'no /show before both rechecks');
  assert.match(afterChain,
    /if \(!launcherutil::IsTcpPortOpen\(59011\) \|\|\s*!launcherutil::WaitForTcpPort\(59013, 500\)\)\s*\{[\s\S]*?return false;\s*\}/,
    'either unavailable port fails closed, not success');
  assert.match(afterChain,
    /!launcherutil::ReadConfigBool\(L"Overlay", L"UseOverlayEnabled", false\)/,
    'power OFF still wins after readiness waits');
});
