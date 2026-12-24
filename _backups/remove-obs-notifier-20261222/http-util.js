'use strict';
// ตัวช่วย HTTP ของ adapter — ไม่พึ่ง express เพื่อให้ harness (Node built-in) ใช้ตัวเดียวกันได้
const fs = require('fs');
const path = require('path');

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
    '.eot': 'application/vnd.ms.font-eot',
    '.mp4': 'video/mp4',
    '.webm': 'video/webm'
};

function sendJson(res, status, value) {
    const text = JSON.stringify(value);
    res.writeHead(status, {'Content-Type': 'application/json; charset=utf-8', 'Content-Length': Buffer.byteLength(text), 'Cache-Control': 'no-store'});
    res.end(text);
}

function sendText(res, status, text, type) {
    const body = Buffer.from(text, 'utf8');
    res.writeHead(status, {'Content-Type': type || MIME['.txt'], 'Content-Length': body.length, 'Cache-Control': 'no-store'});
    res.end(body);
}

function readJsonBody(req, maxBytes) {
    const max = maxBytes || 1024 * 1024;
    return new Promise((resolve, reject) => {
        const chunks = [];
        let size = 0;
        req.on('data', chunk => {
            size += chunk.length;
            if (size > max) {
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

// ให้เฉพาะไฟล์ที่อยู่ใต้ root จริง
function serveStatic(res, root, requested) {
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

// ฉีดสคริปต์ของเราเป็นสคริปต์แรกของ <head> — bundle ต้นฉบับไม่ถูกแก้
function injectHead(html, scripts, styles) {
    if (!/<head[^>]*>/i.test(html)) throw new Error('index.html ไม่มี <head>');
    const tags = (styles || []).map(href => '<link rel="stylesheet" href="' + href + '">')
        .concat(scripts.map(src => '<script src="' + src + '"></script>'));
    return html.replace(/<head([^>]*)>/i, '<head$1>\n        ' + tags.join('\n        '));
}

module.exports = {MIME: MIME, sendJson: sendJson, sendText: sendText, readJsonBody: readJsonBody, serveStatic: serveStatic, injectHead: injectHead};
