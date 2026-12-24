# NEXT Helper

`NEXT Helper` is the loopback-facing entry point for NEXT Overlay. It binds to
`127.0.0.1:59014`, serves the UI and Base assets, and forwards only supported
routes to the independent `NEXT Backend` on `127.0.0.1:59015`. It does not
connect to NodeAPI on port `59011` or launch WBHelper/NvNode.

At Frontend startup, Helper injects Base config, Crimson shim and overlay controls.
Base assets come from `Backend/src/Base`. The original vendor bundle is kept
unchanged on disk. At the known main JS URL, Helper applies the embedded,
SHA-256-checked native Angular UI manifest from
`Backend/src/Module/NativeUI` to the response, or rejects unknown bundle
bytes. The legacy HTML settings script is not injected.

The Container starts Backend, then Helper, then the OSC host and hotkey helper.
It passes the local control-token file to Backend and Helper; Helper adds the
token only when forwarding authorized OpenShare and hotkey actions. Unsupported
IPC returns `501`; unmatched routes return `404` rather than falling back to
ShadowPlay. Persistent callback registrations are held by `crimson-shim.js` in
the UI context: Helper acknowledges the registration, and the shim polls
Helper's `/__crimson/events` bridge to receive records from Backend's bounded
`/events` queue.
The vendor UI's static localization lookup is answered with an empty local
override, its change notification remains idle, and `/mods/list` returns an
empty list because this Overlay package contains no legacy mods.

| Route | Contract |
|---|---|
| `GET /health` | Helper liveness. |
| `GET /api/overlay-data` | Backend read. |
| `PUT /api/overlay-data` | Revision-checked Backend replacement. |
| `PATCH /api/overlay-data` | Revision-checked Backend merge. |
| `POST /__crimson/OverlayData/{Get,Set,Patch}` | Overlay Data IPC adapter. |
| `POST /__crimson/NvLocalizedConfig/GetLocalizationData` | Empty local locale override. |
| `POST /__crimson/NvLocalizedConfig/LocalizationDataChangeNotification` | Idle local subscription; no server-side locale changes exist. |
| `POST /__crimson/ApplicationControl/ReadGenericConfig` | Reads the known empty `overrides.json` locale override only; other generic config reads remain unsupported. |
| `POST /__crimson/SystemInfo/GetDeviceId` | Returns the app-local identifier `shadowplay-next-local`; it is not a hardware or NVIDIA account ID. |
| `POST /__crimson/ShareServer/GetInitData` | Returns `null` because no capture provider supplies initialization data; the vendor UI uses its built-in fallback, which marks recording features disabled. |
| `POST /__crimson/ShareServer/SetOverlayReady` | Acknowledges the UI readiness notification locally; it does not imply capture readiness. |
| `POST /__crimson/ShareServer/{GetMicMode,GetMicCount,GetMicSettings}` | Reports microphone off/unavailable; no microphone provider is initialized. |
| `POST /__crimson/GraphicsSetting/{RegisterUserPreferredLanguageChangeNotification,UserPreferredLanguageChangeNotification}` | Idle local subscription; Helper has no language-change event source. |
| `POST /__crimson/ShareServer/{RegisterWindowStateChangeNotifications,RegisterHotkeyNotifications,RegisterGeneralNotifications}` | Registration acknowledgement; callback state is held by the UI Shim, and events arrive through the shim poll. |
| `GET /__crimson/events?since=N` | Backend event poll; `X-Crimson-Wait: 1` enables bounded long polling. |
| `GET /mods/list` | Empty list; avoids probing an absent legacy module directory. |
| `GET /Backend/v.1.0/HotkeyConfig` | Backend hotkey snapshot. |
| `GET, POST /Backend/v.1.0/OpenShare` | Backend OpenShare state; POST requires the control token. |
| `POST /?hk=<Name>` | Queue a Backend hotkey event; requires the control token. |

`NEXT_OVERLAY_ROOT`, `NEXT_OVERLAY_BACKEND_EXE`, and
`NEXT_OVERLAY_CONTROL_TOKEN_FILE` are optional absolute-path overrides for
development layouts.
