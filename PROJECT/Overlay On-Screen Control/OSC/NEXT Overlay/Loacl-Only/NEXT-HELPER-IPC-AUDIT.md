# NEXT Helper IPC Audit — 2.1

**Scope:** Static source audit of NEXT Helper IPC routing, Crimson Shim transport, NEXT Backend routes, compatibility fallbacks and existing Rust test coverage.

**Status:** Source inspection complete. No runtime service, vendor bundle or Tablet deployment was changed. Rust unit tests could not be executed in this environment because the Windows Resource Compiler `rc.exe` is unavailable; `cargo fmt --check` passed for both crates.

## 1. Runtime message path

```text
CEF / Frontend UI
  window.cefQuery(...)
       |
       v
Backend/src/Base/Shims/crimson-shim.js
  - intercepts QUERY_IPC_EXTENSION_MESSAGE
  - stores persistent callbacks in the UI context
  - POSTs /__crimson/{module}/{method}
       |
       v
NEXT Helper — 127.0.0.1:59014
  - validates loopback / same-origin request metadata
  - handles selected compatibility IPC locally
  - proxies OverlayData IPC and selected service routes
  - serves Frontend/osc and Base UI assets
       |
       v
NEXT Backend — 127.0.0.1:59015
  - persistent Overlay Data + revision checks
  - bounded event queue
  - OpenShare / hotkey / Container event routes
```

Persistent subscriptions do not become server-side Helper subscription objects. The Shim owns callback registration in the UI process. It polls `GET /__crimson/events?since=N`; Helper forwards that request to Backend's `GET /events?since=N` and propagates the event response (including the reset header).

## 2. Static API inventory

The generated Vendor UI catalog contains **47 IPC modules / 635 IPC method identifiers** and **144 host command identifiers**. These are compiled-bundle API surfaces, not a measurement of methods invoked during a particular UI session.

Helper has 18 explicit IPC method handlers across six modules. Fourteen overlap the generated vendor IPC catalog. Four are NEXT-specific bridge/config methods that are not in that vendor catalog:

- `ApplicationControl.ReadGenericConfig`
- `OverlayData.Get`
- `OverlayData.Set`
- `OverlayData.Patch`

The 18 handled methods are:

| Module | Helper handling | Methods |
|---|---|---|
| `SystemInfo` | Local compatibility response | `GetSystemInfo`, `GetDeviceId` |
| `ApplicationControl` | Narrow local config response | `ReadGenericConfig` |
| `ShareServer` | Local no-provider response / registration acknowledgement | `GetInitData`, `SetOverlayReady`, `GetMicMode`, `GetMicCount`, `GetMicSettings`, `RegisterWindowStateChangeNotifications`, `RegisterHotkeyNotifications`, `RegisterGeneralNotifications` |
| `GraphicsSetting` | Idle notification acknowledgement | `RegisterUserPreferredLanguageChangeNotification`, `UserPreferredLanguageChangeNotification` |
| `OverlayData` | Proxied to NEXT Backend | `Get`, `Set`, `Patch` |
| `NvLocalizedConfig` | Empty local localization response / idle notification | `GetLocalizationData`, `LocalizationDataChangeNotification` |

All other IPC module/method pairs fail closed with `501 unsupported_ipc`. This is an explicit allowlist, not a general ShadowPlay/NvNode proxy. The 635-item catalog alone does not prove that every listed method is called by the active overlay UI.

## 3. Overlay Data contract

Helper maps the custom IPC methods as follows:

| UI IPC | Helper → Backend |
|---|---|
| `OverlayData.Get` | `GET /v1/overlay-data` |
| `OverlayData.Set` | `PUT /v1/overlay-data` |
| `OverlayData.Patch` | `PATCH /v1/overlay-data` |

Backend GET returns `{ schemaVersion, revision, values }`. PUT requires `expectedRevision` and object-valued `values`; PATCH requires `expectedRevision` and object-valued `patch`. A stale revision returns `409 revision_conflict`; invalid data returns `400`. Helper forwards the HTTP status/body rather than translating a success-shaped response.

The three OverlayData methods are NEXT-specific and are not part of the vendor static IPC catalog. They are a separate project integration contract.

## 4. Explicit compatibility responses and stubs

These are current implementation behaviors, not a real capture, microphone or NVIDIA service provider:

| IPC / route | Current behavior | Interpretation |
|---|---|---|
| `SystemInfo.GetSystemInfo` | Reports requested `OSName` / `Platform` fields as `Windows` | Fixed Windows compatibility response |
| `SystemInfo.GetDeviceId` | `shadowplay-next-local` | App-local identifier, not hardware or NVIDIA account identity |
| `ApplicationControl.ReadGenericConfig` | Returns `{ "overrides": {} }` only for the exact `overrides.json` / `["overrides"]` request; other config reads return 501 | Narrow locale bootstrap shim |
| `ShareServer.GetInitData` | Returns `null` | No capture provider; README records that vendor UI uses disabled-feature fallback |
| `ShareServer.SetOverlayReady` | Validates `bReady`, then acknowledges with `null` | UI readiness acknowledgement only; not capture readiness |
| `ShareServer.GetMicMode` / `GetMicCount` | Reports `off` / `0` | No microphone provider |
| `ShareServer.GetMicSettings` | `index:-1` sentinel is acknowledged; real device index returns 503 | Explicitly unavailable |
| `GraphicsSetting` notifications | Returns `null` | No language-change event provider |
| `NvLocalizedConfig.GetLocalizationData` | Returns `{}` | Empty local localization response |
| `/mods/list` | Returns `[]` | No legacy mods package |

These responses are intentionally limited and should remain visibly unavailable rather than being converted into fabricated successful capture/microphone state.

## 5. Event and control paths

- Helper `GET /__crimson/events?since=N` proxies Backend `GET /events?since=N`.
- Shim adds `X-Crimson-Wait: 1` for long polling. Backend waits up to 2.5 seconds and maintains a bounded queue of up to 256 events.
- Backend publishes ShareServer window-state and hotkey events. Container-originated events enter through Backend `POST /Backend/v.1.0/ContainerEvents`.
- Helper forwards `GET /Backend/v.1.0/HotkeyConfig`.
- Helper forwards OpenShare GET and adds the local control token to OpenShare POST and `POST /?hk=...`; Backend validates the token.
- **Potential contract gap:** Backend implements optional OpenShare long-poll via `X-SPN-OpenShare-Wait`, but Helper's request parser and proxy do not preserve/forward this header on OpenShare GET. Verify whether a Container/Worker caller requires this before adding the header to Helper's pass-through contract.
- Static file requests for the vendor UI resolve under `Frontend/osc`; Base config, Shim, Overlay-Base controls and Settings assets remain project-owned assets.

## 6. Existing test coverage and gaps

Helper source contains Rust tests for:
- Script injection order and idempotency.
- Loopback / same-origin request authorization.
- Backend proxy wait/reset-header forwarding.
- Control-token attachment to OpenShare requests.
- Unsupported IPC failing closed.
- Local SystemInfo, locale config, microphone-unavailable and GFE-sync fallback responses.
- Persistent subscription acknowledgement.
- Static path traversal protection.
- Base config and Settings UI asset serving.

NEXT Backend source contains tests for:
- OpenShare token validation and state-event publication.
- Hotkey config derived from Overlay Data and hotkey event queueing.
- Container event name mapping to ShareServer subscriptions.

At the initial 2.1 audit, these route-level and Shim callback tests were missing. They have since been added as part of 2.2; see the Integration Tests Added section below.

The Rust unit tests are not yet executed on this machine: both crates' build scripts invoke `rc.exe`, which is not installed or available on PATH, and `link.exe` is also unavailable. The Rust test code does pass `cargo check --tests` for the installed Android target, which verifies compilation/type-checking only and does not execute the tests.

## 7. Audit conclusions

1. The current Helper is an explicit, fail-closed IPC bridge, not a universal implementation of all 635 vendor IPC identifiers.
2. The event subscription model is UI-Shim-owned callback state plus Backend-owned event queue; Helper is the HTTP bridge between them.
3. OverlayData is the intended project-owned persistence route and correctly maps to revision-checked Backend endpoints at source level.
4. Compatibility stubs are explicit and mostly documented. They do not imply that capture, microphone or NVIDIA services are implemented.
5. Focused 2.2 tests now cover the Helper IPC mapping, Backend revision behavior and Shim event callback separately. A live cross-process E2E remains to be run once the native Windows Rust test toolchain is available.

## 8. 2.2 Integration tests added

The test layer now covers the main IPC bridge boundaries without using the production ports or changing the live runtime.

### Helper tests

Added to `NEXT Helper/src/main.rs`:

- `overlay_data_ipc_routes_preserve_payloads_and_backend_error_statuses` — starts a mock Backend on a random loopback port and verifies:
  - `OverlayData.Get` maps to Backend `GET /v1/overlay-data`.
  - `OverlayData.Set` maps to `PUT` and forwards the exact `expectedRevision` / `values` body.
  - `OverlayData.Patch` maps to `PATCH` and forwards the exact `expectedRevision` / `patch` body.
  - Backend `200`, `409 revision_conflict` and `400` responses pass through Helper without being converted into success.
- `crimson_event_route_forwards_wait_cursor_and_reset_header` — verifies `/__crimson/events?since=N` maps to Backend `/events?since=N`, forwards `X-Crimson-Wait: 1`, and preserves `X-Crimson-Reset: 1`.

The test seam is private to the Helper implementation: production requests still resolve and use `127.0.0.1:59015`; tests inject only a temporary `127.0.0.1:0` listener.

### Backend tests

Added to `Backend/NEXT Backend/src/main.rs`:

- `overlay_data_http_routes_enforce_revision_and_preserve_values` — exercises the real Backend request handler with a per-test temporary data file:
  - Initial GET returns revision 0 and empty values.
  - PUT at revision 0 commits revision 1.
  - Stale PATCH at revision 0 returns 409 and current revision 1.
  - PATCH at revision 1 commits revision 2 and retains untouched values.
  - Malformed JSON returns 400.

### Crimson Shim test

Added `Backend/src/tests/crimson-shim.test.cjs`:

- Exercises a persistent `ShareServer.RegisterWindowStateChangeNotifications` request.
- Confirms the Shim posts with `X-Crimson-Persistent: 1`.
- Confirms it polls `/__crimson/events?since=0` with `X-Crimson-Wait: 1`.
- Delivers the event to the registered callback and cancels that callback cleanly.

### Validation results

| Check | Result |
|---|---|
| Node active tests | **10/10 passed** |
| `cargo fmt --check` — Helper | Passed |
| `cargo fmt --check` — Backend | Passed |
| `cargo check --tests --target x86_64-linux-android` — Helper | Passed, exit 0 |
| Same test type-check — Backend | Passed, exit 0 |
| Windows `cargo test` execution | **Blocked** |

The Android-target `cargo check --tests` compiles and type-checks the Rust test code, including `cfg(test)`, but does not execute those tests. Native Windows `cargo test` still cannot run here because `rc.exe` is missing; `link.exe` is also unavailable on PATH. Therefore the Rust test cases are added and type-checked, not yet runtime-passed.

### Validation boundary

This is layered integration coverage, not yet a single live cross-process E2E run: Helper tests use a mock Backend, the Node Shim test uses a fake fetch transport, and Backend tests use its real handler with isolated temporary data. The next proof step is to execute the Rust tests on a machine with the Windows SDK/resource compiler and linker, then run the actual Helper → Backend → Shim path together.

No vendor IPC allowlist expansion, vendor bundle change, Tablet runtime action or deployment was performed.
## 9. Settings UI ↔ OverlayData persistence integration

The project-owned Overlay Settings page now uses the existing Crimson IPC contract:

- On page open, OverlayData.Get loads the authoritative { schemaVersion, revision, values } snapshot.
- The FPS slider reads values.overlayFps; absent or out-of-range values display the UI default of 120 without silently writing a default.
- On committed slider change, the UI sends OverlayData.Patch with expectedRevision and only { overlayFps: requestedFps }. Other persisted keys are not replaced.
- A 409 revision_conflict triggers a fresh OverlayData.Get; the UI displays the latest stored value and asks the user to review/apply again rather than retrying over another writer.
- Loading, saving, transport, invalid-response and retry states are surfaced in the page. The slider is disabled until a valid snapshot is loaded and while a write is pending.
- The UI uses cefQuery / QUERY_IPC_EXTENSION_MESSAGE; it does not bypass Crimson with a direct HTTP call.
- NEXT Helper already serves the project-owned JS/CSS from Backend/src/Base/Overlay-Base/Settings/Overlay Settings and routes the IPC calls to NEXT Backend. No Helper or Backend API contract change was required.

Added Backend/src/tests/overlay-settings-ui.test.cjs with source-contract checks for loading, revision-checked patching, conflict recovery and Helper asset/IPC routing. The full Node suite currently passes 14/14; these four new checks are source-contract checks, not a browser-runtime test.

### Runtime application boundary

A source scan of NEXT OSC128 and NEXT Container found no consumer of overlayFps or the DataOverlay persistence path yet. Therefore this phase establishes persistent preference storage only; it does not claim that changing the slider currently changes the live HOST128 frame cadence. The Host runtime consumer and measured application remain a later integration/verification task. The UI description was adjusted to call this a target FPS preference rather than claim immediate runtime application.

No Vendor Bundle files were changed. No Tablet deployment, runtime change, Git staging or commit was performed.

### 9.1 HOST128 FPS ownership correction (2026-12-24)

Section 9's initial OverlayData FPS wiring was superseded after inspecting the active HOST128 source. HOST128 already implements `QUERY_OSC_GET_FPS` / `QUERY_OSC_SET_FPS`, persists `maxFps` atomically to its roaming `OSC.json`, and applies the value to the live desktop cadence. The Overlay Settings page now uses those native Host commands through Crimson Shim pass-through; it no longer reads or writes `OverlayData.overlayFps`. This avoids maintaining two competing FPS values. OverlayData remains available for other frontend preferences. See `Loacl-Only/NEXT-HOST128-INTEGRATION-AUDIT.md` for the source trace and verification boundary.