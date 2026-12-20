/*
 * crimson-shim.js — สะพานระหว่าง UI ใหม่ (NEXT Overlay bundle) กับ backend ของ NEXT Overlay
 *
 * UI ใหม่เรียก window.cefQuery({request, persistent, onSuccess, onFailure}) โดย request เป็น
 * JSON {command, system, module, method, payload}
 *   - command = QUERY_IPC_EXTENSION_MESSAGE → ส่งต่อไปยัง <endpoint>/<module>/<method> (adapter)
 *   - คำสั่งอื่น (QUERY_WIN_OPEN_OSC, QUERY_OSC_SET_DISPLAY_RECTS, …) เป็นงานของ host
 *     → ส่งให้ cefQuery ของ CEF ถ้าไม่มี (harness) ให้ตอบด้วย mock ของ host
 *
 * ไม่มีการแก้ไฟล์ใน bundle — สคริปต์นี้ถูกฉีดเป็นสคริปต์แรกของ <head> และต้องมาก่อนสคริปต์ของหน้า
 *
 * การตั้งค่าผ่าน window.__CRIMSON_CONFIG__
 *   endpoint   ฐาน URL ของ adapter (ค่าตั้งต้น /__crimson)
 *   push       'poll' = ดึงเหตุการณ์ของ persistent query จาก <endpoint>/events, ค่าอื่น = ปิด
 *   hostLog    true = ส่งคำสั่ง host ที่ตอบด้วย mock ไปที่ <endpoint>/host-log (harness)
 *   host mock  window.__CRIMSON_HOST_MOCK__ = {<command>: คำตอบ หรือ function (cmd, opts)} (harness)
 *
 * IPC call แบบ persistent ส่ง header X-Crimson-Persistent: 1 ไปกับคำขอด้วย
 * Syntax เป็นแบบเดิม (ไม่มี arrow function / optional chaining) เพื่อโหลดใน vm ของเทสต์ได้ทุกรุ่น
 */
(function (global) {
'use strict';
if (global.__crimsonShim) return;

var cfg = global.__CRIMSON_CONFIG__ || {};
var endpoint = cfg.endpoint || '/__crimson';
var IPC_COMMAND = 'QUERY_IPC_EXTENSION_MESSAGE';
var nativeCefQuery = typeof global.__nativecefQuery === 'function' ? global.__nativecefQuery : (typeof global.cefQuery === 'function' ? global.cefQuery : null);
var nativeCefQueryCancel = typeof global.__nativecefQueryCancel === 'function' ? global.__nativecefQueryCancel : (typeof global.cefQueryCancel === 'function' ? global.cefQueryCancel : null);

var registrations = {};      // id -> persistent query ที่รอ push
var nextId = 0;
var lastEventId = 0;
var polling = false;
var pendingPageAction = null;
var deliveredPageAction = null;

function post(pathName, body, persistent) {
    var headers = {'Content-Type': 'application/json'};
    if (persistent) headers['X-Crimson-Persistent'] = '1';
    return fetch(endpoint + pathName, {
        method: 'POST',
        headers: headers,
        body: JSON.stringify(body === undefined ? null : body)
    }).then(function (res) {
        return res.text().then(function (text) {
            return {status: res.status, text: text};
        });
    });
}

function fail(opts, code, message) {
    if (opts && typeof opts.onFailure === 'function') opts.onFailure(code, message);
}

function succeed(opts, text) {
    if (opts && typeof opts.onSuccess === 'function') opts.onSuccess(text);
}

function hasRegistrations() {
    return Object.keys(registrations).length > 0;
}

// คำตอบของ persistent query = เหตุการณ์ 1 ครั้ง callback เดิมถูกเรียกซ้ำต่อเหตุการณ์
function emit(registration, text) {
    try {
        succeed(registration, text);
    } catch (e) {
        // ข้อผิดพลาดในหน้าเว็บไม่ใช่ของ shim
    }
}

function deliver(ev) {
    if (typeof ev.id === 'number' && ev.id > lastEventId) lastEventId = ev.id;
    Object.keys(registrations).forEach(function (id) {
        var r = registrations[id];
        if (r && r.module === ev.module && r.method === ev.method) emit(r, ev.text);
    });
}

function delay(ms) {
    return new Promise(function (resolve) { setTimeout(resolve, ms); });
}

function pollLoop() {
    if (!hasRegistrations()) {
        polling = false;
        return;
    }
    // header นี้บอกให้ server ถือคำขอไว้จนมีเหตุการณ์ (long-poll) ไม่ใช่ตอบว่างทันที
    fetch(endpoint + '/events?since=' + lastEventId, {headers: {'X-Crimson-Wait': '1'}})
        .then(function (res) {
            // คิวของ server เริ่มนับใหม่ (backend รีสตาร์ต) — เลข id เดิมใช้ไม่ได้ รับเหตุการณ์ทั้งหมดที่มี
            if (res.headers.get('x-crimson-reset') === '1') lastEventId = 0;
            return res.json();
        })
        .then(function (events) {
            if (Array.isArray(events)) events.forEach(deliver);
        })
        .catch(function () { return delay(2000); })
        .then(pollLoop);
}

function ensurePolling() {
    if (polling || cfg.push !== 'poll') return;
    polling = true;
    pollLoop();
}

function register(module, method, onSuccess) {
    var id = ++nextId;
    registrations[id] = {module: module, method: method, onSuccess: onSuccess};
    ensurePolling();
    if (isWindowStateRegistration(registrations[id])) setTimeout(flushPageAction, 0);
    return id;
}

function sendIpc(cmd, opts) {
    var persistent = opts.persistent === true;
    var id = persistent ? register(cmd.module, cmd.method, opts.onSuccess) : ++nextId;
    post('/' + encodeURIComponent(cmd.module) + '/' + encodeURIComponent(cmd.method), cmd.payload, persistent)
        .then(function (res) {
            // ถูกยกเลิกระหว่างรอคำตอบ
            if (persistent && !registrations[id]) return;
            if (res.status < 200 || res.status >= 300) {
                if (persistent) delete registrations[id];
                fail(opts, res.status, 'HTTP ' + res.status + ': ' + res.text);
                return;
            }
            if (!persistent) {
                succeed(opts, res.text);
                return;
            }
            // adapter ตอบ null = ยังไม่มีเหตุการณ์แรก คำตอบอื่นคือเหตุการณ์แรก
            if (res.text && res.text !== 'null') emit(registrations[id], res.text);
        })
        .catch(function (err) {
            if (persistent) delete registrations[id];
            fail(opts, -1, 'CRIMSON_TRANSPORT: ' + err);
        });
    return id;
}

// harness เท่านั้น: ไม่มี CEF จึงตอบคำสั่ง host เอง แล้วบันทึกว่าหน้าส่งอะไรมา
var HOST_DEFAULTS = {
    QUERY_WIN_OPEN_OSC: 'true',
    QUERY_WIN_CLOSE_OSC: 'true',
    QUERY_OSC_DISPLAY_IS_DESKTOP_MODE: 'true',
    QUERY_FULLSCREEN_STATE: 'false'
};

function hostMock(cmd, opts) {
    var persistent = opts.persistent === true;
    // ให้ harness ส่งเหตุการณ์เข้า callback ของคำสั่ง host แบบ persistent ได้เหมือน IPC
    var id = (persistent && typeof cmd.module === 'string' && typeof cmd.method === 'string')
        ? register(cmd.module, cmd.method, opts.onSuccess)
        : ++nextId;
    if (cfg.hostLog) {
        try {
            fetch(endpoint + '/host-log', {
                method: 'POST',
                headers: {'Content-Type': 'application/json'},
                body: JSON.stringify({command: cmd.command, persistent: persistent, request: cmd})
            });
        } catch (e) {
            // การบันทึกไม่จำเป็นต่อการทำงาน
        }
    }
    var custom = (global.__CRIMSON_HOST_MOCK__ || {})[cmd.command];
    if (typeof custom === 'function') {
        custom(cmd, opts);
        return id;
    }
    // host จริงถือ callback ของ persistent query ไว้ ไม่มี mock = ค้างไว้เช่นกัน
    if (persistent) return id;
    var text = Object.prototype.hasOwnProperty.call(HOST_DEFAULTS, cmd.command)
        ? HOST_DEFAULTS[cmd.command]
        : (custom === undefined ? '{}' : JSON.stringify(custom));
    succeed(opts, text);
    return id;
}

global.cefQuery = function (opts) {
    var cmd = null;
    try {
        cmd = JSON.parse(opts && opts.request);
    } catch (e) {
        cmd = null;
    }
    if (!cmd || typeof cmd.command !== 'string') {
        fail(opts, -1, 'CRIMSON_BAD_REQUEST');
        return 0;
    }
    if (cmd.command === IPC_COMMAND && typeof cmd.module === 'string' && typeof cmd.method === 'string') {
        return sendIpc(cmd, opts || {});
    }
    if (nativeCefQuery) return nativeCefQuery(opts);
    return hostMock(cmd, opts || {});
};

global.cefQueryCancel = function (id) {
    if (registrations[id]) {
        delete registrations[id];
        return;
    }
    if (nativeCefQueryCancel) nativeCefQueryCancel(id);
};

global.__crimsonShim = {deliver: deliver};

// host (NEXT OSC128) สั่งเปิด/ปิด overlay โดยตรง — ส่งเป็น push ช่องเดียวกับที่ Alt+Z ใช้
function isWindowStateRegistration(r) {
    return r && r.module === 'ShareServer' &&
        r.method === 'RegisterWindowStateChangeNotifications' &&
        typeof r.onSuccess === 'function';
}

function flushPageAction() {
    if (pendingPageAction === null) return;
    var listeners = Object.keys(registrations).map(function (id) {
        return registrations[id];
    }).filter(isWindowStateRegistration);
    if (!listeners.length) return;
    var action = pendingPageAction;
    pendingPageAction = null;
    if (action === deliveredPageAction) return;
    deliveredPageAction = action;
    var text = JSON.stringify({windowMsg: action === 'close' ? 'dismiss' : 'overlayToggle'});
    listeners.forEach(function (r) { emit(r, text); });
}

global.__crimsonShim.pageAction = function (action) {
    if (action !== 'open' && action !== 'close') return;
    // Store only the newest intent while Angular initializes the listener.
    pendingPageAction = action;
    flushPageAction();
};

})(typeof window !== 'undefined' ? window : globalThis);
