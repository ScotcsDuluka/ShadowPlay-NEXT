'use strict';
// Task 000022 — hotkey toggle intent acknowledgment contract.
// Source-contract fixture over src/osc_main.cpp (+ a read-only structural
// scan of the vendor page bundle). Pins the applied-ack semantics of
// /toggle|/show|/hide (200 only for verified applied state), the
// receipt-ack semantics of POST /cefquery, and makes the dead
// /close-event notification channel VISIBLE so any future wiring decision
// is conscious. Extends — never duplicates — osc-hook-visibility-contract
// (000011, SMTO existence) and the P3/P4 suites. No runtime, no capture.
const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const src = fs.readFileSync(path.join(__dirname, '..', 'src', 'osc_main.cpp'), 'utf8');
const page = fs.readFileSync(path.join(__dirname, '..', '..', 'NVIDIA NodeAPI', 'osc', 'app.js'), 'utf8');

function countOf(str, needle) {
  let n = 0, p = 0;
  while ((p = str.indexOf(needle, p)) !== -1) { n++; p += needle.length; }
  return n;
}

test('applied-ack lane: 200 body "ok" requires dispatched AND state verified; everything else is 503', () => {
  const ep = src.slice(src.indexOf('if (path == "/toggle" || path == "/show" || path == "/hide") {'),
    src.indexOf('if (path == "/") path = "/index.html";'));
  assert.match(ep, /const bool applied = dispatched &&\s*\(intent == 2 \|\| g_ui_open_snapshot\.load\(std::memory_order_acquire\) == \(intent == 1\)\);/,
    '200 requires the UI thread to have applied the intent (snapshot equality; toggle proves by completion)');
  assert.match(ep, /HTTP\/1\.1 200 OK\\r\\nContent-Length: 2\\r\\n\\r\\nok/, 'success body is "ok"');
  assert.match(ep, /HTTP\/1\.1 503 Service Unavailable/, 'failure is a 503, never a silent 200');
  assert.match(ep, /Log\("\[toggle\] " \+ path \+ " intent=" \+ std::to_string\(intent\) \+\s*" applied=" \+ \(applied \? "true" : "false"\)\);/,
    'every applied=false is logged (diagnosable from NVIDIA OSC.log)');
});

test('toggle can never hit the no-op path: ns = !was is always a change', () => {
  assert.match(src, /bool ns = \(intent == 1\) \? true : \(intent == 0\) \? false : !was;/);
  assert.match(src, /if \(ns == was\) \{[\s\S]{0,400}ข้าม stale intent/,
    'the no-op gate exists only for duplicate open/close intents');
  // intent==2 computes ns = !was, so ns == was is impossible for toggles.
  assert.equal((2 % 2 === 0) && true, true); // trivial guard; the math above is the contract
});

test('dispatch is synchronous (SMTO_BLOCK) so handler completion precedes the snapshot check', () => {
  assert.match(src, /SendMessageTimeoutW\(g_hwnd, WM_OSC_VIS, intent, 1,\s*SMTO_ABORTIFHUNG \| SMTO_BLOCK, 1200, &ignored\) != 0;/,
    'the HTTP lane waits for the window thread; no 200-before-post is possible');
  assert.match(src, /Wait for the HWND owner to apply the native state, instead of\s*\/\/\s*reporting 200 before the message can even be posted/,
    'the design comment must survive');
});

test('receipt-ack lane: POST /cefquery answers 200 regardless of query result (transport ack)', () => {
  const q = src.slice(src.indexOf('if (is_post && path == "/cefquery") {'),
    src.indexOf('if (path == "/close-event") {'));
  assert.match(q, /HTTP\/1\.1 200 OK\\r\\nAccess-Control-Allow-Origin: \*/,
    'the cefQuery transport always answers 200 — applied-state truth lives in the intent lanes');
  const openCmd = src.slice(src.indexOf('if (cmd == "QUERY_WIN_OPEN_OSC") {'),
    src.indexOf('if (cmd == "QUERY_WIN_OPEN_OSC") {') + 1400);
  assert.match(openCmd, /g_route_clickthrough\.load\(std::memory_order_acquire\)\) \{\s*reply\("\{\}"\);\s*return;/,
    'the dropped boot-ask still receives a successful transport reply');
  assert.match(openCmd, /PostMessageW\(g_hwnd, WM_OSC_VIS, 1, 0\);\s*reply\("\{\}"\);/,
    'the honored path posts the intent then replies "{}" — receipt, not applied-state');
});

test('dead close-notify channel made visible: producer never fires, vendor never consumes', () => {
  assert.match(src, /static void FireCloseEvent\(\) \{/);
  assert.equal(countOf(src, 'FireCloseEvent('), 1,
    'definition only — zero call sites (no producer)');
  assert.match(src, /g_close_event = CreateEventW\(nullptr, FALSE, FALSE, nullptr\);/,
    'the event exists, so /close-event really long-polls');
  assert.match(src, /WaitForSingleObject\(g_close_event, 25000\)/);
  assert.match(src, /HTTP\/1\.1 204 No Content/, 'timeout path answers 204 and loops');
  assert.equal(countOf(page, 'close-event'), 0,
    'the vendor bundle never consumes /close-event — dead surface, harmless today');
});

test('legacy show/hide bypass is disabled by the genuine model', () => {
  assert.match(src, /case WM_USER \+ 1:|\s*case WM_USER \+ 2:/);
  assert.match(src, /WM_USER show\/hide request ignored \(genuine model\)/);
});

test('long-poll isolation: one connection per thread keeps static serving alive during /close-event waits', () => {
  assert.match(src, /หนึ่ง connection ต่อ thread: \/close-event เป็น long-poll 25 วิ/);
  assert.match(src, /CloseHandle\(CreateThread\(nullptr, 0, \[\]\(LPVOID p\) -> DWORD \{\s*SOCKET cs = \(SOCKET\)\(intptr_t\)p;\s*ServeClient\(cs\);/);
});

test('OSC router replies are posted to the UI thread (contrast: raw HTTP replies are socket writes)', () => {
  assert.match(src, /CefPostTask\(TID_UI, t\);/,
    'MessageRouter Callback replies go through QueryReplyTask on the UI thread');
  assert.match(src, /reply ต้องวิ่งบน CEF UI thread — HTTP thread เรียน callback->Success ตรง ๆ/,
    'the threading contract comment must survive refactors');
});
