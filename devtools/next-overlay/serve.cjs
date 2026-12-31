#!/usr/bin/env node
/*
 * NEXT Overlay harness — เปิด UI ใหม่ในเบราว์เซอร์ธรรมดาโดยไม่ต้องมี CEF host หรือ backend จริง
 *
 * ใช้ Node built-in อย่างเดียว ฟังเฉพาะ 127.0.0.1 และไม่แก้ไฟล์ใดใน bundle:
 *   /                         bundle ที่ <bundle> โดยฉีด crimson-shim.js เป็นสคริปต์แรกของ <head>
 *   POST /__crimson/<module>/<method>   ตอบจาก <mocks>/<module>/<method>.json แล้วบันทึก call
 *   POST /__crimson/host-log            คำสั่งระดับ host ที่หน้าส่ง (ตอบด้วย mock ใน shim)
 *   GET  /__crimson/events?since=N      long-poll ของเหตุการณ์ persistent
 *   POST /__crimson-push                {module, method, text|payload} = จำลอง push
 *   GET  /__crimson/calls               call log ทั้งหมด · POST /__crimson/calls/reset ล้าง
 *
 * ใช้ร่วมกับ START_HARNESS.cmd ซึ่งเปิด Edge โดยบล็อกชื่อโดเมนภายนอก (UI นี้ส่ง telemetry ไป NVIDIA)
 *
 *   node serve.cjs [--port=8124] [--host=127.0.0.1] [--adapter=<backend port>] [--bundle=<dir>] [--www=<dir>] [--shim=<file>] [--mocks=<dir>] [--out=<dir>]
 *
 * --adapter=59011   IPC ทุกตัวไป backend จริงของ NEXT Overlay แล้วเรียก backend เดิม (เปิดเฉพาะ 127.0.0.1 — ไม่มีรหัสผ่าน และคำสั่งจริงเช่น EnableRecord ผ่านได้)
 */
'use strict';

const http = require('http');
const fs = require('fs');
const path = require('path');

const ROOT = path.resolve(__dirname, '..', '..');
const DEFAULTS = {
    port: 8124,
    bundle: path.join(ROOT, 'PROJECT', '_BUILD', 'Overlay On-Screen Control', 'NEXT Overlay', 'osc'),
    shim: path.join(ROOT, 'PROJECT', '_BUILD', 'Overlay On-Screen Control', 'NEXT Overlay', 'shims', 'crimson-shim.js'),
    mocks: path.join(__dirname, 'mocks'),
    installedNvidiaWww: path.join(process.env.ProgramFiles || 'C:\\Program Files', 'NVIDIA Corporation', 'NVIDIA App', 'www'),
    out: path.join(__dirname, 'out')
};

const MIME = {
    '.html': 'text/html; charset=utf-8',
    '.js': 'text/javascript; charset=utf-8',
    '.mjs': 'text/javascript; charset=utf-8',
    '.css': 'text/css; charset=utf-8',
    '.json': 'application/json; charset=utf-8',
    '.map': 'application/json; charset=utf-8',
    '.txt': 'text/plain; charset=utf-8',
    '.svg': 'image/svg+xml',
    '.png': 'image/png',
    '.webp': 'image/webp',
    '.ico': 'image/x-icon',
    '.woff': 'font/woff',
    '.woff2': 'font/woff2',
    '.ttf': 'font/ttf',
    '.eot': 'application/vnd.ms-fontobject',
    '.mp4': 'video/mp4',
    '.webm': 'video/webm'
};

const INJECT = '<script src="/__crimson/config.js"></script>\n        <script src="/__crimson/crimson-shim.js"></script>\n        <script src="/__crimson/host-mock.js"></script>';
const MAX_BODY = 1024 * 1024;
const POLL_TIMEOUT_MS = 20000;

function parseArgs(argv) {
    const options = {};
    for (const arg of argv) {
        const match = /^--([a-z]+)(?:=(.*))?$/.exec(arg);
        if (match) options[match[1]] = match[2] === undefined ? true : match[2];
    }
    return options;
}

function createHarness(overrides) {
    const options = Object.assign({}, DEFAULTS, overrides);
    const bundle = path.resolve(options.bundle);
    const mocks = path.resolve(options.mocks);
    const shim = path.resolve(options.shim);
    // โฟลเดอร์ www ที่วางข้าง osc: ของโปรเจกต์ถ้ามี ไม่งั้นอ่านจาก NVIDIA App ที่ติดตั้งไว้แบบอ่านอย่างเดียว
    const www = [options.www, path.join(bundle, '..', 'www'), DEFAULTS.installedNvidiaWww]
        .filter(dir => typeof dir === 'string' && dir).map(dir => path.resolve(dir)).find(dir => fs.existsSync(path.join(dir, 'assets', 'config', 'config.json'))) || null;
    const out = path.resolve(options.out);
    const logFile = path.join(out, 'calls.jsonl');
    const pollTimeoutMs = Number(options.pollTimeoutMs) || POLL_TIMEOUT_MS;

    if (!fs.existsSync(path.join(bundle, 'index.html'))) {
        throw new Error('Bundle ไม่มี index.html: ' + bundle);
    }
    if (!fs.existsSync(shim)) throw new Error('ไม่พบ shim: ' + shim);
    fs.mkdirSync(out, {recursive: true});

    // ภาษาของ UI: เก็บต่อเบราว์เซอร์ใน cookie crimson_lang (คนอื่นเปิดหน้าเดียวกันไม่ต้องเปลี่ยนตาม)
    // ค่าใน out\harness-language.json เป็นค่าตั้งต้นสำหรับผู้ใช้ที่ยังไม่เคยเลือก · รายชื่อมาจาก osc\assets\i18n
    const LANGUAGE_COOKIE = 'crimson_lang=';
    const languageFile = path.join(out, 'harness-language.json');
    let language = null;
    try {
        language = JSON.parse(fs.readFileSync(languageFile, 'utf8')).languageCode || null;
    } catch (e) {
        language = null;
    }
    function requestLanguage(req) {
        const cookies = String(req.headers.cookie || '').split(';');
        for (const part of cookies) {
            const item = part.trim();
            if (item.startsWith(LANGUAGE_COOKIE)) {
                const code = decodeURIComponent(item.slice(LANGUAGE_COOKIE.length));
                if (/^[a-z]{2,3}_[A-Z]{2}$/.test(code)) return code;
            }
        }
        return language;
    }
    let locales = [];
    try {
        locales = fs.readdirSync(path.join(bundle, 'assets', 'i18n'))
            .filter(file => /^[a-z]{2,3}_[A-Z]{2}\.json$/.test(file)).map(file => file.slice(0, -5)).sort();
    } catch (e) {
        locales = [];
    }

    let calls = [];
    let seq = 0;
    const events = [];
    let eventSeq = 0;
    const waiters = [];

    // --adapter=<port>: IPC ทุกตัวไปที่ backend ของ NEXT Overlay ตัวจริง แล้วต่อ backend เดิมที่ <port> แทน mock
    const adapterPort = Number(options.adapter) || 0;
    const adapter = adapterPort
        ? require(path.join(ROOT, 'PROJECT', '_BUILD', 'Overlay On-Screen Control', 'NEXT Overlay', 'backend')).createAdapter({
            port: adapterPort, pollTimeoutMs: pollTimeoutMs, extraHead: ['/__crimson/host-mock.js'],
            log: message => console.log('[adapter] ' + message), onCall: record
        })
        : null;
    const HARNESS_ONLY = ['/__crimson/health', '/__crimson/host-log', '/__crimson-push', '/__crimson/calls', '/__crimson/calls/reset',
        '/__crimson/host-mock.js', '/__crimson/config.js'];

    function record(entry) {
        seq += 1;
        entry.seq = seq;
        entry.t = new Date().toISOString();
        calls.push(entry);
        fs.appendFile(logFile, JSON.stringify(entry) + '\n', () => {});
        const target = entry.module ? entry.module + '.' + entry.method : entry.command;
        const payload = entry.payload === undefined ? '' : ' ' + JSON.stringify(entry.payload).slice(0, 160);
        console.log('[' + seq + '] ' + (entry.persistent ? 'push ' : 'call ') + target + payload);
    }

    function defaultReply() {
        const file = path.join(mocks, '_default.json');
        if (fs.existsSync(file)) return JSON.parse(fs.readFileSync(file, 'utf8'));
        return {status: 200, text: '{}'};
    }

    function mockReply(req, module, method) {
        // ภาษาที่ผู้ใช้เลือกใน harness สำคัญกว่า mock
        if (!adapter && module === 'GraphicsSetting' && method === 'GetUserPreferredLanguage' && requestLanguage(req)) {
            return {status: 200, text: JSON.stringify({languageCode: requestLanguage(req)})};
        }
        const file = path.join(mocks, module, method + '.json');
        if (!fs.existsSync(file)) return defaultReply();
        return {status: 200, text: fs.readFileSync(file, 'utf8')};
    }

    function wake() {
        while (waiters.length && waiters[0].since < eventSeq) waiters.shift().resolve();
    }

    function readBody(req) {
        return new Promise((resolve, reject) => {
            const chunks = [];
            let size = 0;
            req.on('data', chunk => {
                size += chunk.length;
                if (size > MAX_BODY) {
                    reject(new Error('body too large'));
                    req.destroy();
                    return;
                }
                chunks.push(chunk);
            });
            req.on('end', () => {
                const text = Buffer.concat(chunks).toString('utf8');
                if (!text) return resolve(null);
                try {
                    resolve(JSON.parse(text));
                } catch (e) {
                    reject(new Error('invalid JSON body'));
                }
            });
            req.on('error', reject);
        });
    }

    function sendJson(res, status, value) {
        const text = JSON.stringify(value);
        res.writeHead(status, {'Content-Type': 'application/json; charset=utf-8', 'Content-Length': Buffer.byteLength(text), 'Cache-Control': 'no-store'});
        res.end(text);
    }

    function sendText(res, status, text, type) {
        res.writeHead(status, {'Content-Type': type || 'text/plain; charset=utf-8', 'Content-Length': Buffer.byteLength(text), 'Cache-Control': 'no-store'});
        res.end(text);
    }

    function serveFile(res, root, requested) {
        // ให้เฉพาะไฟล์ที่อยู่ใต้ root จริง
        const rel = path.relative(root, requested);
        if (rel.startsWith('..') || path.isAbsolute(rel)) return sendJson(res, 403, {message: 'forbidden'});
        fs.stat(requested, (err, stat) => {
            if (err || !stat.isFile()) return sendJson(res, 404, {message: 'not found'});
            res.writeHead(200, {
                'Content-Type': MIME[path.extname(requested).toLowerCase()] || 'application/octet-stream',
                'Content-Length': stat.size,
                'Cache-Control': 'no-store'
            });
            const stream = fs.createReadStream(requested);
            stream.on('error', () => res.destroy());
            stream.pipe(res);
        });
    }

    // path แบบExpress: /__crimson/:module/:method
    const IPC = /^\/__crimson\/([A-Za-z0-9_]+)\/([A-Za-z0-9_]+)$/;

    async function handle(req, res, parsed) {
        const route = parsed.pathname;

        if (route === '/__crimson/config.js') {
            const hint = [
                'window.__CRIMSON_CONFIG__ = {endpoint: "/__crimson", push: "poll"' + (adapter ? '' : ', hostLog: true') + '};',
                '// ป้ายบอกปุ่มของ harness มุมขวาล่าง' + (adapter ? '' : ' + ปุ่มเลือกภาษา'),
                'document.addEventListener("DOMContentLoaded", function () {',
                '    var bar = document.createElement("div");',
                '    bar.style.cssText = "position:fixed;right:12px;bottom:12px;z-index:2147483647;display:flex;align-items:center;gap:8px";',
                '    var hint = document.createElement("div");',
                '    hint.textContent = "NEXT Overlay harness  ·  Ctrl+Alt+O = เปิด/ปิด (จำลอง Alt+Z)";',
                '    hint.style.cssText = "background:#393939;color:#fff;font:13px sans-serif;padding:6px 10px;border-radius:4px;opacity:.85;pointer-events:none";',
                '    bar.appendChild(hint);',
                adapter ? '' : [
                    '    var sel = document.createElement("select");',
                    '    sel.title = "ภาษาของ UI";',
                    '    sel.style.cssText = "background:#393939;color:#fff;font:13px sans-serif;padding:6px;border:0;border-radius:4px";',
                    '    fetch("/__crimson/lang").then(function (r) { return r.json(); }).then(function (st) {',
                    '        st.locales.forEach(function (code) { var o = document.createElement("option"); o.value = code; o.textContent = code; if (code === st.language) o.selected = true; sel.appendChild(o); });',
                    '        sel.onchange = function () { document.cookie = "crimson_lang=" + sel.value + "; path=/; max-age=31536000"; location.reload(); };',
                    '    });',
                    '    bar.appendChild(sel);'
                ].join('\n'),
                '    document.body.appendChild(bar);',
                '});',
                ''
            ].join('\n');
            return sendText(res, 200, hint, MIME['.js']);
        }
        if (route === '/__crimson/lang' && req.method === 'GET') return sendJson(res, 200, {language: requestLanguage(req), locales: locales});
        // POST = ตั้งค่าตั้งต้นของ server (คนที่ยังไม่เคยเลือก) — ผู้ใช้แต่ละคนเก็บใน cookie ของตัวเอง
        if (route === '/__crimson/lang' && req.method === 'POST') {
            const body = await readBody(req);
            const code = body && body.languageCode;
            if (typeof code !== 'string' || !/^[a-z]{2,3}_[A-Z]{2}$/.test(code)) return sendJson(res, 400, {message: 'need {languageCode: "th_TH"}'});
            language = code;
            fs.writeFileSync(languageFile, JSON.stringify({languageCode: code}));
            console.log('[lang] UI language -> ' + code);
            return sendJson(res, 200, {ok: true, language: code});
        }
        if (route === '/__crimson/crimson-shim.js') return serveFile(res, path.dirname(shim), shim);
        if (route === '/__crimson/host-mock.js') return serveFile(res, __dirname, path.join(__dirname, 'host-mock.js'));
        if (route === '/__crimson/health') {
            // unknown = method ที่ UI เรียกแต่ adapter ยังไม่มี handler (โหมด adapter เท่านั้น)
            return sendJson(res, 200, {ok: true, calls: calls.length, adapter: !!adapter, unknown: adapter ? adapter.unknown : {}});
        }

        if (route === '/__crimson/host-log' && req.method === 'POST') {
            const body = await readBody(req);
            record({kind: 'host', command: body && body.command, persistent: !!(body && body.persistent),
                request: body && body.request});
            return sendJson(res, 200, {ok: true});
        }
        if (route === '/__crimson-push' && req.method === 'POST') {
            const body = await readBody(req);
            if (!body || typeof body.module !== 'string' || typeof body.method !== 'string') {
                return sendJson(res, 400, {message: 'need {module, method, text|payload}'});
            }
            if (adapter) {
                adapter.bus.push(body.module, body.method, typeof body.text === 'string' ? body.text : body.payload);
            } else {
                eventSeq += 1;
                events.push({id: eventSeq, module: body.module, method: body.method,
                    text: typeof body.text === 'string' ? body.text : JSON.stringify(body.payload === undefined ? null : body.payload)});
                wake();
            }
            record({kind: 'inject', module: body.module, method: body.method, payload: body.payload, text: body.text});
            return sendJson(res, 200, {ok: true});
        }
        // โหมด adapter: IPC และ long-poll เป็นของ backend ตัวจริง (route ของ harness เองยังทำงานเหมือนเดิม)
        if (adapter && route.startsWith('/__crimson/') && HARNESS_ONLY.indexOf(route) < 0) {
            return await adapter(req, res, () => sendJson(res, 404, {message: 'unknown harness route'}));
        }

        if (route === '/__crimson/events') {
            const since = Number(parsed.searchParams.get('since')) || 0;
            const ready = events.filter(ev => ev.id > since);
            if (ready.length || req.headers['x-crimson-wait'] !== '1') return sendJson(res, 200, ready);
            return await new Promise(resolve => {
                const finish = () => resolve(sendJson(res, 200, events.filter(ev => ev.id > since)));
                const waiter = {since: eventSeq, resolve: finish};
                waiters.push(waiter);
                setTimeout(() => {
                    // ถูกปลุกด้วยเหตุการณ์แล้ว คำขอนี้จบไปแล้ว ห้ามตอบซ้ำ (ตอบซ้ำครั้งหนึ่งเคยทำให้ server crash)
                    const index = waiters.indexOf(waiter);
                    if (index < 0) return;
                    waiters.splice(index, 1);
                    finish();
                }, pollTimeoutMs);
            });
        }
        if (route === '/__crimson/calls' && req.method === 'GET') return sendJson(res, 200, calls);
        if (route === '/__crimson/calls/reset' && req.method === 'POST') {
            calls = [];
            return sendJson(res, 200, {ok: true});
        }

        const ipc = IPC.exec(route);
        if (ipc) {
            if (req.method !== 'POST') return sendJson(res, 405, {message: 'POST only'});
            const body = await readBody(req);
            const persistent = req.headers['x-crimson-persistent'] === '1';
            record({kind: 'ipc', module: ipc[1], method: ipc[2], persistent: persistent, payload: body});
            // การลงทะเบียนช่อง push ที่ไม่มี mock = ยังไม่มีเหตุการณ์แรก
            const hasMock = fs.existsSync(path.join(mocks, ipc[1], ipc[2] + '.json'));
            const reply = hasMock ? mockReply(req, ipc[1], ipc[2]) : (persistent ? {status: 200, text: 'null'} : defaultReply());
            return sendText(res, reply.status, reply.text, 'application/json; charset=utf-8');
        }

        if (route === '/__crimson' || route.startsWith('/__crimson/')) return sendJson(res, 404, {message: 'unknown harness route'});

        // UI ใหม่อ่าน config ของแอปจาก ../www/assets/config/config.json — โครงเดียวกับ NVIDIA App
        if (www && (route === '/www' || route.startsWith('/www/'))) {
            return serveFile(res, www, path.resolve(www, '.' + (route === '/www' ? '/' : decodeURIComponent(route.slice(4)))));
        }
        if (route === '/' || route === '/index.html') {
            const html = fs.readFileSync(path.join(bundle, 'index.html'), 'utf8');
            if (!/<head[^>]*>/i.test(html)) return sendJson(res, 500, {message: 'index.html ไม่มี <head>'});
            return sendText(res, 200, html.replace(/<head([^>]*)>/i, '<head$1>\n        ' + INJECT), MIME['.html']);
        }
        return serveFile(res, bundle, path.resolve(bundle, '.' + decodeURIComponent(route)));
    }

    const server = http.createServer((req, res) => {
        const parsed = new URL(req.url, 'http://127.0.0.1');
        handle(req, res, parsed).catch(err => {
            if (!res.headersSent) sendJson(res, 400, {message: err.message});
            else res.end();
        });
    });
    server.on('close', () => waiters.forEach(waiter => waiter.resolve()));

    return {server, port: options.port, bundle, www, mocks, shim, out, adapter};
}

function main() {
    const options = Object.assign({}, DEFAULTS, parseArgs(process.argv.slice(2)));
    options.port = Number(options.port) || DEFAULTS.port;
    const harness = createHarness(options);
    // ค่าตั้งต้นฟังเฉพาะ 127.0.0.1; --host=0.0.0.0 เพื่อให้เครื่องอื่นเปิดดูได้ (harness ไม่มีรหัสผ่าน และตอบค่าจำลองอย่างเดียว)
    const host = typeof options.host === 'string' && options.host ? options.host : '127.0.0.1';
    // harness ของนักพัฒนา: บันทึกข้อผิดพลาดที่ไม่ได้จับไว้แล้วทำงานต่อ ดีกว่าปล่อยให้หน้าต่างที่เปิดอยู่ตายเงียบ ๆ
    process.on('uncaughtException', err => {
        console.error('[harness] uncaught exception: ' + (err && err.stack || err));
    });
    harness.server.listen(harness.port, host, () => {
        console.log('NEXT Overlay harness: http://' + (host === '0.0.0.0' ? '127.0.0.1' : host) + ':' + harness.port + '/ (listening on ' + host + ')');
        console.log('  bundle ' + harness.bundle);
        console.log('  www    ' + (harness.www || '(none)'));
        console.log('  mocks  ' + harness.mocks);
        console.log('  log    ' + path.join(harness.out, 'calls.jsonl'));
    });
}

module.exports = {createHarness, DEFAULTS, MIME};
if (require.main === module) main();
