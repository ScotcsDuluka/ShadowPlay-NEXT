'use strict';
// เทสต์ backend ของ NEXT Overlay: node --test tests/ (จากโฟลเดอร์ NEXT Overlay)
// backend เดิมถูกจำลองด้วย http server ของ Node built-in ตอบรูปร่างเดียวกับที่ backend จริงตอบ (ตรวจด้วย devtools\next-overlay\probe-legacy.cjs)
const test = require('node:test');
const assert = require('node:assert/strict');
const http = require('node:http');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const vm = require('node:vm');
const {createAdapter, LEGACY_PUSH} = require('../../Backend/NEXT Overlay Adapter');

const SP = '/ShadowPlay/v.1.0/';
const OK = {
    [SP + 'Capture/State']: {captureMode: 0, recordingState: 0},
    [SP + 'Hotkey/screenshot']: {keys: [18, 112]},
    [SP + 'Hotkey/Monitor']: {enable: true},
    [SP + 'Microphone']: {mode: 'ptt'},
    [SP + 'Microphone/Present']: {present: 1},
    [SP + 'Record/Enable']: {status: false, available: false},
    [SP + 'Record/Settings']: {quality: 'VeryGood', resolution: 'In-game', framerate: 60, bitrateBps: 50000000},
    [SP + 'InstantReplay/Settings']: {quality: 'Custom', resolution: '1440p HD', framerate: 60, bitrateBps: 50000000, replayLengthSeconds: 15},
    [SP + 'Resolutions']: {resolutions: ['In-game', '2160p 4K', '1440p HD', '1080p HD', '720p HD']},
    [SP + 'Framerates']: {framerates: [60, 30]},
    [SP + 'RecordPaths']: {videos: 'C:\\Videos', tempFiles: 'C:\\Temp\\'},
    '/Settings/v.1.0/Language': {language: 'th-TH'}
};
const UNAVAILABLE = {codeText: 'NVCONTAINER_UNAVAILABLE', message: 'NvContainer is required to handle this OSC request'};
const FAIL = [SP + 'InstantReplay/Enable', SP + 'InstantReplay/Running', SP + 'Screenshot/Support', SP + 'Record/Enable'];

// backend เดิมจำลอง: บันทึกทุกคำขอ, GET ตอบจากตาราง, POST ตอบ {}
async function startLegacy() {
    const calls = [];
    const server = http.createServer((req, res) => {
        calls.push({method: req.method, url: req.url});
        const body = JSON.stringify(FAIL.includes(req.url) ? Object.assign({type: 'Error', code: -1}, UNAVAILABLE) : OK[req.url] || {});
        res.writeHead(FAIL.includes(req.url) ? 503 : 200, {'Content-Type': 'application/json'});
        res.end(body);
    });
    await new Promise(resolve => server.listen(0, '127.0.0.1', resolve));
    return {server, port: server.address().port, calls, stop: () => new Promise(resolve => server.close(resolve))};
}

async function startFront(handler) {
    // front เดียวกับที่ mount ใน express: app.use(adapter) แล้ว route ถัดไป
    const server = http.createServer((req, res) => handler(req, res, () => {
        res.writeHead(404, {'Content-Type': 'application/json'});
        res.end('{"message":"fell through"}');
    }));
    await new Promise(resolve => server.listen(0, '127.0.0.1', resolve));
    const base = 'http://127.0.0.1:' + server.address().port;
    return {base, stop: () => new Promise(resolve => server.close(resolve))};
}

async function request(base, route, options) {
    const res = await fetch(base + route, options);
    const text = await res.text();
    let json = null;
    try {
        json = JSON.parse(text);
    } catch (e) {
        json = null;
    }
    return {status: res.status, type: res.headers.get('content-type') || '', text: text, json: json, reset: res.headers.get('x-crimson-reset')};
}

const post = (base, route, body, headers) => request(base, route, {
    method: 'POST', headers: Object.assign({'Content-Type': 'application/json'}, headers || {}), body: JSON.stringify(body === undefined ? null : body)
});

test('adapter: getter แปลค่าของ backend เดิมเป็นรูปร่างที่ UI ใหม่อ่าน', async () => {
    const legacy = await startLegacy();
    const adapter = createAdapter({port: legacy.port});
    try {
        const call = (method, payload) => adapter.dispatch('ShareServer', method, payload, legacy.port);
        assert.deepEqual((await call('GetSupportedResolutionsCodecs')).body,
            {resolutions: ['In-game', '2160p 4K', '1440p', '1080p', '720p'], codecs: ['H264'], defaultCodec: 'H264'});
        assert.deepEqual((await call('GetRecordSettings')).body,
            {quality: 'High', resolution: 'In-game', framerate: 60, bitrateBps: 50000000, replayLengthSeconds: undefined, codec: 'H264'});
        assert.deepEqual((await call('GetMicMode')).body, {mode: 'push-to-talk'});
        assert.deepEqual((await call('GetMicCount')).body, {present: 1});
        assert.deepEqual((await call('GetCaptureState')).body, {state: 'Ready'});
        assert.deepEqual((await call('GetHotkeyShortcut', {hotkey: 'Screenshot'})).body, {keys: [18, 112]});
        assert.deepEqual((await call('GetInitData')).body, {captureSupported: true});
        assert.deepEqual((await adapter.dispatch('GraphicsSetting', 'GetUserPreferredLanguage', null, legacy.port)).body, {languageCode: 'th-TH'});
        const gallery = (await adapter.dispatch('Gallery', 'GetSettings', null, legacy.port)).body.settings;
        assert.deepEqual([gallery.path, gallery.tempFolderPath], ['C:\\Videos', 'C:\\Temp\\']);
        assert.equal(typeof gallery.capacity, 'number');   // ที่ว่างของไดรฟ์ (Node เก่าที่ไม่มี statfs = 0)
    } finally {
        await legacy.stop();
    }
});

test('adapter: ส่งต่อความจริงของ backend เดิม — 503 ไม่ถูกปลอมเป็น false', async () => {
    const legacy = await startLegacy();
    const adapter = createAdapter({port: legacy.port});
    try {
        const enable = await adapter.dispatch('ShareServer', 'EnableInstantReplay', {enable: true}, legacy.port);
        assert.equal(enable.status, 503);
        assert.equal(enable.body.codeText, 'NVCONTAINER_UNAVAILABLE');

        // ตัวอ่านสถานะ: ปิดอยู่ + บอกเหตุผลว่าทำไม
        const status = await adapter.dispatch('ShareServer', 'GetInstantReplayEnableStatus', null, legacy.port);
        assert.equal(status.status, 200);
        assert.deepEqual(status.body, {status: false, available: false, unavailableReason: 'NVCONTAINER_UNAVAILABLE'});

        // backend เดิมไม่อยู่ = คำสั่งล้มเหลว ไม่ตอบ true
        await legacy.stop();
        const gone = await adapter.dispatch('ShareServer', 'EnableRecord', {enable: true}, legacy.port);
        assert.equal(gone.status, 502);
        assert.equal(gone.body.codeText, 'BACKEND_UNREACHABLE');
    } finally {
        if (legacy.server.listening) await legacy.stop();
    }
});

test('adapter: คำสั่งส่งไป route จริงของ backend เดิมด้วยรูปร่างของเดิม', async () => {
    const legacy = await startLegacy();
    const adapter = createAdapter({port: legacy.port});
    try {
        assert.deepEqual(await adapter.dispatch('ShareServer', 'SetHotkeyShortcut', {hotkey: 'OpenIGO', keys: [18, 90]}, legacy.port), {status: 200, body: true});
        assert.deepEqual(await adapter.dispatch('ShareServer', 'SetMicMode', {mode: 'push-to-talk'}, legacy.port), {status: 200, body: true});
        assert.deepEqual(await adapter.dispatch('ShareServer', 'SetRecordSettings', {quality: 'High', resolution: '1080p', framerate: 60, codec: 'H264'}, legacy.port), {status: 200, body: true});
        assert.deepEqual(legacy.calls, [
            {method: 'POST', url: SP + 'Hotkey/openshare'},
            {method: 'POST', url: SP + 'Microphone'},
            {method: 'POST', url: SP + 'Record/Settings'}
        ]);
    } finally {
        await legacy.stop();
    }
});

test('adapter: method ที่ยังไม่มี handler ตอบตามชนิด ไม่ตอบ true ลอย ๆ', async () => {
    const adapter = createAdapter({port: 1});
    assert.equal((await adapter.dispatch('Nope', 'Nothing', null, 1)).status, 404);
    assert.equal((await adapter.dispatch('ShareServer', 'Nope', null, 1)).status, 404);
    assert.deepEqual(await adapter.dispatch('BackgroundAgent', 'IPC_CHECK_FOR_UPDATE', null, 1), {status: 200, body: {}});
    // ช่อง push ที่ยังไม่มี handler = ยังไม่มีเหตุการณ์แรก
    assert.deepEqual(await adapter.dispatch('ShareServer', 'RegisterGeneralNotifications', null, 1), {status: 200, body: null});
    assert.equal((await adapter.dispatch('AppDiscovery', 'InstallApp', {id: 1}, 1)).status, 501);
    assert.equal((await adapter.dispatch('AppDiscovery', 'InstallApp', {id: 1}, 1)).body.codeText, 'UNSUPPORTED_IN_NEXT');
});

test('adapter: serve shim, config และ patched bundle โดยไม่แก้ไฟล์ต้นฉบับ', async () => {
    const adapter = createAdapter();
    const front = await startFront(adapter);
    try {
        const page = await request(front.base, '/next-overlay/osc/');
        assert.equal(page.status, 200);
        const head = page.text.slice(page.text.indexOf('<head'), page.text.indexOf('<head') + 240);
        assert.match(page.text, /<link rel="stylesheet" href="\/next-overlay\/www\/assets\/obs-settings\.css">/);
        assert.doesNotMatch(page.text, /obs-settings-ui\.js/);
        assert.match(head, /\/__crimson\/config\.js/);
        assert.match(head, /\/__crimson\/crimson-shim\.js/);
        assert.doesNotMatch(fs.readFileSync(path.join(__dirname, '..', 'osc', 'index.html'), 'utf8'), /__crimson/);
        const obsStyles = await request(front.base, '/next-overlay/www/assets/obs-settings.css');
        assert.equal(obsStyles.status, 200);
        assert.match(obsStyles.text, /obs-settings\.ico/);
        assert.match(obsStyles.text, /nv-item-button\.obs-settings-entry/);
        assert.match(obsStyles.text, /obs-notifications-list/);
        assert.match(obsStyles.text, /order:\s*0/);
        assert.doesNotMatch(obsStyles.text, /border-radius|obs-connection-section|obs-connection-button/);
        assert.equal((await request(front.base, '/next-overlay/www/assets/obs-settings-ui.js')).status, 404);
        const obsIcon = await fetch(front.base + '/next-overlay/www/assets/obs-settings.ico');
        assert.equal(obsIcon.status, 200);
        assert.equal(obsIcon.headers.get('content-type'), 'image/x-icon');
        assert.deepEqual(Buffer.from(await obsIcon.arrayBuffer()),
            fs.readFileSync(path.join(__dirname, '..', 'www', 'assets', 'obs-settings.ico')));

        assert.equal((await request(front.base, '/__crimson/config.js')).text.includes('push: "poll"'), true);
        assert.match((await request(front.base, '/__crimson/crimson-shim.js')).text, /__crimsonShim/);
        assert.equal((await request(front.base, '/next-overlay/www/assets/config/config.json')).status, 200);
        const bundlePath = path.join(__dirname, '..', 'osc', 'main.497d57969ef1c036.js');
        const originalBundle = fs.readFileSync(bundlePath);
        const main = await request(front.base, '/next-overlay/osc/main.497d57969ef1c036.js');
        assert.equal(main.status, 200);
        // Unlock NVIDIA App UI surfaces while preserving GFN-only gates.
        assert.match(main.text, /webcam:!0,nvcamera:!0/);
        assert.match(main.text, /clientInput:!0,hotkey:!0/);
        assert.match(main.text, /meme:!0,trim:!0,gfnInfo:!1/);
        assert.match(main.text, /statistics:!0,gamepadOrientedMode:!1/);
        assert.match(main.text, /enableInputControl:!1,controlUGC:!1,connectionStatus:!1/);
        assert.match(main.text, /this\.oscNotificationService\.show\(E,N\.selection/);
        assert.match(main.text, /N\.arg1,void 0,N\.arg2,\{durationUnavailable:N\.durationUnavailable===!0\}/);
        assert.match(main.text, /saveStr:"obsRecordStarted",control:1001,enable:this\.initialState,controlledNotifiers:\[128\]/);
        assert.match(main.text, /saveStr:"obsRecordSaved",control:1002,enable:this\.initialState,controlledNotifiers:\[129\]/);
        assert.match(main.text, /saveStr:"obsReplayState",control:1003,enable:this\.initialState,controlledNotifiers:\[130\]/);
        assert.match(main.text, /saveStr:"obsReplaySaved",control:1004,enable:this\.initialState,controlledNotifiers:\[131\]/);
        assert.match(main.text, /saveStr:"obsBroadcastState",control:1005,enable:this\.initialState,controlledNotifiers:\[132\]/);
        assert.match(main.text, /header:"OBS notifications"/);
        assert.match(main.text, /control:1001,text:"settings\.MRStatus"/);
        assert.match(main.text, /control:1002,text:"notification\.ManualRecordStopped"/);
        assert.match(main.text, /control:1003,text:"settings\.IRStatus"/);
        assert.match(main.text, /control:1004,text:"notification\.InstantReplaySaved"/);
        assert.match(main.text, /control:1005,text:"settings\.BCStatus"/);
        assert.match(main.text, /path:"obs",component:\(\(\)=>\{function obsRows\(rn,Di\).*?class rn extends yo/);
        assert.match(main.text, /selectors:\[\["igo-obs-settings"\]\]/);
        assert.match(main.text, /j41\(10,"nv-item-button",24\)/);
        assert.match(main.text, /\["svgIcon","record","titleString","OBS Settings","subTitle","Manage OBS notifications","chevron","true","class","obs-settings-entry"\]/);
        assert.match(main.text, /obsSettingsClicked\(\)\{this\.navigationService\.navigate\(\["\.\.\/settings\/obs"\],\{relativeTo:this\.route\.parent,skipLocationChange:!0\},f\.jby\.notifications\)/);
        assert.match(main.text, /ngOnInit\(\)\{this\.caller="\.\.\/settings\/notifications",this\.bar\("OBS Settings"\),this\.notifications=\[\{header:"OBS notifications"/);
        assert.match(main.text, /getNotificationControls\(\);this\.notifications\.forEach\(row=>\{if\(row\.control\)/);
        assert.match(main.text, /function obsRows\(rn,Di\)/);
        assert.match(main.text, /DNE\(31,obsRows,3,1,"ng-container",12\)/);
        const regularNotificationRows = main.text.slice(
            main.text.indexOf('this.notifications=[{header:"commonLabels.General"'),
            main.text.indexOf('path:"obs",component:'));
        assert.doesNotMatch(regularNotificationRows, /header:"OBS notifications"/);
        const obsRouteStart = main.text.indexOf('path:"obs",component:');
        const obsRouteEnd = main.text.indexOf('path:"shortcuts"', obsRouteStart);
        const obsRoute = main.text.slice(obsRouteStart, obsRouteEnd);
        assert.match(obsRoute, /data:\{level:3\}/);
        assert.match(obsRoute, /i\.nrm\(32,"nv-divider",13\)/);
        assert.doesNotMatch(obsRoute, /settings\.NotificationsDisable/);
        assert.match(main.text, /\/OBS\/v\.1\.0\/settings/);
        assert.match(main.text, /\/OBS\/v\.1\.0\/status/);
        assert.match(main.text, /\/OBS\/v\.1\.0\/test/);
        assert.match(main.text, /Host \/ IP address/);
        assert.match(main.text, /class","toggle-height"/);
        assert.match(main.text, /"font-color-primary","font-body1"/);
        assert.match(main.text, /1,"settings-padding",3,"ngModelChange"/);
        assert.match(main.text, /WebSocket password/);
        assert.match(main.text, /Connection status/);
        assert.match(main.text, /inputType:"inputType"/);
        assert.match(main.text, /inputType\|\|"text"/);
        assert.match(main.text, /"inputType","password"/);
        assert.match(main.text, /"width:100%;min-width:0;box-sizing:border-box"/);
        assert.match(main.text, /super\.bar\("settings\.Notifications"\)/);
        assert.match(main.text, /NvItemButton:\(\)=>L/);
        assert.match(main.text, /dependencies:\[s\(43822\)\.NvItemButton,s\(21254\)\.Q,/);
        assert.ok(main.text.indexOf('DNE(6,Pi,4,3,"ng-container",5)') <
            main.text.indexOf('j41(10,"nv-item-button",24)'),
            'OBS Settings entry should follow the Notifications list');
        assert.doesNotMatch(main.text, /__nextOverlayObsSettings|obs-settings-ui\.js/);
        assert.match(main.text, /ae\.selection>=128&&ae\.selection<=132/);
        assert.match(main.text, /ae\.alternateNotificationData&&ae\.alternateNotificationData\.durationUnavailable===!0/);
        assert.doesNotThrow(() => new vm.Script(main.text));
        assert.deepEqual(fs.readFileSync(bundlePath), originalBundle);
        const unknownMain = await request(front.base, '/next-overlay/osc/main.unverified.js');
        assert.equal(unknownMain.status, 503);
        assert.equal(unknownMain.json.codeText, 'OBS_NOTIFIER_PATCH_UNSUPPORTED');
        for (const route of ['/next-overlay/osc/../shims/crimson-shim.js', '/next-overlay/osc/%2e%2e/shims/crimson-shim.js', '/next-overlay/osc/nope.js']) {
            assert.notEqual((await request(front.base, route)).status, 200, route);
        }
        // path อื่นส่งต่อให้ route ของ backend เดิม
        assert.equal((await request(front.base, '/ShadowPlay/v.1.0/Hotkey/screenshot')).json.message, 'fell through');
    } finally {
        await front.stop();
    }
});

test('adapter: push ของ backend เดิมไปถึง long-poll ของ UI ใหม่ และ emit อื่นยังผ่าน', async () => {
    const delivered = [];
    const io = {sockets: {emit: (...args) => delivered.push(args)}};
    const mounted = require('../../Backend/NEXT Overlay Adapter').mount({use: fn => fn}, io, {pollTimeoutMs: 2000});
    const adapter = mounted.adapter;
    const front = await startFront(adapter);
    try {
        const poll = request(front.base, '/__crimson/events?since=0', {headers: {'X-Crimson-Wait': '1'}});
        await new Promise(resolve => setTimeout(resolve, 50));
        io.sockets.emit('/ShadowPlay/v.1.0/WindowState', {windowMsg: 'overlayToggle'});
        io.sockets.emit('something-else', 1);
        const events = (await poll).json;
        assert.deepEqual(events.map(event => [event.module, event.method, JSON.parse(event.text)]),
            [['ShareServer', 'RegisterWindowStateChangeNotifications', {windowMsg: 'overlayToggle'}]]);
        assert.equal(delivered.length, 2);
        assert.equal(LEGACY_PUSH['/ShadowPlay/v.1.0/WindowState'][0], 'ShareServer');

        // since เกินเลขปัจจุบัน = คิวเริ่มใหม่ ตอบทุกเหตุการณ์ + header บอก shim
        const reset = await request(front.base, '/__crimson/events?since=999');
        assert.equal(reset.reset, '1');
        assert.equal(reset.json.length, 1);

        mounted.close();
        io.sockets.emit('/ShadowPlay/v.1.0/WindowState', {windowMsg: 'dismiss'});
        assert.equal(adapter.bus.seq, 1);
    } finally {
        await front.stop();
    }
});

test('adapter: unsupported NEXT Overlay bundle fails closed instead of serving unpatched JS', async () => {
    const root = fs.mkdtempSync(path.join(os.tmpdir(), 'next-overlay-obs-notifier-'));
    const oscRoot = path.join(root, 'osc');
    const bundlePath = path.join(oscRoot, 'main.497d57969ef1c036.js');
    fs.mkdirSync(oscRoot);
    fs.writeFileSync(bundlePath, 'not the verified bundle');
    const adapter = createAdapter({root: root});
    const front = await startFront(adapter);
    try {
        const response = await request(front.base, '/next-overlay/osc/main.497d57969ef1c036.js');
        assert.equal(response.status, 503);
        assert.equal(response.json.codeText, 'OBS_NOTIFIER_PATCH_UNSUPPORTED');
    } finally {
        await front.stop();
        fs.unlinkSync(bundlePath);
        fs.rmdirSync(oscRoot);
        fs.rmdirSync(root);
    }
});

test('adapter: OBS selections reach NEXT general notifications with bounded replay duration data', async () => {
    const delivered = [];
    const io = {sockets: {emit: (...args) => delivered.push(args)}};
    const mounted = require('../../Backend/NEXT Overlay Adapter').mount({use: fn => fn}, io);
    const front = await startFront(mounted.adapter);
    try {
        io.sockets.emit('/Duluka/v1/OBSNotification', {selection: 'RECORD_STARTED', eventId: 'discarded'});
        io.sockets.emit('/Duluka/v1/OBSNotification', {selection: 'CAPTURE_STARTED'});
        io.sockets.emit('/Duluka/v1/OBSNotification', {selection: 'INSTANT_REPLAY_SAVED', arg1: 2, arg2: 5});
        io.sockets.emit('/Duluka/v1/OBSNotification', {selection: 'INSTANT_REPLAY_SAVED', arg1: -1, arg2: 60});
        io.sockets.emit('/Duluka/v1/OBSNotification', {selection: 'INSTANT_REPLAY_SAVED', arg1: 35791394, arg2: 8});

        const events = (await request(front.base, '/__crimson/events?since=0')).json;
        assert.deepEqual(events.map(event => JSON.parse(event.text)), [
            {obsNotification: {selection: 'RECORD_STARTED'}},
            {obsNotification: {selection: 'INSTANT_REPLAY_SAVED', durationUnavailable: false, arg1: 2, arg2: 5}},
            {obsNotification: {selection: 'INSTANT_REPLAY_SAVED', durationUnavailable: true}},
            {obsNotification: {selection: 'INSTANT_REPLAY_SAVED', durationUnavailable: true}}
        ]);
        assert.equal(delivered.length, 5);
        assert.equal(mounted.bus.seq, 4);
        assert.equal(LEGACY_PUSH['/Duluka/v1/OBSNotification'][1], 'RegisterGeneralNotifications');
    } finally {
        mounted.close();
        await front.stop();
    }
});

test('adapter: IPC ผ่าน HTTP ตามที่ shim ส่ง', async () => {
    const legacy = await startLegacy();
    const adapter = createAdapter({port: legacy.port, pollTimeoutMs: 100});
    const front = await startFront(adapter);
    try {
        const hotkey = await post(front.base, '/__crimson/ShareServer/GetHotkeyShortcut', {hotkey: 'Screenshot'});
        assert.deepEqual(hotkey.json, {keys: [18, 112]});
        assert.equal((await request(front.base, '/__crimson/ShareServer/GetHotkeyShortcut')).status, 405);
        const registration = await post(front.base, '/__crimson/ShareServer/RegisterGeneralNotifications', null, {'X-Crimson-Persistent': '1'});
        assert.equal(registration.text, 'null');
        assert.equal((await post(front.base, '/__crimson/Unknown/Method', {})).status, 404);
    } finally {
        await front.stop();
        await legacy.stop();
    }
});

test('Desktop process info uses the no-game CMS id rather than an undefined id', async () => {
    const adapter = createAdapter({});
    const reply = await adapter.dispatch('ShareServer', 'GetCaptureProcessInfo', {appType: 'last-proc'});
    assert.equal(reply.status, 200);
    assert.equal(reply.body.pid, 0);
    assert.equal(reply.body.cmsId, 0);
    assert.equal(reply.body.cmsId.toString(), '0');
    assert.equal(reply.body.shortName, '');
});