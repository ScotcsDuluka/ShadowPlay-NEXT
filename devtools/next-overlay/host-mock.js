/*
 * host-mock.js — คำตอบแทน host (NEXT OSC) ของ harness เท่านั้น ไม่ได้ใช้ใน production
 * ปรับคำตอบได้เลย แล้วรีเฟรชหน้า harness คำสั่งที่ไม่มีในนี้จะถูกบันทึกและตอบ "{}"
 * ค่าที่เป็น function จะได้รับ (cmd, opts): เรียก opts.onSuccess(text) เอง คำสั่ง persistent ถูกเรียกซ้ำได้
 */
(function (global) {
'use strict';

function modulesActive() {
    var modules = ['ApplicationControl', 'SystemInfo', 'NvLocalizedConfig', 'ShareServer', 'Gallery',
        'NvCamera', 'NvPerfMon', 'DesktopNotification', 'ClientNotification'];
    return JSON.stringify({modules: modules.map(function (name) { return {module: name, state: 'active'}; })});
}

global.__CRIMSON_HOST_MOCK__ = {
    // เหตุการณ์แรก = รายชื่อ module ที่พร้อม ภาษาของหน้ารอส่วนนี้
    QUERY_IPC_MODULES_ACTIVE_NOTIFICATION: function (cmd, opts) { opts.onSuccess(modulesActive()); },
    QUERY_BROWSER_INFO: {browserName: 'Chrome', browserVersion: '128.0.0.0'}
};

// จำลองปุ่มลัด Alt+Z ของ host ด้วย Ctrl+Alt+O: ส่ง push ตัวเดียวกับที่ backend เดิมใช้เปิด/ปิด overlay
document.addEventListener('keydown', function (event) {
    if (event.ctrlKey && event.altKey && !event.shiftKey && event.code === 'KeyO') {
        event.preventDefault();
        fetch('/__crimson-push', {
            method: 'POST',
            headers: {'Content-Type': 'application/json'},
            body: JSON.stringify({
                module: 'ShareServer',
                method: 'RegisterWindowStateChangeNotifications',
                payload: {windowMsg: 'overlayToggle'}
            })
        });
    }
});
})(typeof window !== 'undefined' ? window : globalThis);
