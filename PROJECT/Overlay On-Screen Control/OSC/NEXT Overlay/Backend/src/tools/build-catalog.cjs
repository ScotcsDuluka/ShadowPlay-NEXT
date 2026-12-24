#!/usr/bin/env node
/*
 * build-catalog.cjs — สร้าง Loacl-Only\catalog-data.js จาก bundle ของ UI ใหม่
 *
 * อ่าน osc\main.*.js เป็นข้อความอย่างเดียว (ไม่ execute) แล้วดึงตาราง catalog ที่ฝังอยู่:
 *   NAME:{legacyCommand:"QUERY_IPC_EXTENSION_MESSAGE",system:"CrimsonNative",module:"X",method:"Y",persistent:!0|!1}
 *   NAME:{legacyCommand:"QUERY_WIN_...", ...}   = คำสั่งระดับ host
 *
 *   node tools/build-catalog.cjs            เขียน Loacl-Only\catalog-data.js
 *   node tools/build-catalog.cjs --check    แค่ตรวจว่าไฟล์ตรงกับ bundle (exit 1 ถ้าไม่ตรง)
 */
'use strict';

const fs = require('fs');
const path = require('path');

const OVERLAY_ROOT = path.resolve(__dirname, '../../..');
const BUNDLE_DIR = path.join(OVERLAY_ROOT, 'Frontend', 'osc');
const OUTPUT = path.join(OVERLAY_ROOT, 'Loacl-Only', 'catalog-data.js');

function findBundle() {
    const name = fs.readdirSync(BUNDLE_DIR).find(file => /^main\.[a-f0-9]+\.js$/.test(file));
    if (!name) throw new Error('ไม่พบ osc\\main.*.js');
    return path.join(BUNDLE_DIR, name);
}

function extract(file) {
    const text = fs.readFileSync(file, 'utf8');
    const ipc = {};
    const host = {};
    const ipcRow = /([A-Za-z0-9_]+):\{legacyCommand:"QUERY_IPC_EXTENSION_MESSAGE",system:"CrimsonNative",module:"([A-Za-z0-9_]+)",method:"([A-Za-z0-9_]+)",persistent:!(0|1)/g;
    const hostRow = /([A-Za-z0-9_]+):\{legacyCommand:"(QUERY_(?!IPC_EXTENSION_MESSAGE)[A-Z0-9_]+)"/g;
    let match;
    while ((match = ipcRow.exec(text))) {
        const module = match[2];
        if (!ipc[module]) ipc[module] = {};
        ipc[module][match[3]] = match[4] === '0' ? 1 : 0;
    }
    while ((match = hostRow.exec(text))) host[match[1]] = match[2];
    return {ipc, host};
}

function render(data) {
    const lines = [
        '// สร้างโดย tools\\build-catalog.cjs จาก osc\\main.*.js (catalog ของ UI ใหม่) — ห้ามแก้ด้วยมือ',
        "'use strict';",
        '// ipc[module][method] = 1 เมื่อเป็นช่อง push (persistent) ไม่งั้น 0',
        '// host[ชื่อ] = คำสั่งระดับ host ที่หน้าส่งถึง NEXT OSC ไม่ผ่าน backend นี้',
        'module.exports = {',
        '  ipc: {'
    ];
    const modules = Object.keys(data.ipc).sort();
    modules.forEach((module, index) => {
        const methods = data.ipc[module];
        const names = Object.keys(methods).sort();
        const body = names.map(name => name + ': ' + methods[name]).join(', ');
        lines.push('    ' + JSON.stringify(module) + ': { ' + body + ' }' + (index < modules.length - 1 ? ',' : ''));
    });
    lines.push('  },', '  host: {');
    const names = Object.keys(data.host).sort();
    names.forEach((name, index) => {
        lines.push('    ' + JSON.stringify(name) + ': ' + JSON.stringify(data.host[name]) + (index < names.length - 1 ? ',' : ''));
    });
    lines.push('  }', '};', '');
    return lines.join('\n');
}

function main() {
    const check = process.argv.includes('--check');
    const next = render(extract(findBundle()));
    if (check) {
        const current = fs.existsSync(OUTPUT) ? fs.readFileSync(OUTPUT, 'utf8') : '';
        if (current !== next) {
            console.error('Loacl-Only\\catalog-data.js ไม่ตรงกับ bundle — รัน node tools/build-catalog.cjs');
            process.exit(1);
        }
        console.log('catalog-data.js ตรงกับ bundle');
        return;
    }
    fs.writeFileSync(OUTPUT, next);
    const data = extract(findBundle());
    const count = Object.keys(data.ipc).reduce((sum, module) => sum + Object.keys(data.ipc[module]).length, 0);
    console.log('เขียน analysis inventory ' + OUTPUT + ' — method ' + count + ' ตัวใน ' + Object.keys(data.ipc).length + ' module, คำสั่ง host ' + Object.keys(data.host).length + ' ตัว');
}

if (require.main === module) main();
module.exports = {extract, render, findBundle, OUTPUT};
