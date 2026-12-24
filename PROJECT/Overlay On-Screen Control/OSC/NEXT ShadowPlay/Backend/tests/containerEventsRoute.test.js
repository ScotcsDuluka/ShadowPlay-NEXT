'use strict';

const test = require('node:test');
const assert = require('node:assert/strict');
const { EventEmitter } = require('node:events');
const http = require('node:http');
const registerContainerEvents = require('../../Backend/shims/container-events-route.js');
const { normalizeContainerHotkeyEvent } = require('../../Backend/shims/container-hotkey-event.js');
const gpuRuntimeValidation = require('../../Backend/gpuRuntimeValidation.js');
const gameWatcherValidation = require('../../Backend/gameWatcherValidation.js');

const HOTKEY = '/ShadowPlay/v.1.0/Hotkey';
const WINDOW_STATE = '/ShadowPlay/v.1.0/WindowState';
const OBS = '/Duluka/v1/OBSNotification';
const nativeEvent = (name = 'OpenShare', id = 'intent-1') => ({
  name: HOTKEY,
  data: { hotkeyId: 'OSC', hotKeyName: name, requestId: id, createdAtUnixMs: 10000 }
});
const obsEvent = selection => ({ name: OBS, data: { selection } });

// Only the route is loaded: no NodeAPI startup, server, sockets or native runtime.
function harness(options = {}) {
  const emitted = [], nativeCalls = [], routes = [];
  const runtimeState = options.runtimeState || { hotkeyMonitor: true };
  registerContainerEvents({ post: (path, handler) => routes.push({ path, handler }) }, {
    containerHotkeyEvents: {
      normalizeContainerHotkeyEvent,
      dispatchNativeOscToggle(data) {
        nativeCalls.push(data);
        return options.dispatch ? options.dispatch(data) : Promise.resolve(true);
      }
    },
    hotkeyRuntimeState: runtimeState,
    gpuRuntimeValidation,
    gameWatcherValidation,
    emit(name, data) {
      emitted.push({ name, data });
      if (options.emit) options.emit(name, data);
    }
  });
  assert.equal(routes.length, 1);
  assert.equal(routes[0].path, '/Backend/v.1.0/ContainerEvents');

  function begin(remoteAddress = '127.0.0.1') {
    const req = new EventEmitter();
    if (remoteAddress !== null) req.socket = { remoteAddress };
    req.destroyed = false;
    req.destroy = () => { req.destroyed = true; };
    let resolveResponse;
    const done = new Promise(resolve => { resolveResponse = resolve; });
    const res = {
      statusCode: null, headers: null, endCount: 0,
      writeHead(statusCode, headers) {
        this.statusCode = statusCode;
        this.headers = headers;
      },
      end(body) {
        this.endCount++;
        this.body = JSON.parse(body);
        resolveResponse(this);
      }
    };
    routes[0].handler(req, res);
    return { req, res, done };
  }

  function sendRaw(raw, remoteAddress) {
    const request = begin(remoteAddress);
    if (!request.res.endCount) {
      request.req.emit('data', raw);
      if (!request.req.destroyed) request.req.emit('end');
    }
    return request.done;
  }

  return {
    emitted, nativeCalls, runtimeState, handler: routes[0].handler, begin, sendRaw,
    send: (events, remoteAddress) => sendRaw(JSON.stringify({ events }), remoteAddress)
  };
}

function expectDelivery(response, statusCode, delivered, attempts = 0, failures = 0) {
  assert.equal(response.statusCode, statusCode);
  assert.deepEqual(response.headers, { 'Content-Type': 'application/json' });
  assert.equal(response.endCount, 1);
  assert.deepEqual(response.body, {
    delivered, nativeToggleAttempts: attempts, nativeToggleFailures: failures
  });
}

test('accepts all three supported loopback forms', async () => {
  for (const remote of ['127.0.0.1', '::1', '::ffff:127.0.0.1']) {
    const h = harness();
    expectDelivery(await h.send([obsEvent('RECORD_STARTED')], remote), 200, 1);
    assert.equal(h.emitted.length, 1);
  }
});

test('rejects other addresses or missing socket before reading or dispatching', async () => {
  for (const remote of ['192.0.2.1', '127.0.0.2', '::ffff:192.0.2.1', null]) {
    const h = harness();
    const request = h.begin(remote);
    const response = await request.done;
    assert.equal(response.statusCode, 403);
    assert.deepEqual(response.body, { error: 'loopback only' });
    assert.equal(request.req.listenerCount('data'), 0);
    assert.equal(request.req.listenerCount('end'), 0);
    assert.deepEqual(h.emitted, []);
    assert.deepEqual(h.nativeCalls, []);
  }
});

test('malformed JSON and invalid events shapes retain their distinct errors', async () => {
  for (const [raw, error] of [
    ['{', 'invalid JSON'], ['null', 'invalid JSON'],
    ['', 'invalid events'], ['{}', 'invalid events'], ['[]', 'invalid events'],
    ['{"events":null}', 'invalid events'], ['{"events":{}}', 'invalid events'],
    ['{"events":"invalid"}', 'invalid events']
  ]) {
    const h = harness();
    const response = await h.sendRaw(raw);
    assert.equal(response.statusCode, 400, raw);
    assert.deepEqual(response.body, { error }, raw);
    assert.deepEqual(h.emitted, []);
    assert.deepEqual(h.nativeCalls, []);
  }
});

test('accepts empty events and exactly 32 events but rejects 33 before dispatch', async () => {
  const h = harness();
  expectDelivery(await h.send([]), 200, 0);
  const events = Array.from({ length: 32 }, () => obsEvent('RECORD_PAUSED'));
  expectDelivery(await h.send(events), 200, 32);
  assert.equal(h.emitted.length, 32);
  const response = await h.send(events.concat(obsEvent('RECORD_RESUMED')));
  assert.equal(response.statusCode, 400);
  assert.deepEqual(response.body, { error: 'invalid events' });
  assert.equal(h.emitted.length, 32, 'rejected batch must not partially dispatch');
});

test('accepts an exactly 65536-character body assembled across chunks', async () => {
  const h = harness();
  const request = h.begin();
  const raw = '{"events":[]}'.padEnd(65536, ' ');
  request.req.emit('data', raw.slice(0, 40000));
  request.req.emit('data', raw.slice(40000));
  assert.equal(request.req.destroyed, false);
  request.req.emit('end');
  expectDelivery(await request.done, 200, 0);
});

test('destroys the request when accumulated body exceeds 65536 characters', () => {
  const h = harness();
  const request = h.begin();
  request.req.emit('data', ' '.repeat(65536));
  assert.equal(request.req.destroyed, false);
  request.req.emit('data', ' ');
  assert.equal(request.req.destroyed, true);
  assert.equal(request.res.endCount, 0);
  assert.deepEqual(h.emitted, []);
  assert.deepEqual(h.nativeCalls, []);
});

test('ignores unknown and malformed events without claiming batch delivery', async () => {
  const h = harness();
  expectDelivery(await h.send([
    null, {}, { name: HOTKEY }, { name: HOTKEY, data: { hotkeyId: 42 } },
    { name: '/Unknown', data: {} },
    { name: WINDOW_STATE, data: { windowMsg: 'overlayToggle' } }
  ]), 503, 0);
  assert.deepEqual(h.emitted, []);
  assert.deepEqual(h.nativeCalls, []);
});

test('ordinary hotkeys preserve channel and payload without native dispatch', async () => {
  const h = harness();
  const events = [
    { name: HOTKEY, data: { hotkeyId: 'Screenshot', hotKeyName: 'Screenshot', extra: 7 } },
    { name: HOTKEY, data: { hotkeyId: 'OSC', hotKeyName: 'Unknown' } }
  ];
  expectDelivery(await h.send(events), 200, 2);
  assert.deepEqual(h.emitted, events);
  assert.deepEqual(h.nativeCalls, []);
});

test('OpenShare and OverlayToggle have exactly one native visibility owner', async () => {
  const h = harness();
  const events = [nativeEvent(), nativeEvent('oVeRlAyToGgLe', 'intent-2')];
  expectDelivery(await h.send(events), 200, 2, 2);
  assert.deepEqual(h.nativeCalls, events.map(event => event.data));
  assert.deepEqual(h.emitted, [], 'do not also emit Hotkey or WindowState to Socket.IO');
});

test('reads the shared hotkey monitor at delivery time and preserves other events', async () => {
  const h = harness();
  const request = h.begin();
  request.req.emit('data', JSON.stringify({ events: [nativeEvent(), obsEvent('RECORD_STARTED')] }));
  h.runtimeState.hotkeyMonitor = false;
  request.req.emit('end');
  expectDelivery(await request.done, 503, 1);
  assert.deepEqual(h.nativeCalls, []);
  assert.deepEqual(h.emitted, [obsEvent('RECORD_STARTED')]);

  expectDelivery(await h.send([{ name: HOTKEY, data: { hotkeyId: 'Screenshot' } }]), 503, 0);
  assert.equal(h.emitted.length, 1);
  h.runtimeState.hotkeyMonitor = true;
  expectDelivery(await h.send([nativeEvent()]), 200, 1, 1);
  assert.equal(h.nativeCalls.length, 1);
});

test('does not acknowledge an outstanding native toggle before it settles', async () => {
  let release;
  const pending = new Promise(resolve => { release = resolve; });
  const h = harness({ dispatch: () => pending });
  const request = h.begin();
  request.req.emit('data', JSON.stringify({ events: [nativeEvent()] }));
  request.req.emit('end');
  await Promise.resolve();
  assert.equal(request.res.endCount, 0);
  assert.equal(h.nativeCalls.length, 1);
  assert.deepEqual(h.emitted, []);
  release(true);
  expectDelivery(await request.done, 200, 1, 1);
});

test('failed or timed-out native dispatch is not delivery and is not retried', async () => {
  const h = harness({ dispatch: () => Promise.resolve(false) });
  expectDelivery(await h.send([nativeEvent()]), 503, 0, 1, 1);
  assert.equal(h.nativeCalls.length, 1);
  assert.deepEqual(h.emitted, []);
});

test('a rejected native dispatch returns unavailable instead of a false acknowledgement', async () => {
  const h = harness({ dispatch: () => Promise.reject(new Error('native unavailable')) });
  const response = await h.send([nativeEvent()]);
  assert.equal(response.statusCode, 503);
  assert.deepEqual(response.body, { error: 'OSC native toggle unavailable' });
  assert.equal(response.endCount, 1);
  assert.equal(h.nativeCalls.length, 1);
  assert.deepEqual(h.emitted, []);
});

test('mixed batches count accepted, rejected and native results separately', async () => {
  const h = harness({ dispatch: data => Promise.resolve(data.requestId === 'accepted') });
  expectDelivery(await h.send([
    obsEvent('RECORD_STARTED'), nativeEvent('OpenShare', 'accepted'),
    nativeEvent('OverlayToggle', 'failed'), { name: '/Unknown', data: {} }
  ]), 503, 2, 2, 1);
  assert.deepEqual(h.emitted, [obsEvent('RECORD_STARTED')]);
  assert.equal(h.nativeCalls.length, 2);
});

function validatedEvents() {
  const now = new Date().toISOString();
  return [
    { name: '/Duluka/v1/GpuRuntimeState', data: {
      schemaVersion: 1, eventId: 'runtime', state: 'Unknown', exePath: 'C:\\test\\game.exe',
      reason: 'test-owned unknown state', pid: 42, windowDurationMs: 100,
      windowStartUtc: now, engineTypes: [], adapters: []
    } },
    { name: '/Duluka/v1/GpuPreferenceApplied', data: {
      schemaVersion: 1, eventId: 'preference', exePath: 'C:\\test\\game.exe',
      adapterId: '', isSystemDefault: true, appliedUtc: now
    } },
    { name: '/Duluka/v1/GpuAdapterInventory', data: {
      schemaVersion: 1, eventId: 'inventory', capturedUtc: now, adapters: []
    } },
    { name: '/Duluka/v1/GameWatcherStatus', data: {
      schemaVersion: 1, eventId: 'watcher', publishedUtc: now,
      status: {
        enabled: true, running: false, catalogReady: false, catalogReachable: false,
        catalogEmpty: true, catalogVersion: '', catalogGameCount: 0,
        knownExecutableNames: 0, cachedExecutableResolutions: 0,
        candidateProcessCount: 0, matchedGameCount: 0, lastRefreshStatusCode: 0,
        matchedGames: [], lastCatalogRefreshUtc: null, lastScanUtc: null,
        catalogError: '', lastError: ''
      }
    } }
  ];
}

test('forwards valid GPU and GameWatcher data unchanged through their real validators', async () => {
  const h = harness();
  const events = validatedEvents();
  expectDelivery(await h.send(events), 200, events.length);
  assert.deepEqual(h.emitted, events);
  assert.deepEqual(h.nativeCalls, []);
});

test('accepts a simulated verified GPU event through an isolated loopback HTTP endpoint', async () => {
  const h = harness();
  const event = {
    name: '/Duluka/v1/GpuRuntimeState',
    data: {
      schemaVersion: 1,
      eventId: 'test-process-4242',
      state: 'Verified',
      exePath: 'C:\\TestHarness\\Synthetic.exe',
      reason: 'Synthetic 3D counters mapped to a test adapter.',
      pid: 4242,
      windowDurationMs: 750,
      windowStartUtc: new Date().toISOString(),
      engineTypes: ['3d'],
      adapters: [{ adapterId: 'VEN_10DE&DEV_1B06&SUBSYS_85F11043' }]
    }
  };
  const server = http.createServer((req, res) => {
    h.handler(req, res);
  });
  await new Promise((resolve, reject) => {
    server.once('error', reject);
    server.listen(0, '127.0.0.1', resolve);
  });

  try {
    const response = await new Promise((resolve, reject) => {
      const request = http.request({
        host: '127.0.0.1',
        port: server.address().port,
        path: '/Backend/v.1.0/ContainerEvents',
        method: 'POST',
        headers: { 'Content-Type': 'application/json' }
      }, res => {
        let body = '';
        res.setEncoding('utf8');
        res.on('data', chunk => { body += chunk; });
        res.on('end', () => resolve({ statusCode: res.statusCode, body: JSON.parse(body) }));
      });
      request.once('error', reject);
      request.end(JSON.stringify({ events: [event] }));
    });

    assert.equal(response.statusCode, 200);
    assert.deepEqual(response.body, {
      delivered: 1, nativeToggleAttempts: 0, nativeToggleFailures: 0
    });
    assert.deepEqual(h.emitted, [event]);
  } finally {
    await new Promise((resolve, reject) => {
      server.close(error => error ? reject(error) : resolve());
    });
  }
});

test('rejects invalid schemas and stale GPU/GameWatcher snapshots before emission', async () => {
  const h = harness();
  const invalid = validatedEvents().map(event => ({
    name: event.name, data: { ...event.data, schemaVersion: 2 }
  }));
  expectDelivery(await h.send(invalid), 503, 0);
  const stale = validatedEvents();
  const fields = ['windowStartUtc', 'appliedUtc', 'capturedUtc', 'publishedUtc'];
  stale.forEach((event, i) => { event.data[fields[i]] = '2000-01-01T00:00:00.000Z'; });
  expectDelivery(await h.send(stale), 503, 0);
  assert.deepEqual(h.emitted, []);
  assert.deepEqual(h.nativeCalls, []);
});

test('OBS accepts only the existing complete notification whitelist', async () => {
  const h = harness();
  const events = [
    'RECORD_STARTED', 'RECORD_STOPPED', 'RECORD_PAUSED', 'RECORD_RESUMED',
    'INSTANT_REPLAY_STARTED', 'INSTANT_REPLAY_STOPPED', 'INSTANT_REPLAY_SAVED',
    'BROADCAST_STARTED', 'BROADCAST_STOPPED'
  ].map(obsEvent);
  expectDelivery(await h.send(events), 200, events.length);
  assert.deepEqual(h.emitted, events);
  expectDelivery(await h.send([
    obsEvent('record_started'), obsEvent('RECORD_STARTED_EXTRA'), obsEvent(''),
    { name: OBS, data: {} }, { name: '/Other/OBSNotification', data: { selection: 'RECORD_STARTED' } }
  ]), 503, 0);
  assert.equal(h.emitted.length, events.length);
});

test('preserves OBS replay duration and the explicit no-duration fallback', async () => {
  const h = harness();
  const events = [
    { name: OBS, data: {
      selection: 'INSTANT_REPLAY_SAVED', eventId: 'obs-replay-1', arg1: 2, arg2: 5
    } },
    { name: OBS, data: {
      selection: 'INSTANT_REPLAY_SAVED', eventId: 'obs-replay-2', durationUnavailable: true
    } }
  ];
  expectDelivery(await h.send(events), 200, 2);
  assert.deepEqual(h.emitted, events);
});

test('emission can use a service initialized after route registration', async () => {
  let socket;
  const calls = [];
  const h = harness({ emit: (name, data) => socket.emit(name, data) });
  socket = { emit: (name, data) => calls.push({ name, data }) };
  expectDelivery(await h.send([obsEvent('RECORD_STARTED')]), 200, 1);
  assert.deepEqual(calls, [obsEvent('RECORD_STARTED')]);
});
