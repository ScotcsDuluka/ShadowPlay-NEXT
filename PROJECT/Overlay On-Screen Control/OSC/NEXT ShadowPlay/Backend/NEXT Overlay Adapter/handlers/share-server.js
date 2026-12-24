'use strict';
// ShareServer: สถานะและคำสั่ง ShadowPlay — ทุกค่ามาจาก route จริงของ backend เดิม (NEXT ShadowPlay)
// ของที่ backend เดิมไม่มีให้ตอบ 501 (UNSUPPORTED) ส่วนที่เดิมตอบ 4xx/5xx ส่งต่อรหัสนั้นไม่ตอบ true ลอย ๆ
const errors = require('../errors');

const SP = '/ShadowPlay/v.1.0/';

// ชื่อ hotkey ของ UI ใหม่ → ชื่อใน backend เดิม (route-floor.js: HOTKEYS) ตรวจแล้วทั้ง 16 ตัวบน backend จริง
const HOTKEYS = {
    OpenIGO: 'openshare', OverlayToggle: 'openshare',
    Screenshot: 'screenshot',
    RecordToggle: 'recordtoggle', DVRSave: 'recordsave', DVRToggle: 'dvrtoggle',
    CameraToggle: 'cameratoggle', MicToggle: 'mictoggle', PTT: 'ptt', CommentsToggle: 'commentstoggle',
    CustomOverlayA: 'overlayaswitch',
    OpenFreestyle: 'modsui', FreestyleToggle: 'modsui', OpenAnsel: 'nvcameraui',
    FPS: 'fps', StatisticsToggle: 'pmocoverlay', BroadcastToggle: 'broadcasttoggle'
};

// backend เดิมใช้ "1080p HD" / quality "VeryGood" — UI ใหม่ใช้ "1080p" / "High"
function toUiResolution(value) {
    return typeof value === 'string' ? value.replace(/\s+HD$/, '') : value;
}
function toLegacyQuality(value) {
    return ({High: 'VeryGood', VeryGood: 'VeryGood', Medium: 'Medium', Low: 'Low', Custom: 'Custom'})[value] || value;
}
function toUiQuality(value) {
    return ({VeryGood: 'High', High: 'High', Medium: 'Medium', Low: 'Low', Custom: 'Custom'})[value] || value;
}
// backend เดิม: "off" | "on" | "ptt" — UI ใหม่อ่าน "on" | "off" | "push-to-talk"
function toUiMicMode(value) {
    return value === 'ptt' ? 'push-to-talk' : value;
}
function toLegacyMicMode(value) {
    return value === 'push-to-talk' ? 'ptt' : value;
}
function keysToUi(reply) {
    return {keys: Array.isArray(reply && reply.keys) ? reply.keys : []};
}

module.exports = function buildShareServer() {
    // เรียก backend เดิม ถ้าไม่ได้ 200 หรือเป็น Error object ถือว่าคำสั่งล้มเหลว
    async function need(ctx, method, pathName, body) {
        const reply = await ctx.legacy.request(method, pathName, body, ctx.port);
        if (reply.status !== 200 || (reply.body && reply.body.type === 'Error')) throw errors.fromLegacy(reply);
        return reply.body;
    }
    // ค่าที่อ่านได้แต่ "ใช้ไม่ได้ตอนนี้" (เช่น IR เมื่อ NvContainer ไม่อยู่ → 503) → คืน fallback พร้อมเหตุผล
    async function soft(ctx, pathName, fallback) {
        try {
            return await need(ctx, 'GET', pathName);
        } catch (e) {
            if (e instanceof errors) return Object.assign({available: false, unavailableReason: e.codeText}, fallback);
            throw e;
        }
    }

    const videoSettings = async function (ctx, kind) {
        const reply = await need(ctx, 'GET', SP + kind + '/Settings');
        return {
            quality: toUiQuality(reply.quality), resolution: toUiResolution(reply.resolution),
            framerate: reply.framerate, bitrateBps: reply.bitrateBps, replayLengthSeconds: reply.replayLengthSeconds, codec: 'H264'
        };
    };

    return {
        // ---- การเริ่มระบบ ----
        // backend เดิมไม่มี "capture ใช้ได้ไหม" ตัวตรง ๆ — ดูจากว่า Capture/State ตอบหรือไม่
        GetInitData: async function (payload, ctx) {
            return {captureSupported: (await ctx.legacy.get(ctx.port, SP + 'Capture/State')).status === 200};
        },
        SetOverlayReady: async function () { return true; },
        SyncShadowPlaySettings: async function () { return true; },
        SetTelemtryInfoToShadowPlay: async function () { return true; },
        NotifyAppOverlayState: async function () { return true; },
        GetAppConfigs: async function () { return {}; },
        GetSDKPermissions: async function () { return {}; },
        GetSDKInstanceActive: async function () { return {active: false}; },

        // ---- hotkey ----
        GetHotkeyShortcut: async function (payload, ctx) {
            const name = payload && payload.hotkey;
            return keysToUi(await need(ctx, 'GET', SP + 'Hotkey/' + (HOTKEYS[name] || String(name || '').toLowerCase())));
        },
        SetHotkeyShortcut: async function (payload, ctx) {
            const name = payload && payload.hotkey;
            await need(ctx, 'POST', SP + 'Hotkey/' + (HOTKEYS[name] || String(name || '').toLowerCase()), {keys: payload.keys});
            return true;
        },
        SetHotkeyDynamicEnable: async function () { return true; },
        GetHotkeyMonitoring: async function (payload, ctx) {
            const reply = await need(ctx, 'GET', SP + 'Hotkey/Monitor');
            return {enable: reply.enable, enabled: reply.enable};
        },

        // ---- ไมโครโฟน ----
        GetMicCount: async function (payload, ctx) { return await need(ctx, 'GET', SP + 'Microphone/Present'); },
        GetMicMode: async function (payload, ctx) {
            const reply = await need(ctx, 'GET', SP + 'Microphone');
            return {mode: toUiMicMode(reply.mode)};
        },
        SetMicMode: async function (payload, ctx) {
            await need(ctx, 'POST', SP + 'Microphone', {mode: toLegacyMicMode(payload.mode)});
            return true;
        },
        GetMicSettings: async function (payload, ctx) {
            const reply = await need(ctx, 'GET', SP + 'Microphone/' + (payload && payload.index || 0) + '/Settings');
            return {settings: reply};
        },
        SetMicSettings: async function (payload, ctx) {
            const settings = payload.settings || payload;
            await need(ctx, 'POST', SP + 'Microphone/' + (payload && payload.index || 0) + '/Settings', settings);
            return true;
        },

        // ---- สถานะ capture ----
        // 0/0 = ว่าง; ค่าอื่นของ backend เดิมยังไม่ได้ยืนยันว่าตรงกับ state string ตัวไหนของ UI
        GetCaptureState: async function (payload, ctx) {
            const reply = await need(ctx, 'GET', SP + 'Capture/State');
            return {state: !reply.captureMode && !reply.recordingState ? 'Ready' : 'Recording'};
        },
        GetCaptureProcessInfo: async function () {
            // No game was identified. The UI uses numeric zero in its own no-game state.
            return {appType: 'in-focus', appName: '', pid: 0, cmsId: 0, DRSAppName: '', profileName: '', shortName: ''};
        },

        // ---- Desktop capture ----
        GetDesktopCaptureSupportReason: async function (payload, ctx) {
            return await soft(ctx, SP + 'DesktopCapture/Support', {support: false});
        },
        GetDesktopCaptureEnabled: async function (payload, ctx) {
            const reply = await need(ctx, 'GET', SP + 'DesktopCapture/Enable');
            return {enable: reply.enabled, enabled: reply.enabled};
        },
        SetDesktopCaptureEnabled: async function (payload, ctx) {
            await need(ctx, 'POST', SP + 'DesktopCapture/Enable', {enabled: !!payload.enable});
            return true;
        },

        // ---- Instant Replay ----
        GetInstantReplayEnableStatus: async function (payload, ctx) {
            return await soft(ctx, SP + 'InstantReplay/Enable', {status: false});
        },
        GetInstantReplayRunningStatus: async function (payload, ctx) {
            const reply = await soft(ctx, SP + 'InstantReplay/Running', {running: false});
            return {status: !!reply.running, available: reply.available, unavailableReason: reply.unavailableReason};
        },
        GetInstantReplaySettings: async function (payload, ctx) { return await videoSettings(ctx, 'InstantReplay'); },
        SetInstantReplaySettings: async function (payload, ctx) {
            const settings = Object.assign({}, payload);
            if (settings.quality) settings.quality = toLegacyQuality(settings.quality);
            delete settings.codec;
            delete settings.replayLengthSeconds; // ของ backend เดิมมาจาก Container ตั้งผ่านทางอื่นไม่ได้
            await need(ctx, 'POST', SP + 'InstantReplay/Settings', settings);
            return true;
        },
        EnableInstantReplay: async function (payload, ctx) {
            await need(ctx, 'POST', SP + 'InstantReplay/Enable', {status: !!payload.enable});
            return true;
        },
        SaveInstantReplay: async function (payload, ctx) {
            await need(ctx, 'POST', SP + 'InstantReplay/Save', {});
            return true;
        },

        // ---- Record ----
        GetRecordEnableStatus: async function (payload, ctx) {
            return await soft(ctx, SP + 'Record/Enable', {status: false});
        },
        GetRecordRunningStatus: async function (payload, ctx) {
            const reply = await soft(ctx, SP + 'Record/Running', {running: false});
            return {status: !!reply.running, available: reply.available, unavailableReason: reply.unavailableReason};
        },
        GetRecordSettings: async function (payload, ctx) { return await videoSettings(ctx, 'Record'); },
        SetRecordSettings: async function (payload, ctx) {
            const settings = Object.assign({}, payload);
            if (settings.quality) settings.quality = toLegacyQuality(settings.quality);
            delete settings.codec;
            await need(ctx, 'POST', SP + 'Record/Settings', settings);
            return true;
        },
        EnableRecord: async function (payload, ctx) {
            await need(ctx, 'POST', SP + 'Record/Enable', {status: !!payload.enable});
            return true;
        },

        // ---- ตัวเลือกวิดีโอ ----
        GetSupportedResolutionsCodecs: async function (payload, ctx) {
            const reply = await need(ctx, 'GET', SP + 'Resolutions');
            return {
                resolutions: (reply.resolutions || []).map(toUiResolution),
                codecs: ['H264'],   // backend เดิมไม่มีข้อมูล HEVC จึงไม่เสนอ
                defaultCodec: 'H264'
            };
        },
        GetSupportedFramerates: async function (payload, ctx) { return await need(ctx, 'GET', SP + 'Framerates'); },
        // backend เดิมเรียก BitRates/<quality>/<resolution "1080p HD"> — ช่องว่างต้อง encode ใน URL
        GetSupportedBitrates: async function (payload, ctx) {
            return await need(ctx, 'GET', SP + 'BitRates/' + encodeURIComponent(toLegacyQuality(payload.quality)) + '/' + encodeURIComponent((payload.resolution || '1080p') + ' HD'));
        },
        GetSupportedBitratesFramerates: async function (payload, ctx) {
            const rates = await need(ctx, 'GET', SP + 'BitRates/' + encodeURIComponent(toLegacyQuality(payload.quality)) + '/' + encodeURIComponent((payload.resolution || '1080p') + ' HD'));
            const framerates = await need(ctx, 'GET', SP + 'Framerates');
            return Object.assign({framerates: framerates.framerates}, rates);
        },
        GetQualityDefaultData: async function (payload, ctx) {
            return await need(ctx, 'GET', SP + 'Resolutions/' + encodeURIComponent(toLegacyQuality(payload.quality)));
        },
        GetHevcSupportedState: async function () { return {supported: false}; },

        // ---- ภาพหน้าจอ ----
        GetScreenshotSupport: async function (payload, ctx) {
            return await soft(ctx, SP + 'Screenshot/Support', {support: false});
        },
        CaptureScreenshot: async function (payload, ctx) {
            return await need(ctx, 'POST', SP + 'Screenshot/Capture', {});
        },

        // ---- เสียง / เว็บแคม ----
        GetAudioMode: async function (payload, ctx) { return await need(ctx, 'GET', SP + 'Audio'); },
        SetAudioMode: async function (payload, ctx) {
            await need(ctx, 'POST', SP + 'Audio', {mode: payload.mode});
            return true;
        },
        GetAudioSettings: async function (payload, ctx) { return await need(ctx, 'GET', SP + 'AudioSettings'); },
        SetAudioSettings: async function (payload, ctx) {
            await need(ctx, 'POST', SP + 'AudioSettings', payload.settings || payload);
            return true;
        },
        GetWebcamPresent: async function (payload, ctx) { return await need(ctx, 'GET', SP + 'Webcam/Present'); },
        GetWebcamEnable: async function (payload, ctx) {
            const reply = await need(ctx, 'GET', SP + 'Webcam/Enable');
            return {enable: reply.enabled, enabled: reply.enabled};
        },
        GetWebcamShown: async function (payload, ctx) { return await need(ctx, 'GET', SP + 'Webcam/Shown'); },
        EnableWebcam: async function (payload, ctx) {
            await need(ctx, 'POST', SP + 'Webcam/Enable', {enabled: !!payload.enable});
            return true;
        },
        ToggleWebcam: async function (payload, ctx) {
            const reply = await need(ctx, 'GET', SP + 'Webcam/Enable');
            await need(ctx, 'POST', SP + 'Webcam/Enable', {enabled: !reply.enabled});
            return true;
        },

        // ---- Highlights ----
        GetHighlightsEnable: async function (payload, ctx) {
            const reply = await need(ctx, 'GET', '/SDK/v.1.0/Highlights/Enable');
            return {enable: !!reply.enabled, enabled: !!reply.enabled};
        },
        SetHighlightsEnable: async function (payload, ctx) {
            await need(ctx, 'POST', '/SDK/v.1.0/Highlights/Enable', {enabled: !!payload.enable});
            return true;
        },
        GetHighlightsActive: async function () { return {active: false}; },
        GetHighlightsConfig: async function (payload, ctx) { return await need(ctx, 'GET', SP + 'Highlights/Customize'); },
        SetHighlightsConfig: async function (payload, ctx) {
            await need(ctx, 'POST', SP + 'Highlights/Customize', payload);
            return true;
        },

        // ---- Custom overlay ----
        GetCustomOverlaySupport: async function (payload, ctx) {
            const reply = await need(ctx, 'GET', SP + 'CustomOverlay/Support');
            return {support: reply.support === 'multiple', mode: reply.support};
        },
        GetCustomOverlayEnable: async function (payload, ctx) { return await need(ctx, 'GET', SP + 'CustomOverlay/Enable'); },
        SetCustomOverlayEnable: async function (payload, ctx) {
            await need(ctx, 'POST', SP + 'CustomOverlay/Enable', {enable: !!payload.enable});
            return true;
        },
        GetCustomOverlayPath: async function (payload, ctx) { return await need(ctx, 'GET', SP + 'CustomOverlay/Path'); },
        SetCustomOverlayPath: async function (payload, ctx) {
            await need(ctx, 'POST', SP + 'CustomOverlay/Path', {path: payload.path});
            return true;
        },
        GetCustomOverlayDefaultPath: async function (payload, ctx) { return await need(ctx, 'GET', SP + 'CustomOverlay/DefaultPath'); },

        // ---- Indicator / Broadcast ----
        GetIndicatorSupported: async function (payload, ctx) { return await need(ctx, 'GET', SP + 'Indicator/fps/Support'); },
        GetIndicatorOverlaySettings: async function (payload, ctx) { return await need(ctx, 'GET', SP + 'Indicator/fps/Settings'); },
        SetIndicatorOverlaySettings: async function (payload, ctx) {
            await need(ctx, 'POST', SP + 'Indicator/fps/Settings', payload.settings || payload);
            return true;
        },
        GetBroadcastSupported: async function (payload, ctx) {
            const reply = await soft(ctx, SP + 'Broadcast/Support', {support: false});
            return {supported: !!reply.support};
        },
        GetBroadcastEnableStatus: async function (payload, ctx) {
            return await soft(ctx, SP + 'Broadcast/Enable', {status: false});
        },
        GetBroadcastRunningStatus: async function (payload, ctx) {
            const reply = await soft(ctx, SP + 'Broadcast/Running', {running: false});
            return {status: !!reply.running, available: reply.available, unavailableReason: reply.unavailableReason};
        },
        GetNvCameraToggleState: async function (payload, ctx) {
            const reply = await soft(ctx, '/NvCamera/v.1.0/GetFreestyleSupport', {});
            return {enable: !!(reply.freestyleWhitelisted || reply.supported)};
        }
    };
};
