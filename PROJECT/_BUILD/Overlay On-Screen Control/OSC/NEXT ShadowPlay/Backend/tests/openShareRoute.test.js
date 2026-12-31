'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const { EventEmitter } = require('node:events');
const { createRequire } = require('node:module');
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');

const file = require.resolve('../../Backend/shims/open-share-route.js');
const route = '/Backend/v.1.0/OpenShare';
const token = 'a'.repeat(64); // fixture only; never read the running service's token
const requireRoute = createRequire(file);

function fixture(configuredToken = token) {
  const runtime = { hotkeyMonitor: true };
  const handlers = new Map();
  const module = { exports: {} };
  const factory = vm.runInThisContext('(function(module,require,__dirname){' +
    fs.readFileSync(file, 'utf8') + '\n})', { filename: file });
  factory(module, id => {
    if (id === './osc-runtime-state') return runtime;
    if (id === 'fs') return { readFileSync() {
      if (!configuredToken) throw new Error('missing fixture token');
      return configuredToken;
    } };
    return requireRoute(id);
  }, path.dirname(file));
  module.exports.register({
    get: (url, handler) => handlers.set('GET ' + url, handler),
    post: (url, handler) => handlers.set('POST ' + url, handler)
  });
  function request(method, body, headers = { 'content-type': 'application/json', 'x-spn-overlay-control': token }) {
    const req = Object.assign(new EventEmitter(), { headers });
    const result = { status: 200, body: null, headers: {} };
    const res = Object.assign(new EventEmitter(), {
      setHeader(key, value) { result.headers[key] = value; },
      type() { return this; },
      sendStatus(status) { result.status = status; },
      send(data) { result.body = data; },
      json(data) { result.body = data; }
    });
    handlers.get(method + ' ' + route)(req, res);
    if (body !== undefined) req.emit('data', Buffer.from(body));
    req.emit('end');
    return result;
  }
  return { runtime, get: () => request('GET'), post: (mode, headers) => request('POST', JSON.stringify({ mode }), headers), request };
}

test('Launcher open and close remain idempotent; hotkey toggles', () => {
  const f = fixture();
  assert.equal(f.get().body, 'closed');
  for (const [mode, expected] of [[true,true],[true,true],['toggle',false],['toggle',true],[false,false],[false,false]]) {
    const reply = f.post(mode);
    assert.equal(reply.status, 200);
    assert.deepEqual(reply.body, { ok: true, open: expected });
    assert.equal(f.get().body, expected ? 'open' : 'closed');
  }
  assert.equal(f.get().headers['Cache-Control'], 'no-store');
});

test('shortcut editor pause suppresses toggle but does not block explicit Launcher commands', () => {
  const f = fixture();
  f.runtime.hotkeyMonitor = false;
  assert.equal(f.post('toggle').status, 409);
  assert.equal(f.get().body, 'closed');
  assert.deepEqual(f.post(true).body, { ok: true, open: true });
  assert.equal(f.post('toggle').status, 409);
  assert.equal(f.get().body, 'open');
  f.runtime.hotkeyMonitor = true;
  assert.deepEqual(f.post('toggle').body, { ok: true, open: false });
});

test('invalid credentials and malformed commands never change logical state', () => {
  const f = fixture();
  assert.equal(f.post(true, { 'content-type': 'application/json' }).status, 403);
  assert.equal(f.post(true, { 'content-type': 'application/json', 'x-spn-overlay-control': 'b'.repeat(64) }).status, 403);
  assert.equal(fixture(null).post(true).status, 403);
  assert.equal(f.post(true, { 'content-type': 'text/plain', 'x-spn-overlay-control': token }).status, 415);
  assert.equal(f.post('open').status, 400);
  assert.equal(f.request('POST', '{"mode":true,"extra":1}').status, 400);
  assert.equal(f.request('POST', '{"mode":').status, 400);
  assert.equal(f.get().body, 'closed');
});
test('watch replies immediately to actual opens and closes, not duplicate writes', () => {
  const f = fixture();
  const waiting = f.request('GET', undefined, {'x-spn-openshare-wait':'closed'});
  assert.equal(waiting.body, null);
  f.post(false);
  assert.equal(waiting.body, null);
  f.post(true);
  assert.equal(waiting.body, 'open');
  const open = f.request('GET', undefined, {'x-spn-openshare-wait':'open'});
  f.post(false);
  assert.equal(open.body, 'closed');
});

test('what the host knows differs from backend: return current state immediately', () => {
  const f = fixture();
  const reply = f.request('GET', undefined, {'x-spn-openshare-wait':'open'});
  assert.equal(reply.body,'closed');
  assert.equal(reply.headers['X-SPN-OpenShare-Watch'],'1');
});

test('authorization failure does not wake a host waiting for a real transition', async () => {
  const f = fixture();
  const waiting = f.request('GET', undefined, {'x-spn-openshare-wait':'closed'});
  assert.equal(f.post(true,{}).status,403);
  assert.equal(waiting.body,null);
  await new Promise(resolve => setTimeout(resolve,275));
  assert.equal(waiting.body,'closed');
});
test('revision-bound legacy OpenShare rejects stale cursor and honors the fresh one',()=>{const f=fixture();const cursor=require('../shims/hotkey-config-revision').current();assert.equal(f.request('POST',JSON.stringify({mode:'toggle',cursor:'0000000000000000-0'})).status,409);assert.equal(f.get().body,'closed');assert.equal(f.request('POST',JSON.stringify({mode:'toggle',cursor})).status,200);assert.equal(f.get().body,'open');});
