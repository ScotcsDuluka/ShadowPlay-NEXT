'use strict';
// Offline source-contract tests for the OSC input-rectangle pipeline
// (task 000012): QUERY_OSC_SET_DISPLAY_RECTS publisher -> ParseDisplayRects
// consumer state -> ScreenInUiRects hit-testing. Pure Node fixture checks
// over src/osc_main.cpp plus a READ-ONLY structural scan of the genuine
// page bundle (NEXT ShadowPlay/osc/app.js — cross-owner read for contract
// evidence only). No OSC/NEXT Container process, no window, no capture.
//
// Complements (never duplicates) osc-hook-visibility-contract.test.cjs
// from task 000011: that suite pins the rects-never-state rule and the
// empty->full-client policy; THIS suite pins freshness/invalidation
// boundaries of the rect set itself.
//
// FINDING 000012 (documented here, NOT patched natively — MateBook cannot
// compile; see the P3 proposal in the task file): rect invalidation is
// bound to the PAGE-initiated close lane only (QUERY_WIN_CLOSE_OSC) and
// renderer termination, while intent-close lanes (HTTP /toggle, /hide,
// WM_OSC_ROUTE follow-close) and every open lane leave g_ui_rects intact.
// A stale set from a previous session is therefore the active capture
// region between WM_OSC_VIS(1) being applied and the page's asynchronous
// openOSC -> setDisplayRects([]) clear landing.
const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const src = fs.readFileSync(path.join(__dirname, '..', 'src', 'osc_main.cpp'), 'utf8');
const pageBundlePath = path.join(__dirname, '..', '..', 'NEXT ShadowPlay', 'osc', 'app.js');
const page = fs.readFileSync(pageBundlePath, 'utf8');

function countOf(str, needle) {
  let n = 0, p = 0;
  while ((p = str.indexOf(needle, p)) !== -1) { n++; p += needle.length; }
  return n;
}

test('rect invalidation inventory: exactly two host-side clears, both OUTSIDE WM_OSC_VIS', () => {
  assert.equal(countOf(src, 'g_ui_rects.clear()'), 2,
    'clears: QUERY_WIN_CLOSE_OSC + OnRenderProcessTerminated only');
  const visHandler = src.slice(src.indexOf('case WM_OSC_VIS {') >= 0
    ? src.indexOf('case WM_OSC_VIS {') : src.indexOf('case WM_OSC_VIS: {'),
    src.indexOf('case WM_NCHITTEST'));
  assert.ok(!visHandler.includes('g_ui_rects'),
    'WM_OSC_VIS (open AND close intents) never invalidates the rect set — the documented asymmetry');
});

test('page-initiated close lane clears rects + notifier before posting the close intent', () => {
  const closeCmd = src.slice(src.indexOf('if (cmd == "QUERY_WIN_CLOSE_OSC")'),
    src.indexOf('if (cmd == "QUERY_WIN_CLOSE_OSC")') + 600);
  assert.match(closeCmd, /g_ui_rects\.clear\(\);/);
  assert.match(closeCmd, /ClearNotifierRects\(\);/);
  assert.match(closeCmd, /PostMessageW\(g_hwnd, WM_OSC_VIS, 0, 0\);/,
    'clear happens synchronously with the command, the intent only moves state');
});

test('renderer death is fail-closed: rects cleared + forced close + page reload (anti invisible-open)', () => {
  const death = src.slice(src.indexOf('OnRenderProcessTerminated'),
    src.indexOf('OnRenderProcessTerminated') + 1600);
  assert.match(death, /TERMINATED status=/);
  assert.match(death, /g_ui_rects\.clear\(\);/);
  assert.match(death, /ClearNotifierRects\(\);/);
  assert.match(death, /PostMessageW\(g_hwnd, WM_OSC_VIS, 0, 0\);/);
  assert.match(death, /LoadURL\(g_page_url\);/);
});

test('ParseDisplayRects swaps under the mutex; a malformed publish (no array) keeps the previous set', () => {
  const fn = src.slice(src.indexOf('static void ParseDisplayRects'),
    src.indexOf('static void RequestNotifierFrameRefresh'));
  assert.match(fn, /size_t ab = req\.find\('\[', p\);\s*if \(ab == std::string::npos\) return;/,
    'key-without-array early-returns WITHOUT swapping — stale set stays live (documented fail-open)');
  assert.match(fn, /std::lock_guard<std::mutex> lock\(g_ui_rects_mutex\);\s*g_ui_rects\.swap\(parsedRects\);/,
    'the only non-clear mutation is the mutex-guarded swap');
});

test('coordinate mapping guards: css-scale fallback, missing w/h -> 1x1, degenerate rects skipped', () => {
  const fn = src.slice(src.indexOf('static void ParseDisplayRects'),
    src.indexOf('static void RequestNotifierFrameRefresh'));
  assert.match(fn, /if \(displayWidth > 0 && displayHeight > 0 && g_view_w > 0 && g_view_h > 0\) \{[\s\S]{0,600}\} else \{[\s\S]{0,400}g_css_scale/,
    'unavailable display metrics fall back to css scale');
  assert.match(fn, /if \(w <= -1e8 \|\| h <= -1e8\) \{ w = 1; h = 1; \}/);
  assert.match(fn, /if \(r\.right > r\.left && r\.bottom > r\.top\) \{\s*parsedRects\.push_back\(r\);/);
});

test('consumer reads rects only under the mutex and maps each rect to the current game client', () => {
  const hit = src.slice(src.indexOf('static bool ScreenInUiRects'),
    src.indexOf('static bool ScreenInUiRects') + 2600);
  assert.match(hit, /std::lock_guard<std::mutex> lock\(g_ui_rects_mutex\);/);
  assert.match(hit, /MapDisplayRectToGameClient\(rect, gameClient, mapped\)/,
    'stored display-space rects are re-mapped against the live client rect at hit-test time');
});

test('empty-rects -> full game client capture stays the documented policy (Main directive, unchanged)', () => {
  const hit = src.slice(src.indexOf('static bool ScreenInUiRects'),
    src.indexOf('static bool ScreenInUiRects') + 2600);
  assert.match(hit, /Main OSC routes currently publish an empty rect list/);
  assert.match(hit, /if \(g_ui_rects\.empty\(\)\)\s*return true;/);
});

test('page publisher contract (read-only bundle scan): openOSC clears first, updates suppressed while open-with-input', () => {
  const openIdx = page.indexOf('M.openOSC=function');
  assert.ok(openIdx > 0, 'oscDisplayService.openOSC found in the genuine bundle');
  assert.match(page.slice(openIdx, openIdx + 120), /M\.openOSC=function\(e,t\)\{if\(M\.setDisplayRects\(\[\]\),z\)return;/,
    'every open starts by publishing an EMPTY rect list (async clear)');
  assert.match(page, /e\.length>0&&\(P\|\|R>1\)\?void V\.info\("ignoring setDisplayRects:",e\)/,
    'non-empty updates are suppressed while open-with-input — host-side staleness between publishes is by page design');
  assert.match(page, /updateDisplayRects/, 'the perf/OSD module owns its own rect publishing interval');
});
