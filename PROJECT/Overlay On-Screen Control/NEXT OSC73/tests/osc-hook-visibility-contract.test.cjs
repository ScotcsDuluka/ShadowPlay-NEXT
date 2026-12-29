'use strict';
// Offline source-contract tests for the OSC Hook-mode visibility state
// machine (task 000011). Pure Node fixture checks over src/osc_main.cpp:
// no OSC/NEXT Container process, no overlay window, no capture, no network.
//
// These pin the structural invariants Main relies on (trace evidence in
// ShadowPlay-NEXT-Queue 000011). Patterns are content-anchored, not
// line-anchored, so ordinary line drift does not break them; any SEMANTIC
// change to the gated expressions must revisit this contract.
const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const src = fs.readFileSync(path.join(__dirname, '..', 'src', 'osc_main.cpp'), 'utf8');

function countOf(str, needle) {
  let n = 0, p = 0;
  while ((p = str.indexOf(needle, p)) !== -1) { n++; p += needle.length; }
  return n;
}

test('g_game_focused has exactly two store writers (boot init + WM_OSC_FOCUS_MODE) and one exchange (timer 5)', () => {
  // Any additional writer can create the stale-state class where the host
  // believes Hook Mode is active while no hook pixels publish.
  assert.equal(countOf(src, 'g_game_focused.store('), 2,
    'writers: boot init + WM_OSC_FOCUS_MODE handler only');
  assert.equal(countOf(src, 'g_game_focused.exchange('), 1,
    'timer-5 poll is the only transition detector');
});

test('WM_OSC_FOCUS_MODE is the single transition message, sent from the 200ms-stable timer poll', () => {
  assert.match(src, /static bool IsHookGameForegroundStable\(\)/);
  assert.match(src, /constexpr ULONGLONG transitionDelayMs = 200;/,
    'mode flip is debounced 200ms before it becomes authoritative');
  assert.match(src,
    /const bool wasHookMode = g_game_focused\.exchange\(\s*hookMode, std::memory_order_acq_rel\);\s*if \(wasHookMode != hookMode\)\s*SendMessageW\(g_hwnd, WM_OSC_FOCUS_MODE,/,
    'timer 5 exchanges the stable value and dispatches WM_OSC_FOCUS_MODE on change');
  assert.match(src, /if \(msg == WM_OSC_FOCUS_MODE\) \{\s*const bool hookMode = w != FALSE;\s*g_game_focused\.store\(hookMode, std::memory_order_release\);/,
    'the handler is the authoritative store for mode transitions');
});

test('IsHookGameForeground requires the full evidence chain before declaring Hook Mode', () => {
  const chain = /GetConsumerAdapterInfo\(\);[\s\S]{0,400}ConsumerAdapterMagic[\s\S]{0,200}ConsumerAdapterVersion[\s\S]{0,300}ownerProcessId[\s\S]{0,300}IsHookGameFullscreen[\s\S]{0,200}IsGameOrNvidiaOverlayForeground/;
  assert.match(src, chain,
    'consumer shm identity + pid + fullscreen + foreground must ALL be verified');
});

test('WM_OSC_VIS open path: desktop ShowWindow is gated on !g_game_focused && !fullscreenHookCandidate', () => {
  assert.match(src,
    /const bool fullscreenHookCandidate = ns &&\s*!g_game_focused\.load\(std::memory_order_acquire\) &&\s*IsHookGameForeground\(\);/,
    'an unstabilized fullscreen hook candidate must not steal focus');
  assert.match(src,
    /if \(!g_game_focused\.load\(std::memory_order_acquire\) &&\s*!fullscreenHookCandidate\)\s*ShowWindow\(g_hwnd, IsOverlayInputClickThrough\(\)\s*\? SW_SHOWNOACTIVATE : SW_SHOW\);/,
    'the open ShowWindow is unreachable while Hook Mode is believed active');
});

test('WM_OSC_FOCUS_MODE hook branch hides the desktop window and publishes a retained frame only when a page is visible', () => {
  const hookBranch = src.slice(src.indexOf('if (msg == WM_OSC_FOCUS_MODE)'));
  assert.match(hookBranch, /ShowWindow\(h, SW_HIDE\);/,
    'hook mode hides the desktop OSC window by design');
  assert.match(hookBranch,
    /const bool overlayVisible =\s*g_ui_open_snapshot\.load\(std::memory_order_acquire\) \|\|\s*g_notifier_overlay_visible\.load\(std::memory_order_acquire\);[\s\S]{0,600}if \(overlayVisible && g_shared_tex\) \{[\s\S]{0,300}PublishFrameLocked\(g_shared_tex, fullFrame\);/,
    'retained full-frame publish requires visible page AND an existing shared texture');
  assert.match(hookBranch, /\[adapter-bridge\] no visible page overlay on game focus/,
    'the silent-ish path must still log why nothing is published');
  assert.match(hookBranch, /if\(g_ui_open\) ShowWindow\(h, SW_SHOWNOACTIVATE\);/,
    'returning to desktop mode restores the window only if it was open');
});

test('stale in-game frames are dropped: metadata publishes on close-in-hook-mode and on desktop-mode transition', () => {
  assert.match(src,
    /if \(!ns && g_game_focused\.load\(std::memory_order_acquire\)\)\s*osc::d3d11_frame_publisher::PublishMetadata\(\);/,
    'WM_OSC_VIS close path publishes an explicit hidden frame while hooked');
  assert.match(src, /PublishMetadataLocked\(true\);/,
    'desktop-mode transition must also force consumers to drop cached frames');
});

test('route-follow contract: #/base closes, a real route opens, boot ask on #/base is an ack only', () => {
  assert.match(src, /\[route\] page navigated to #\/base while open -> following close/,);
  assert.match(src, /\[route\] page navigated off #\/base while closed -> following open/);
  assert.match(src,
    /if \(!g_ui_open_snapshot\.load\(std::memory_order_acquire\) &&\s*g_route_clickthrough\.load\(std::memory_order_acquire\)\) \{\s*reply\("\{\}"\);/,
    'QUERY_WIN_OPEN_OSC from the boot path on #/base must not re-open (anti ping-pong)');
});

test('display rects are click bounds only — never the open/closed state', () => {
  assert.match(src, /rects = ขอบเขตคลิกเท่านั้น — ห้ามแตะสถานะเด็ดขาด/,
    'the owner rule comment must survive refactors');
  assert.match(src, /g_ui_rects\.swap\(parsedRects\);/,
    'rect parsing only swaps the rect list');
});

test('hook-mode hit-testing: empty UI rects fall back to the whole game client (documented coarse capture)', () => {
  assert.match(src,
    /if \(!GetHookGameClientBounds\(gameClient\) \|\| !PtInRect\(&gameClient, s\)\)\s*return false;/,
    'without a verified game client rect, clicks pass to the game');
  assert.match(src, /if \(g_ui_rects\.empty\(\)\)\s*return true;/,
    'empty rect list = whole client is the capture area while open');
});

test('toggle server is fail-closed: 200 only when the UI thread actually applied the intent', () => {
  assert.match(src, /SMTO_ABORTIFHUNG \| SMTO_BLOCK, 1200/,
    'a hung window thread cannot freeze the HTTP lane beyond 1200ms');
  assert.match(src,
    /const bool applied = dispatched &&/,
    'applied state is verified against the snapshot before answering 200');
});

test('input click-through is derived from route + open snapshot, not stored directly', () => {
  const fn = src.slice(src.indexOf('static bool IsOverlayInputClickThrough()'),
    src.indexOf('static bool IsOverlayInputClickThrough()') + 300);
  assert.match(fn, /g_route_clickthrough\.load\(std::memory_order_acquire\)/);
  assert.match(fn, /!g_ui_open_snapshot\.load\(std::memory_order_acquire\)/,
    'an OPEN overlay is never click-through even on #/base residue');
});
