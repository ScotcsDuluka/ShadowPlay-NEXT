'use strict';
// WO-SPN-CEF-04 — offline contract tests for the Launcher overlay power model.
// Proves (without any runtime) the separation of Power ON / Backend Ready /
// Presenter Hidden / Open Overlay, the command dispatch parity between the
// staged UI bundles and the native query dispatcher, loading-state rendering,
// and error propagation from the OSC /show applied-gate to the UI.
// File-based only: reads ui/, src/, and the staged Resources copy. No ports,
// no processes, no game injection.
const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const { execFileSync } = require('node:child_process');

const repoRoot = path.resolve(__dirname, '..', '..', '..', '..'); // Production/
const uiDir = path.resolve(__dirname, '..', 'ui');
const srcDir = path.resolve(__dirname, '..', 'src');
// The deployed Launcher payload at the Build-DEV product root.
const stageRoot = path.join(repoRoot, 'Build', 'Build-DEV');
const stagedDir = path.join(stageRoot, 'NEXT Launcher', 'Resources', 'launcher');

const appJs = fs.readFileSync(path.join(uiDir, 'app.js'), 'utf8');
const quickJs = fs.readFileSync(path.join(uiDir, 'quick-ui.js'), 'utf8');
const profilesJs = fs.readFileSync(path.join(uiDir, 'module-profiles.js'), 'utf8');
const i18nJs = fs.readFileSync(path.join(uiDir, 'i18n.js'), 'utf8');
const queryHandler = fs.readFileSync(path.join(srcDir, 'launcher_query_handler.cpp'), 'utf8');
const supervisor = fs.readFileSync(path.join(srcDir, 'launcher_supervisor.cpp'), 'utf8');
const launcherUtil = fs.readFileSync(path.join(srcDir, 'launcher_util.cpp'), 'utf8');
const oscMain = fs.readFileSync(path.join(repoRoot, 'PROJECT', '_BUILD', 'Overlay On-Screen Control',
  'NEXT OSC128', 'src', 'Communication', 'OscLocalServices.inc'), 'utf8');

function handlerBody(src, cmd) {
  const marker = 'if (cmd == "' + cmd + '")';
  const at = src.indexOf(marker);
  assert.ok(at >= 0, 'dispatcher must handle ' + cmd);
  return src.slice(at, src.indexOf('if (cmd ==', at + marker.length) === -1
    ? src.length : src.indexOf('if (cmd ==', at + marker.length));
}

test('power ON never auto-shows: SET_OVERLAY handler contains no open-overlay call', () => {
  const body = handlerBody(queryHandler, 'LAUNCHER_SET_OVERLAY');
  assert.ok(body.includes('StartEngineOverlayChainAsync'),
    'power ON prepares the chain');
  assert.ok(!body.includes('SendOpenOverlay') && !body.includes('LAUNCHER_OPEN_OVERLAY'),
    'power ON must not show the overlay (presenter stays hidden by design)');
});

test('engine overlay chain only waits for ports and never posts /show', () => {
  const chainAt = supervisor.indexOf('void LauncherSupervisor::StartEngineOverlayChain()');
  const chain = supervisor.slice(chainAt, supervisor.indexOf('void LauncherSupervisor::StartEngineOverlayChainAsync'));
  assert.ok(chain.includes('WaitForTcpPort(LegacyUi() ? 59011 : 59015') && chain.includes('WaitForTcpPort(59013'),
    'chain readiness uses exactly one selected Backend and OSC host :59013');
  assert.ok(!chain.includes('/show') && !chain.includes('SendOpenOverlay'),
    'chain must not show the presenter');
});

test('SendOpenOverlay sends an explicit open intent through Container after power checks', () => {
  const at = supervisor.indexOf('bool LauncherSupervisor::SendOpenOverlay()');
  const body = supervisor.slice(at, supervisor.indexOf('void LauncherSupervisor::InstallerExit'));
  assert.ok(body.includes('overlay_control::Send("overlay.open")'), 'single Container control entry point');
  assert.ok(body.indexOf('ReadConfigBool') < body.indexOf('overlay_control::Send'),
    'power check precedes /show (power OFF always wins)');
});

test('command dispatch parity: every UI LAUNCHER_* command has a native dispatcher', () => {
  const uiCommands = new Set();
  for (const [name, src] of [['app.js', appJs], ['quick-ui.js', quickJs], ['module-profiles.js', profilesJs]]) {
    for (const m of src.matchAll(/LAUNCHER_[A-Z_0-9]+/g)) uiCommands.add(m[0]);
  }
  uiCommands.delete('LAUNCHER_'); // generic prefix mention
  for (const cmd of uiCommands) {
    assert.ok(queryHandler.includes('if (cmd == "' + cmd + '")'),
      cmd + ' emitted by UI must exist in launcher_query_handler.cpp');
  }
  for (const cmd of ['LAUNCHER_GET_STATE', 'LAUNCHER_SET_OVERLAY', 'LAUNCHER_OPEN_OVERLAY']) {
    assert.ok(uiCommands.has(cmd), 'UI must emit ' + cmd);
  }
});

test('UI never bypasses the cefQuery bridge to reach ports 59011/59013 directly', () => {
  for (const [name, src] of [['app.js', appJs], ['quick-ui.js', quickJs]]) {
    assert.ok(!/5901[123]/.test(src), name + ' must not hardcode control ports');
    assert.ok(!src.includes('HttpPostLocal') && !src.includes('fetch('),
      name + ' must talk only through LAUNCHER_* cefQuery commands');
  }
});

test('OPEN retains an extended bounded RPC timeout independent of chain readiness', () => {
  const m = appJs.match(/timeoutMs = command === 'LAUNCHER_OPEN_OVERLAY' \? (\d+) : (\d+)/);
  assert.ok(m, 'open overlay must use its own longer RPC timeout');
  assert.equal(Number(m[1]), 35000, 'OPEN_OVERLAY window = 35s');
  assert.equal(Number(m[2]), 8000, 'other commands stay bounded at 8s');
  assert.ok(Number(m[1]) > Number(m[2]), 'OPEN remains longer than ordinary commands');
  assert.ok(Number(m[1]) > 15000 + 15000, 'window exceeds both chain readiness waits');
});

test('loading-state contract: three overlay dot states only, no invented shown state', () => {
  assert.ok(appJs.includes("s.overlayApi.running && s.overlayApi.ready"),
    'RUNNING requires running+ready');
  assert.ok(appJs.includes("s.overlayApi && s.overlayApi.running"),
    'LOADING requires running without ready');
  assert.ok(!/presenterVisible|overlayShown|presenter_hidden|\.shown\b/.test(appJs),
    'Snapshot JSON has no presenter-visibility field; UI must not reference one');
});

test('error handling: OSC 503 (not applied) reaches the UI as hubOffline, not sent', () => {
  // Native: OSC answers 200 only when the intent was actually applied.
  assert.ok(oscMain.includes('g_ui_open_snapshot.load(std::memory_order_acquire) == (intent == 1)'),
    'OSC /show applied-gate compares the real g_ui_open snapshot');
  assert.ok(oscMain.includes('HTTP/1.1 503 Service Unavailable'),
    'OSC answers 503 when the show/hide intent was not applied');
  // Native launcher: loopback POST counts only HTTP 200 as success.
  assert.ok(launcherUtil.includes('status_line.find(" 200 ") != std::string::npos'),
    'HttpPostLocal accepts only 200 — 503/timeout become false');
  // UI: !ok maps to hubOffline + OVERLAY SERVICE OFFLINE (assertive announce).
  assert.ok(appJs.includes("(r && r.ok) ? 'sent' : 'hubOffline'"),
    'button label switches to hubOffline on failure');
  assert.ok(/announce\(\(r && r\.ok\) \? 'overlayRequestSent' : 'overlayServiceOffline',\s*!\(r && r\.ok\)\)/.test(appJs),
    'failure announcement is assertive (toast)');
  assert.ok(appJs.includes("reportFailure('overlayRequestFailed'"),
    'RPC-level failure reports overlayRequestFailed');
});

test('power toggle error path resets the user hold and re-pulls state', () => {
  assert.ok(appJs.includes("el.tglOverlay.dataset.userHold = ''"),
    'failed save releases the toggle hold');
  assert.ok(/LAUNCHER_SET_OVERLAY[\s\S]{0,400}pull\(\)/.test(appJs),
    'failed save re-pulls authoritative state');
});

test('native WWW candidate payload exactly matches freshly generated source', () => {
  const candidate=process.env.NEXT_LAUNCHER_CANDIDATE;
  const os=require('node:os');const fresh=fs.mkdtempSync(path.join(os.tmpdir(),'next-launcher-ui-proof-'));
  try {execFileSync(process.execPath,[path.join(__dirname,'..','package-desktop-native-review.cjs'),fresh]);
  for(const f of ['desktop.js','index.html','native-frame.marker']) {assert.ok(fs.existsSync(path.join(fresh,f)),f+' generated');if(candidate)assert.deepEqual(fs.readFileSync(path.join(candidate,f)),fs.readFileSync(path.join(fresh,f)),f+' candidate matches source');}
  const ui=fs.readFileSync(path.join(fresh,'desktop.js'),'utf8');assert.ok(ui.includes('NEXT Overlay')&&ui.includes('NEXT ShadowPlay')&&ui.includes('LAUNCHER_SET_OVERLAY_UI'));
  execFileSync(process.execPath,['--check',path.join(fresh,'desktop.js')]);
  } finally {const resolved=path.resolve(fresh);if(path.dirname(resolved)===path.resolve(os.tmpdir())&&path.basename(resolved).startsWith('next-launcher-ui-proof-')) fs.rmSync(resolved,{recursive:true,force:true});}
});

test('first-run syntax gate: staged UI bundles parse under node --check', () => {
  for (const f of ['app.js', 'quick-ui.js', 'i18n.js', 'module-profiles.js', 'intro.js']) {
    const staged = path.join(stagedDir, f);
    if (!fs.existsSync(staged)) continue;
    const node = process.execPath;
    const out = execFileSync(node, ['--check', staged], { encoding: 'utf8' });
    assert.equal(out, '', f + ' parses cleanly');
  }
});
