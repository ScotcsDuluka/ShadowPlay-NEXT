# P14 · NEXT Container Capture Gateway

NEXT Container User forwards requests and publishes snapshots. NEXT Capture keeps request receipts, job identity and state. Duluka owns the recording session. Reconnection reads Status before control resumes. No automatic Start or Stop on reconnect.

- GET /v1/capture/status and /v1/capture/capabilities
- POST /v1/capture/request with original requestId, command and body. Mutations require the isolated TEST channel and sandbox. Browser-origin POST is rejected.
- /Duluka/v1/CaptureSnapshot is a snapshot event. Watch compares runtimeId and revision, retries failed delivery, and publishes Unknown on loss including initial unavailability. Busy and mutation-enabled TEST polling use 250 ms. Other idle polling uses 2 s. Consumers should fetch status on reconnect. Intermediate transitions can be skipped.

## Isolated process restart test

Use a disposable package ending in -TEST with NEXT Capture/NEXT Capture.exe and its synthetic Worker, plus an empty NEXT Container directory. Set NEXT_P14_PACKAGE to the absolute package directory. Run from PROJECT/NEXT Container with the Windows SDK resource compiler available through SPN_RC.

    cargo test --release --offline --locked --lib gateway_real_synthetic_process_and_duplicate_receipts -- --ignored --test-threads=1 --nocapture

The test stages a Rust test host named NEXT Container User.exe for fixed-layout discovery. Use only disposable test directories. The first host issues Start twice with the same request ID and exits after observing Recording. A fresh host must receive the same runtime, job and session in the initial event, then issue job-scoped Stop, verify FullDecode and observe Idle with the matching last result. The witness file supplies assertions only. Capture remains in its original process.

Full Container User startup, HTTP transport, WebSocket delivery to UI and live media require separate acceptance.

## Targeted Watch and process-restart acceptance (29 December 2026 ICT)

A separate regression exercises the real Watch task with a disposable TEST gateway and no Start command. With the owner absent, initial Unknown is published. The first event callback deliberately fails; Watch retries, and after delivery does not repeat an unchanged snapshot. The TEST owner then starts and produces a known Idle snapshot. Terminating only that owned fixture process causes Unknown; starting a new owner produces Idle with a different runtimeId. No real display/audio acquisition or live service restart is performed.

Replay the complete targeted suite, including real gateway process replacement:
```powershell
cargo test --release --offline --locked -j 1 --lib capture_gateway::tests -- --include-ignored --test-threads=1 --nocapture
```

Result: 5 passed, 0 failed, 0 ignored, Exit 0. Fixed-layout gateway test host PID 30344 -> 10464 retained the same Capture runtime, job and session; job-scoped Stop produced a verified 22-frame synthetic NVENC/MP4 result, and Idle with the matching lastResultJobId was observed. Source-level Watch callback acceptance passed (initial Unknown, retry, Idle, owner loss Unknown, new-runtime Idle). Release incremental build used one job and BelowNormal priority alongside the existing CEF build.

Evidence: Build/Build-Validation/NEXT-Capture-P14-Restart/watch-recovery-regression.log. The installed Container, real HTTP/WebSocket/UI and live capture remain separate validation gates. Nothing was deployed.

## HTTP and Overlay integration · 29 December 2026 ICT

The later gateway restart test uses ControlApi on an ephemeral loopback port and the real post_overlay_events sender. It checks status, capabilities, browser and content-type rejection, duplicate Start receipts, the matching Stop result and the final Idle event. The receiver for this restart test is a fixture. The [P15 test](../P15/README.md) exercises the actual Backend receiver and Helper long polling in a separate run.

On the 29 December rerun, gateway host PID 30196 was replaced by 30444. The Capture runtime and active job/session survived and the synthetic result had 20/20 decoded frames. All five P14 tests passed. The P15 child host requires its own coordinator and is excluded from this standalone count.

    cargo test --release --offline --locked -j 1 --lib capture_gateway::tests -- --include-ignored --skip p15_gateway_host --test-threads=1 --nocapture

Evidence is under Build/Build-Validation/NEXT-Capture-P15-Bridge-1229 in p14-18172.log and restart-18172. The installed supervisor and CEF were outside both runs.

## Installed owner lifecycle preparation — 29 December 2026 ICT

Read-only inspection of current Build-DEV showed Container User/Backend/Helper/OSC running but NEXT Capture absent; gateway Status/Capabilities returned pipe_unavailable (503). The new per-user Container owner watcher is decoupled from the overlay kill-on-close job and native Record command. It checks same-user/session/channel mutex lease and authenticated fixed-path Health, fails closed on unknown/mismatched owner identity, launches the exact installed NEXT Capture.exe with no arguments only when the NEXT Overlay lane is enabled and the Capture owner is absent, and observes rather than kills an existing owner. Container restart may reattach; Overlay OFF/legacy does not terminate a recording owner. No automatic Start or replay, and Product capture mutation remains disabled.

Isolated installed-like TEST startup/dedup fixture opened the actual unarmed Capture owner, verified Idle/canStart=false and the same runtime over repeated owner attachment, then terminated only its owned process. No real desktop/audio or installed runtime was modified.

## Installed DEV restart acceptance - 29 December 2026, 15:10 ICT

Owner explicitly approved replacing exactly five DEV executables (Container User, Capture, Capture CLI, Duluka Worker, Backend) after SHA-verified rollback backup. Source and destination SHA matched all five. Actual installed Container User PID 31636 was replaced by PID 20788 while Capture PID 32476 and runtimeId 3e54c79fb8a74228a64ab87327ffe333 remained unchanged. The authenticated status endpoint returned HTTP 200, known Idle, null activeJob, commandReady=false/canStart=false and engine_unavailable, before and after. Helper 59014 and Backend 59015 health both returned HTTP 200. All local Overlay processes restarted. No screen/audio capture, no CEF DLL replacement, no control mutation, no Product deployment. This closes P14 installed DEV Idle lifecycle; not an installed active-recording or Product acceptance.
