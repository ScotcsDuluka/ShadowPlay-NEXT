'use strict';

// NvContainer publishes events here; NodeAPI validates and forwards them.
// Keep native toggle ownership/queuing in container-hotkey-event.js. Dependencies
// are supplied by the service entry point so this route can run in isolation.
module.exports = function registerContainerEvents(app, options) {
    var containerHotkeyEvents = options.containerHotkeyEvents;
    var hotkeyRuntimeState = options.hotkeyRuntimeState;
    var gpuRuntimeValidation = options.gpuRuntimeValidation;
    var isValidGpuRuntimeState = gpuRuntimeValidation.isValidGpuRuntimeState;
    var gameWatcherValidation = options.gameWatcherValidation;
    var emit = options.emit;
    // UI ใหม่ (NVIDIA App port) เปิดเมนูจาก persistent WindowStateChange —
    // ผลัก {windowMsg:'overlayToggle'} คู่กับ native toggle ทุกครั้ง (มาจาก index.js)
    var crimsonWindowStateToggle = options.crimsonWindowStateToggle;

    app.post('/Backend/v.1.0/ContainerEvents', function (req, res) {
        var remote = req.socket && req.socket.remoteAddress;
        if (remote !== '127.0.0.1' && remote !== '::1' && remote !== '::ffff:127.0.0.1') {
            res.writeHead(403, { 'Content-Type': 'application/json' });
            res.end(JSON.stringify({ error: 'loopback only' }));
            return;
        }
        var body = '';
        req.on('data', function (chunk) {
            body += chunk;
            if (body.length > 65536) req.destroy();
        });

        req.on('end', function () {
            try {
                var payload = JSON.parse(body || '{}');
                if (!Array.isArray(payload.events) || payload.events.length > 32) {
                    res.writeHead(400, { 'Content-Type': 'application/json' });
                    res.end(JSON.stringify({ error: 'invalid events' }));
                    return;
                }
                var delivered = 0;
                var nativeToggles = [];
                payload.events.forEach(function (event) {
                    if (!event || !event.data) return;
                    if (event.name === '/ShadowPlay/v.1.0/Hotkey' &&
                        typeof event.data.hotkeyId === 'string') {
                        if (hotkeyRuntimeState.hotkeyMonitor === false) return;
                        // The native HWND is the visibility owner, even when CEF
                        // is still at #/base. Do not also emit WindowState:
                        // the OSC Host will update the CEF route on its own.
                        var routed = containerHotkeyEvents.normalizeContainerHotkeyEvent(event);
                        if (routed.name === '/ShadowPlay/v.1.0/WindowState') {
                            if (typeof crimsonWindowStateToggle === 'function') {
                                crimsonWindowStateToggle();
                            }
                            nativeToggles.push(containerHotkeyEvents.dispatchNativeOscToggle(event.data));
                        } else {
                            emit(routed.name, routed.data);
                            delivered++;
                        }
                        return;
                    }
                    if (event.name === '/Duluka/v1/GpuRuntimeState') {
                        if (isValidGpuRuntimeState(event.data)) {
                            emit(event.name, event.data);
                            delivered++;
                        }
                        return;
                    }
                    if (event.name === '/Duluka/v1/GpuPreferenceApplied') {
                        if (gpuRuntimeValidation.isValidGpuPreferenceApplied(event.data)) {
                            emit(event.name, event.data);
                            delivered++;
                        }
                        return;
                    }
                    if (event.name === '/Duluka/v1/GpuAdapterInventory') {
                        if (gpuRuntimeValidation.isValidGpuAdapterInventory(event.data)) {
                            emit(event.name, event.data);
                            delivered++;
                        }
                        return;
                    }
                    if (event.name === '/Duluka/v1/GameWatcherStatus') {
                        if (gameWatcherValidation.isValidGameWatcherStatus(event.data)) {
                            emit(event.name, event.data);
                            delivered++;
                        }
                        return;
                    }
                    if (event.name !== '/Duluka/v1/OBSNotification' ||
                        !/^(RECORD_STARTED|RECORD_STOPPED|RECORD_PAUSED|RECORD_RESUMED|INSTANT_REPLAY_STARTED|INSTANT_REPLAY_STOPPED|INSTANT_REPLAY_SAVED|BROADCAST_STARTED|BROADCAST_STOPPED)$/.test(event.data.selection)) return;
                    emit(event.name, event.data);
                    delivered++;
                });
                Promise.all(nativeToggles).then(function (results) {
                    results.forEach(function (ok) { if (ok) delivered++; });
                    var allAccepted = delivered === payload.events.length;
                    res.writeHead(allAccepted ? 200 : 503,
                        { 'Content-Type': 'application/json' });
                    res.end(JSON.stringify({ delivered: delivered,
                        nativeToggleAttempts: results.length,
                        nativeToggleFailures: results.filter(function (ok) { return !ok; }).length }));
                }).catch(function () {
                    res.writeHead(503, { 'Content-Type': 'application/json' });
                    res.end(JSON.stringify({ error: 'OSC native toggle unavailable' }));
                });
            } catch (e) {
                res.writeHead(400, { 'Content-Type': 'application/json' });
                res.end(JSON.stringify({ error: 'invalid JSON' }));
            }
        });
    });
};
