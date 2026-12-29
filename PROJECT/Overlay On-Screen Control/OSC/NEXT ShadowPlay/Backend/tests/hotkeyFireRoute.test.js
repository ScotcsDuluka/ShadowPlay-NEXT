'use strict';
// Offline contract for the hotkey fire route: POST /?hk=<Name> only, and the
// action name is mandatory. No ports and no NVIDIA backend are involved.
const test = require('node:test');
const assert = require('node:assert/strict');
const route = require('../../Backend/shims/hotkey-fire-route.js');

function call(handler, url, method) {
    return new Promise((resolve, reject) => {
        const out = { status: 0, body: '', headers: {} };
        const res = {
            writeHead(status, headers) { out.status = status; out.headers = headers || {}; },
            end(body) { out.body = body || ''; resolve(out); }
        };
        try { handler({ url, method }, res); } catch (e) { reject(e); }
    });
}

test('register mounts POST / only and never GET /', () => {
    const mounted = [];
    const app = {
        post(path, handler) { mounted.push(['POST', path, handler]); },
        get() { assert.fail('GET / must not be registered: it can fire a default action'); }
    };
    route.register(app);
    assert.equal(mounted.length, 1);
    assert.deepEqual(mounted[0].slice(0, 2), ['POST', '/']);
});

test('fires the named action and reports the callback verdict', async () => {
    const fired = [];
    const handler = route.fireRoute(() => (name) => { fired.push(name); return fired.length === 1; });
    const ok = await call(handler, '/?hk=OpenShare', 'POST');
    assert.deepEqual([ok.status, ok.body], [200, 'fired OpenShare']);
    const notReady = await call(handler, '/?hk=FPS', 'POST');
    assert.deepEqual([notReady.status, notReady.body], [503, 'hotkey callback is not ready']);
    assert.deepEqual(fired, ['OpenShare', 'FPS']);
});

test('a request without an explicit action never fires anything', async () => {
    let fired = 0;
    const handler = route.fireRoute(() => () => { fired++; return true; });
    for (const url of ['/', '/index.html', '/?hk=', '/?hk=Open&share=1', '/?other=OpenShare', 'http://x/?hk=OpenShare']) {
        const out = await call(handler, url, 'POST');
        assert.deepEqual([out.status, out.body], [400, 'missing hk'], url);
    }
    assert.equal(fired, 0);
});

test('missing or throwing callback answers 503 without crashing', async () => {
    const absent = await call(route.fireRoute(() => undefined), '/?hk=OpenShare', 'POST');
    assert.deepEqual([absent.status, absent.body], [503, 'fire not ready']);
    const thrown = await call(route.fireRoute(() => () => { throw new Error('boom'); }), '/?hk=OpenShare', 'POST');
    assert.deepEqual([thrown.status, thrown.body], [503, 'hotkey callback is unavailable']);
});
