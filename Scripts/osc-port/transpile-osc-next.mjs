#!/usr/bin/env node
// transpile-osc-next.mjs — แปลง NVIDIA App overlay bundle (ES2021) ให้ parse ผ่าน CEF 73 (Chromium 73)
//
// ทำงานบน dev เครื่องเท่านั้น (ต้องติดตั้ง deps ก่อน: npm install --prefix Scripts/osc-port)
// หลักการ:
//   - แปลง syntax ที่ Chromium 80+ เท่านั้นรองรับ: optional chaining ?., nullish ??,
//     logical assignment ||= &&= ??=, class fields/static blocks
//   - ไม่ฉีด core-js polyfill (useBuiltIns:false) — runtime built-in จัดการโดย osc/compat-polyfills.js
//   - เขียนกลับทับไฟล์เดิมด้วย "ชื่อเดิม" เพื่อไม่พัง webpack chunk map ของ runtime.js
//   - รันซ้ำได้: ถ้าไฟล์ต้นฉบับโดนแปลงไปแล้ว ให้กู้จาก osc-legacy? ไม่ — กู้จาก NVIDIA App
//     (ใช้ --restore เพื่อคัดลอกไฟล์ใหม่จากต้นทางก่อนแปลง)
//
// ใช้: node Scripts/osc-port/transpile-osc-next.mjs [--osc <path>] [--restore <nvidia-osc-src>]
import fs from 'node:fs';
import path from 'node:path';

const args = process.argv.slice(2);
function argValue(flag) {
  const i = args.indexOf(flag);
  return i >= 0 ? args[i + 1] : undefined;
}

const projectOsc = argValue('--osc') ||
  path.resolve(import.meta.dirname, '..', '..', 'PROJECT', 'Overlay On-Screen Control', 'NVIDIA NodeAPI', 'osc');
const restoreSrc = argValue('--restore');

// bundle ชุดที่ index.html โหลด + lazy chunks + data bundle (ชื่อ hash ของ build 16 Oct 2025)
const BUNDLE_FILES = [
  'runtime.72bf320b7312b900.js',
  'polyfills.73c526d93c1ea155.js',
  'main.497d57969ef1c036.js',
  'common.b167d8f3fbac7504.js',
  'gfn-web.49e7f311e041ae51.js',
  '137.b12ae6cf932a6e38.js',
  '177.51c6c837ebd192b5.js',
  '832.bd2a3a59d362eb64.js',
  'marquee-image-metadata.46eb015e88c016e6.js'
];

if (restoreSrc) {
  for (const f of BUNDLE_FILES) {
    const from = path.join(restoreSrc, f);
    const to = path.join(projectOsc, f);
    fs.copyFileSync(from, to);
    console.log('[restore] ' + f);
  }
}

const { transformAsync } = await import('@babel/core');

let ok = 0, skip = 0, fail = 0;
for (const f of BUNDLE_FILES) {
  const file = path.join(projectOsc, f);
  if (!fs.existsSync(file)) {
    console.log('[skip] missing ' + f);
    skip++;
    continue;
  }
  const source = fs.readFileSync(file, 'utf8');
  try {
    const result = await transformAsync(source, {
      filename: f,
      compact: true,
      comments: false,
      sourceType: 'module',
      retainLines: false,
      babelrc: false,
      configFile: false,
      browserslistConfigFile: false,
      presets: [[
        '@babel/preset-env',
        {
          targets: { chrome: '73' },
          useBuiltIns: false,
          modules: false,
          include: [
            'transform-optional-chaining',
            'transform-nullish-coalescing-operator',
            'transform-logical-assignment-operators',
            'transform-class-properties',
            'transform-private-property-in-object'
          ]
        }
      ]]
    });
    if (!result || !result.code) throw new Error('babel returned no code');
    fs.writeFileSync(file, result.code);
    const before = Buffer.byteLength(source), after = Buffer.byteLength(result.code);
    console.log('[ok] ' + f + '  ' + before + ' → ' + after + ' bytes');
    ok++;
  } catch (e) {
    console.error('[FAIL] ' + f + ': ' + e.message);
    fail++;
  }
}

console.log('done: ok=' + ok + ' skip=' + skip + ' fail=' + fail);
if (fail > 0) process.exit(1);
