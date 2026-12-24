'use strict';
// ไคลเอนต์เรียก backend เดิม (NEXT ShadowPlay) ของ process นี้เองผ่าน HTTP loopback — ไม่ดึง route ภายในมาผูกกันโดยตรง
// จึงผ่าน localApiSecurity และ route-floor ชุดเดียวกับที่ UI เดิมใช้ และเทสต์แยกด้วย fake server ได้
const http = require('http');

module.exports = function createLegacyClient(options) {
    const opts = Object.assign({timeoutMs: 4000}, options || {});

    // คืน {status, body, text} เสมอ (ไม่ reject): status 0 = เรียกไม่ถึง backend
    function request(method, pathName, body, port) {
        return new Promise(resolve => {
            const data = body === undefined ? null : Buffer.from(JSON.stringify(body));
            const headers = {};
            if (data) {
                headers['Content-Type'] = 'application/json';
                headers['Content-Length'] = data.length;
            }
            const req = http.request({host: '127.0.0.1', port: port, method: method, path: pathName, headers: headers, agent: false}, res => {
                const chunks = [];
                res.on('data', chunk => chunks.push(chunk));
                res.on('end', () => {
                    const text = Buffer.concat(chunks).toString('utf8');
                    let parsed = null;
                    try {
                        parsed = JSON.parse(text);
                    } catch (e) {
                        parsed = null;
                    }
                    resolve({status: res.statusCode, body: parsed, text: text});
                });
                res.on('error', () => resolve({status: 0, body: null, text: ''}));
            });
            req.on('error', () => resolve({status: 0, body: null, text: ''}));
            req.setTimeout(opts.timeoutMs, () => req.destroy(new Error('timeout')));
            if (data) req.write(data);
            req.end();
        });
    }

    return {
        request: request,
        get: function (port, pathName) {
            return request('GET', pathName, undefined, port);
        },
        post: function (port, pathName, body) {
            return request('POST', pathName, body === undefined ? {} : body, port);
        }
    };
};
