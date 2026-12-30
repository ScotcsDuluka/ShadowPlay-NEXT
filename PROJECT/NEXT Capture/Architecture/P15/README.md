# P15 · Overlay recording state and verified results

29 December 2026 ICT · [Roadmap](../05-Roadmap.md) · [Gateway restart](../P14/README.md)

## RecordToggle and Overlay reopen (29 December 2026, 16:33 ICT)

**Installed DEV.** With the original idle owner, SPHelper reported Alt+Z for OpenShare and Alt+F9 for RecordToggle. Windows keyboard input opened and closed the installed Overlay twice. NEXT OSC128 received foreground focus on both opens. Alt+F9 was sent with the Overlay focused. Capture stayed Idle with engine_unavailable, canStart false and no active job. A separate RecordToggle request through the Container control pipe returned overlay_not_applied. The Overlay was restored to closed and the original runtime, PID and revision were retained. This is a negative recording check on DEV.

**Isolated active recording.** Set `NEXT_P15_CEF_MODE=hotkey-reopen` on the disposable CEF fixture described below. The coordinator sends RecordToggle and OpenShare to the TEST Backend with the current hotkey configuration cursor. The proxy blocks renderer recording commands. The test must see Stop, then no recording buttons with the menu closed, then Stop again on reopen. It checks the same runtime, configuration revision, job, session, source and start time while the owner clock advances. The second RecordToggle must end the clip before the 60-frame automatic limit. This tests the hotkey handlers without sending OS keys to the isolated fixture.

Two synthetic CEF runs passed with Gallery enabled. The first run used freshly built Capture and Worker binaries. The confirmation used SHA-256 matched copies of the installed DEV Capture and Worker in a fresh TEST package. The latter observed 373, 591 and 1010 ms before, during and after dismissal. Both saved one verified 45/45 frame MP4 (1500 ms, no audio), showed Recording saved, and returned to Idle. Only the confirmation required the configuration cursor. Evidence is in `Build/Build-Validation/NEXT-Capture-P15-Hotkey-Reopen-1229-1633/`.

The installed owner deliberately rejects Synthetic outside TEST. End-to-end Windows shortcuts during active recording in the installed channel remain unverified. No installed binaries or settings changed.

## Settings, Record and Stop in one CEF session (29 December 2026, 16:25 ICT)

The native Video capture page now reads the TEST subfolder from the owner. The editor is available only for an idle, ready Synthetic Duluka NVENC/H.264 session without audio. The Helper and Backend accept only the folder name, runtime ID and expected configuration revision. The Backend preserves the verified plan and sends one UpdateConfig to the owner. The UI shows Saved only after matching acknowledgement and owner readback. An unknown completion requires reopening the page. Product destinations remain under Gallery control.

Use the existing P15 fixture and disposable package with `NEXT_P15_CEF_MODE=settings-controls` and `NEXT_P15_CEF_FIXTURE` pointing to the isolated CEF executable. The runner clicks Settings and Video capture, tests rejected names, edits the field with keyboard input, clicks Save, navigates back and clicks the real Record and Stop controls. It checks the revision on the recording, owner config on disk, runtime, job, session, actual MP4 location, decoded frames and reset to Start.

For the optional Gallery check, use Build-GalleryFixture.ps1 beside the TEST Backend as in P16 and set NEXT_CAPTURE_GALLERY_TEST and NEXT_CAPTURE_GALLERY_THUMB_TEST to 1. The fixture independently selects the matching TEST directory for Gallery before opening CEF. Saving this field does not change installed Gallery preferences.

Two isolated CEF 128 runs changed revision 2 to 3 once, saved to P15-CEF-Clips and returned to Idle. FullDecode passed for 33/33 frames (1100 ms) and 22/22 frames (733 ms), both without audio. Each produced one verified result, the original Recording saved notification, one matching Recent item and a 70×70 thumbnail. The native counter was visible on Stop. A separate timer observation reached 00:00:01 but ran to the 60-frame limit, so it is excluded from Stop acceptance.

Evidence in `Build/Build-Validation/NEXT-Capture-P15-CEF-Settings-1229-1625/` includes the two runs, UI captures, logs and synthetic media. The separate one-second image is timer-only. No installed session, real desktop or audio capture, direct route or global shortcut was exercised.

## What the test proves

The [Windows runner](Test-Bridge.ps1) builds isolated Release test hosts for NEXT Container, NEXT Backend and NEXT Helper. The [Node coordinator](../../tests/p15/bridge.cjs) copies the Capture executable and its synthetic Worker into a fresh TEST package, creates an empty data directory and starts the three hosts on ephemeral loopback ports. It uses the real ControlApi, Watch, ContainerEvents receiver, Helper proxy and Backend hotkey handler. The Backend uses its normal test state and a test-only gateway address. Production ports and the installed user chain remain untouched.

Helper serves its own config.js, disk shim and embedded sdk-statistics.js from a temporary layout with the same folder names as the installed Overlay. The coordinator compares both scripts against the current source and executes them in separate Node VM contexts. Commands use HTTP and the Capture named pipe. The return path uses POST /Backend/v.1.0/ContainerEvents then GET /__crimson/events through the Helper long poll.

1. Subscribe and read Idle. Send one EnableRecord request through the OSC script. Observe Recording with the Synthetic source.
2. Cancel the first subscription and create a fresh script context. Require the same runtimeId, jobId, sessionId and startedAt, with a larger owner-provided elapsedMs. Reopening cannot generate a recording command.
3. Send RecordToggle to the Backend hotkey handler while the same job is active. Require an early Stop, one verified result and an Idle snapshot for that job. Compare the UI duration, decoded frame count and file identity with GetResult. Require a nonempty MP4 in the unique job directory. Worker validation must report FullDecode with matching positive frame counts and zero audio tracks.
4. Reopen once more at Idle. No historical notification or second result request may appear.

A connection loss invalidates outstanding result reads. After reconnect the shim skips queued capture transitions and requests a current snapshot, including when the event cursor is retained. Snapshot reads can retry after 250, 500 and 1000 ms. State changes and cancellation clear pending timers. Retry applies only to reads. The acknowledgement for a subscription holds no server state, so a transient failure can recover through polling. An explicit HTTP 403 still fails the registration.

## Run from PROJECT/NEXT Capture

Use Windows, a compatible NVIDIA GPU, Node with fetch, Rust, the Windows SDK and cached Cargo dependencies. Set SPN_RC if the resource compiler is outside the standard SDK location. The example reuses the existing synthetic package from P14. Run one TEST owner at a time.

```powershell
$validation = (Resolve-Path '../../Build/Build-Validation').Path
& .\Architecture\P15\Test-Bridge.ps1 -Package "$validation/NEXT-Capture-P14-Restart/Capture-TEST" -EvidenceDir "$validation/NEXT-Capture-P15-Bridge-1229"
$js = '../Overlay On-Screen Control/OSC/NEXT Overlay/Backend/src/tests'
node --test "$js/crimson-shim.test.cjs" "$js/dev-playground.test.cjs"
```

Each run writes proof.json, hosts.log and its own sandbox next to the disposable hosts in a unique bridge-* folder. The coordinator has a 60-second watchdog after compilation. The number of frames before Stop depends on scheduling.

## Observed results

Evidence directory · Build/Build-Validation/NEXT-Capture-P15-Bridge-1229

| Check | Result | Evidence |
| --- | --- | --- |
| Fresh NEXT Capture Release build with the same synthetic Worker | 156 → 533 ms, 39/39 frames, 1300 ms, one result, no replay | bridge-YNSISC/proof.json and fresh-hashes.json |
| Full Test-Bridge.ps1 invocation with P14 portable package | Exit 0, 280 → 529 ms, 39/39 frames, 1300 ms | bridge-l3el3G/proof.json and replay-20576.log |
| Helper-served scripts and recreated UI state | 280 → 528 ms, same job and session, 38/38 frames, 1267 ms, one result, no replay | bridge-ooLPmI/proof.json |
| P14 isolated HTTP gateway replacement | 5/5, 20/20 frames | p14-18172.log |
| CaptureUI including the same P14 result | 5/5 | backend-tests-current.log |
| Backend event receiver and cursor reset | 2/2 | receiver-tests.log |
| Helper proxy, origin checks, subscriptions and lane | 6/6 | helper-lane-tests.log |
| OSC scripts including disconnect, retry and cancellation | 29/29 | osc.log |
| NEXT Capture Release | 37 normal tests plus 2 opt-in synthetic tests, full 60/60 and Stop 22/22 | next-tests.log and p12-extra.log |

Release cargo check passed for the non-test Backend and Helper binaries. Existing unused code warnings remain in NEXT Worker and Helper. The five P14 tests ran on their own disposable package, separately from the P15 checks.

## Remaining acceptance

Test settings, Record and Stop buttons, visible timer, error states and notifications in a rendered CEF window. Exercise actual keyboard input and installed Container User restart separately. The script test invokes the hotkey HTTP handler directly. It uses synthetic frames only and never acquires a display, game, microphone or system audio. P13 live gates still apply. No deployed executable or recording permission was changed.

## Settings gateway acceptance (29 December 2026, 12:52 ICT)

The bridge now reads the actual TEST Capture owner capabilities and versioned configuration before requesting Record. It rejects a retired runtime, stale configuration revision, system-audio enable, microphone enable, and an unsafe output folder; every rejected transaction is followed by an exact readback of the unchanged configuration. A valid sandbox output-folder update increments the revision by exactly one and is read back. The existing OSC Record/Stop flow then produces verified media in that new folder.

Observed result: **five rejected transactions unchanged, one valid setting persisted, 27/27 decoded frames, 900 ms, one Saved event, no command replay**. `node --check` passed; the complete bridge process exited successfully. This run used the existing P15 TEST host executables and the SHA-verified Fresh-TEST worker/Capture package from the earlier build. The current source matched all 13 recorded prior source hashes before the bridge test edit. No Rust rebuild was made in this run (the toolchain resides on D:, which requires repair).

Evidence: `Build/Build-Validation/NEXT-Capture-P15-Settings-1229-1251/proof.json`, `run.log`, and `host-hashes.json`. The test output lives in a disposable sandbox. This is a Gateway settings integration test, not proof that the settings controls render or save in CEF. The actual CEF UI and installed Container User gates remain open.

Follow-up run at 12:53 ICT additionally compares the persisted on-disk config JSON to the owner response before Start. Exact match at revision 2, **32/32 decoded frames, 1067 ms**, one Saved event. Evidence: `Build/Build-Validation/NEXT-Capture-P15-Settings-1229-1253/proof.json` (SHA256 9976AB607E2F213F3EDFA928941EBF04A72925FF7DEF3C4FCE4970A2A0E5BF0B).

### Regression rerun (29 December 2026, 12:55–12:57 ICT)

- NEXT Capture: 28 library + 9 standalone + 2 opt-in synthetic tests passed (full 60/60 frames, early Stop 24/24; controller restart recovery).
- P14 Gateway: 5/5 passed with a fresh fixed-layout TEST package, actual owner continuity and 18 verified frames after gateway replacement. Initial fixture attempt failed because the reused package lacked the `NEXT Container` directory; corrected setup was isolated on C: and rerun successfully. Both logs retained.
- P15 Backend/Helper: 5 CaptureUI (including the fresh P14 result), 2 receiver and 6 Helper lane/origin/proxy tests passed. Current OSC JavaScript 29/29 passed. These 86 checks plus the new settings bridge were run against the recorded existing test binaries and current JS, not a fresh Rust build.
- Evidence: `Build/Build-Validation/NEXT-Capture-P15-Regression-1229-1255/`. No installed service was changed, and no actual desktop or audio input was acquired. A real rendered CEF test still requires a distinct TEST host: OSC73 and OSC128 currently share `Local\NVIDIA.ShadowPlay.OSC` and the installed DEV host is running. Rust/CEF SDK on D: remains unavailable for safe rebuild until verified storage repair or a validated alternative toolchain.

## Isolated rendered CEF128 acceptance (29 December 2026, 13:10 ICT)

A separate test browser is compiled from `tests/p15/cef-fixture.cpp` using `Build-CefFixture.ps1`, without sharing the installed OSC host mutex, user profile, toggle port, or any Capture API. It renders the genuine OSC frontend from the Helper with a dedicated loopback-only proxy: Capture IPC goes to the actual TEST Gateway/Backend/Helper, unrelated settings/Gallery/system information are synthetic or denied, and there is no live service access. The debug listener must be loopback-only and owned by the fixture process. The matched CEF128.4.12 SDK was copied/read from D: with SHA verification (279 files); compilation and runtime used C: only. Build script independently rebuilt the executable successfully.

Reproduce with a verified SDK copy and matching runtime package:

```powershell
$fixture = & .\Architecture\P15\Build-CefFixture.ps1 -SdkCopy 'C:\verified-sdk' -Runtime 'C:\verified-cef128-runtime' -OutputDir 'C:\unique-p15-cef-test'
$env:NEXT_P15_CEF_FIXTURE = $fixture[-1]
$env:NEXT_P15_CEF_MODE = 'controls'
& .\Architecture\P15\Test-Bridge.ps1 -Package '<synthetic-TEST-package>' -EvidenceDir '<unique-evidence-dir>'
```

Use existing validated TEST host binaries with `tests/p15/bridge.cjs` when Rust cannot be rebuilt. Without the fixture environment variables the original VM bridge behavior remains unchanged.

| Round | Actual UI action and terminal evidence |
| --- | --- |
| controls-1 | Click Record Start, then Stop and save; 20/20 frames, 667 ms, matching owner result |
| controls-2 | Same actual CEF mouse clicks, persisted config 2, 22/22 frames, 733 ms, verified Saved returned to CEF once, UI resets to Start |
| controls-3 | Rebuilt fixture, debug listener loopback-only ownership verified, actual clicks, 20/20 frames, 667 ms, matching verified result once |
| VM regression | 34/34 frames, 1133 ms, one Saved and no replay |

Evidence: `Build/Build-Validation/NEXT-Capture-P15-CEF-1229-1310/` (OSR paint, rendered UI, screenshots, request/proof JSON and build hashes). No desktop, microphone, system audio, game or installed service was captured or altered. This proves the rendered original OSC controls and real synthetic IPC path, not the installed NEXT OSC128 host's rendering/input lifecycle. The original UI shows **Saving recording** and resets to Start after terminal proof; the actual Gallery captureSaved event and native final saved toast still need integration. Do not invent a Gallery path/thumbnail or mark a real recording supported. CEF settings UI still needs authoritative settings mapping; the test proves Gateway persistence, not the vendor settings controls.

The `NEXT_P15_CEF_MODE=settings` probe uses the original Settings gear and Video capture navigation, then reads the authoritative TEST owner config again. At 13:14 ICT the real native menu and detail rendered at 1280×720; no recording command was emitted and config revision 2 remained unchanged. The detail still shows legacy quality choices and `No data!` for Resolution/Frame rate, with cursor capture unavailable. This proves UI navigation and read-only owner stability, **not settings binding**. Evidence: `Build/Build-Validation/NEXT-Capture-P15-CEF-1229-1310/settings-ui-3/`. Bind only implemented capabilities; do not represent legacy mocked choices as real capture settings.

## Actual owner settings exposed in native OSC (29 December 2026, 13:23 ICT)

`Duluka/GetCaptureSettings` is an authenticated, local-only read of the Capture owner's current snapshot, `GetConfig` and `GetCapabilities`. Matching runtime/config revision and engine/encoder identities are required; races or unavailable owners fail rather than returning mock defaults. It exposes only implemented scalar config/capability fields, not an absolute path. Invalid requests do not mutate the owner.

The original Angular `igo-video` page now reads that API in the real Capture lane, uses its native heading/typography for Engine, Encoder, Codec, Source and audio flags, and does not offer fake Desktop, mouse-cursor, Instant Replay, Quality, Resolution, FPS or bitrate settings. Unsupported legacy write calls are rejected; no save-on-close in this lane. The existing public/DEV simulation without `nativeStorageReal` stays separate. No vendor bundle file changed; output is a deterministic, pinned native transform.

Actual isolated CEF screenshot shows **Duluka Capture / NVIDIA NVENC / H.264 / Synthetic (TEST only) / System audio Off / Microphone Off**, exact owner config revision 2. Settings navigation made no capture or unsupported writes. The subsequent actual Record → Stop UI regression produced **14/14 decoded frames, 467 ms**, one verified Saved result and reset to Start. Final JS/native manifest tests 47/47; freshly built CaptureUI tests 7/7 and Helper targeted tests 6/6. Both non-test Backend and Helper Release builds succeeded using a C: copied Rust 1.100.1 toolchain and 21 crates checked against Cargo.lock; D: was read-only. No installed package was changed. Evidence: `Build/Build-Validation/NEXT-Capture-P15-Authoritative-Settings-1229-1323/`. The remaining gate is the real Gallery final event/thumbnail linkage, verified live sources, and installed HOST acceptance; settings not implemented by the owner remain unavailable.

## P16 Capture-owned Gallery receipt (29 December 2026, 13:33 ICT)

The Capture owner now records Windows volume serial, file index, last-write stamp and byte length in its terminal journal transaction, while holding the non-reparse, single-link output open without write/delete sharing. The optional journal field preserves old journal serialization; a legacy Saved result without this evidence is not a Gallery receipt. The read-only GetGalleryReceipt command accepts only the original runtime, job and session IDs. It resolves the accepted job's historical output folder (not the current config), pins existing directories, reopens the exact file, and compares its identity. It cannot change active state, create an output folder, accept a caller-provided path, or admit Partial/Failed/Cancelled/Unverified results.

Fresh Release all-targets: 30 library tests and 9 standalone tests passed, 2 explicitly opted-in synthetic cases skipped. The real isolated NVENC synthetic test then passed 60/60 frames and early Stop 21/21 frames; exact file length/path, foreign session rejection, prior runtime after restart, and rejection after modifying the synthetic file were verified. The separate unit test confirms a delayed receipt for A cannot change active B. Logs and synthetic proofs are preserved independently on C:. No physical desktop capture, mic, loopback, installed HOST, push or deployment.

This is the receipt boundary only. Container Gateway forwarding, Gallery authorized-root registration, durable delivery/dedup, original provider thumbnail and actual CEF Saved/Recent appearance remain unverified; do not claim Gallery integration is complete.

## P16 Gallery receipt end-to-end TEST (29 December 2026, 13:45 ICT)

The native-only TEST Gateway now lists bounded historical receipt identities and resolves individual immutable receipts without relying on the current active job. The Backend's separate opt-in TEST poller registers only validated synthetic receipts inside the actual selected Gallery root. It rechecks the native Windows file identity, full-decode proof, job and canonical path, does not move media, and excludes every unverified file in a TEST-owned job directory, including pending.mp4. The existing inventory/cache supplies the one path-derived Recent item; the original GalleryNotifications route emits one Manual captureSaved event. A persisted delivery ledger commits before publication; a recreated renderer must not replay the historical toast. No new UI or thumbnail generator.

Acceptance:
- Capture Release: 30 library + 9 standalone tests; real synthetic 60/60 and early Stop 21/21 with immutable receipt and altered-file rejection. Separate P14 Gateway restart suite 5/5; actual HTTP receipt returned after gateway replacement, 23/23 frames. Backend Gallery/Storage 10/10 and CaptureUI 7/7 including fresh exact P14 result.
- Actual isolated Helper/Backend/Gateway VM: twice 33/33 decoded, one original Gallery event, one same-ID Recent card, zero replay on re-created renderer. Initial run exposed pending.mp4 in the gallery; fixed before these passes. Real native 70x70 PNG cache miss then memory cache hit.
- Actual isolated rendered CEF128: existing OSC Record Start and Stop mouse clicks, 20/20 decoded (667 ms), actual localized "Recording saved" visible, one matching Recent item and native original provider 70x70 thumbnail. The initial CEF attempt failed because the test proxy incorrectly rejected null Gallery payloads; corrected before passing. The legitimate dark first frame of the original synthetic capture yields a dark thumbnail.
- Separately built 60-frame NVENC alternating-bar MP4 with nonuniform first frame, no audio or screen acquisition. Installed, SHA-pinned OSC Gallery.dll returned 70x70 and 128x128 PNGs with the predicted square-center-crop eight-probe pattern 0x33 at both sizes, confirming the actual media pixels, not a flat placeholder. Reproducible via the new ignored duluka-media test and Build-GalleryFixture.ps1/Test-GalleryThumbnail.ps1. The test provider changes only its private staging root, not the original OSC DLL, ABI, or checksum validation. The fixture's thumbnail cache is isolated via LOCALAPPDATA.
- Evidence: Build/Build-Validation/NEXT-Capture-P16-Gallery-1229-1345/; 21 source evidence files SHA-verified from C: independent copies.

Set NEXT_CAPTURE_GALLERY_TEST=1 only with the disposable P15 package; the Backend watcher deliberately cannot enable real recording or write production Gallery state. NEXT_CAPTURE_GALLERY_THUMB_TEST=1 additionally requires the separately built TEST provider beside the Backend TEST executable. The isolated fixture can use NEXT_P15_CEF_FIXTURE and NEXT_P15_CEF_MODE=controls with actual Gallery read IPC constrained to the selected owned root. Do not apply to installed DEV/Production. Remaining: real Desktop or exclusive source and audio capture, authoritative configurable live Gallery output mapping (the test intentionally selects exact owner output root), installed Host regression and production readiness, durable delivery beyond bounded owner history and crash-ambiguity handling. Exactly-once delivery across arbitrary crashes is not claimed.

Fresh production-config Release builds of both NEXT Container binaries and NEXT Backend passed on C: Rust target (artifact hashes in the validation directory). The opt-in fixture and production gate remain distinct; no binaries installed or deployed.
