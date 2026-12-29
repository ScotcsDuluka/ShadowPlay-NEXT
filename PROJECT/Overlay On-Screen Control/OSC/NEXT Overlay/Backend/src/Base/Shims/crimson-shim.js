/*
 * crimson-shim.js — สะพานระหว่าง UI ใหม่ (NEXT Overlay bundle) กับ backend ของ NEXT Overlay
 *
 * UI ใหม่เรียก window.cefQuery({request, persistent, onSuccess, onFailure}) โดย request เป็น
 * JSON {command, system, module, method, payload}
 *   - command = QUERY_IPC_EXTENSION_MESSAGE → ส่งต่อไปยัง NEXT Helper ที่ <endpoint>/<module>/<method>
 *   - คำสั่งอื่น (QUERY_WIN_OPEN_OSC, QUERY_OSC_SET_DISPLAY_RECTS, …) เป็นงานของ host
 *     → ส่งให้ cefQuery ของ CEF ถ้าไม่มี (harness) ให้ตอบด้วย mock ของ host
 *
 * ไม่มีการแก้ไฟล์ใน bundle — สคริปต์นี้ถูกฉีดเป็นสคริปต์แรกของ <head> และต้องมาก่อนสคริปต์ของหน้า
 *
 * การตั้งค่าผ่าน window.__CRIMSON_CONFIG__
 *   endpoint   ฐาน URL ของ NEXT Helper HTTP bridge (ค่าตั้งต้น /__crimson)
 *   push       'poll' = ดึงเหตุการณ์ persistent query จาก Helper /events ที่ proxy ไป NEXT Backend, ค่าอื่น = ปิด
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
var lastEventId = 0; var eventBaselineReady = false;
var polling = false;
var captureResync = false;
var pollRetryMs = 150;
var pendingPageAction = null;
var deliveredPageAction = null;
var pageOpenState = false;
var latestLanguage = null;
var latestTheme = null;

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

function isLanguageRegistration(r) {
    return r && r.module === 'GraphicsSetting' && r.method === 'UserPreferredLanguageChangeNotification';
}
function rememberLanguage(text) {
    var value;
    try { value = JSON.parse(text); } catch (_) { return null; }
    if (!value || !/^[a-z]{2}-[A-Z]{2}$/.test(value.languageCode) || !Number.isSafeInteger(value.revision) || value.revision < 0) return null;
    if (!latestLanguage || value.revision > latestLanguage.revision) latestLanguage = value;
    return latestLanguage;
}
function emitLatestLanguage(registration) {
    if (!registration.languageReady || !latestLanguage || registration.languageRevision >= latestLanguage.revision) return;
    registration.languageRevision = latestLanguage.revision;
    emit(registration, JSON.stringify(latestLanguage));
}
function isThemeRegistration(r) {
    return r && r.module === 'NvKVStorage' && r.method === 'Notification';
}
function newerTheme(a,b) {
    return !b || a.revision > b.revision || (a.revision === b.revision && a.themeSeq > b.themeSeq);
}
function rememberTheme(text) {
    var value;
    try { value = JSON.parse(text); } catch (_) { return null; }
    if (!value || value.key !== 'userThemePreference' || ['dark','light','system'].indexOf(value.value)<0 ||
        (value.effectiveTheme!==null && ['dark','light'].indexOf(value.effectiveTheme)<0) ||
        !Number.isSafeInteger(value.revision) || value.revision<0 || !Number.isSafeInteger(value.themeSeq) || value.themeSeq<0) return null;
    if (newerTheme(value,latestTheme)) latestTheme=value;
    return latestTheme;
}
function emitLatestTheme(registration) {
    if (!registration.themeReady || !latestTheme || !newerTheme(latestTheme,registration.lastTheme)) return;
    registration.lastTheme=latestTheme;
    emit(registration,JSON.stringify(latestTheme));
}
function resetThemeSnapshot() {
    latestTheme=null;
    Object.keys(registrations).forEach(function(id){
        var r=registrations[id];if(!isThemeRegistration(r))return;
        r.themeReady=false;r.lastTheme=null;
        post('/NvKVStorage/Notification',null,true).then(function(res){
            if(registrations[id]!==r)return;
            if(res.status>=200&&res.status<300)rememberTheme(res.text);
            r.themeReady=true;emitLatestTheme(r);
        }).catch(function(){if(registrations[id]===r)r.themeReady=true;});
    });
}
function deliver(ev) {
    if (typeof ev.id === 'number') {
        if (ev.id <= lastEventId) return;
        lastEventId = ev.id;
    }
    if (ev.module==='NvKVStorage' && ev.method==='Notification' && rememberTheme(ev.text)) {
        Object.keys(registrations).forEach(function(id){var r=registrations[id];if(isThemeRegistration(r))emitLatestTheme(r);});
        return;
    }
    if (ev.module === 'GraphicsSetting' && ev.method === 'UserPreferredLanguageChangeNotification') {
        if (rememberLanguage(ev.text)) Object.keys(registrations).forEach(function(id) {
            var r = registrations[id]; if (isLanguageRegistration(r)) emitLatestLanguage(r);
        });
        return;
    }
    if (ev.module === 'ShareServer' && ev.method === 'RegisterWindowStateChangeNotifications') {
        try {
            var msg = JSON.parse(ev.text);
            if (msg.windowMsg === 'cancelPanel' && msg.open === false) {
                // Pending specialist intent canceled before Host can adopt it.
                // Must emit an explicit close even when its prior state was closed.
                pendingPageAction = null;
                deliveredPageAction = 'close';
                pageOpenState = false;
                Object.keys(registrations).forEach(function(id) {
                    var r=registrations[id]; if(isWindowStateRegistration(r)) emit(r, JSON.stringify({windowMsg:'dismiss',nextIntent:'close'}));
                });
                return;
            }
            var action = null;
            if (msg.windowMsg === 'adopt' && msg.open === true) action = 'adopt';
            else if (typeof msg.open === 'boolean') action = msg.open ? 'open' : 'close';
            else if (msg.windowMsg === 'dismiss' || msg.windowMsg === 'close') action = 'close';
            else if (msg.windowMsg === 'open') action = 'open';
            else if (msg.windowMsg === 'overlayToggle') {
                var current = pendingPageAction === null ? pageOpenState : pendingPageAction === 'open';
                action = current ? 'close' : 'open';
            }
            if (action !== null) {
                // The native Host already observes authoritative Backend OpenShare
                // and emits pageAction. Mirroring this event would toggle it twice.
                // Only a browser-only UI harness needs Backend events for this gate.
                if (!nativeCefQuery) global.__crimsonShim.pageAction(action);
                return;
            }
        } catch (e) { }
    }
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
    fetch(endpoint + '/events?since=' + lastEventId, {headers: eventBaselineReady && !captureResync ? {'X-Crimson-Wait': '1'} : {}})
        .then(function (res) {
            // คิวของ server เริ่มนับใหม่ (backend รีสตาร์ต) — เลข id เดิมใช้ไม่ได้ รับเหตุการณ์ทั้งหมดที่มี
            if (res.headers.get('x-crimson-reset') === '1') { lastEventId = 0; eventBaselineReady = false; resetThemeSnapshot(); }
            if (typeof res.status === 'number' && (res.status < 200 || res.status >= 300)) {
                throw new Error('Crimson event HTTP ' + res.status);
            }
            return res.json();
        })
        .then(function (events) {
            if (!Array.isArray(events)) throw new Error('Invalid Crimson event response');
            pollRetryMs = 150;
            var newBaseline = !eventBaselineReady || captureResync;
            events.forEach(function(ev) {
                // Initial/reconnected stream is a historical snapshot, not a queue of UI actions.
                // State snapshots can initialize the UI, but stale hotkeys must never toggle
                // recording, HUD, or other controls after Host reload.
                var historicalAction = !eventBaselineReady && (
                    (ev.module === 'ShareServer' && ['RegisterHotkeyNotifications','CaptureSavedNotification','RegisterCaptureStateChangeNotifications'].includes(ev.method)) ||
                    (ev.module === 'Gallery' && ['GalleryNotifications','GalleryUpdatedNotification'].includes(ev.method)) ||
                    (ev.module === 'Duluka' && ['OBSNotification','CaptureSnapshot'].includes(ev.method)));
                if (historicalAction || (captureResync && ev.module === 'Duluka' && ev.method === 'CaptureSnapshot')) {
                    if (typeof ev.id === 'number') lastEventId = Math.max(lastEventId, ev.id);
                    return;
                }
                deliver(ev);
            });
            eventBaselineReady = true;
            captureResync = false;
            // Capture is a current-state contract. Never replay old Recording/Idle
            // transitions; request a fresh snapshot after a new event baseline.
            if (newBaseline) Object.keys(registrations).forEach(function(id) {
                var r=registrations[id];
                if (r && r.module === 'Duluka' && r.method === 'CaptureSnapshot') emit(r, JSON.stringify({resync:true}));
            });
        })
        .catch(function () {
            // A reconnect may retain the event cursor. A queued Recording
            // followed by Idle must never look like a newly observed job.
            if (!captureResync) Object.keys(registrations).forEach(function(id) {
                var r = registrations[id];
                if (r && r.module === 'Duluka' && r.method === 'CaptureSnapshot') {
                    captureResync = true;
                    emit(r, JSON.stringify({recordingKnown: false, recordingState: 'Unknown'}));
                }
            });
            var wait = pollRetryMs;
            pollRetryMs = Math.min(pollRetryMs * 2, 1000);
            return delay(wait);
        })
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
    if (isLanguageRegistration(registrations[id])) { registrations[id].languageReady = false; registrations[id].languageRevision = -1; }
    if (isThemeRegistration(registrations[id])) { registrations[id].themeReady=false; registrations[id].lastTheme=null; }
    ensurePolling();
    if (isWindowStateRegistration(registrations[id])) setTimeout(flushPageAction, 0);
    return id;
}

function sendIpc(cmd, opts) {
    var persistent = opts.persistent === true;
    // This POST acknowledges a local subscription. The Helper holds no
    // registration state and /events can recover independently.
    var capturePoll = persistent && cfg.push === 'poll' &&
        cmd.module === 'Duluka' && cmd.method === 'CaptureSnapshot';
    var id = persistent ? register(cmd.module, cmd.method, opts.onSuccess) : ++nextId;
    post('/' + encodeURIComponent(cmd.module) + '/' + encodeURIComponent(cmd.method), cmd.payload, persistent)
        .then(function (res) {
            // ถูกยกเลิกระหว่างรอคำตอบ
            if (persistent && !registrations[id]) return;
            if (res.status < 200 || res.status >= 300) {
                if (capturePoll && res.status >= 500) return;
                if (persistent) delete registrations[id];
                fail(opts, res.status, 'HTTP ' + res.status + ': ' + res.text);
                return;
            }
            if (!persistent) {
                if(cmd.module==='NvKVStorage'&&cmd.method==='Read'&&cmd.payload&&cmd.payload.key==='userThemePreference'){
                    var theme=rememberTheme(res.text);
                    if(theme){succeed(opts,JSON.stringify(theme));return;}
                }
                if (cmd.module === 'GraphicsSetting' && cmd.method === 'GetUserPreferredLanguage') {
                    var language = rememberLanguage(res.text);
                    if (language) { succeed(opts, JSON.stringify(language)); return; }
                }
                succeed(opts, res.text);
                return;
            }
            if (isThemeRegistration(registrations[id])) {
                rememberTheme(res.text);
                registrations[id].themeReady=true;
                emitLatestTheme(registrations[id]);
                return;
            }
            if (isLanguageRegistration(registrations[id])) {
                rememberLanguage(res.text);
                registrations[id].languageReady = true;
                emitLatestLanguage(registrations[id]);
                return;
            }
            // NEXT Helper ตอบ null = ยังไม่มีเหตุการณ์แรก คำตอบอื่นคือเหตุการณ์แรก
            if (res.text && res.text !== 'null') emit(registrations[id], res.text);
        })
        .catch(function (err) {
            if (capturePoll) return;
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
// One in-memory snapshot per CEF renderer. Prefetch on startup and real opens,
// no interval. Do not retain results across a profile mutation.
(function warmGameProfiles(){
    if(!nativeCefQuery || !global.fetch || !global.document) return;
    var value=null, inflight=null, epoch=0;
    function get(){return value;}
    function invalidate(){epoch++;value=null;inflight=null;}
    function remember(result){if(result&&Array.isArray(result.profiles)&&Array.isArray(result.adapters)) value=result;}
    function prepare(){
        if(inflight)return inflight;
        var generation=epoch;
        var promise=global.fetch("/Duluka/v1/gpu/manager-fresh",{headers:{"X-NEXT-Game-Profile":"1"},cache:"no-store"})
            .then(function(r){if(!r.ok)throw Error("Game Profile unavailable");return r.json();})
            .then(function(result){if(generation===epoch)remember(result);return generation===epoch?result:null;})
            .catch(function(){return null;}).finally(function(){if(inflight===promise)inflight=null;});
        inflight=promise;return promise;
    }
    global.__nextGameProfilePreview={get:get,prepare:prepare,invalidate:invalidate,remember:remember};
    prepare();
})();

// Angular nv-osd owns the aggregate visibility of Statistics, Performance,
// status indicators and any other native OSD children. Its direct root
// [hidden] is independent of the interactive route. Observe only this state,
// not frames, metrics or the entire active DOM; no interval/polling.
(function observeNativeOsd() {
    if (!nativeCefQuery || !global.document || !global.MutationObserver) return;
    var doc = global.document, root = null, container = null, last = null;
    var discovery = new global.MutationObserver(attach);
    var lifecycle = new global.MutationObserver(attach);
    var visibility = new global.MutationObserver(report);
    function report() {
        var visible = !!(container && container.isConnected && !container.hidden);
        if (visible === last) return;
        last = visible;
        try { nativeCefQuery({request:JSON.stringify({command:"QUERY_OSC_SET_OSD_VISIBLE",visible:visible}),
            onSuccess:function(){},onFailure:function(){if(last===visible)last=null;}}); }
        catch (_) { if(last===visible)last=null; }
    }
    function attach() {
        var nextRoot = doc.querySelector("nv-osd");
        var next = nextRoot && nextRoot.firstElementChild;
        if (root === nextRoot && container === next && next && next.isConnected) { report(); return; }
        visibility.disconnect(); lifecycle.disconnect(); discovery.disconnect();
        root = nextRoot; container = next;
        if (root && root.isConnected) {
            lifecycle.observe(root,{childList:true});
            if(root.parentNode) lifecycle.observe(root.parentNode,{childList:true});
            if(container) visibility.observe(container,{attributes:true,attributeFilter:["hidden"]});
        } else if(doc.documentElement) discovery.observe(doc.documentElement,{childList:true,subtree:true});
        report();
    }
    if(doc.documentElement) attach();
    else doc.addEventListener("DOMContentLoaded",attach,{once:true});
})();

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
    pageOpenState = action === 'open';
    if(pageOpenState && global.__nextGameProfilePreview) global.__nextGameProfilePreview.prepare();
    var event = {windowMsg: action === 'close' ? 'dismiss' : 'overlayToggle'}; if (cfg.nativeUiPlayground === true) event.nextIntent = action; var text = JSON.stringify(event);
    listeners.forEach(function (r) { emit(r, text); });
}

global.__crimsonShim.pageAction = function (action) {
    // Angular already opened the specialist route; acknowledge state without
    // emitting an overlayToggle (which would close it or navigate Main Menu).
    if (action === 'adopt') {
        pendingPageAction = null;
        deliveredPageAction = 'open';
        pageOpenState = true;
        if(global.__nextGameProfilePreview) global.__nextGameProfilePreview.prepare();
        return;
    }
    if (action === 'toggle') {
        var currentlyOpen = pendingPageAction === null ? pageOpenState : pendingPageAction === 'open';
        action = currentlyOpen ? 'close' : 'open';
    }
    if (action !== 'open' && action !== 'close') return;
    // Store only the newest intent while Angular initializes the listener.
    pendingPageAction = action;
    flushPageAction();
};

})(typeof window !== 'undefined' ? window : globalThis);



