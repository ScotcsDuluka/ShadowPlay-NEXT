# NEXT Overlay Base

This directory contains the project-owned base assets consumed by the NEXT Overlay CEF128 frontend.

## Layout

- `!BaseConfig.json` — frontend bootstrap configuration, served at `/next-overlay/www/assets/config/config.json`.
- `Shims/` — `crimson-shim.js`, the compatibility bridge that intercepts UI IPC calls and sends them to NEXT Helper.
- `Overlay-Base/` — the project-owned Main-menu UI surface, including page controls and custom Settings UI.

The Main-menu surface is specifically owned by `Overlay-Base/`; this folder is not the Rust Backend service.

`Frontend/osc` contains the vendor Angular bundle and must not be edited as part of Base UI work. Project-owned bootstrap, shim, controls and Settings assets remain under `Backend/src/Base`.

Native Settings and main-menu presentation are supplied by `Backend/src/Module/NativeUI` through the Helper response transform. The legacy custom HTML Settings assets remain available for reference, but are not injected by Helper.
