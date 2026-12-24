# Overlay layout: PROJECT and Build-DEV

Both trees use the same folders under Overlay On-Screen Control:

    NEXT OSC73/                  Host 73 (NEXT OSC.exe)
    NEXT OSC128/                 Host 128 (NEXT OSC128.exe)
    NEXT WBHelper/               Rust supervisor (NEXT WBHelper.exe)
    OSC/
      Backend/                   One NodeAPI (NvNode.exe, index.js, native modules, shims)
        NEXT Overlay Adapter/    Compatibility routes served by the same NodeAPI
      NEXT ShadowPlay/osc/       Legacy CEF 73 UI
      NEXT Overlay/              NEXT CEF 128 UI (osc/, shims/, www/)

NEXT Container User starts NEXT WBHelper, which starts OSC/Backend/NvNode.exe on
127.0.0.1:59011. The container selects one host at a time. Both web entry points
use the same NodeAPI, and the container control API remains on port 59012.
CEF libraries remain under the build root's Runtime/CEF and Runtime/CEF128.

The NEXT Overlay adapter forwards allowlisted OBS notifications through the
existing general-notification channel. At the bottom of the native
`igo-notifications` list, a standard `nv-item-button` OBS Settings row uses the
supplied OBS ICO and opens a distinct `settings/obs` route with its own title
and return path to Notifications. The route renders a separate
`igo-obs-settings` page component rather than swapping content inside
`igo-notifications`. It does not share a card with the global notification
toggle. The OBS-only event checkboxes use the existing
`OscNotificationService` global store and native checkbox rendering on the OBS
Settings route, not on the Notifications list; no NVIDIA capture-state
notifications are introduced. The OBS notification group is ordered above the
WebSocket form, with a native divider between the two sections. The route has
level 3 (Notifications is level 2), which activates `nv-sidebar`'s native
slide-in/slide-out transitions on entry and return. Its navigation preserves
the native `skipLocationChange` behavior.

The OBS route uses native Overlay controls (`mat-slide-toggle`, `nv-input`,
and `nv-item-button`) for WebSocket enablement, connection status, host/IP,
port, password entry, save/test actions, and saved-password clearing. It uses
the existing `/OBS/v.1.0/settings`, `/status`, and `/test` routes through the
local Container API; the form and inputs fill the native sidebar content width,
and password values are never read back into the UI. The enable row mirrors the
native global Notifications switch: title and toggle share one row, explanatory
text sits beneath it, and native dividers separate notification preferences
from the connection form. The
stylesheet only maps the supplied ICO onto the native row icon. The in-memory
main-bundle patch is pinned to the verified SHA-256 and exact anchors; the
vendor file is never edited. A bundle or anchor mismatch returns 503 rather
than serving an unpatched main bundle.

The current patch target is `main.497d57969ef1c036.js` with SHA-256
`45cd035a32677a23232e94a016101bab981bd39064c0e0998af82f59b99f0c7c`.
The OBS section provides independent toggles for recording started/saved,
Replay Buffer on/off/saved, and broadcast started/ended. All OBS toasts also
respect the existing global notifications switch. Revalidate the notification
settings component, notification service, and toast component before updating
anchors for a different bundle.

Use Build Manager to stage the current source layout. NVIDIA Web Helper and
nvnodejslauncher.exe are not active runtime dependencies and are not shipped
by this lane. Existing legacy source/reference files were not deleted.