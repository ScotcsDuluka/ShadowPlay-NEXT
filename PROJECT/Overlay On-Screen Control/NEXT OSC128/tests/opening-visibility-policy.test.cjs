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
    assert.ok(window.includes('OscBeginOpeningVisibility(h, ns)'));
    assert.ok(window.includes('w == kOpeningVisibilityTimerId &&'));
    assert.ok(window.includes('!OscOpeningVisibilityActive(GetTickCount64())'));
    assert.ok(gpu.includes('if (g_visibility_last_probe_ms && now - g_visibility_last_probe_ms < interval)'));
    assert.ok(gpu.includes('D3D11_MAP_FLAG_DO_NOT_WAIT'));
    assert.ok(services.includes('(g_cfg.windowed ? nativeContentVisible : hasPixels) && !hookPresentation'));
    assert.ok(gpu.includes('OscTransitionTrace("alpha_visible"'));assert.ok(services.includes('OscTransitionTrace("hwnd_visible"'));
});
