/* The native Launcher owns the MP4 intro; the dashboard must not play it twice. */
'use strict';
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const crypto = require('node:crypto');
const ui = path.resolve(__dirname, '../ui');
const html = fs.readFileSync(path.join(ui, 'index.html'), 'utf8');
assert.doesNotMatch(html, /launcherIntro|intro\.js|intro\.css|Loading\.webm|Loading\.mp4/i);
const mp4 = path.join(ui, 'media', 'Loading.mp4');
assert.ok(fs.statSync(mp4).size > 0);
const hash = crypto.createHash('sha256').update(fs.readFileSync(mp4)).digest('hex');
const frame = fs.readFileSync(path.join(ui, 'media', 'Loading-end-' + hash + '.bmp'));
assert.equal(frame.subarray(0, 2).toString('ascii'), 'BM');
assert.ok(frame.length > 54);
console.log('intro-video.test.cjs PASS: no duplicate intro; MP4 has a matching final-frame bitmap');
