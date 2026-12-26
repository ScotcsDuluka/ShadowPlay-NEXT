'use strict';
const {test}=require('node:test'),assert=require('node:assert/strict'),fs=require('node:fs'),path=require('node:path');
const root=path.join(__dirname,'../src');
test('opening acceleration remains bounded and actual positive alpha gates display',()=>{
    const policy=fs.readFileSync(path.join(root,'Rendering/OscOpeningVisibilityPolicy.h'),'utf8'),gpu=fs.readFileSync(path.join(root,'Rendering/LegacyGpuPipeline.inc'),'utf8'),window=fs.readFileSync(path.join(root,'Window/OscWindowProcedure.inc'),'utf8'),services=fs.readFileSync(path.join(root,'Window/OscWindowServices.inc'),'utf8');
    assert.match(policy,/kOpeningVisibilityBudgetMs = 250/);assert.match(policy,/kOpeningVisibilityIntervalMs = 16/);
    assert.match(policy,/kSteadyVisibilityProbeMs = 100/);assert.match(policy,/kSteadyVisibilityReadbackMs = 50/);
    assert.match(policy,/return open && !hasPositiveAlpha && deadline != 0 && now < deadline/);
    assert.ok(gpu.includes('hasContent) g_visibility_open_until_ms.store(0'));
    assert.ok(gpu.includes('KillTimer(hwnd, kOpeningVisibilityTimerId)'));
    assert.ok(window.includes('OscBeginOpeningVisibility(h, OscAnyVisualIntent())'));
    assert.ok(window.includes('w == kOpeningVisibilityTimerId &&'));
    assert.ok(window.includes('!OscOpeningVisibilityActive(GetTickCount64())'));
    assert.ok(gpu.includes('if (g_visibility_last_probe_ms && now - g_visibility_last_probe_ms < interval)'));assert.ok(gpu.includes('g_visibility_deferred=true; OscRequestVisibilityReadback()'));
    assert.ok(gpu.includes('D3D11_MAP_FLAG_DO_NOT_WAIT'));
    assert.ok(services.includes('(g_cfg.windowed ? nativeContentVisible : hasPixels) && !hookPresentation'));
    assert.ok(gpu.includes('OscTransitionTrace("alpha_visible"'));assert.ok(services.includes('OscTransitionTrace("hwnd_visible"'));
});

test('passive OSD and notifier share opening acceleration without making the panel interactive',()=>{
 const gpu=fs.readFileSync(path.join(root,'Rendering/LegacyGpuPipeline.inc'),'utf8'),services=fs.readFileSync(path.join(root,'Window/OscWindowServices.inc'),'utf8');
 assert.match(gpu,/bool OscAnyVisualIntent\(\).*?\{[\s\S]*?g_ui_open_snapshot\.load[\s\S]*?\|\| OscPassiveVisualDemand\(\)/);
 assert.match(gpu,/void OscPassiveVisibilityTransition\(bool added\)[\s\S]*?OpeningVisibilityDeadline[\s\S]*?WM_OSC_PRESENTATION_SYNC/);
 assert.match(services,/OscPassiveVisibilityTransition\(hasVisibleCards\)/);
 assert.match(services,/OscPassiveVisibilityTransition\(visible\)/);
 assert.match(services,/\(g_cfg\.windowed \? nativeContentVisible : hasPixels\) && !hookPresentation/);
});
test('frame-driven visibility tracks the latest frame and has no idle readback cycle',()=>{
 const gpu=fs.readFileSync(path.join(root,'Rendering/LegacyGpuPipeline.inc'),'utf8'),services=fs.readFileSync(path.join(root,'Window/OscWindowServices.inc'),'utf8'),browser=fs.readFileSync(path.join(root,'CEF/OscCefBrowser.inc'),'utf8'),window=fs.readFileSync(path.join(root,'Window/OscWindowProcedure.inc'),'utf8');
 assert.doesNotMatch(services,/WasHidden\(!renderDemand\)/);
 assert.match(browser,/created->GetHost\(\)->WasHidden\(false\)/);
 assert.match(gpu,/OscDrainVisibilityWorkLocked[\s\S]*?OscQueueSurfaceVisibilityProbeLocked\(g_shared_srv/);
 assert.match(gpu,/AlphaThreshold[\s\S]*?alpha > AlphaThreshold/);
 assert.match(gpu,/VisibilityParams constants\{[\s\S]*?0\.0f, 0/);
 assert.match(window,/if \(!OscDrainVisibilityWorkLocked\(\)\)\s*KillTimer\(h,kSurfaceVisibilityTimerId\)/);
 assert.match(services,/g_cfg\.windowed \? nativeContentVisible : hasPixels/);
});