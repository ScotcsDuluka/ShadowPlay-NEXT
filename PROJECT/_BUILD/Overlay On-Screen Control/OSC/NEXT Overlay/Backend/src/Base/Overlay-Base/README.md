# NEXT Overlay — Main-menu UI

`Overlay-Base/` is the project-owned Main-menu UI area for NEXT Overlay. It contains page-level UI behavior and custom UI assets layered around the vendor CEF128 Angular application.

## Contents

- `!main-menu` — Main-menu ownership/entry marker.
- `overlay-controls.js` — Main-menu page controls, including the page open/close action bridge.
- `Settings/Overlay Settings/` — project-owned Settings UI script and stylesheet.

## Boundaries

- Vendor Angular UI stays in `Frontend/osc`; do not patch or rewrite it here.
- Crimson transport compatibility stays in `Backend/src/Base/Shims/crimson-shim.js`.
- NEXT Helper serves these assets and injects the page scripts; NEXT Backend owns persistent Overlay Data and event state.
- Keep changes scoped to this UI surface. Do not move these files into Rust service folders.
