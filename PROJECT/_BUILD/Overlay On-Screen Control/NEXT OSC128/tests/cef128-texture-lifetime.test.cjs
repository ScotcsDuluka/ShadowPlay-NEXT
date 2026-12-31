const fs = require('node:fs');
const path = require('node:path');
const assert = require('node:assert/strict');
const test = require('node:test');
const src = path.join(__dirname,'..','src');
const gpu = fs.readFileSync(path.join(src,'Rendering','LegacyGpuPipeline.inc'),'utf8');
const cef = fs.readFileSync(path.join(src,'CEF','OscCefBrowser.inc'),'utf8');
const win = fs.readFileSync(path.join(src,'Window','OscWindowProcedure.inc'),'utf8');
const capture=gpu.slice(gpu.indexOf('static bool CaptureCefOwnedTexture('),gpu.indexOf('static OscPresentResult GpuAcquireNativeSharedTexture('));
test('CEF 128 imports each callback rather than reusing numerical handles',()=>{
  assert.ok(!gpu.includes('g_shared_handle_cached'));
  assert.match(capture,/OpenSharedResource1\(handle/);
  assert.match(capture,/unique_ptr<ID3D11Texture2D, decltype\(releaseImport\)> source/);
  assert.match(capture,/g_shared_tex = owned/);
  assert.ok(!/g_shared_tex\s*=\s*(?:imported|source|texture|tex)\s*;/.test(gpu));
});
test('retained GPU image is allocated without shared flags, copied and submitted before returning',()=>{
  assert.match(capture,/ownedDesc\.MiscFlags = 0/);
  assert.match(capture,/ownedDesc\.CPUAccessFlags = 0/);
  assert.match(capture,/CopyResource\(g_shared_tex, source\.get\(\)\);\s*(?:LogSlowGpuStage\("cef-copy", copyStartUs\);\s*const auto flushStartUs = OscPerfNowUs\(\);\s*)?g_gpu_ctx->Flush\(\);/);
  assert.match(capture,/g_shared_desc\.Format != desc\.Format/);
  assert.match(capture,/desc\.MipLevels != 1/);
});
test('both rendering paths capture into host-owned resources and never publish failed imports',()=>{
  assert.match(gpu,/!CaptureCefOwnedTexture\(shared_handle, true, width, height\)/);
  assert.match(gpu,/!CaptureCefOwnedTexture\(shared_handle, false, w, h\)/);
  assert.match(cef,/compositeResult != OscPresentResult::Failed\)[\s\S]{0,400}QueueD3D9ExGpuFrameLocked\(/);
  assert.match(win,/g_shared_desc\.Width/);
  assert.match(win,/g_shared_desc\.Height/);
});

test('desktop shared drawing is coalesced after capacity wait without retaining CEF pool handles',()=>{
  const comp=gpu.slice(gpu.indexOf('static OscPresentResult GpuComposite('),gpu.indexOf('static void GpuUploadComposite('));
  const worker=gpu.slice(gpu.indexOf('static DWORD WINAPI OscDesktopPresentWorkerProc('),gpu.indexOf('static bool OscStartDesktopPresentWorker('));
  assert.match(comp,/CaptureCefOwnedTexture\(shared_handle, false, w, h\)/);
  assert.match(comp,/OscQueueDesktopPresentFrame\(srv, w, h\)/);
  assert.match(comp,/if \(transitionDraw\) \{[\s\S]*?DrawSharedTexture\(srv, w, h\)[\s\S]*?return PresentToSwap\(w, h, true\);/);
  assert.match(comp,/OscOpeningVisibilityActive\(GetTickCount64\(\)\)/);
  assert.match(worker,/WaitForMultipleObjects\(2, capacityWaits[\s\S]*?g_desktop_frames\.NeedsCopy\(\)[\s\S]*?DrawSharedTexture\(g_desktop_pending_shared_srv[\s\S]*?CopyOwnRTToSwap\(/);
  assert.match(gpu,/if \(srv\) srv->AddRef\(\)/);
  assert.match(gpu,/g_desktop_pending_shared_srv->Release\(\)/);
  assert.match(gpu,/g_desktop_frames\.MarkCopied\(\);\s*OscSetPendingSharedDrawLocked\(nullptr, 0, 0\)/);
  assert.match(cef,/lockStartUs = OscPerfNowUs\(\);\s*std::lock_guard[^;]+;\s*LogSlowGpuStage\("publisher-lock", lockStartUs\)/);
});