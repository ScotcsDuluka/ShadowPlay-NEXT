#!/usr/bin/env node
/*
 * capture.cjs — เปิด UI ใหม่ใน Edge แบบไม่โชว์หน้าต่าง แล้วบันทึกสิ่งที่หน้าทำในช่วงแรก
 *
 * ใช้คู่กับ serve.cjs (ต้องรันอยู่ก่อน) และใช้ Node built-in อย่างเดียว (CDP ผ่าน WebSocket ในตัว)
 *   out/screenshot.png   ภาพหน้าจอหลังรอ <ms>
 *   out/console.log      console และข้อผิดพลาดของหน้า
 *   out/network.log      คำขอที่หน้าพยายามส่งออก (ถูกบล็อกด้วย --host-resolver-rules)
 *   out/page.txt         URL, title และข้อความบนหน้า
 *   out/calls.json       call log ของ harness ในขณะนั้น
 *
 * Edge ถูกเปิดด้วย profile แยกใต้ out\ จึงไม่แตะ profile ของผู้ใช้ และปิดเมื่อจบ
 *
 *   node capture.cjs [--url=http://127.0.0.1:8124/] [--ms=12000] [--out=<dir>] [--width=1920] [--height=1080]
 *                     [--push=<ms>:<Module.Method>:<json>] ...   จำลอง push ของ backend เมื่อครบ <ms> หลังเปิดหน้า
 *                     [--shot=<ms>:<ชื่อไฟล์>] ...                บันทึกภาพหน้าจอเพิ่มเมื่อครบ <ms> เป็น out\<ชื่อไฟล์>.png
 *   เช่น --push=4000:ShareServer.RegisterWindowStateChangeNotifications:{"windowMsg":"overlayToggle"}
 */
'use strict';

const {spawn, execFileSync} = require('child_process');
const fs = require('fs');
const path = require('path');

const DEFAULTS = {
    url: 'http://127.0.0.1:8124/',
    ms: 12000,
    out: path.join(__dirname, 'out'),
    width: 1920,
    height: 1080,
    debugPort: 9333
};

function parseArgs(argv) {
    const options = {};
    for (const arg of argv) {
        const match = /^--([a-z]+)(?:=(.*))?$/.exec(arg);
        if (!match) continue;
        // --push และ --shot ให้ได้หลายครั้ง
        if (match[1] === 'push' || match[1] === 'shot') (options[match[1]] = options[match[1]] || []).push(match[2]);
        else options[match[1]] = match[2] === undefined ? true : match[2];
    }
    return options;
}

function findEdge() {
    const candidates = [
        path.join(process.env['ProgramFiles(x86)'] || '', 'Microsoft', 'Edge', 'Application', 'msedge.exe'),
        path.join(process.env.ProgramFiles || '', 'Microsoft', 'Edge', 'Application', 'msedge.exe')
    ];
    const found = candidates.find(file => file && fs.existsSync(file));
    if (!found) throw new Error('ไม่พบ msedge.exe');
    return found;
}

function sleep(ms) {
    return new Promise(resolve => setTimeout(resolve, ms));
}

// CDP แบบพอใช้: ส่งคำสั่งแล้วรอผลตาม id เก็บ event ผ่าน callback
function connect(wsUrl, onEvent) {
    const ws = new WebSocket(wsUrl);
    const pending = new Map();
    let nextId = 0;
    ws.addEventListener('message', event => {
        const message = JSON.parse(event.data);
        if (message.id && pending.has(message.id)) {
            const {resolve, reject} = pending.get(message.id);
            pending.delete(message.id);
            if (message.error) reject(new Error(message.error.message));
            else resolve(message.result);
        } else if (message.method) {
            onEvent(message.method, message.params);
        }
    });
    const opened = new Promise((resolve, reject) => {
        ws.addEventListener('open', resolve);
        ws.addEventListener('error', () => reject(new Error('ไม่เชื่อมต่อ CDP ได้: ' + wsUrl)));
    });
    return {
        opened,
        send(method, params) {
            const id = ++nextId;
            return new Promise((resolve, reject) => {
                pending.set(id, {resolve, reject});
                ws.send(JSON.stringify({id, method, params: params || {}}));
            });
        },
        close() { ws.close(); }
    };
}

function describeRemoteObject(arg) {
    if (!arg) return '';
    if ('value' in arg) return typeof arg.value === 'string' ? arg.value : JSON.stringify(arg.value);
    if (arg.unserializableValue !== undefined) return String(arg.unserializableValue);
    return arg.description || (arg.type === 'undefined' ? 'undefined' : '<' + arg.type + '>');
}

async function main() {
    const options = Object.assign({}, DEFAULTS, parseArgs(process.argv.slice(2)));
    for (const key of ['ms', 'width', 'height', 'debugPort']) options[key] = Number(options[key]) || DEFAULTS[key];
    const out = path.resolve(options.out);
    fs.mkdirSync(out, {recursive: true});
    const harnessBase = new URL(options.url).origin;

    const edge = findEdge();
    const child = spawn(edge, [
        '--headless=new',
        '--remote-debugging-port=' + options.debugPort,
        '--user-data-dir=' + path.join(out, 'profile'),
        // UI นี้ส่ง telemetry ไป NVIDIA: บล็อกทุกชื่อโดเมนยกเว้น loopback
        '--host-resolver-rules=MAP * ~NOTFOUND , EXCLUDE localhost, EXCLUDE 127.0.0.1',
        '--no-first-run',
        '--no-default-browser-check',
        '--disable-extensions',
        '--disable-sync',
        '--window-size=' + options.width + ',' + options.height,
        '--force-device-scale-factor=1',
        'about:blank'
    ], {stdio: 'ignore'});

    const consoleLines = [];
    const externalRequests = [];
    try {
        let version = null;
        for (let attempt = 0; attempt < 60 && !version; attempt++) {
            try {
                const res = await fetch('http://127.0.0.1:' + options.debugPort + '/json/version');
                if (res.ok) version = await res.json();
            } catch (e) {
                await sleep(250);
            }
        }
        if (!version) throw new Error('Edge ไม่เปิด CDP port');

        const target = await (await fetch('http://127.0.0.1:' + options.debugPort + '/json/new?about:blank', {method: 'PUT'})).json();
        const cdp = connect(target.webSocketDebuggerUrl, (method, params) => {
            if (method === 'Runtime.consoleAPICalled') {
                const text = (params.args || []).map(describeRemoteObject).join(' ');
                consoleLines.push('[' + params.type + '] ' + text);
            } else if (method === 'Runtime.exceptionThrown') {
                const detail = params.exceptionDetails || {};
                consoleLines.push('[exception] ' + (detail.exception && (detail.exception.description || detail.exception.value) || detail.text));
            } else if (method === 'Log.entryAdded') {
                const entry = params.entry || {};
                consoleLines.push('[log:' + entry.level + '] ' + entry.text + (entry.url ? '  ' + entry.url : ''));
            } else if (method === 'Network.requestWillBeSent') {
                const requestUrl = params.request && params.request.url;
                if (requestUrl && !/^https?:\/\/(127\.0\.0\.1|localhost)[:/]/.test(requestUrl) && !/^(data|blob|about):/.test(requestUrl)) {
                    externalRequests.push(requestUrl);
                }
            }
        });
        await cdp.opened;
        await cdp.send('Runtime.enable');
        await cdp.send('Page.enable');
        await cdp.send('Log.enable');
        await cdp.send('Network.enable');
        await cdp.send('Emulation.setDeviceMetricsOverride', {width: options.width, height: options.height, deviceScaleFactor: 1, mobile: false});

        console.log('navigate ' + options.url + ' then wait ' + options.ms + ' ms');
        await fetch(harnessBase + '/__crimson/calls/reset', {method: 'POST'}).catch(() => {});
        await cdp.send('Page.navigate', {url: options.url});

        // จำลอง push ของ backend ที่เวลาที่กำหนด: <ms>:<Module.Method>:<json>
        const pushes = (Array.isArray(options.push) ? options.push : []).map(spec => {
            const match = /^(\d+):([A-Za-z0-9_]+)\.([A-Za-z0-9_]+):([\s\S]*)$/.exec(spec);
            if (!match) throw new Error('--push ต้องเป็น <ms>:<Module.Method>:<json>');
            return {at: Number(match[1]), module: match[2], method: match[3], payload: JSON.parse(match[4])};
        }).sort((a, b) => a.at - b.at);
        // ภาพหน้าจอระหว่างทาง: <ms>:<ชื่อไฟล์> (ไม่มี .png)
        const shots = (Array.isArray(options.shot) ? options.shot : []).map(spec => {
            const match = /^(\d+):([A-Za-z0-9_-]+)$/.exec(spec);
            if (!match) throw new Error('--shot ต้องเป็น <ms>:<ชื่อไฟล์>');
            return {at: Number(match[1]), name: match[2]};
        });
        const timeline = pushes.map(push => ({
            at: push.at,
            run: async () => {
                await fetch(harnessBase + '/__crimson-push', {method: 'POST', headers: {'Content-Type': 'application/json'}, body: JSON.stringify(push)});
                console.log('push -> ' + push.module + '.' + push.method + ' ' + JSON.stringify(push.payload));
            }
        })).concat(shots.map(shot => ({
            at: shot.at,
            run: async () => {
                const frame = await cdp.send('Page.captureScreenshot', {format: 'png'});
                fs.writeFileSync(path.join(out, shot.name + '.png'), Buffer.from(frame.data, 'base64'));
                console.log('shot -> ' + shot.name + '.png');
            }
        }))).sort((a, b) => a.at - b.at);
        const started = Date.now();
        for (const item of timeline) {
            const wait = item.at - (Date.now() - started);
            if (wait > 0) await sleep(wait);
            await item.run();
        }
        const remaining = options.ms - (Date.now() - started);
        if (remaining > 0) await sleep(remaining);

        const shot = await cdp.send('Page.captureScreenshot', {format: 'png'});
        fs.writeFileSync(path.join(out, 'screenshot.png'), Buffer.from(shot.data, 'base64'));

        const evaluate = async expression => {
            const result = await cdp.send('Runtime.evaluate', {expression, returnByValue: true});
            return result.result && result.result.value;
        };
        const page = {
            url: await evaluate('location.href'),
            title: await evaluate('document.title'),
            readyState: await evaluate('document.readyState'),
            resources: await evaluate('performance.getEntriesByType("resource").length'),
            text: await evaluate('document.body ? document.body.innerText.slice(0, 3000) : ""')
        };
        cdp.close();

        fs.writeFileSync(path.join(out, 'console.log'), consoleLines.join('\n') + '\n');
        fs.writeFileSync(path.join(out, 'network.log'), Array.from(new Set(externalRequests)).join('\n') + '\n');
        fs.writeFileSync(path.join(out, 'page.txt'),
            'url: ' + page.url + '\ntitle: ' + page.title + '\nreadyState: ' + page.readyState + '\nresources: ' + page.resources + '\n--- innerText ---\n' + page.text + '\n');

        let calls = [];
        try {
            const res = await fetch(harnessBase + '/__crimson/calls');
            if (res.ok) calls = await res.json();
        } catch (e) {
            consoleLines.push('[harness] อ่าน call log ไม่ได้: ' + e.message);
        }
        fs.writeFileSync(path.join(out, 'calls.json'), JSON.stringify(calls, null, 2) + '\n');

        console.log('page url: ' + page.url + '  resources: ' + page.resources);
        console.log('console lines: ' + consoleLines.length + '   external requests (blocked): ' + new Set(externalRequests).size);
        console.log('calls: ' + calls.length);
        for (const call of calls) {
            const target = call.module ? call.module + '.' + call.method : call.command;
            const flag = call.persistent ? ' [push]' : '';
            const payload = call.payload === undefined ? '' : ' ' + JSON.stringify(call.payload).slice(0, 200);
            console.log('  ' + String(call.seq).padStart(3) + ' ' + (call.kind === 'host' ? 'host ' : call.kind === 'inject' ? 'inj  ' : 'ipc  ') + target + flag + payload);
        }
    } finally {
        try {
            execFileSync('taskkill.exe', ['/PID', String(child.pid), '/T', '/F'], {stdio: 'ignore'});
        } catch (e) {
            child.kill();
        }
    }
}

main().catch(err => {
    console.error('capture failed: ' + err.message);
    process.exitCode = 1;
});
