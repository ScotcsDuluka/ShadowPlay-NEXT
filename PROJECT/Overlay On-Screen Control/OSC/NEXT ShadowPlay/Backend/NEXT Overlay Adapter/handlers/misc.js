'use strict';
// โมดูลนอก ShareServer ที่ UI เรียกตอนบูตเมนูหลัก — ค่ามาจาก backend เดิมหรือจากเครื่องนี้โดยตรง ไม่มีค่าปลอม
const fs = require('fs');
const os = require('os');
const path = require('path');

const SP = '/ShadowPlay/v.1.0/';

// ค่าคงที่ที่บอกว่า "ไม่มีใน ShadowPlay NEXT" — UI จะซ่อน/ปิด tile นั้น
const NONE = {supported: false};
const yes = async function () { return true; };
const kvStore = new Map();

// ระบบภาษา: backend เดิมเก็บ "en-US" / "th-TH"
async function language(ctx) {
    const reply = await ctx.legacy.get(ctx.port, '/Settings/v.1.0/Language');
    return reply.status === 200 && reply.body && reply.body.language ? reply.body.language : 'en-US';
}

function systemInfo(payload) {
    const wanted = payload && Array.isArray(payload.keys) ? payload.keys : [];
    const cpu = os.cpus();
    const values = {
        CPUName: cpu.length ? cpu[0].model.replace(/\s+/g, ' ').trim() : '',
        OSName: 'Windows', OSVersion: os.release(), OSBuildNumber: (os.release().split('.')[2] || ''),
        PhysicalMemoryCapacity: os.totalmem(), Platform: 'Windows', ProcessorArchitecture: os.arch() === 'x64' ? 'x64' : 'x86',
        SystemName: os.hostname(), DeviceType: 'Desktop', ConfidenceInBrowser: true, IsBrowserForged: false,
        ProductVersion: '1.0', ProductName: 'ShadowPlay NEXT', Make: '', Model: 'NEXT',
        BrowserNameNative: 'ShadowPlay NEXT OSC', BrowserVersionNative: process.versions.chrome || ''
    };
    const out = {};
    wanted.forEach(function (key) {
        if (Object.prototype.hasOwnProperty.call(values, key)) out[key] = values[key];
    });
    return out;
}

module.exports = {
    SystemInfo: {
        GetSystemInfo: async function (payload) { return systemInfo(payload); },
        // backend เดิมไม่มี device id ของ NVIDIA — ให้ค่าคงที่ของเครื่องนี้ ไม่ได้ลงทะเบียนกับใคร
        GetDeviceId: async function () { return {DeviceId: 'shadowplay-next-local', deviceId: 'shadowplay-next-local'}; },
        GetBrowserInfo: async function () {
            return {BrowserNameNative: 'ShadowPlay NEXT OSC', BrowserVersionNative: process.versions.chrome || ''};
        }
    },

    GraphicsSetting: {
        GetUserPreferredLanguage: async function (payload, ctx) { return {languageCode: await language(ctx)}; },
        SetUserPreferredLanguage: async function (payload, ctx) {
            const code = payload && payload.languageCode || payload && payload.language;
            const reply = await ctx.legacy.post(ctx.port, '/Settings/v.1.0/Language', {language: code});
            if (reply.status !== 200) throw require('../errors').fromLegacy(reply);
            return true;
        },
        GetAIDVCSupport: async function () { return {supported: false}; },
        GetAIHDRSupport_V2: async function () { return NONE; },
        GetNIS2State: async function () { return {enabled: false}; }
    },

    // โฟลเดอร์วิดีโอของ backend เดิม; capacity = ที่ว่างของไดรฟ์นั้น (อ่านไม่ได้ = 0)
    Gallery: {
        GetFolderListing: async function (payload, ctx) {
            const AdapterError = require('../errors');
            const settings = await ctx.legacy.get(ctx.port, SP + 'RecordPaths');
            if (settings.status !== 200) throw AdapterError.fromLegacy(settings);
            const videos = settings.body && settings.body.videos;
            if (typeof videos !== 'string' || !videos.trim())
                throw new AdapterError(503, 'GALLERY_PATH_UNAVAILABLE');
            const supplied = payload && payload.directory;
            if (supplied !== undefined && supplied !== null && typeof supplied !== 'string')
                throw new AdapterError(400, 'INVALID_GALLERY_DIRECTORY');
            const requested = supplied && supplied.trim() ? supplied : videos;
            const real = function (name) {
                return new Promise(function (resolve, reject) {
                    fs.realpath(name, function (err, result) { if (err) reject(err); else resolve(result); });
                });
            };
            const relative = function (base, child) {
                const rel = path.relative(base, child);
                return rel !== '..' && !rel.startsWith('..' + path.sep) && !path.isAbsolute(rel);
            };
            if (!path.isAbsolute(requested) || !relative(path.resolve(videos), path.resolve(requested)))
                throw new AdapterError(403, 'GALLERY_DIRECTORY_OUTSIDE_CAPTURE_ROOT');
            let canonicalRoot, canonicalFolder;
            try {
                canonicalRoot = await real(videos);
                canonicalFolder = await real(requested);
            } catch (err) {
                if (err && err.code === 'ENOENT') throw new AdapterError(404, 'GALLERY_DIRECTORY_NOT_FOUND');
                throw new AdapterError(503, 'GALLERY_DIRECTORY_UNAVAILABLE');
            }
            if (!relative(canonicalRoot, canonicalFolder))
                throw new AdapterError(403, 'GALLERY_DIRECTORY_OUTSIDE_CAPTURE_ROOT');
            const reply = await ctx.legacy.post(ctx.port, '/Gallery/v.1.2/GetFolderListing', {
                directory: canonicalFolder,
                shouldGetOnlyNv: !!(payload && payload.shouldGetOnlyNv),
                excludeDirectoryType: payload && payload.excludeDirectoryType
            });
            if (reply.status !== 200) throw AdapterError.fromLegacy(reply);
            if (!reply.body || !Array.isArray(reply.body.directories) || !Array.isArray(reply.body.files))
                throw new AdapterError(502, 'INVALID_GALLERY_RESPONSE');
            return {directories: reply.body.directories, files: reply.body.files};
        },
        GetSettings: async function (payload, ctx) {
            const reply = await ctx.legacy.get(ctx.port, SP + 'RecordPaths');
            const videos = reply.status === 200 && reply.body && reply.body.videos || '';
            const temp = reply.status === 200 && reply.body && reply.body.tempFiles || '';
            let capacity = 0;
            try {
                const root = path.parse(path.resolve(videos || temp)).root || 'C:\\';
                capacity = fs.statfsSync ? fs.statfsSync(root).bavail * fs.statfsSync(root).bsize : 0;
            } catch (e) {
                capacity = 0;
            }
            return {settings: {path: videos, tempFolderPath: temp, capacity: capacity}};
        }
    },

    NvPerfMon: {
        GetRLAMonitorSupport: async function () { return NONE; },
        CheckRLASupportedDriver: async function () { return NONE; },
        GetGpuInfo: async function () { return {gpus: []}; },
        GetDefaultLoggingPath: async function () {
            const dir = path.join(process.env.LOCALAPPDATA || os.tmpdir(), 'ShadowPlay NEXT', 'Logs');
            return {path: {logpath: dir}};
        },
        SetMetricSampleSize: yes
    },

    NvCamera: {
        GetFreestyleWhitelisted: async function (payload, ctx) {
            const reply = await ctx.legacy.get(ctx.port, '/NvCamera/v.1.0/GetFreestyleSupport');
            return {whitelisted: !!(reply.status === 200 && reply.body && reply.body.freestyleWhitelisted)};
        },
        SetNvCameraConfig: yes
    },

    // ไม่มีบัญชี NVIDIA ใน ShadowPlay NEXT — consent = ไม่ให้ ไม่มี userId
    NvAccount: {
        GetUserAccountAndDeviceConsent: async function () { return {deviceConsent: false, accountConsent: false, userId: ''}; }
    },

    NvCplDisplayPlugin: {GetDDSState: async function () { return {enabled: false}; }},

    // ค่าคีย์-ค่าของหน้า UI เก็บในหน่วยความจำของ process นี้ (ไม่มีไฟล์ของ NVIDIA เกี่ยวข้อง)
    NvKVStorage: {
        Read: async function (payload) {
            if (!kvStore.has(payload && payload.key)) return null;
            return kvStore.get(payload.key);
        },
        Write: async function (payload) {
            if (payload && typeof payload.key === 'string') {
                if (payload.value === null || payload.value === undefined) kvStore.delete(payload.key);
                else kvStore.set(payload.key, payload.value);
            }
            return true;
        }
    },
    Rise: {
        RiseSupported: async function () { return NONE; },
        VqVoiceQuerySupported: async function () { return NONE; },
        GameAssistSupported: async function () { return NONE; }
    },
    Diagnostics: {SendExceptionInfo: yes},
    NvLocalizedConfig: {GetLocalizationData: async function () { return {}; }}
};
