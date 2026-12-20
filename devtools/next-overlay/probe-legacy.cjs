#!/usr/bin/env node
/*
 * probe-legacy.cjs — สำรวจ backend เดิม (GET เท่านั้น ไม่เปลี่ยนค่าใด) เพื่อดูว่า path ที่ adapter จะ map
 * มีอยู่จริงไหมและตอบรูปร่างอย่างไร
 *
 *   node probe-legacy.cjs [--port=59011] [--get=/path] (ซ้ำได้)
 */
'use strict';

const http = require('http');

const SP = '/ShadowPlay/v.1.0/';
const DEFAULT_PATHS = [
    '/health', '/ShadowPlay/v.1.0/Health',
    SP + 'Capture/State',
    ...['openshare', 'screenshot', 'recordtoggle', 'recordsave', 'dvrtoggle', 'mictoggle', 'ptt', 'cameratoggle',
        'fps', 'pmocoverlay', 'broadcasttoggle', 'overlayaswitch', 'modsui', 'nvcameraui', 'commentstoggle',
        'overlaytoggle', 'openfreestyle', 'statistics', 'toggle', 'push-to-talk', 'mic', 'webcam', 'overlay']
        .map(name => SP + 'Hotkey/' + name),
    SP + 'Hotkey/Monitor',
    SP + 'Microphone', SP + 'Microphone/Present', SP + 'Microphone/0/Settings',
    SP + 'RecordPaths', SP + 'Record/Enable', SP + 'Record/Running', SP + 'Record/Settings',
    SP + 'InstantReplay/Enable', SP + 'InstantReplay/Running', SP + 'InstantReplay/Settings',
    SP + 'Screenshot/Support',
    SP + 'Resolutions', SP + 'Resolutions/High', SP + 'Framerates', SP + 'BitRates/High/1080p',
    SP + 'DesktopCapture/Support', SP + 'DesktopCapture/Enable', SP + 'DesktopCapture/Status',
    SP + 'Webcam/Present', SP + 'Webcam/Enable', SP + 'Webcam/Shown',
    SP + 'Audio', SP + 'AudioSettings',
    SP + 'Highlights/Active', SP + 'Highlights/Customize', '/SDK/v.1.0/Highlights/Enable',
    SP + 'CustomOverlay/Support', SP + 'CustomOverlay/Enable', SP + 'CustomOverlay/Path', SP + 'CustomOverlay/DefaultPath',
    SP + 'Indicator/fps/Support', SP + 'Indicator/fps/Settings',
    SP + 'Broadcast/Enable', SP + 'Broadcast/Running', SP + 'Broadcast/Support',
    SP + 'Hevc/Support', SP + 'Hevc', SP + '4K/Support',
    '/NvCamera/v.1.0/GetFreestyleSupport', '/NvCamera/v.1.0/Compatible',
    '/Settings/v.1.0/Language',
    '/Hardware/v.1.0/Info', '/Hardware/v.1.0/Gpu', '/ShadowPlay/v.1.0/HardwareInfo',
    '/ShadowPlay/v1.0/OSC/GetCustomize/Record', '/ShadowPlay/v1.0/OSC/GetCustomize/InstantReplay'
];

function get(port, pathName) {
    return new Promise(resolve => {
        const req = http.request({host: '127.0.0.1', port: port, method: 'GET', path: pathName, agent: false}, res => {
            const chunks = [];
            res.on('data', chunk => chunks.push(chunk));
            res.on('end', () => resolve({status: res.statusCode, text: Buffer.concat(chunks).toString('utf8')}));
        });
        req.on('error', err => resolve({status: 0, text: err.code || err.message}));
        req.setTimeout(4000, () => req.destroy(new Error('timeout')));
        req.end();
    });
}

async function main() {
    const options = {port: 59011, get: []};
    for (const arg of process.argv.slice(2)) {
        const match = /^--([a-z]+)(?:=(.*))?$/.exec(arg);
        if (!match) continue;
        if (match[1] === 'get') options.get.push(match[2]);
        else options[match[1]] = match[2];
    }
    const paths = options.get.length ? options.get : DEFAULT_PATHS;
    for (const pathName of paths) {
        const reply = await get(Number(options.port), pathName);
        console.log(String(reply.status).padEnd(4) + pathName + '  ' + reply.text.replace(/\s+/g, ' ').slice(0, 260));
    }
}

main();
