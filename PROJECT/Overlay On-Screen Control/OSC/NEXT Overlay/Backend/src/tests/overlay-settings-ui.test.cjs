'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');

const overlayRoot = path.resolve(__dirname, '../../..');
const settingsRoot = path.join(overlayRoot, 'Backend', 'src', 'Base', 'Overlay-Base', 'Settings', 'Overlay Settings');
const hostRoot = path.resolve(overlayRoot, '..', '..', 'NEXT OSC128', 'src');
const uiSource = fs.readFileSync(path.join(settingsRoot, 'overlay-settings-ui.js'), 'utf8');
const cssSource = fs.readFileSync(path.join(settingsRoot, 'overlay-settings.css'), 'utf8');
const helperSource = fs.readFileSync(path.join(overlayRoot, 'NEXT Helper', 'src', 'main.rs'), 'utf8');
const shimSource = fs.readFileSync(path.join(overlayRoot, 'Backend', 'src', 'Base', 'Shims', 'crimson-shim.js'), 'utf8');
const hostApiSource = fs.readFileSync(path.join(hostRoot, 'Communication', 'OscHostApi.inc'), 'utf8');
const hostCoreSource = fs.readFileSync(path.join(hostRoot, 'Base', 'OscHostCore.inc'), 'utf8');

test('Overlay Settings reads the live HOST128 FPS value through the existing native query API', () => {
    assert.match(uiSource, /requestHostFps\('QUERY_OSC_GET_FPS'/);
    assert.match(hostApiSource, /command == "QUERY_OSC_GET_FPS"/);
    assert.match(hostApiSource, /data->SetInt\("fps", g_desktop_fps_limit/);
    assert.match(shimSource, /if \(nativeCefQuery\) return nativeCefQuery\(opts\)/);
    assert.doesNotMatch(uiSource, /OverlayData|overlayFps/);
});

test('Overlay Settings applies changes through HOST128 QUERY_OSC_SET_FPS', () => {
    assert.match(uiSource, /requestHostFps\('QUERY_OSC_SET_FPS', requestedFps/);
    assert.match(uiSource, /saved\.fps !== requestedFps/);
    assert.match(hostApiSource, /command != "QUERY_OSC_SET_FPS" \|\| !osc::IsValidDesktopFps\(fps\)/);
    assert.match(hostApiSource, /new OscSaveFpsTask\(g_osc_config_path, static_cast<int>\(fps\), reply\)/);
});

test('HOST128 saves the FPS limit atomically and applies it to the running renderer', () => {
    assert.match(hostCoreSource, /g_osc_config_path = \(std::filesystem::path\(OrTemp\(g_data\.roaming\)\) \/ L"OSC\.json"\)/);
    assert.match(hostApiSource, /osc::WriteConfigFileAtomically\(path_, updated, error\)/);
    assert.match(hostApiSource, /g_desktop_fps_limit\.store\(fps_, std::memory_order_release\)/);
    assert.match(hostApiSource, /OscApplyCefFpsOnUi\(\)/);
    assert.match(hostApiSource, /SetEvent\(g_desktop_present_frame_event\)/);
});

test('Helper serves the project-owned Settings assets and the page exposes recovery UI', () => {
    assert.match(helperSource, /\/next-overlay\/www\/assets\//);
    assert.match(helperSource, /Backend\/src\/Base\/Overlay-Base\/Settings\/Overlay Settings/);
    assert.match(uiSource, /retry\.addEventListener\('click', loadHostFps\)/);
    assert.match(cssSource, /\.next-overlay-settings-status/);
});
