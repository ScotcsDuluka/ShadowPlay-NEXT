'use strict';
// เทสต์ของ harness: node --test serve.test.cjs (จากโฟลเดอร์นี้) — ใช้ Node built-in อย่างเดียว
const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const {createHarness} = require('./serve.cjs');

async function startHarness(overrides) {
    const out = fs.mkdtempSync(path.join(os.tmpdir(), 'next-overlay-test-'));
    const harness = createHarness(Object.assign({out: out, pollTimeoutMs: 200}, overrides));
    await new Promise(resolve => harness.server.listen(0, '127.0.0.1', resolve));
    harness.base = 'http://127.0.0.1:' + harness.server.address().port;
    harness.stop = async () => {
        await new Promise(resolve => harness.server.close(resolve));
        fs.rmSync(out, {recursive: true, force: true});
    };
    return harness;
}

async function request(base, route, options) {
    const res = await fetch(base + route, options);
    const text = await res.text();
    return {status: res.status, type: res.headers.get('content-type') || '', text: text};
}

function postJson(base, route, body, headers) {
    return request(base, route, {
        method: 'POST',
        headers: Object.assign({'Content-Type': 'application/json'}, headers || {}),
        body: JSON.stringify(body)
    });
}

test('harness: หน้า index.html ได้ shim เป็นสคริปต์แรกของ head โดยไม่แก้ไฟล์ใน bundle', async () => {
    const harness = await startHarness();
    try {
        const page = await request(harness.base, '/');
        assert.equal(page.status, 200);
        assert.match(page.type, /text\/html/);
        const head = page.text.slice(page.text.indexOf('<head'));
        const firstScript = head.slice(head.indexOf('<script'), head.indexOf('<script') + 60);
        assert.match(firstScript, /\/__crimson\/config\.js/);
        assert.match(head, /\/__crimson\/crimson-shim\.js/);
        assert.match(head, /\/__crimson\/host-mock\.js/);
        // ไฟล์ต้นฉบับยังไม่มีสคริปต์ของเรา
        const original = fs.readFileSync(path.join(harness.bundle, 'index.html'), 'utf8');
        assert.doesNotMatch(original, /__crimson/);
    } finally {
        await harness.stop();
    }
});

test('harness: ตอบ IPC จาก mock, ค่าตั้งต้น และการลงทะเบียนช่อง push', async () => {
    const harness = await startHarness();
    try {
        const mocked = await postJson(harness.base, '/__crimson/ShareServer/GetMicCount', null);
        assert.equal(mocked.status, 200);
        assert.deepEqual(JSON.parse(mocked.text), {present: 1});

        const unknown = await postJson(harness.base, '/__crimson/Unknown/Method', {a: 1});
        assert.equal(unknown.status, 200);
        assert.equal(unknown.text, '{}');

        // การลงทะเบียนช่อง push ที่ไม่มี mock = ยังไม่มีเหตุการณ์แรก
        const registration = await postJson(harness.base, '/__crimson/ShareServer/RegisterGeneralNotifications', null,
            {'X-Crimson-Persistent': '1'});
        assert.equal(registration.text, 'null');

        const logged = await postJson(harness.base, '/__crimson/host-log',
            {command: 'QUERY_WIN_OPEN_OSC', persistent: false, request: {command: 'QUERY_WIN_OPEN_OSC'}});
        assert.equal(logged.status, 200);

        const calls = JSON.parse((await request(harness.base, '/__crimson/calls')).text);
        assert.deepEqual(calls.map(call => [call.kind, call.module || call.command, call.method || '', !!call.persistent]), [
            ['ipc', 'ShareServer', 'GetMicCount', false],
            ['ipc', 'Unknown', 'Method', false],
            ['ipc', 'ShareServer', 'RegisterGeneralNotifications', true],
            ['host', 'QUERY_WIN_OPEN_OSC', '', false]
        ]);
    } finally {
        await harness.stop();
    }
});

test('harness: long-poll ที่ถูกปลุกด้วย push แล้วต้องไม่ทำให้ server ตายเมื่อหมดเวลา', async () => {
    const harness = await startHarness();
    try {
        const poll = request(harness.base, '/__crimson/events?since=0', {headers: {'X-Crimson-Wait': '1'}});
        // ให้ server รับคำขอ long-poll ก่อน แล้วจึงส่ง push
        await new Promise(resolve => setTimeout(resolve, 50));
        await postJson(harness.base, '/__crimson-push',
            {module: 'ShareServer', method: 'RegisterWindowStateChangeNotifications', payload: {windowMsg: 'overlayToggle'}});
        const polled = await poll;
        assert.equal(polled.status, 200);
        const events = JSON.parse(polled.text);
        assert.deepEqual(events.map(event => [event.module, event.method, JSON.parse(event.text)]),
            [['ShareServer', 'RegisterWindowStateChangeNotifications', {windowMsg: 'overlayToggle'}]]);

        // เลยเวลาของตัวจับเวลาของ long-poll ที่จบไปแล้ว server ยังต้องตอบ
        await new Promise(resolve => setTimeout(resolve, 500));
        const health = await request(harness.base, '/__crimson/health');
        assert.equal(health.status, 200);

        // long-poll ที่ไม่มีเหตุการณ์หมดเวลาเป็นรายการว่าง
        const empty = await request(harness.base, '/__crimson/events?since=99', {headers: {'X-Crimson-Wait': '1'}});
        assert.equal(empty.text, '[]');
    } finally {
        await harness.stop();
    }
});

test('harness: serve ไฟล์ของ bundle และ config ของโปรเจกต์ แต่ไม่ให้ออกนอกโฟลเดอร์', async () => {
    const harness = await startHarness();
    try {
        const script = await request(harness.base, '/runtime.72bf320b7312b900.js');
        assert.equal(script.status, 200);
        assert.match(script.type, /text\/javascript/);
        assert.match(script.text, /webpack/);

        const config = JSON.parse((await request(harness.base, '/www/assets/config/config.json')).text);
        assert.equal(path.resolve(harness.www), path.resolve(harness.bundle, '..', 'www'));
        assert.equal(config.build.version, '11.0.5.420');
        assert.equal(config.otelTracerConfig.exportConfig.collectorUrl, '');

        for (const route of ['/../shims/crimson-shim.js', '/%2e%2e/shims/crimson-shim.js', '/www/../../README.md', '/no-such-file.js']) {
            const escaped = await request(harness.base, route);
            assert.notEqual(escaped.status, 200, route);
            assert.doesNotMatch(escaped.text, /__crimsonShim/, route);
        }

        const shim = await request(harness.base, '/__crimson/crimson-shim.js');
        assert.equal(shim.status, 200);
        assert.match(shim.text, /__crimsonShim/);
    } finally {
        await harness.stop();
    }
});
