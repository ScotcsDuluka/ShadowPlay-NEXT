'use strict';

// crimson-bridge.js — แปลงภาษาคำสั่งของ NVIDIA App overlay ตัวใหม่ (system "CrimsonNative")
// ให้ไปใช้ backend เดิมของโปรเจค (route-floor / DulukaCapture / NvContainer / OSC native host)
//
// หน้า UI ใหม่ยิง window.cefQuery ด้วย JSON:
//   { command: <legacyCommand>, system: "CrimsonNative", module: "...", method: "...", payload: {...} }
// และถอดคำตอบด้วย unpackReturnPayload ซึ่ง unwrap เมื่อ object มีครบ
//   { reference_uniqueid, method, payload }
// ดังนั้นทุกคำตอบของ bridge ต้องอยู่ใน envelope รูปนั้น (payload ห้ามขาด)
//
// กลยุทธ์ v1 (port 2026-11-22):
//   - คำสั่งที่แมปได้ → เรียก shim/route เดิม (in-process หรือ loopback HTTP พร้อม
//     x_local_security_cookie ที่แย่งจาก scope ของ index.js)
//   - คำสั่งหน้าต่าง native (QUERY_OSC_*) → ส่งต่อ POST :59013 /window-command ของ osc_main
//   - คำสั่งที่ยังไม่รองรับ → คืน payload เปล่า + เก็บ surface log เพื่อวน implement ตามที่ UI เรียกจริง
//   - persistent commands → queue ผ่าน GET /close-event (cefquery-shim.js long-poll อยู่แล้ว)
const http = require('http');
const fs = require('fs');
const path = require('path');

const SURFACE_LOG_MAX_BYTES = 2 * 1024 * 1024;
const SURFACE_LOG_MAX_PER_KEY = 5;
const MAX_PENDING_EVENTS = 64;

module.exports = function createCrimsonBridge(options) {
    options = options || {};
    const logger = options.logger || console;
    const getBackendPort = options.getBackendPort || function () { return options.backendPort || 59011; };
    const getSecurityCookie = options.getSecurityCookie || function () { return options.securityCookie || ''; };
    const getOscHostPort = options.getOscHostPort || function () { return options.oscHostPort || 59013; };
    const getCaptureStateSync = options.getCaptureStateSync || function () { return null; };

    const surfaceLogPath = path.join(__dirname, '..', 'crimson-surface.log.jsonl');
    const surfaceCounts = {};
    const surfaceLogged = {};
    const pendingEvents = [];

    // ---------------------------------------------------------------- surface log
    function logSurfaceFile(line) {
        try {
            let stat = null;
            try { stat = fs.statSync(surfaceLogPath); } catch (_e) { /* ยังไม่มีไฟล์ */ }
            if (stat && stat.size > SURFACE_LOG_MAX_BYTES) {
                fs.writeFileSync(surfaceLogPath, '');
            }
            fs.appendFileSync(surfaceLogPath, JSON.stringify(line) + '\n');
        } catch (e) {
            logger.warn && logger.warn('[crimson-bridge] surface log write failed: ' + e.message);
        }
    }

    function recordSurface(q) {
        const key = (q.module || '') + '.' + (q.method || q.command || '');
        surfaceCounts[key] = (surfaceCounts[key] || 0) + 1;
        if ((surfaceLogged[key] || 0) < SURFACE_LOG_MAX_PER_KEY) {
            surfaceLogged[key] = (surfaceLogged[key] || 0) + 1;
            logSurfaceFile({
                at: new Date().toISOString(),
                command: q.command,
                system: q.system,
                module: q.module,
                method: q.method,
                persistent: !!q.persistent,
                payload: q.payload
            });
        }
    }

    // ---------------------------------------------------------------- loopback helpers
    function loopbackBackend(backendPath, method, bodyObj, timeoutMs) {
        return new Promise(function (resolve) {
            const payload = bodyObj === undefined || bodyObj === null ? null : JSON.stringify(bodyObj);
            const headers = { 'x_local_security_cookie': getSecurityCookie() };
            if (payload) {
                headers['content-type'] = 'application/json';
                headers['content-length'] = Buffer.byteLength(payload);
            }
            const req = http.request({
                hostname: '127.0.0.1',
                port: getBackendPort(),
                method: method || 'GET',
                path: backendPath,
                timeout: timeoutMs || 20000,
                headers: headers
            }, function (res) {
                let data = '';
                res.on('data', function (c) { data += c; });
                res.on('end', function () {
                    let parsed;
                    try { parsed = data ? JSON.parse(data) : {}; } catch (_e) { parsed = { raw: data }; }
                    resolve({ status: res.statusCode, body: parsed });
                });
            });
            req.on('timeout', function () { req.destroy(new Error('crimson_loopback_timeout')); });
            req.on('error', function (err) {
                resolve({ status: 0, error: String((err && err.message) || err) });
            });
            if (payload) req.write(payload);
            req.end();
        });
    }

    // ส่งต่อ object ของหน้าเว็บแบบคงรูปไปที่ osc_main :59013 POST /cefquery
    // (ServeClient ใช้ร่วมทุก port → HandleOscQuery จับคำสั่ง QUERY_OSC_*/QUERY_WIN_*
    //  ตระกูลเดียวกับที่ UI ใหม่ยิง; คำสั่งที่ไม่รู้จักตอบ "{}" เป็น ack ล้วนอยู่แล้ว)
    function loopbackOscHostRaw(q) {
        return new Promise(function (resolve) {
            const body = JSON.stringify(q || { command: '' });
            const req = http.request({
                hostname: '127.0.0.1',
                port: getOscHostPort(),
                method: 'POST',
                path: '/cefquery',
                timeout: 8000,
                headers: {
                    'content-type': 'application/json',
                    'content-length': Buffer.byteLength(body)
                }
            }, function (res) {
                let data = '';
                res.on('data', function (c) { data += c; });
                res.on('end', function () {
                    let parsed;
                    try { parsed = data ? JSON.parse(data) : {}; } catch (_e) { parsed = { raw: data }; }
                    resolve({ status: res.statusCode, body: parsed });
                });
            });
            req.on('timeout', function () { req.destroy(new Error('osc_query_relay_timeout')); });
            req.on('error', function (err) {
                resolve({ status: 0, error: String((err && err.message) || err) });
            });
            req.end(body);
        });
    }

    // ---------------------------------------------------------------- event queue (persistent)
    // pushEvent(name, data, target) — target = method/command ของ persistent registration
    // ที่ event นี้มีไว้ส่งให้ (เช่น 'RegisterWindowStateChangeNotifications');
    // popEvent(requestText) จะคืนเฉพาะ event ที่ target ตรงกับ query ที่ poll มา
    // (requestText = body ดิบที่ cefquery-shim โพสต์มาพร้อม /close-event)
    function pushEvent(name, data, target) {
        pendingEvents.push({
            at: Date.now(),
            name: name,
            data: data === undefined ? null : data,
            target: target || null
        });
        while (pendingEvents.length > MAX_PENDING_EVENTS) pendingEvents.shift();
    }

    function popEvent(requestText) {
        let matchKey = null;
        if (typeof requestText === 'string' && requestText.length > 0 && requestText.length <= 65536) {
            try {
                const q = JSON.parse(requestText);
                if (q && typeof q === 'object') matchKey = q.method || q.command || null;
            } catch (_e) { /* body ไม่ใช่ JSON → ใช้พฤติกรรมเดิม (pop อะไรก็ได้) */ }
        }
        if (!matchKey) return pendingEvents.length ? pendingEvents.shift() : null;
        const idx = pendingEvents.findIndex(function (e) { return e.target === matchKey; });
        return idx >= 0 ? pendingEvents.splice(idx, 1)[0] : null;
    }

    // ---------------------------------------------------------------- static payloads
    function nodeInfoPayload() {
        // รูปเดียวกับคำตอบเดิมของ /cefquery และ OscQueryHandler ฝั่ง osc_main.cpp
        return {
            port: getBackendPort(),
            disableSecurity: true,
            securityCookie: '',
            gfwsl: { server: 'https://gfwsl.geforce.com/' }
        };
    }

    function appInfoPayload() {
        return {
            version: 'NEXT-OSC-PORT',
            os: 'Windows',
            platform: 'windows',
            productName: 'ShadowPlay NEXT'
        };
    }

    // ---------------------------------------------------------------- command table
    // key = module.method (crimson) หรือ legacyCommand (QUERY_*)
    const HANDLERS = {
        'QUERY_WIN_NODE_INFO': function () {
            return Promise.resolve(nodeInfoPayload());
        },

        // กลุ่มควบคุมหน้าต่างของ OSC ตัวใหม่ → osc_main :59013 /cefquery (HandleOscQuery)
        // crimson เรียก QUERY_OSC_IS_DESKTOP_MODE แต่ native รองรับชื่อ QUERY_OSC_DISPLAY_IS_DESKTOP_MODE
        // (HandleOscQuery ตอบ raw "true"/"false" → JSON.parse ได้ boolean ตรง ๆ)
        'QUERY_OSC_IS_DESKTOP_MODE': function () {
            return loopbackOscHostRaw({ command: 'QUERY_OSC_DISPLAY_IS_DESKTOP_MODE' }).then(function (r) {
                if (r.status === 200 && typeof r.body === 'boolean') {
                    return { desktopMode: r.body };
                }
                if (r.status === 200 && r.body && typeof r.body === 'object' && r.body.raw !== undefined) {
                    return { desktopMode: String(r.body.raw).indexOf('true') >= 0 };
                }
                return { desktopMode: false };
            });
        },
        'QUERY_OSC_SET_DISPLAY_RECTS': function (q) { return sendWindowCommand(q); },
        'QUERY_OSC_SET_PAINTING': function (q) { return sendWindowCommand(q); },
        'QUERY_OSC_SET_CURSOR_INFO': function (q) { return sendWindowCommand(q); },
        'QUERY_OSC_SET_KEYBOARD_CAPTURE': function (q) { return sendWindowCommand(q); },
        'QUERY_OSC_REGISTER_CLOSE_EVENT': function (q) { return sendWindowCommand(q); },
        'QUERY_OSC_REGISTER_RESIZE_EVENT': function (q) { return sendWindowCommand(q); },
        'QUERY_OSC_DROP_URL': function (q) { return sendWindowCommand(q); },
        'QUERY_WIN_OPEN_OSC': function (q) { return sendWindowCommand(q); },
        'QUERY_WIN_CLOSE_OSC': function (q) { return sendWindowCommand(q); },

        // ApplicationInfo — เวอร์ชัน/ข้อมูลระบบ (UI ใช้ตอน boot และหน้า settings)
        'ApplicationInfo.GetApplicationInfo': function () { return Promise.resolve(appInfoPayload()); },
        'ApplicationInfo.GetVersionInfo': function () { return Promise.resolve(appInfoPayload()); },
        'ApplicationInfo.GetSystemInfo': function () {
            return Promise.resolve({ os: 'Windows', osVersion: '10+', isLaptop: false });
        },
        'ApplicationInfo.GetApplicationTimeInfo': function () {
            return Promise.resolve({ hrs: 0, sessionHrs: 0 });
        },
        'ApplicationInfo.OpenSystemSetting': function () { return Promise.resolve({}); },
        'ApplicationInfo.IsUninstallBlockedByAdmin': function () { return Promise.resolve({ blocked: false }); },

        // กลุ่มที่ v1 ตอบ benign ให้ UI ไปต่อได้ (implement เป็นรายคำสั่งหลัง boot test)
        'NvKVStorage.Get': ackEmpty,
        'NvKVStorage.Set': ackEmpty,
        'NvKVStorage.Delete': ackEmpty,
        'ClientNotification.RegisterForNotifications': ackEmpty,
        'ClientNotification.UnregisterFromNotifications': ackEmpty,
        'NvIGOUtil.GetVersion': ackEmpty,
        'NvIGOUtil.IsOverlaySupported': function () { return Promise.resolve({ supported: true }); },
        'Telemetry.LogEvent': ackEmpty,
        'Telemetry.SendTelemetry': ackEmpty,
        'BackgroundAgent.IPC_CLIENT_HEARTBEAT': ackEmpty,
        'SharedStorage.Get': ackEmpty,
        'SharedStorage.Set': ackEmpty,

        // ---- boot-critical จาก surface log รอบแรก (2026-11-22) ----
        'SystemInfo.GetSystemInfo': function (q) {
            // payload {keys:[...]} → คืนเฉพาะ key ที่ขอ จากตารางด้านล่าง
            const keys = (q.payload && Array.isArray(q.payload.keys)) ? q.payload.keys : [];
            const out = {};
            keys.forEach(function (k) {
                if (SYSTEM_INFO_VALUES[k] !== undefined) out[k] = SYSTEM_INFO_VALUES[k];
            });
            return Promise.resolve(out);
        },
        'SystemInfo.GetDeviceId': function () {
            return Promise.resolve({ deviceId: 'SPN-LOCAL-DEVICE', DeviceId: 'SPN-LOCAL-DEVICE' });
        },
        'SystemInfo.GetBrowserInfo': function () {
            return Promise.resolve({
                browserVersion: '128.0.6613.138',
                chromiumVersion: '128.0.6613.138',
                isCefPlatform: true
            });
        },
        'NvLocalizedConfig.LocalizationDataChangeNotification': ackEmpty,
        'NvLocalizedConfig.GetLocalizationData': function () {
            // i18n จริงถูก fetch ตรงจาก assets/i18n/*.json (static) — ค่านี้เป็น locale เริ่มต้น
            return Promise.resolve({ language: 'en-US', locale: 'en-US' });
        },
        'ApplicationControl.ModulesActiveNotification': ackEmpty,
        'ApplicationControl.ReadGenericConfig': function (q) {
            // payload {configname, path:[...]} — อ่านจาก www/assets/config/<configname> ถ้ามี ไม่งั้น {}
            const name = q.payload && q.payload.configname;
            if (typeof name !== 'string' || !/^[a-zA-Z0-9._-]+$/.test(name)) return Promise.resolve({});
            const file = path.join(__dirname, '..', 'www', 'assets', 'config', name);
            return new Promise(function (resolve) {
                fs.readFile(file, 'utf8', function (err, data) {
                    if (err) return resolve({});
                    try { resolve(JSON.parse(data)); } catch (_e) { resolve({}); }
                });
            });
        },
        'ApplicationInfo.GetIsUIRefreshed': function () { return Promise.resolve({ refreshed: true }); },
        'ApplicationInfo.RegisterAppLifetimeEventsCallback': ackEmpty,
        'WindowEvents.RegisterWindowEventsCallback': ackEmpty,
        'Diagnostics.SendExceptionInfo': ackEmpty,

        // ---- ShareServer = API อัด/สถานะหลักของ UI ใหม่ → route-floor facade เดิม ----
        // รูปคำตอบอิงจาก bundle จริง: GetCaptureState → W.state, GetInitData → N.captureSupported,
        // GetInstantReplay*Status → W.status, GetDesktopCaptureSupportReason → W.support
        'ShareServer.GetInitData': function () {
            return Promise.resolve({
                captureSupported: true,
                igo: { supported: true },
                highlightsSupported: false,
                freestyleSupported: false
            });
        },
        'ShareServer.GetCaptureState': function () {
            return Promise.all([
                loopbackBackend('/ShadowPlay/v.1.0/Record/Enable'),
                loopbackBackend('/ShadowPlay/v.1.0/Record/Running'),
                loopbackBackend('/ShadowPlay/v.1.0/InstantReplay/Enable'),
                loopbackBackend('/ShadowPlay/v.1.0/InstantReplay/Running')
            ]).then(function (r) {
                const recEnable = r[0].status === 200 && r[0].body && r[0].body.status;
                const recRun = r[1].status === 200 && r[1].body && r[1].body.running;
                const irEnable = r[2].status === 200 && r[2].body && r[2].body.status;
                const irRun = r[3].status === 200 && r[3].body && r[3].body.running;
                return {
                    state: {
                        captureSupported: true,
                        record: { enable: !!recEnable, running: !!recRun, status: recRun ? 'Running' : 'Stopped' },
                        instantReplay: { enable: !!irEnable, running: !!irRun, status: irRun ? 'Running' : 'Stopped' },
                        broadcast: { enable: false, running: false, status: 'Stopped' }
                    }
                };
            });
        },
        'ShareServer.GetDesktopCaptureSupportReason': function () {
            return Promise.resolve({ support: true, unsupportReason: '' });
        },
        'ShareServer.GetInstantReplayEnableStatus': function () {
            return loopbackBackend('/ShadowPlay/v.1.0/InstantReplay/Enable').then(function (r) {
                return { status: r.status === 200 ? !!r.body.status : false };
            });
        },
        'ShareServer.GetInstantReplayRunningStatus': function () {
            return loopbackBackend('/ShadowPlay/v.1.0/InstantReplay/Running').then(function (r) {
                return { status: r.status === 200 ? !!r.body.running : false };
            });
        },
        'ShareServer.GetHevcSupportedState': function () { return Promise.resolve({ status: true }); },
        'ShareServer.GetSupportedResolutionsCodecs': function () {
            return Promise.resolve({
                resolutions: [{ width: 1920, height: 1080 }, { width: 2560, height: 1440 }, { width: 3840, height: 2160 }],
                codecs: ['h264', 'hevc', 'av1']
            });
        },
        'ShareServer.GetSupportedFramerates': function () {
            return Promise.resolve({ framerates: [30, 60, 120, 144, 240] });
        },
        'ShareServer.GetSupportedBitratesFramerates': function () {
            return Promise.resolve({ framerates: [30, 60, 120, 144, 240], bitrates: [10, 20, 40, 50, 80, 100] });
        },
        'ShareServer.GetMicCount': function () { return Promise.resolve({ count: 0 }); },
        'ShareServer.GetMicMode': function () { return Promise.resolve({ mode: '' }); },
        'ShareServer.GetHotkeyShortcut': function (q) {
            // payload {hotkey:'OpenIGO'|'OpenFreestyle'|'OpenAnsel'|'PTT'|'FPS'} → route-floor hotkey
            const map = { OpenIGO: 'openshare', OpenFreestyle: 'freestyle', OpenAnsel: 'ansel', PTT: 'ptt', FPS: 'fps' };
            const name = q.payload && map[q.payload.hotkey];
            if (!name) return Promise.resolve({ keys: [] });
            return loopbackBackend('/ShadowPlay/v.1.0/Hotkey/' + name).then(function (r) {
                const keys = r.status === 200 && r.body && r.body.keys ? r.body.keys : [];
                return { keys: keys, shortcut: keys };
            });
        },
        'ShareServer.GetInstantReplaySettings': function () {
            return loopbackBackend('/ShadowPlay/v.1.0/InstantReplay/Settings').then(function (r) {
                return r.status === 200 && r.body && typeof r.body === 'object' ? r.body : {};
            });
        },
        'ShareServer.GetNvCameraToggleState': function () { return Promise.resolve({ enabled: false }); },
        'ShareServer.GetHighlightsEnable': function () { return Promise.resolve({ enable: false }); },
        'ShareServer.GetHighlightsActive': function () { return Promise.resolve({ active: false }); },
        'ShareServer.GetExportedGFESettingsData': function () { return Promise.resolve({}); },
        'ShareServer.GetCaptureProcessInfo': function () { return Promise.resolve({}); },
        'ShareServer.SyncShadowPlaySettings': ackEmpty,
        'ShareServer.HandleHighlightsGfeConfig': ackEmpty,
        'ShareServer.SetTelemtryInfoToShadowPlay': ackEmpty,
        // UI ขอเปิด overlay เอง → native window show (visibility owner ยังเป็น osc_main)
        'ShareServer.OpenOsc': function () {
            return loopbackOscHostRaw({ command: 'QUERY_WIN_OPEN_OSC' }).then(function () { return {}; });
        },
        // ลงทะเบียน event จากฝั่ง osc module (close/resize) — native มี state อยู่แล้ว ตอบ ack
        'osc.RegisterCloseCommand': ackEmpty,
        'osc.RegisterResizeEvent': ackEmpty,
        'Share.Osc.RegisterCloseCommand': ackEmpty,
        'Share.Osc.RegisterResizeEvent': ackEmpty,
        'ShareServer.SetOverlayReady': function () {
            pushEvent('overlay-ready', { at: Date.now() });
            return Promise.resolve({});
        },
        'ShareServer.RegisterGeneralNotifications': ackEmpty,
        'ShareServer.RegisterAppNotifications': ackEmpty,
        'ShareServer.RegisterHotkeyNotifications': ackEmpty,
        // Alt+Z จาก NvContainer จะผลัก {windowMsg:'overlayToggle'} มาทาง persistent นี้
        // (bundle: windowEvent → "overlayToggle" === me.windowMsg → toggleOSCFromHotkey())
        'ShareServer.RegisterWindowStateChangeNotifications': ackEmpty,
        'ShareServer.RegisterCaptureStateChangeNotifications': ackEmpty,
        'ShareServer.RegisterSDKNotifications': ackEmpty,
        'ShareServer.SetHotkeyDynamicEnable': ackEmpty,

        // คำสั่งอัดจริง → capture-record-commands chain (OSC UI → NodeAPI → Container :59012 → Capture :59077)
        'ShareServer.SetRecordEnable': recordEnableCommand,
        'ShareServer.StartRecording': recordStartStop(true),
        'ShareServer.StopRecording': recordStartStop(false),

        // ---- GraphicsSetting / NvPerfMon / Rise / NvAccount / Gallery / NvCamera ----
        'GraphicsSetting.GetGPUInfo': function () {
            return Promise.resolve({ name: 'ShadowPlay NEXT GPU', vendor: 'NVIDIA', driverVersion: '' });
        },
        'GraphicsSetting.GetGenericInfo': function () { return Promise.resolve({}); },
        'GraphicsSetting.GetUserPreferredLanguage': function () { return Promise.resolve({ language: 'en-US' }); },
        'GraphicsSetting.RegisterUserPreferredLanguageChangeNotification': ackEmpty,
        'GraphicsSetting.UserPreferredLanguageChangeNotification': ackEmpty,
        'GraphicsSetting.GetAIDVCSupport': function () { return Promise.resolve({ supported: false }); },
        'GraphicsSetting.GetAIHDRSupport_V2': function () { return Promise.resolve({ supported: false }); },
        'GraphicsSetting.GetNIS2State': function () { return Promise.resolve({ supported: false }); },
        'NvPerfMon.CheckRLASupportedDriver': function () { return Promise.resolve({ supported: false }); },
        'NvPerfMon.GetRLAMonitorSupport': function () { return Promise.resolve({ supported: false }); },
        'NvPerfMon.RegisterPerfStatsNotifications': ackEmpty,
        'NvPerfMon.GetGpuInfo': function () { return Promise.resolve({}); },
        'NvPerfMon.GetDefaultLoggingPath': function () { return Promise.resolve({ path: '' }); },
        'NvPerfMon.SetMetricSampleSize': ackEmpty,
        'Rise.VqVoiceQuerySupported': function () { return Promise.resolve({ supported: false }); },
        'Rise.RiseSupported': function () { return Promise.resolve({ supported: false }); },
        'Rise.GameAssistSupported': function () { return Promise.resolve({ supported: false }); },
        'Rise.RiseRegister': ackEmpty,
        'Rise.RiseUpdatesNotifications': ackEmpty,
        'NvCplPlugin.GetProfileSettingsInfo': function () { return Promise.resolve({}); },
        'NvCplDisplayPlugin.GetDDSState': function () { return Promise.resolve({ state: '' }); },
        'NvKVStorage.Read': function () { return Promise.resolve({ value: null }); },
        'NvKVStorage.Notification': ackEmpty,
        'SharedStorage.Cache': ackEmpty,
        'NvAccount.GetUserAccountAndDeviceConsent': function () { return Promise.resolve({ consent: {} }); },
        'NvAccount.PrivacySettingsConsentInformationChangedNotification': ackEmpty,
        'NvAccount.UserConsentChangedNotification': ackEmpty,
        'NvAccount.UserIdChangedNotification': ackEmpty,
        'Gallery.GetSettings': function () { return Promise.resolve({}); },
        'Gallery.GalleryNotifications': ackEmpty,
        'Gallery.CheckDiskSpace': function () { return Promise.resolve({ freeSpace: 0 }); },
        'NvCamera.GetFreestyleWhitelisted': function () { return Promise.resolve({ whitelisted: false }); },
        'NvCamera.SetNvCameraConfig': ackEmpty,
        'NvCamera.NvCameraResponseNotification': ackEmpty,
        'NvCamera.NvCameraFilterResponseNotification': ackEmpty,
        'NvCamera.NgxAIUpResNotifications': ackEmpty,
        'NvCamera.NvCameraUIControlNotificationData': ackEmpty
    };

    function recordEnableCommand(q) {
        const p = q.payload || {};
        const desired = p.desired === true || p.enable === true || p.value === true || p.enableRecording === true;
        return recordStartStop(desired)(q);
    }

    function recordStartStop(desired) {
        return function () {
            // capture-record-commands.js รับเฉพาะ {"confirmed":true} — relay คำตอบ verbatim
            return loopbackBackend(desired ? '/DulukaCapture/v.1.0/record/start' : '/DulukaCapture/v.1.0/record/stop',
                'POST', { confirmed: true }, 50000).then(function (r) {
                if (r.status >= 200 && r.status < 300 && r.body && typeof r.body === 'object') {
                    return r.body;
                }
                return { relayed: false, error: r.body && r.body.error ? r.body.error : 'capture_record_command_failed', status: r.status };
            });
        };
    }

    // ค่าที่ SystemInfo.GetSystemInfo ต้องเติมให้ (จาก keys ที่ UI ขอจริงใน surface log)
    const SYSTEM_INFO_VALUES = {
        CPUName: 'ShadowPlay NEXT Development Machine',
        OSName: 'Windows',
        OSVersion: '10.0.26300',
        BrowserVersion: '128.0.6613.138',
        OSBuildNumber: '26300',
        PhysicalMemoryCapacity: 0,
        Platform: 'windows',
        ProcessorArchitecture: 'x86_64',
        SystemName: 'ShadowPlay NEXT',
        VendorName: 'NVIDIA',
        DeviceType: 'desktop',
        ConfidenceInBrowser: 100,
        IsBrowserForged: false,
        ProductVersion: '11.0.5.420',
        ProductName: 'ShadowPlay NEXT',
        Make: '',
        Model: '',
        UserDefaultUILanguage: 'en-US',
        UserSpecifiedDeviceName: 'ShadowPlay NEXT'
    };

    function ackEmpty() { return Promise.resolve({}); }

    function sendWindowCommand(q) {
        return loopbackOscHostRaw(q).then(function (r) {
            if (r.status === 200) {
                // osc_main ตอบเป็นรูปเก่า ("{}", "true", JSON อื่น) — parse ให้เป็น payload
                // ของ envelope crimson; parse ไม่ได้ส่ง raw string กลับไปเลย
                if (typeof r.body === 'object' && r.body !== null && r.body.raw !== undefined) {
                    return r.body.raw;
                }
                return r.body;
            }
            // native ยังไม่รัน — ตอบ benign ให้ boot ต่อได้
            return {};
        });
    }

    // เก็บ close-event จาก osc_main (:59013/close-event long-poll 25 วิ) มาไว้ใน queue
    // ของ NodeAPI เพื่อส่งต่อให้ persistent cefQuery ของ UI ใหม่ผ่าน GET /close-event
    let closePollStopped = false;
    function startCloseEventPoll() {
        const pollOnce = function () {
            if (closePollStopped) return;
            const req = http.get({
                hostname: '127.0.0.1',
                port: getOscHostPort(),
                path: '/close-event',
                timeout: 30000
            }, function (res) {
                let data = '';
                res.on('data', function (c) { data += c; });
                res.on('end', function () {
                    if (res.statusCode === 200 && data) pushEvent('close', data);
                    // 204 = ไม่มี event → วนใหม่ทันที; poll ถัดไปผ่าน setTimeout ด้านล่าง
                    setTimeout(pollOnce, res.statusCode === 200 ? 50 : 200);
                });
            });
            req.on('timeout', function () { req.destroy(new Error('close_event_poll_timeout')); });
            req.on('error', function () {
                if (!closePollStopped) setTimeout(pollOnce, 1000);
            });
        };
        setTimeout(pollOnce, 1500);
    }

    // ---------------------------------------------------------------- dispatcher
    function dispatch(q) {
        const key = q.module + '.' + q.method;
        const handler = HANDLERS[key] || HANDLERS[q.command];
        if (handler) {
            return Promise.resolve().then(function () { return handler(q); }).then(function (payload) {
                return payload === undefined ? {} : payload;
            }, function (err) {
                logger.error && logger.error('[crimson-bridge] handler failed for ' + key + ': ' + (err && err.message || err));
                return { error: 'crimson_handler_failed' };
            });
        }
        // ยังไม่รองรับ — log เพื่อ implement วนซ้ำ + ตอบ benign ให้ UI boot ต่อได้
        recordSurface(q);
        return Promise.resolve({});
    }

    function handle(rawBody) {
        return new Promise(function (resolve) {
            let q;
            try {
                q = JSON.parse(rawBody || '{}');
            } catch (e) {
                return resolve(JSON.stringify({ error: 'crimson_parse_error', message: e.message }));
            }
            if (!q || typeof q !== 'object') {
                return resolve(JSON.stringify({ error: 'crimson_bad_request' }));
            }

            // รูปแบบ UI ใหม่: มี module+method (crimson) — หรือ legacyCommand เดี่ยว ๆ (QUERY_OSC_*)
            const isCrimsonShape = typeof q.module === 'string' && typeof q.method === 'string';
            const isLegacyShape = typeof q.command === 'string' && HANDLERS[q.command];
            if (!isCrimsonShape && !isLegacyShape) {
                // คำขอเก่าที่ไม่รู้จัก — echo สั้น ๆ ตามพฤติกรรมเดิมของ route (กัน UI เก่าถ้าหลุดมา)
                recordSurface(q);
                return resolve('ECHO body=' + String(rawBody).slice(0, 100));
            }

            dispatch(q).then(function (payload) {
                resolve(JSON.stringify({
                    reference_uniqueid: 'spn-crimson-bridge',
                    method: q.method || q.command,
                    payload: payload === undefined ? {} : payload
                }));
            });
        });
    }

    // เริ่มเก็บ close-event จาก osc_main ตั้งแต่ bridge พร้อม (daemon loop เบา ๆ)
    startCloseEventPoll();

    return {
        handle: handle,
        startCloseEventPoll: startCloseEventPoll,
        pushEvent: pushEvent,
        popEvent: popEvent,
        surfaceSummary: function () {
            return { counts: surfaceCounts, pendingEvents: pendingEvents.length };
        },
        loopbackBackend: loopbackBackend,
        loopbackOscHostRaw: loopbackOscHostRaw
    };
};
