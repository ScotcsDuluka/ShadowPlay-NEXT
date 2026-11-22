'use strict';
// Task 000017 fixture tests for the UNAPPLIED P4 patch
// (tests/p4-malformed-rects-fail-closed.patch): prove at TEXT level that
// the patch is applicable, composable with the UNAPPLIED P3 patch, and
// that the patched parser would fail closed on malformed payloads.
// HONESTY RULE: static fixture != runtime proof — native atof/LONG-cast
// corner rendering and live behavior are UNRUN and belong to AORUS
// acceptance. No native source is modified by this suite.
const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const src = fs.readFileSync(path.join(__dirname, '..', 'src', 'osc_main.cpp'), 'utf8');
const p3 = fs.readFileSync(path.join(__dirname, 'p3-stale-rects-clear-on-open.patch'), 'utf8');
const p4 = fs.readFileSync(path.join(__dirname, 'p4-malformed-rects-fail-closed.patch'), 'utf8');

function countOf(str, needle) {
  let n = 0, p = 0;
  while ((p = str.indexOf(needle, p)) !== -1) { n++; p += needle.length; }
  return n;
}

// Minimal unified-diff applier for context-only/addition patches (P3) and
// deletion+addition patches (P4). Validates every hunk against the text.
function applyPatch(text, patch) {
  const lines = text.split('\r\n');
  const patchLines = patch.split(/\r?\n/);
  let i = 0;
  let out = lines;
  while (i < patchLines.length) {
    if (!patchLines[i].startsWith('@@')) { i++; continue; }
    const m = patchLines[i].match(/^@@ -(\d+),(\d+) \+(\d+),(\d+) @@$/);
    assert.ok(m, 'hunk header: ' + patchLines[i]);
    const oldStart = Number(m[1]) - 1;
    i++;
    const oldLines = [], newLines = [];
    let oldCount = Number(m[2]);
    while (oldCount > 0 || (i < patchLines.length && patchLines[i].startsWith('+'))) {
      const l = patchLines[i];
      if (l.startsWith('+')) { newLines.push(l.slice(1)); i++; continue; }
      if (l.startsWith('-')) { oldLines.push(l.slice(1)); oldCount--; i++; continue; }
      // deletion: exists in the OLD text, absent from the new
      if (l.startsWith(' ')) { oldLines.push(l.slice(1)); newLines.push(l.slice(1)); oldCount--; i++; continue; }
      break;
    }
    // Validate the old lines exist exactly where the header claims.
    for (let k = 0; k < oldLines.length; k++) {
      assert.equal(out[oldStart + k], oldLines[k],
        'context mismatch at ' + (oldStart + k) + ': ' + JSON.stringify(oldLines[k]));
    }
    out = out.slice(0, oldStart).concat(newLines, out.slice(oldStart + oldLines.length));
  }
  return out.join('\r\n');
}

test('P4 artifact declares UNAPPLIED + AORUS gate, and targets only the parser head', () => {
  assert.match(p4, /UNAPPLIED by design/);
  assert.match(p4, /AORUS\s*compile acceptance required/);
  assert.match(p4, /Composable with P3/);
  const changed = p4.split(/\r?\n/).filter(l => l.startsWith('-') && !l.startsWith('---'));
  assert.deepEqual(changed, ['-    if (p == std::string::npos) return;',
    '-    if (ab == std::string::npos) return;'],
    'only the two fail-open early returns are touched');
});

test('pre-patch source: both malformed classes keep the stale set (the hole this closes)', () => {
  assert.match(src, /if \(p == std::string::npos\) return;/);
  assert.match(src, /if \(ab == std::string::npos\) return;/);
  assert.equal(countOf(src, 'g_ui_rects.clear()'), 2);
});

test('post-P4 source (in-memory): malformed payloads clear to policy with distinct logs', () => {
  const patched = applyPatch(src, p4);
  assert.equal(countOf(patched, 'g_ui_rects.clear()'), 4,
    'two close-lane clears + two P4 malformed clears');
  const fn = patched.slice(patched.indexOf('static void ParseDisplayRects'),
    patched.indexOf('static void RequestNotifierFrameRefresh'));
  assert.match(fn, /displayRects payload malformed \(no key\) -> cleared to policy/);
  assert.match(fn, /displayRects payload malformed \(no array\) -> cleared to policy/);
  assert.match(fn, /if \(x <= -1e8 \|\| y <= -1e8\) continue;/,
    'per-entry guards untouched — valid publishes behave exactly as before');
  assert.match(fn, /g_ui_rects\.swap\(parsedRects\);/, 'swap path untouched');
});

test('P3 + P4 are composable: both patches apply in sequence in memory', () => {
  const both = applyPatch(applyPatch(src, p3), p4);
  assert.equal(countOf(both, 'g_ui_rects.clear()'), 5,
    'close-lane 2 + P4 malformed 2 + P3 open-branch 1');
  assert.match(both, /P3 \(task 000015\)/);
  assert.match(both, /P4 \(task 000017\)/);
});

test('post-P4 semantics (ported parser, patched control flow): malformed -> cleared, not stale', () => {
  // Mirror of ParseDisplayRects with the P4 control flow; see the full
  // pre-patch port + matrix in osc-parse-display-rects-matrix.test.cjs.
  const parse = req => {
    let p = req.indexOf('"displayRects"');
    if (p === -1) return { cleared: true, rects: [] };
    const ab = req.indexOf('[', p);
    if (ab === -1) return { cleared: true, rects: [] };
    const ae = req.indexOf(']', ab) === -1 ? req.length : req.indexOf(']', ab);
    const body = req.slice(ab, ae);
    const rects = [];
    let pos = 0;
    for (;;) {
      pos = body.indexOf('{', pos);
      if (pos === -1) break;
      const cb = body.indexOf('}', pos);
      if (cb === -1) break;
      const obj = body.slice(pos, cb);
      pos = cb + 1;
      const num = k => { const q = obj.indexOf(k); return q === -1 ? -1e9 : parseFloat(obj.slice(q + k.length)); };
      const x = num('"x":'), y = num('"y":'), w = num('"width":'), h = num('"height":');
      if (x <= -1e8 || y <= -1e8) continue;
      let W = w, H = h;
      if (W <= -1e8 || H <= -1e8) { W = 1; H = 1; }
      if (x + W > x && y + H > y) rects.push({ x, y, w: W, h: H });
    }
    return { cleared: false, rects, open: rects.length > 0 };
  };
  const truncated = parse('{"command":"QUERY_OSC_SET_DISPLAY_RECTS","displayRects"');
  assert.deepEqual(truncated, { cleared: true, rects: [] },
    'no array -> explicit clear to policy (was: stale retention)');
  const missingKey = parse('{"command":"QUERY_OSC_SET_DISPLAY_RECTS","other":1}');
  assert.equal(missingKey.cleared, true);
  const empty = parse('{"command":"QUERY_OSC_SET_DISPLAY_RECTS","displayRects":[]}');
  assert.deepEqual(empty, { cleared: false, rects: [], open: false },
    'normal [] policy preserved byte-for-byte');
  const valid = parse('{"command":"QUERY_OSC_SET_DISPLAY_RECTS","displayRects":[{"x":10,"y":20,"width":300,"height":200}]}');
  assert.equal(valid.rects.length, 1, 'valid publish unchanged');
});
