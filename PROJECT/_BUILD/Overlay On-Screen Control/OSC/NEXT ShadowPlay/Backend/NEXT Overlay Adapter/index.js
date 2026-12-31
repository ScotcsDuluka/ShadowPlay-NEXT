'use strict';
/*
 * Backend ของ NEXT Overlay — adapter ระหว่าง UI ใหม่ (NVIDIA App overlay) กับ backend เดิมของ ShadowPlay NEXT
 *
 * หน้า UI คุยผ่าน crimson-shim.js:
 *   GET  /__crimson/config.js                       ตั้ง window.__CRIMSON_CONFIG__
 *   GET  /__crimson/crimson-shim.js                 shim จริง (NEXT Overlay\shims)
 *   POST /__crimson/<Module>/<Method>               IPC method → handler → route จริงของ backend เดิม
 *   GET  /__crimson/events?since=N                  long-poll ของเหตุการณ์ persistent (header X-Crimson-Wait: 1)
 *   GET  /next-overlay/osc/..., /next-overlay/www/...   bundle และ config ของโปรเจกต์นี้
 *
 * mount(app, io) ถูกเรียกบรรทัดเดียวจาก NEXT ShadowPlay\index.js — โค้ดทั้งหมดอยู่ในโปรเจกต์นี้
 * syntax ต้องรันบน NvNode (Node 11): ห้าม ?. และ ??
 */
const fs = require('fs');
const path = require('path');
const catalog = require('./catalog-data');
const errors = require('./errors');
const httpUtil = require('./http-util');
const createLegacyClient = require('./legacy-client');
const createEventBus = require('./event-bus');
const buildHandlers = require('./handlers');
const featureSupportPatch = require('./feature-support-patch');

const DEFAULT_CONFIG_JS = 'window.__CRIMSON_CONFIG__ = {endpoint: "/__crimson", push: "poll"};\n';
const IPC_ROUTE = /^\/__crimson\/([A-Za-z0-9_]+)\/([A-Za-z0-9_]+)$/;
const OSC_BASE = '/next-overlay/osc';
const WWW_BASE = '/next-overlay/www';
const FEATURE_SUPPORT_MAIN_FILE = 'main.497d57969ef1c036.js';
// ชื่อ method ที่เป็นคำสั่งเปลี่ยนค่า (ยังไม่มี handler = ไม่มีใน backend เดิม ตอบ 501 ไม่ตอบ true)
const ACTION_LIKE = /^(Set|Enable|Disable|Start|Stop|Save|Toggle|Remove|Delete|Write|Launch|Install|Uninstall|Cancel|Send|Reset|Restore|Copy|Move|RiseRegister|Authorize|Add|Update|Migrate|Mark)/;

// push ของ backend เดิม (socket.io) → ช่อง persistent ของ UI ใหม่
const LEGACY_PUSH = {
    '/ShadowPlay/v.1.0/WindowState': ['ShareServer', 'RegisterWindowStateChangeNotifications'],
    '/ShadowPlay/v.1.0/Hotkey': ['ShareServer', 'RegisterHotkeyNotifications'],
    '/ShadowPlay/v.1.0/Notification': ['ShareServer', 'RegisterGeneralNotifications'],
    '/ShadowPlay/v.1.0/DisplayOscNotification': ['ShareServer', 'RegisterGeneralNotifications'],
    '/ShadowPlay/v.1.0/InstantReplay/Enable': ['ShareServer', 'RegisterCaptureStateChangeNotifications',
        data => ({state: data && data.status ? 'Running' : 'Off'})],
    '/NvCamera/v.1.0/Notifications': ['NvCamera', 'NvCameraResponseNotification'],
    '/Settings/v.1.0/Language': ['GraphicsSetting', 'UserPreferredLanguageChangeNotification', data => ({languageCode: data && data.language})]
};

function createAdapter(options) {
    const opts = Object.assign({
        root: path.resolve(__dirname, '..', '..', 'NEXT Overlay'),
        port: null,              // พอร์ตของ backend เดิม (ถ้าไม่ระบุ ใช้พอร์ตที่คำขอเข้ามา)
        timeoutMs: 4000,
        pollTimeoutMs: 20000,
        log: function () {},
        onCall: null,
        configJs: DEFAULT_CONFIG_JS,
        extraHead: []
    }, options || {});
    const legacy = createLegacyClient({timeoutMs: opts.timeoutMs});
    const bus = createEventBus();
    const table = buildHandlers();
    const shimFile = path.join(opts.root, 'shims', 'crimson-shim.js');
    const oscRoot = path.join(opts.root, 'osc');
    const wwwRoot = path.join(opts.root, 'www');
    const indexFile = path.join(oscRoot, 'index.html');
    const headScripts = ['/__crimson/config.js', '/__crimson/crimson-shim.js', '/__crimson/overlay-controls.js'].concat(opts.extraHead);
    const unknown = {};

    // method ที่ไม่อยู่ใน catalog ของ UI → 404; อยู่แต่ยังไม่มี handler: getter ตอบ {} คำสั่งตอบ 501
    function dispatch(module, method, payload, port) {
        const methods = catalog.ipc[module];
        if (!methods || !Object.prototype.hasOwnProperty.call(methods, method)) {
            return Promise.resolve({status: 404, body: {message: 'unknown method ' + module + '.' + method}});
        }
        const handler = table[module] && table[module][method];
        // ช่อง push ที่ยังไม่มี handler = ยังไม่มีเหตุการณ์แรก (ห้ามตอบ 501 เพราะชื่อขึ้นต้นเหมือนคำสั่ง เช่น RiseUpdatesNotifications)
        if (!handler || methods[method]) {
            if (!handler) {
                const key = module + '.' + method;
                unknown[key] = (unknown[key] || 0) + 1;
                if (!methods[method] && ACTION_LIKE.test(method)) {
                    return Promise.resolve({status: 501, body: {codeText: 'UNSUPPORTED_IN_NEXT', message: key}});
                }
            }
            return Promise.resolve({status: 200, body: methods[method] ? null : {}});
        }
        return handler(payload === undefined ? null : payload, {legacy: legacy, port: port}).then(
            result => ({status: 200, body: result === undefined ? true : result}),
            err => {
                if (err instanceof errors) return {status: err.status, body: {codeText: err.codeText, message: err.detail || err.codeText}};
                opts.log('handler error ' + module + '.' + method + ': ' + (err && err.stack || err));
                return {status: 500, body: {codeText: 'ADAPTER_ERROR', message: String(err && err.message || err)}};
            });
    }

    function record(entry) {
        if (typeof opts.onCall === 'function') {
            try {
                opts.onCall(entry);
            } catch (e) {
                // ตัวบันทึกของ harness ล้มพลาดไม่ใช่ข้อผิดพลาดของ adapter
            }
        }
    }

    function serveIndex(res) {
        let html;
        try {
            html = fs.readFileSync(indexFile, 'utf8');
        } catch (e) {
            return httpUtil.sendJson(res, 500, {message: 'NEXT Overlay bundle ไม่อยู่ที่ ' + indexFile});
        }
        httpUtil.sendText(res, 200, httpUtil.injectHead(html, headScripts), httpUtil.MIME['.html']);
    }

    // connect/express middleware: จัดการเฉพาะ path ของตัวเอง ที่เหลือส่งต่อให้ route อื่นของ backend เดิม
    async function handle(req, res, next) {
        const url = new URL(req.url, 'http://127.0.0.1');
        const route = url.pathname;
        const port = opts.port || req.socket.localPort;

        if (route === '/__crimson/config.js') return httpUtil.sendText(res, 200, opts.configJs, httpUtil.MIME['.js']);
        if (route === '/__crimson/crimson-shim.js') return httpUtil.serveStatic(res, path.dirname(shimFile), shimFile);
        if (route === '/__crimson/overlay-controls.js') return httpUtil.serveStatic(res, path.dirname(shimFile), path.join(path.dirname(shimFile), 'overlay-controls.js'));
        if (route === '/__crimson/events') {
            const wait = req.headers['x-crimson-wait'] === '1' ? opts.pollTimeoutMs : 0;
            const result = await bus.poll(url.searchParams.get('since'), wait);
            if (result.reset) res.setHeader('X-Crimson-Reset', '1');
            return httpUtil.sendJson(res, 200, result.events);
        }
        const ipc = IPC_ROUTE.exec(route);
        if (ipc) {
            if (req.method !== 'POST') return httpUtil.sendJson(res, 405, {message: 'POST only'});
            const payload = await httpUtil.readJsonBody(req);
            const persistent = req.headers['x-crimson-persistent'] === '1';
            record({kind: 'ipc', module: ipc[1], method: ipc[2], persistent: persistent, payload: payload});
            const reply = await dispatch(ipc[1], ipc[2], payload, port);
            return httpUtil.sendJson(res, reply.status, reply.body);
        }
        if (route.startsWith('/__crimson')) return httpUtil.sendJson(res, 404, {message: 'unknown adapter route'});

        if (route === OSC_BASE || route === OSC_BASE + '/' || route === OSC_BASE + '/index.html') return serveIndex(res);
        if (route.startsWith(OSC_BASE + '/')) {
            const relativeAsset = decodeURIComponent(route.slice(OSC_BASE.length + 1));
            const assetName = path.basename(relativeAsset);
            if (path.dirname(relativeAsset) === '.' && /^main\..+\.js$/.test(assetName)) {
                if (assetName !== FEATURE_SUPPORT_MAIN_FILE) {
                    return httpUtil.sendJson(res, 503, {
                        codeText: 'FEATURE_SUPPORT_PATCH_UNSUPPORTED',
                        message: 'This NEXT Overlay main bundle has not been verified for the feature-support patch'
                    });
                }

                const mainBundlePath = path.join(oscRoot, FEATURE_SUPPORT_MAIN_FILE);
                if (fs.existsSync(mainBundlePath)) {
                    let patchedBundle;
                    try {
                        patchedBundle = featureSupportPatch.patchMainBundle(fs.readFileSync(mainBundlePath));
                    } catch (error) {
                        if (error.code !== 'FEATURE_SUPPORT_BUNDLE_UNSUPPORTED' &&
                            error.code !== 'FEATURE_SUPPORT_PATCH_ANCHOR_MISMATCH') {
                            throw error;
                        }
                        opts.log('Feature-support patch unavailable: ' + error.message);
                        return httpUtil.sendJson(res, 503, {
                            codeText: 'FEATURE_SUPPORT_PATCH_UNSUPPORTED',
                            message: error.message
                        });
                    }
                    return httpUtil.sendText(res, 200, patchedBundle.toString('utf8'), httpUtil.MIME['.js']);
                }
            }
            return httpUtil.serveStatic(res, oscRoot, path.resolve(oscRoot, '.' + decodeURIComponent(route.slice(OSC_BASE.length))));
        }
        if (route === WWW_BASE || route.startsWith(WWW_BASE + '/')) {
            return httpUtil.serveStatic(res, wwwRoot, path.resolve(wwwRoot, '.' + decodeURIComponent(route.slice(WWW_BASE.length)) + (route === WWW_BASE ? '/' : '')));
        }
        if (typeof next === 'function') next();
    }

    handle.dispatch = dispatch;
    handle.bus = bus;
    handle.unknown = unknown;
    return handle;
}

// ดัก push ของ backend เดิม (io.sockets.emit ของ namespace "/") แล้วส่งเข้าคิวของ UI ใหม่ด้วย
function tapIo(io, bus, log) {
    const namespace = io.sockets || io;
    const original = namespace.emit;
    function tapped(name) {
        const args = Array.prototype.slice.call(arguments, 1);
        const map = typeof name === 'string' && LEGACY_PUSH[name];
        if (map) {
            try {
                bus.push(map[0], map[1], map[2] ? map[2](args[0]) : args[0]);
            } catch (e) {
                log('push tap error ' + name + ': ' + (e && e.message));
            }
        }
        return original.apply(namespace, arguments);
    }
    namespace.emit = tapped;
    return function untap() {
        if (namespace.emit === tapped) namespace.emit = original;
    };
}

// express 4 ไม่รู้จัก promise ที่ reject — จับเอง ไม่ปล่อยให้คำขอค้าง
function mount(app, io, options) {
    const adapter = createAdapter(options);
    const log = options && options.log || function () {};
    app.use(function (req, res, next) {
        adapter(req, res, next).catch(err => {
            log('request error ' + req.url + ': ' + (err && err.message || err));
            if (!res.headersSent) httpUtil.sendJson(res, 400, {codeText: 'BAD_REQUEST', message: String(err && err.message || err)});
            else res.destroy();
        });
    });
    const untap = io ? tapIo(io, adapter.bus, options && options.log || function () {}) : function () {};
    return {adapter: adapter, bus: adapter.bus, unknown: adapter.unknown, close: untap};
}

module.exports = {mount: mount, createAdapter: createAdapter, LEGACY_PUSH: LEGACY_PUSH};
