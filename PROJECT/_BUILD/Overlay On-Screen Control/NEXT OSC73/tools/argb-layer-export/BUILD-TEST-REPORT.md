# NVIDIA OSC — ARGB Layer Extraction Handoff (2026-10-29)

**Project:** C:\My Project\NVIDIA-Shadowplay  
**Device:** AORUS-DESKTOP / Windows 11 / Stable branch  
**Status:** REAL CEF RENDER EXPORT SUCCEEDED — Test-only tooling, no production deploy.

## Verified source
`NVIDIA OSC\src\osc_main.cpp`:
- `OscClient::OnPaint` handles CEF CPU BGRA PET_VIEW.
- `OscClient::OnAcceleratedPaint` processes a CEF shared GPU texture and passes it to D3D11 GPU compositor; GPU Present uses premultiplied DXGI AlphaMode.
- `CreateBrowserNow` configures OSR with transparent CEF background, shared texture and a full-view raster.
- `OnContextInitialized` creates native fullscreen host; production already has local CDP debug access.
- NodeAPI DOM selectors established live: `nv-osc-top-bar`, `#nv-osc-background`, `.main-menu-container`.

## Changes
New test-only source files under `tools\argb-layer-export\`:
- `export-cef-layers.cjs`: DOM isolation at render time + CEF PNG surface readback + manifest + original screenshot for QA.
- `verify-cef-layers.cjs`: real PNG decode, Alpha, channel, recomposition checks + reconstructed/diff PNGs.
- `calibrate-alpha.cjs`: native CEF 50% red alpha calibration.
- `README.md`: rerun and limits.

No C++ / Visual Studio project files were modified. No MSBuild run was needed for standalone Node test tool. `node --check` passed; real OSC render, PNG decoder and verifier executed successfully.

## Confirmed
- Live CEF viewport 1920x1200 CSS; screenshot pixel canvas 1680x1050; DPR .875.
- All three output PNGs true RGBA8, real non-transparent content and transparent empty regions.
- Topbar output has no menu controls; Main Menu shows NVIDIA tiles and green focus rectangle; Background mode is classic (black) at 50% opacity.
- Transparent RGBA outside Topbar/Menu is [0,0,0,0].
- Straight-alpha test: expected [255,0,0,128], actual **[255,0,0,128]**.
- Two full exports succeeded. Native /hide returned HTTP 200 both times after opt-in /show.
- v1 mismatch around focus highlight diagnosed; v2 preserves ancestors and captures menu first.
- v2 mean abs channel difference **0.0113**, max sum channel difference **4.15**, and **0/1,764,000** pixels exceed sum-error threshold 12.
- CEF renderer capture never reads the Windows desktop or game texture.
- No production OSC restart, executable overwrite, or changes to other agents' Capture files.

## Remaining considerations
- Check that OSC opens/closes normally on the interactive desktop after this run (native /hide confirmed, process still exists).
- Website animation mode should be exported separately if video needs Glow/Particles; current PNG reflects NVIDIA classic setting.
- For sub-frame-locked Canvas2D/WebGL effects in future, add a test-time frozen clock; CSS animations already paused during export.
- Production C++ build was not changed or rebuilt. The isolated tool has been verified against the running production renderer.
