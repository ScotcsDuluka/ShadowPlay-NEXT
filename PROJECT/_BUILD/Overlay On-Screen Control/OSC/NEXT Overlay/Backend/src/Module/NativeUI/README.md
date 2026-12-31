# Native UI

This module unlocks and composes the vendor's native Angular controls. It does not implement real device or capture providers. The original vendor bundles remain byte-for-byte intact; NEXT Helper applies a pinned manifest only to the known response bytes, and refuses unknown input hashes. Production does not receive the DEV-only placeholder bridge.

## Ownership

- `build-manifest.cjs`: native UI capability/presentation composition and deterministic exact-anchor validation. It imports the owned Overlay Settings page from `../../Base/Overlay-Base/Settings/Overlay Settings/`.
- `native-overlay-edits.json`: generated main and lazy Replay bundle transforms, embedded in Rust NEXT Helper.
- `dev-playground.js`: in-memory UI-only capability slots and local preference state needed to unlock native Capture, Replay, Mic, Webcam, GPU/Statistics, Disk and FPS UI. PerfMon reads live statistics through the same-origin NEXT Helper endpoint when SDK Viewer is available. Capture, account and file actions remain simulated. Native notifier previews remain simulated.
- The immutable confirmed FPS reference (`native-fps-reference.cjs`, SHA-256 `653e5d191a06c00ba28b1bad8d06aa23fffece03506ddbbb9df6d43dc9d35953`) and owned native menu/child/slider/transition definition are in the per-page Base directory above, not this module.

## Placeholder data policy

Only the exact `Build-DEV` lane injects the in-memory preview bridge. PerfMon obtains its inventory and live samples from SDK Viewer. If a reader is unavailable it keeps an anonymous slot and omits missing metrics so the UI can show N/A. Virtual disk size/free/usage and simulated capture hardware dimensions are neutral zero. Physical disk capacity facts cannot be changed through UI preference writes. Valid local FPS/video/audio/replay/volume/limit choices remain selectable, not measured hardware facts. The Gallery stays empty. Simulated recording/replay/screenshot events drive the native notifier only, with no media produced. Page reload discards preview state. See [SDK Viewer](../../../../../../../SDK%20Viewer/README.md) for the read-only statistics provider. Native Host and established Crimson window/hotkey state bridge are untouched.

Local DEV includes the native Game Filter and Photo Mode no-game panels, Highlights (native read-only settings), and native read-only DLSS Override and Project G-Assist pages. Highlights and NGX/G-Assist/Reflex Analyzer never start unsupported providers. Statistics now exposes View all even when fewer than seven metrics are available. The existing native G-Assist interactive chat, AI voice input, GFN account/streaming pages and game-only client-area are deliberately not activated by this DEV UI work. GFN-only cloud controls remain scoped to GFN. The Debug page exposes the existing display-language selector. The original GFE Statistics flag remains false because it belongs to the GFN-only internal service; native local PerfMon uses its own capability and a live per-GPU inventory when available. The native Overlay Settings child retains the exact native sidebar transition and true 60–240 `nv-hig-slider`.

## Verification

Run `node build-manifest.cjs --check` from this directory, `node --test ../../tests/*.test.cjs` for focused UI/source tests, and `cargo test --release --locked --bin NEXT-Helper` in NEXT Helper. The main vendor hash remains `45cd035a32677a23232e94a016101bab981bd39064c0e0998af82f59b99f0c7c`; the Replay vendor hash remains `80ca9664a59174326e910268d50476d649374e0fba438e2fc02f01fffd1b8fb5`. The current manifest preserves prior reviewed native appearance and animation bytes. Live CEF validation is still needed for each deployment.
