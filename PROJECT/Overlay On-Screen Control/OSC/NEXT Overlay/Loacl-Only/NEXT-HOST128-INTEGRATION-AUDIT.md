# NEXT HOST128 Integration Audit

Date: 2026-12-24
Scope: source-level integration review only; no runtime deployment.

## 1. Active OpenShare path

- The CBT1 Host starts `WatchBackendOpenShare` from the active CEF entry path.
- `OscNodeOpenShareWatcher.inc` connects directly to `127.0.0.1:59015` and calls `/Backend/v.1.0/OpenShare`.
- It reads the per-user shared `OverlayControl.token`, sends `X-SPN-Overlay-Control` for close requests, and uses `X-SPN-OpenShare-Wait` for state-change long polling.
- Therefore the previously documented Helper limitation (not forwarding `X-SPN-OpenShare-Wait` on its OpenShare GET proxy) does not affect this active HOST128 watcher. That watcher does not traverse Helper port 59014.
- The watcher preserves the last local input state during transient Backend loss and releases local input after a sustained loss; it does not interpret a failed read as an immediate close.

## 2. HOST128 FPS API is already implemented

The active `NEXT OSC128/src/Communication/OscHostApi.inc` contains:

- `QUERY_OSC_GET_FPS`: returns `fps`, `effectiveFps`, `cefFps`, supported min/max and `scope`.
- `QUERY_OSC_SET_FPS`: validates the requested integer through `osc::IsValidDesktopFps`, with the shared policy allowing 15–240 FPS.
- The save task writes `maxFps` into the existing `OSC.json` by using `osc::WriteConfigFileAtomically`.
- After a successful save, it updates `g_cfg.max_fps` and `g_desktop_fps_limit`, calls `OscApplyCefFpsOnUi`, and wakes the desktop present worker.
- HOST128 loads `OSC.json` from the roaming data root resolved by `OscDataPaths.h`; it is the existing persistence/runtime owner for this FPS setting.

## 3. Settings UI wiring correction

The project-owned Overlay Settings page now calls the existing native CEF query API:

1. UI sends `QUERY_OSC_GET_FPS` via `window.cefQuery`.
2. Crimson Shim intercepts only `QUERY_IPC_EXTENSION_MESSAGE`; other commands pass through to the native CEF query handler.
3. HOST128 returns the current FPS state.
4. On slider commit, UI sends `QUERY_OSC_SET_FPS`; HOST128 saves `OSC.json` and applies the new runtime limit.
5. UI confirms the returned FPS value and shows host errors without displaying a false success.

The page keeps its requested slider range at **60–240 FPS**. The shared Host API still accepts 15–240 for other callers. If an existing Host config contains a value below 60, the page reports the actual stored value and requires the slider to be moved into its supported range before changing it.

This supersedes the FPS-specific portion of Section 9 in `NEXT-HELPER-IPC-AUDIT.md`: Overlay FPS is **not** stored as a second `OverlayData.overlayFps` value. OverlayData remains the persistence route for other NEXT-owned frontend preferences. Any old `overlayFps` key written by an earlier DEV iteration is left untouched and is no longer read by this page.

## 4. Shared source note

The HOST128 project intentionally references CEF-independent headers and publisher sources from `NEXT OSC73/src` through the `Osc73Dir` MSBuild property. For this feature, `OscDesktopFps.h`, `OscAtomicConfigFile.h` and `OscDataPaths.h` are shared native policy/storage code; this does not mean HOST128 uses the CEF73 runtime. HOST128 links against the CEF128 wrapper and keeps its own CEF-dependent source.

## 5. Verification boundary

- `node --check` passed for the Settings UI and its test file.
- `node --test Backend/src/tests/*.test.cjs`: **14 passed, 0 failed**.
- New checks are source-contract tests for native query pass-through, GET/SET command use, atomic OSC config save, runtime FPS update and Helper static asset serving.
- No HOST128 C++ build or live HOST128 runtime test was performed in this pass. The source audit does not prove the active deployed binary contains this implementation.
- No vendor bundle edit, service restart, runtime deployment, Build-DEV replacement, Tablet change, Git staging or commit was performed.
