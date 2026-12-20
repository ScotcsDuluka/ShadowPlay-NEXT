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

Use Build Manager to stage the current source layout. NVIDIA Web Helper and
nvnodejslauncher.exe are not active runtime dependencies and are not shipped
by this lane. Existing legacy source/reference files were not deleted.