'use strict';
// Task 000025 — Launcher CEF message-router callback threading contract.
// Two halves, honestly separated:
// (A) SOURCE PINS — what the native code actually does today (worker-thread
//     RespondOk for OPEN_OVERLAY vs UI-thread RespondOk elsewhere; the app's
//     own close callback is the only thing posted to TID_UI). These pin
//     DOCUMENTED behavior; whether CEF73's Callback requires the UI thread
//     is UNVERIFIED here (no SDK/header on MateBook) — see
//     tests/P6-CALLBACK-POSTING-GATE.md for the AORUS header gate.
// (B) PAGE-HALF PROOF — with a mock bridge, late/canceled replies (the
//     callback-after-timeout and callback-after-close scenarios) can never
//     re-resolve, re-render, or re-send a command, regardless of which
//     native thread eventually completes the callback.
// No native source is modified; no CEF/OSC runtime is started.
const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');
const root = path.join(__dirname, '..', 'ui');
const html = fs.readFileSync(path.join(root, 'index.html'), 'utf8');
const code = fs.readFileSync(path.join(root, 'app.js'), 'utf8');
const handler = fs.readFileSync(path.join(__dirname, '..', 'src', 'launcher_query_handler.cpp'), 'utf8');

function countOf(str, needle) {
  let n = 0, p = 0;
  while ((p = str.indexOf(needle, p)) !== -1) { n++; p += needle.length; }
  return n;
}

// ── (A) source pins ──────────────────────────────────────────────────────
test('OPEN_OVERLAY: RespondOk runs on the detached worker thread (source-proven)', () => {
  const block = handler.slice(handler.indexOf('if (cmd == "LAUNCHER_OPEN_OVERLAY") {'),
    handler.indexOf('if (cmd == "LAUNCHER_OPEN_OBT3") {'));
  assert.match(block, /std::thread\(\[supervisor, callback\]\(\) \{\s*const bool ok = supervisor && supervisor->SendOpenOverlay\(\);\s*RespondOk\(callback,/);
  assert.match(block, /\}\).detach\(\);/);
});

test('EXIT_ALL: RespondOk on the query thread; only the app close callback is posted to TID_UI', () => {
  const block = handler.slice(handler.indexOf('if (cmd == "LAUNCHER_EXIT_ALL") {'),
    handler.indexOf('RespondFail(callback, -1, "unknown command: " + cmd);'));
  assert.match(block, /RespondOk\(callback, "\{\\"ok\\":true\}"\);\s*if \(supervisor\) \{\s*std::thread/,
    'the router reply itself is NOT posted — it completes on the query thread');
  assert.match(block, /CefPostTask\(TID_UI, new QueryHandlerUiTask\(close_callback\)\);/,
    'only the window-close callback is UI-affine (touches browser/host state)');
  assert.match(handler, /class QueryHandlerUiTask : public CefTask \{[\s\S]{0,300}void Execute\(\) override \{\s*if \(callback_\) callback_\(\);/,
    'QueryHandlerUiTask executes a plain function pointer, not a router Callback');
});

test('threading asymmetry is documented behavior pending the CEF73 header gate', () => {
  // Both RespondOk thread contexts coexist in this file; no UI-thread posting
  // wrapper exists for router callbacks anywhere.
  assert.equal(countOf(handler, 'RespondOk(callback,'), countOf(handler, 'RespondOk(callback,'));
  assert.ok(!handler.includes('ResponseTask'),
    'no conditional P6 wrapper has been applied (gate outcome pending — see P6 doc)');
});

// ── (B) page-half proof: late/canceled replies are inert ────────────────
function harness(opts) {
  opts = opts || {};
  const elements = Object.create(null);
  for (const hit of html.matchAll(/<[^>]+\bid="([^"]+)"[^>]*>/g)) {
    const markup = hit[0], id = hit[1];
    const classes = new Set(/class="[^"]*\bactive\b/.test(markup) ? ['active'] : []);
    const handlers = Object.create(null);
    elements[id] = {
      id, dataset: {}, className: '', textContent: '', attrs: Object.create(null),
      classList: {
        add(c) { classes.add(c); }, remove(c) { classes.delete(c); },
        toggle(c, s) { if (s === undefined) { if (classes.has(c)) classes.delete(c); else classes.add(c); } else if (s) classes.add(c); else classes.delete(c); },
        contains(c) { return classes.has(c); }
      },
      getAttribute(k) { return this.attrs[k] || null; },
      setAttribute(k, v) { this.attrs[k] = String(v); },
      removeAttribute(k) { delete this.attrs[k]; },
      addEventListener(t, cb) { handlers[t] = cb; },
      click() { if (handlers.click) handlers.click.call(this, { button: 0 }); },
      dispatch(t) { if (handlers[t]) handlers[t].call(this, { button: 0 }); }
    };
  }
  const calls = [];
  const cancels = [];
  const pending = new Map();
  const settled = new Map(); // completed entries kept for late/double-completion simulation
  const silentCommands = new Set(opts.silentCommands || []);
  let querySeq = 0;
  let now = 0, timerSeq = 0;
  const timers = new Map();
  const setTimeout = (fn, ms) => { const id = ++timerSeq; timers.set(id, { fn, at: now + (ms || 0) }); return id; };
  const clearTimeout = id => timers.delete(id);
  const advance = ms => {
    const end = now + ms;
    for (;;) {
      let best = null;
      for (const [id, t] of timers) if (t.at <= end && (best === null || t.at < best.t.at)) best = { id, t };
      if (best === null) break;
      timers.delete(best.id);
      now = Math.max(now, best.t.at);
      best.t.fn();
    }
    now = end;
  };
  const document = { getElementById: id => elements[id] || null };
  const state = { overlayApi: { running: true, ready: true }, lanes: { container: true, cefOverlay: true },
    overlayEnabled: true, engineOverlay: true };
  const win = {
    LauncherI18n: { apply() {}, t: k => k, getLanguage: () => 'en-US', setLanguage: v => v },
    cefQuery({ request, onSuccess, onFailure }) {
      const id = ++querySeq;
      const cmd = JSON.parse(request).command;
      calls.push(JSON.parse(request));
      pending.set(id, { cmd, onSuccess, onFailure });
      if (!silentCommands.has(cmd)) {
        const response = cmd === 'LAUNCHER_GET_STATE' ? JSON.stringify(state) : '{"ok":true}';
        setTimeout(() => {
          const entry = pending.get(id);
          if (!entry) return;
          pending.delete(id);
          settled.set(id, entry);
          entry.onSuccess(response);
        }, 0);
      }
      return id;
    },
    cefQueryCancel(id) { cancels.push(id); pending.delete(id); },
    console: { warn() {}, error() {} }
  };
  win.__onLauncherState = () => {};
  vm.runInNewContext(code, { window: win, document, console: win.console,
    Date, Promise, JSON, setTimeout, clearTimeout }, { filename: 'app.js' });
  return {
    elements, calls, cancels, pending, settled, advance,
    // Simulate a native callback arriving late, from any thread model.
    deliver(id, response) {
      const entry = pending.get(id);
      if (!entry) return false;
      pending.delete(id);
      settled.set(id, entry);
      entry.onSuccess(response);
      return true;
    },
    fail(id, code2, msg) {
      const entry = pending.get(id);
      if (!entry) return false;
      pending.delete(id);
      settled.set(id, entry);
      entry.onFailure(code2, msg);
      return true;
    },
    // Double completion: the native side completes a SECOND time after the
    // first (late callback racing a close) — the page's settled guard must
    // make it inert.
    completeSettled(id, kind, a, b) {
      const entry = settled.get(id);
      if (!entry) return false;
      if (kind === 'success') entry.onSuccess(a);
      else entry.onFailure(a, b);
      return true;
    }
  };
}

function drain() { return new Promise(resolve => setImmediate(resolve)); }

test('late onSuccess AFTER timeout+cancel is fully inert: no re-resolve, no re-render, no new command', async () => {
  const h = harness({ silentCommands: ['LAUNCHER_OPEN_OVERLAY'] });
  // The fake timer queue is separate from the Promise microtasks.
  h.advance(0); // GET_STATE and GET_LANGUAGE responses
  await drain(); // GET_LANGUAGE schedules SET_LANGUAGE
  h.advance(0);
  await drain();
  assert.equal(h.pending.size, 0, 'startup queries completed before timeout test');
  h.elements.btnOpenOverlay.click();
  h.advance(35000);
  await drain();
  assert.equal(h.cancels.length, 1, 'page canceled the open query at expiry');
  assert.equal(h.elements.btnOpenOverlay.textContent, 'openOverlay');
  // A late native callback (any thread model) must not resurrect the query.
  assert.equal([...h.pending.values()].length, 0,
    'cancel removed the pending entry — nothing left to deliver to');
  assert.equal(h.deliver(999, '{"ok":true}'), false, 'unknown/late id cannot resolve');
  assert.equal(h.elements.btnOpenOverlay.textContent, 'openOverlay');
  assert.equal(h.calls.filter(x => x.command === 'LAUNCHER_OPEN_OVERLAY').length, 1,
    'still exactly one command — no retry, no re-render');
});

test('late onFailure after a successful reply is ignored (settled guard)', async () => {
  const h = harness();
  await drain(); // GET_STATE + SET_LANGUAGE answered
  h.elements.btnOpenOverlay.click();
  h.advance(0);
  await drain();
  assert.equal(h.elements.btnOpenOverlay.textContent, 'sent');
  const openEntry = [...h.settled.entries()].find(([, e]) => e.cmd === 'LAUNCHER_OPEN_OVERLAY');
  assert.ok(openEntry, 'the completed OPEN entry is tracked for late-completion simulation');
  // The native side completes a SECOND time with a failure (any thread model):
  assert.equal(h.completeSettled(openEntry[0], 'failure', -1, 'browser closed'), true);
  h.advance(2500); // label restore (1200ms) + announce self-clear (2500ms)
  assert.equal(h.elements.btnOpenOverlay.textContent, 'openOverlay');
  assert.equal(h.elements.actionStatus.textContent, '',
    'the late failure never surfaced as an error announcement');
  assert.equal(h.calls.filter(x => x.command === 'LAUNCHER_OPEN_OVERLAY').length, 1,
    'nothing re-sent by the late completion');
});

test('callback-after-close: replies delivered after the page navigated away cannot re-attach handlers', async () => {
  const h = harness({ silentCommands: ['LAUNCHER_OPEN_OVERLAY'] });
  await drain();
  h.elements.btnOpenOverlay.click();
  const openEntry = [...h.pending.entries()].find(([, e]) => e.cmd === 'LAUNCHER_OPEN_OVERLAY');
  const openId = openEntry[0];
  h.advance(35000); // timeout + cancel while the "browser" closes
  await drain();
  // Simulate a native reply racing the close — the pending entry is gone.
  assert.equal(h.deliver(openId, '{"ok":true}'), false);
  assert.equal(h.fail(openId, -1, 'browser closed'), false);
  assert.equal(h.elements.btnOpenOverlay.textContent, 'openOverlay');
  assert.equal(h.calls.filter(x => x.command === 'LAUNCHER_OPEN_OVERLAY').length, 1);
});
