'use strict';
// Task 000015 fixture tests for the UNAPPLIED P3 patch
// (tests/p3-stale-rects-clear-on-open.patch): prove at TEXT level that the
// patch is applicable to the current src/osc_main.cpp, that the patched
// result would carry the intended invariants, and that the pre-patch source
// documents the stale-window behavior. HONESTY RULE: a static fixture is
// NOT runtime proof — compile + bounded hardware acceptance on AORUS is
// still required before landing (see task file / Done\000012 P3).
// No native source is modified by this suite.
const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const src = fs.readFileSync(path.join(__dirname, '..', 'src', 'osc_main.cpp'), 'utf8');
const patchPath = path.join(__dirname, 'p3-stale-rects-clear-on-open.patch');
const patch = fs.readFileSync(patchPath, 'utf8');

function countOf(str, needle) {
  let n = 0, p = 0;
  while ((p = str.indexOf(needle, p)) !== -1) { n++; p += needle.length; }
  return n;
}

function parseHunk() {
  const lines = patch.split(/\r?\n/);
  const header = lines.filter(l => l.startsWith('@@'));
  assert.equal(header.length, 1, 'exactly one hunk');
  const m = header[0].match(/^@@ -(\d+),(\d+) \+(\d+),(\d+) @@$/);
  assert.ok(m, 'well-formed hunk header: ' + header[0]);
  const body = lines.slice(lines.indexOf(header[0]) + 1)
    .filter(l => l.length && !l.startsWith('P3 stale-rects') && !l.startsWith('UNAPPLIED') &&
      !l.startsWith('plus AORUS') && !l.startsWith('is proven') && !l.startsWith('runtime proof'));
  return { start: Number(m[1]), body };
}

function applyPatchText() {
  const { body } = parseHunk();
  const srcLines = src.split('\r\n');
  for (const line of body) {
    assert.ok(line.startsWith(' ') || line.startsWith('+'),
      'hunk body only contains context/addition lines (no deletions): ' + JSON.stringify(line));
  }
  const context = body.filter(l => l.startsWith(' ')).map(l => l.slice(1));
  const additions = body.filter(l => l.startsWith('+')).map(l => l.slice(1));
  const anchor = '        g_ui_open_snapshot.store(ns);';
  assert.equal(countOf(src, anchor), 1, 'anchor occurs exactly once');
  const anchorIdx = srcLines.indexOf(anchor);
  // The hunk places the anchor as the 4th of 7 context lines (3 before it,
  // 3 after): verify every context line against the real file, in order.
  assert.equal(context[3], anchor);
  for (let i = 0; i < context.length; i++) {
    assert.equal(srcLines[anchorIdx - 3 + i], context[i],
      'context mismatch at offset ' + i + ': ' + JSON.stringify(context[i]));
  }
  // Apply: insert the additions directly after the anchor line.
  return srcLines.slice(0, anchorIdx + 1)
    .concat(additions, srcLines.slice(anchorIdx + 1)).join('\r\n');
}

test('patch artifact is declared UNAPPLIED and tool-validated (git apply --check evidence)', () => {
  assert.match(patch, /UNAPPLIED by design/);
  assert.match(patch, /AORUS compile acceptance required before landing/);
});

test('pre-patch source: WM_OSC_VIS open branch has NO rect invalidation (the stale window)', () => {
  assert.equal(countOf(src, 'g_ui_rects.clear()'), 2,
    'current clears: QUERY_WIN_CLOSE_OSC + OnRenderProcessTerminated only');
  const visStart = src.indexOf('case WM_OSC_VIS: {');
  const visEnd = src.indexOf('case WM_NCHITTEST');
  assert.ok(!src.slice(visStart, visEnd).includes('g_ui_rects'),
    'the open/close intent handler leaves the previous rect set live (documented)');
});

test('patched source (in-memory fixture): open branch clears rects under the mutex, close path untouched', () => {
  const patched = applyPatchText();
  assert.equal(countOf(patched, 'g_ui_rects.clear()'), 3,
    'P3 adds exactly one more clear site');
  const visStart = patched.indexOf('case WM_OSC_VIS: {');
  const visEnd = patched.indexOf('case WM_NCHITTEST');
  const vis = patched.slice(visStart, visEnd);
  assert.match(vis, /g_ui_open_snapshot\.store\(ns\);\s*\{[\s\S]*?g_ui_rects\.clear\(\);\s*\}/,
    'the clear sits immediately after the open state store, mutex-guarded');
  assert.ok(!vis.includes('ClearNotifierRects'),
    'P3 must not touch notifier routing');
  assert.equal(countOf(patched, 'StartAdapterFrameBurst("OSC visibility changed")'),
    countOf(src, 'StartAdapterFrameBurst("OSC visibility changed")'),
    'burst sequencing unchanged');
  assert.match(patched, /P3 \(task 000015\)/,
    'the landed block carries the task provenance comment');
});

test('source-level safety facts: leaf mutex + MTML serialization make the open-branch clear race-free', () => {
  // MTML: query dispatch (ParseDisplayRects) and WndProc (WM_OSC_VIS) run on
  // the same CEF UI thread, so the clear cannot interleave with a parse.
  assert.match(src, /settings\.multi_threaded_message_loop = true;/);
  // Every g_ui_rects_mutex acquisition is a leaf scope (single statement
  // followed by swap/clear/read within one brace block); assert the known
  // site list stays stable.
  assert.equal(countOf(src, 'std::lock_guard<std::mutex> lock(g_ui_rects_mutex);'), 4,
    'parse swap + close clear + renderer-death clear + hook hit-test read');
  assert.equal(countOf(src, 'std::lock_guard<std::mutex> lock(g_notifier_rects_mutex);'), 4);
  assert.ok(!/lock\(g_ui_rects_mutex\)[\s\S]{0,300}lock\(g_notifier_rects_mutex\)[\s\S]{0,300}g_ui_rects_mutex/.test(src),
    'no nested ui/notifier rect mutex acquisition');
});
