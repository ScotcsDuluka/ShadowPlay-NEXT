# NEXT Overlay — Local Analysis Workspace

This directory stores generated, machine-readable and human-readable analysis artifacts for the CEF128 UI. It is not a runtime module and is not loaded by NEXT Helper, NEXT Backend or the Container.

## Source ownership

- `Frontend/osc/` — vendor Angular/CEF128 bundle. Treat as read-only.
- `Backend/src/Base/Overlay-Base/` — project-owned Main-menu UI and custom Settings UI.
- `Backend/src/Base/Shims/` — Crimson compatibility shim used by the UI.
- `NEXT Helper/` — Rust HTTP bridge, static asset server and IPC proxy.
- `Backend/NEXT Backend/` — Rust service for persistent Overlay Data, revision checks and event state.
- `Backend/src/tests/` — active tests for project-owned Base UI behavior.
- `Backend/src/tools/` — read-only bundle and UI-contract analysis tools.

## Analysis outputs

| File | Purpose |
|---|---|
| `COMPONENT-CATALOG.md` | Inventory of UI element selectors and component Inputs/Outputs |
| `COMPONENT-ARCHITECTURE.md` | Component composition candidates, Material/CDK dependencies, events and style hooks |
| `THEME-TOKENS.md` | CSS custom-property inventory from the index and compiled stylesheet |
| `HOST-INPUT-CONTRACT.md` | Native host command IDs, focus/spatial-navigation markers and Crimson routing boundary |
| `NEXT-HELPER-IPC-AUDIT.md` | NEXT Helper IPC routes, supported method allowlist, fallbacks, event flow and integration-test gaps |
| `component-architecture.json` | Machine-readable component contracts and composition graph |
| `theme-tokens.json` | Machine-readable theme token data |
| `host-input-contract.json` | Machine-readable host/input inventory |
| `catalog-data.js` | Generated IPC/host command inventory for local analysis only |

## Rebuild the analysis

Run from the NEXT Overlay root:

```powershell
node Backend\src\tools\extract-component-catalog.cjs
node Backend\src\tools\analyze-component-architecture.cjs
node Backend\src\tools\extract-theme-tokens.cjs
node Backend\src\tools\extract-host-input-contract.cjs
node Backend\src\tools\build-catalog.cjs
```

These tools read `Frontend/osc` and the project-owned shim. They write only into `Loacl-Only/`; they must not modify the vendor bundle, Base UI source, Rust source, Build output or active runtime.

## Active tests

Run from the NEXT Overlay root:

```powershell
node --test Backend\src\tests\*.test.cjs
cargo test --manifest-path "Backend\NEXT Backend\Cargo.toml"
cargo test --manifest-path "NEXT Helper\Cargo.toml"
```

The active Node tests cover the Base shim, persistent event delivery, page-action behavior, Overlay-Base controls and the Helper's script-injection contract. Rust tests cover Helper OverlayData IPC forwarding / event-header propagation and Backend Overlay Data revision enforcement. `cargo check --tests --locked --target x86_64-linux-android` can type-check both Rust test suites without the Windows resource toolchain, but it does not execute the tests. Native Windows `cargo test` requires the Windows SDK `rc.exe` and MSVC linker `link.exe` to be installed and available.

## Legacy material

`legacy-tests/adapter.test.cjs` is a preserved historical suite for the removed Node Adapter architecture. It is intentionally outside the active test directory; it is not evidence that the former adapter exists or is part of the current runtime.

Analysis results are static findings, not runtime acceptance results. Confirm actual UI behavior in CEF and the current Helper/Backend before relying on an inferred component or command contract.
