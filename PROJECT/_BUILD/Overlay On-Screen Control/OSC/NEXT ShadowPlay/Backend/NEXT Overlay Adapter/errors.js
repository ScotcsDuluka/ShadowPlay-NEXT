'use strict';
// ข้อผิดพลาดของ adapter: status = HTTP ที่ตอบหน้า UI, codeText = รหัสที่ส่งให้ onFailure ของ cefQuery
function AdapterError(status, codeText, detail) {
    this.name = 'AdapterError';
    this.status = status;
    this.codeText = codeText;
    this.detail = detail;
    this.message = codeText + (detail ? ': ' + detail : '');
    if (Error.captureStackTrace) Error.captureStackTrace(this, AdapterError);
}
AdapterError.prototype = Object.create(Error.prototype);
AdapterError.prototype.constructor = AdapterError;

// ไม่มีใน backend เดิม (ของ NVIDIA App ล้วน ๆ) — ตอบ 501 ไม่ตอบ true ลอย ๆ
AdapterError.unsupported = function (module, method) {
    return new AdapterError(501, 'UNSUPPORTED_IN_NEXT', module + '.' + method);
};

// แปลคำตอบของ backend เดิม (410 RECORD_DISABLED, 503 NVCONTAINER_UNAVAILABLE, 404 ...) เป็นข้อผิดพลาดของ adapter
AdapterError.fromLegacy = function (reply) {
    const body = reply.body;
    const code = reply.status === 0
        ? 'BACKEND_UNREACHABLE'
        : (body && (body.codeText || body.code || body.message)) || ('HTTP_' + reply.status);
    return new AdapterError(reply.status || 502, String(code), reply.text && reply.text.slice(0, 200));
};

module.exports = AdapterError;
