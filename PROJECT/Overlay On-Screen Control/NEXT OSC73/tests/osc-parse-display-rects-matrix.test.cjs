'use strict';
// Task 000017 — payload-format matrix for OSC ParseDisplayRects.
//
// The C++ parser is a static function over globals and cannot be compiled
// on MateBook (no VS/CEF SDK), so this suite runs a FAITHFUL JS PORT of
// osc_main.cpp ParseDisplayRects (:1856-1917) over the request-string
// matrix, anchored to the real source by drift assertions on the exact
// guard sequence. The port proves the ALGORITHM's outcome per payload
// class; native atof/LONG-cast corner rendering is labelled UNRUN and must
// be confirmed on AORUS (see the P4 proposal + harness plan in the task
// file). Static source checks != runtime proof.
//
// Pre-P4 semantics proven here (the contract hole Main named): a payload
// WITH the displayRects key but WITHOUT a parseable array keeps the stale
// rect set (fail-open). P4 (tests/p4-malformed-rects-fail-closed.patch)
// flips key-missing / no-array to an explicit clear-to-policy; the patched
// port is exercised by osc-malformed-rects-p4-fixture.test.cjs.
const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const src = fs.readFileSync(path.join(__dirname, '..', 'src', 'osc_main.cpp'), 'utf8');

// ── drift anchors: the guard sequence must stay in this exact order ──────
test('source drift anchors: parser guard sequence unchanged (port validity)', () => {
  const fn = src.slice(src.indexOf('static void ParseDisplayRects'),
    src.indexOf('static void RequestNotifierFrameRefresh'));
  const guards = [
    'size_t p = req.find("\\"displayRects\\"");',
    'if (p == std::string::npos) return;',
    'size_t ab = req.find(\'[\', p);',
    'if (ab == std::string::npos) return;',
    'size_t ae = req.find(\']\', ab);',
    'if (ae == std::string::npos) ae = req.size();',
    'if (x <= -1e8 || y <= -1e8) continue;',
    'if (w <= -1e8 || h <= -1e8) { w = 1; h = 1; }',
    'g_ui_rects.swap(parsedRects);',
  ];
  let cursor = -1;
  for (const g of guards) {
    const at = fn.indexOf(g);
    assert.ok(at > cursor, 'guard out of order or missing: ' + g);
    cursor = at;
  }
});

// ── faithful port (same guard order/operators as the C++) ───────────────
// globals: displayWidth/Height, viewW/H, destinationX/Y, cssScale.
// LONG-cast emulation: native static_cast<LONG>(double) of an out-of-range
// value is implementation-defined (x86 cvttsd2si -> INT_MIN; wrap models
// also exist) — the matrix uses values where every model yields the same
// observable class (degenerate/off-screen); exact native rendering: UNRUN.
function emulateLongCast(v) {
  if (!Number.isFinite(v)) return -2147483648; // cvttsd2si indefinite -> INT_MIN
  const wrapped = ((Math.trunc(v) % 4294967296) + 4294967296) % 4294967296;
  return wrapped > 2147483647 ? wrapped - 4294967296 : wrapped;
}

function parseDisplayRects(req, g) {
  const result = { earlyReturn: false, rects: [], open: false, logOpenState: null };
  let p = req.indexOf('"displayRects"');
  if (p === -1) { result.earlyReturn = true; return result; }       // case A
  const ab = req.indexOf('[', p);
  if (ab === -1) { result.earlyReturn = true; return result; }      // case B (fail-open today)
  let ae = req.indexOf(']', ab);
  if (ae === -1) ae = req.length;                                   // case C: scan to end
  const body = req.slice(ab, ae);
  const rects = [];
  let pos = 0;
  for (;;) {
    pos = body.indexOf('{', pos);
    if (pos === -1) break;
    const cb = body.indexOf('}', pos);
    if (cb === -1) break;                                           // case D: stop at partial object
    const obj = body.slice(pos, cb); // C++ substr(pos, cb-pos) excludes '}'
    pos = cb + 1;
    const num = k => {
      const q = obj.indexOf(k);
      // C++ atof(obj.c_str()+q+len): MSVC UCRT parses "nan"/"inf" as their
      // values; other payloads parse leading numerics. parseFloat mirrors
      // the numeric case; NaN rendering differences are UNRUN on AORUS.
      return q === -1 ? -1e9 : parseFloat(obj.slice(q + k.length));
    };
    const x = num('"x":'), y = num('"y":'), w = num('"width":'), h = num('"height":');
    if (x <= -1e8 || y <= -1e8) continue;
    let W = w, H = h;
    if (W <= -1e8 || H <= -1e8) { W = 1; H = 1; }
    let l, t, r, b;
    if (g.displayWidth > 0 && g.displayHeight > 0 && g.viewW > 0 && g.viewH > 0) {
      l = emulateLongCast(g.destinationX + x * g.displayWidth / g.viewW);
      t = emulateLongCast(g.destinationY + y * g.displayHeight / g.viewH);
      r = emulateLongCast(g.destinationX + (x + W) * g.displayWidth / g.viewW);
      b = emulateLongCast(g.destinationY + (y + H) * g.displayHeight / g.viewH);
    } else {
      l = emulateLongCast(g.destinationX + x * g.cssScale);
      t = emulateLongCast(g.destinationY + y * g.cssScale);
      r = emulateLongCast(g.destinationX + (x + W) * g.cssScale);
      b = emulateLongCast(g.destinationY + (y + H) * g.cssScale);
    }
    if (r > l && b > t) rects.push({ l, t, r, b });
  }
  result.rects = rects;
  result.open = rects.length > 0;
  result.logOpenState = result.open; // log fires when this differs from the ui-open snapshot
  return result;
}

const BASE = { displayWidth: 1920, displayHeight: 1080, viewW: 1920, viewH: 1080,
  destinationX: 0, destinationY: 0, cssScale: 1 };

function payload(list) {
  return JSON.stringify({ command: 'QUERY_OSC_SET_DISPLAY_RECTS', displayRects: list });
}

test('valid payloads swap the parsed set: single, multi, css-fallback when metrics unknown', () => {
  const one = parseDisplayRects(payload([{ x: 10, y: 20, width: 300, height: 200 }]), BASE);
  assert.deepEqual(one, { earlyReturn: false, rects: [{ l: 10, t: 20, r: 310, b: 220 }], open: true, logOpenState: true });
  const two = parseDisplayRects(payload([{ x: 0, y: 0, width: 100, height: 50 },
    { x: 500, y: 600, width: 80, height: 60 }]), BASE);
  assert.equal(two.rects.length, 2);
  assert.equal(two.open, true);
  const fallback = parseDisplayRects(payload([{ x: 10, y: 10, width: 40, height: 30 }]),
    { ...BASE, displayWidth: 0, displayHeight: 0 });
  assert.deepEqual(fallback.rects, [{ l: 10, t: 10, r: 50, b: 40 }],
    'unavailable display metrics fall back to css scale (same outcome at scale 1)');
});

test('empty list is an explicit clear (the documented policy input)', () => {
  const empty = parseDisplayRects(payload([]), BASE);
  assert.equal(empty.earlyReturn, false);
  assert.deepEqual(empty.rects, []);
  assert.equal(empty.open, false);
});

test('FAIL-OPEN hole (pre-P4): key present but no array keeps the previous set', () => {
  const truncated = parseDisplayRects('{"command":"QUERY_OSC_SET_DISPLAY_RECTS","displayRects"', BASE);
  assert.equal(truncated.earlyReturn, true, 'no array opener -> early return, no swap');
  const garbage = parseDisplayRects('{"command":"QUERY_OSC_SET_DISPLAY_RECTS","displayRects":nope}', BASE);
  assert.equal(garbage.earlyReturn, true);
});

test('key missing entirely also early-returns (no swap) under pre-P4 semantics', () => {
  const missing = parseDisplayRects('{"command":"QUERY_OSC_SET_DISPLAY_RECTS","other":1}', BASE);
  assert.equal(missing.earlyReturn, true);
});

test('truncated arrays degrade to partial-or-clear, never to stale retention', () => {
  const unclosed = parseDisplayRects(payload([{ x: 1, y: 2, width: 30, height: 40 }]).replace(']}', ''), BASE);
  assert.equal(unclosed.earlyReturn, false, 'no closing bracket -> scan to payload end');
  assert.equal(unclosed.rects.length, 1, 'the complete object still lands');
  const unterminated = parseDisplayRects(
    '{"command":"QUERY_OSC_SET_DISPLAY_RECTS","displayRects":[{"x":1,"y":2,"width":30,"height":40},{"x":5,"y":5',
    BASE);
  assert.equal(unterminated.rects.length, 1, 'partial trailing object dropped, first kept');
});

test('hostile numeric payloads cannot produce phantom capture regions', () => {
  const nan = parseDisplayRects(payload([{ x: 'NaN', y: 'NaN', width: 'NaN', height: 'NaN' }]), BASE);
  assert.equal(nan.rects.length, 0,
    'NaN fails every relational guard, lands in the degenerate filter (UNRUN: confirm MSVC atof NaN on AORUS)');
  const negW = parseDisplayRects(payload([{ x: 10, y: 10, width: -300, height: 200 }]), BASE);
  assert.equal(negW.rects.length, 0, 'negative width -> right<=left -> degenerate skip');
  const huge = parseDisplayRects(payload([{ x: 2.2e9, y: 10, width: 1, height: 1 }]), BASE);
  for (const rect of huge.rects) {
    assert.ok(rect.r <= rect.l || rect.r <= 0 || rect.l >= BASE.displayWidth,
      'INT32-cast wrap must yield degenerate or off-screen geometry under BOTH cast models ' +
      '(cvttsd2si INT_MIN saturate vs modulo wrap) — exact native rendering UNRUN on AORUS');
  }
  const missingXY = parseDisplayRects(payload([{ width: 100, height: 100 }]), BASE);
  assert.equal(missingXY.rects.length, 0, 'missing x/y -> sentinel skip');
  const missingWH = parseDisplayRects(payload([{ x: 10, y: 10 }]), BASE);
  assert.deepEqual(missingWH.rects, [{ l: 10, t: 10, r: 11, b: 11 }],
    'missing w/h coerces to a 1x1 rect (documented coercion)');
});
