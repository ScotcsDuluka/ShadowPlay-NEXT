# P12 · NEXT Capture ↔ Duluka Capture (Rust IPC)

28 December 2026 — AORUS-DESKTOP / Stable. Synthetic acceptance only.

## Ownership
- NEXT Capture remains the controller: command/receipt cache, configuration revision, jobId, journal, authorized local CLI and named pipe.
- Duluka worker creates its own sessionId and owns exactly one Engine<Resources> with a single synthetic timeline, GPU-bound NVENC pipeline and native MP4 mux. No capture frames or PCM are transported over IPC.
- Only --synthetic-engine on an isolated *-TEST\NEXT Capture installation with an explicit SHADOWPLAY_NEXT_DATA sandbox enables the adapter. Existing ordinary runtime stays unavailable for recording. No Container, UI, service, live source or audio switches are enabled.
- Worker path is a fixed sibling Duluka-Capture-Worker.exe; readiness requires a bounded NVENC synthetic-probe packet, not merely a GPU registration. The child is started directly with inherited stdin/stdout; no external listener. Version-1 control frames are bounded to 8192 bytes. Job/session binding checked on every event and Stop.
- Start persists launch intent, accepts the engine-generated binding, reports Recording only after a frame is encoded and muxed, and uses the original command receipt/idempotence and journal. Stop is job-scoped, including Stop arriving before binding. Worker is bounded to 60 frames at 30 FPS; disabled input tracks remain disabled. Worker EOF/error/timeout is fail-closed; only the owned child is terminated. Controller restart with an existing journal remains Unknown, not auto-replayed.
- Saved requires the native media inspector's full decode of the selected synthetic output, expected frame count, correct markers/timing, zero audio tracks, and a regular nonempty finalized file. Invalid/missing media is not published. Source is explicitly Synthetic; this is not a screen/game recording.
- No FFmpeg, WASAPI, DXGI duplication, WGC, hook or injection. P13 still requires explicit privacy-cleared live test scope and target/LUID validation. P14/P15 remain separate.

## Reproduce
Run Release tests with locked offline dependencies. Build the worker with cargo build -p duluka-control --features worker --release --offline --locked in Duluka Capture; build NEXT Capture with cargo build --release --offline --locked. For the explicitly opt-in hardware-synthetic integration:
 
    $env:NEXT_P12_WORKER = '<absolute path to built Duluka-Capture-Worker.exe>'
    cargo test --release --offline --locked --test standalone p12_owned_worker_start_status_stop_result -- --ignored --nocapture --test-threads=1

This integration test creates a temporary TEST installation and sandbox, launches actual NEXT Capture and its actual CLI, runs real NVENC + native Media Foundation with synthetic video, verifies the same job/session through Start/Status/Stop/Result, and preserves optional evidence only under NEXT_P12_PROOF_DIR. Normal test run skips the hardware-synthetic integration; no production config changes.

Astra's P11 native test was rerun successfully: 60 decoded frames / 2 AAC tracks, video end 1.9999999s, audio end 2.0053332s (5.33ms); 30-frame stop, mic-only synthetic PCM, video-only, truncated media rejected. P11 and P12 evidence/logs: Build/Build-Validation/NEXT-Capture-P12-20261228.


## Final acceptance
- Native P12 Release builds succeeded. Full recording 60/60 decoded frames, manual Stop 32/32; both independently verified, no audio by configuration, same job/session identity. Duplicate Start during Recording returns busy; repeated Stop returns existing result. Different jobs get different IDs. Artifacts in Proof-Final: complete.mp4/json and stopped.mp4/json.
- The controller rejects stale/foreign bindings and wrong frame counts or audio track counts; private unit tests cover failure without publishing. Ordinary Runtime and existing CLI tests pass.
- No commit, push, deployment or production process restart. The next phase is P13, not UI/Gateway deployment.

## Controller interruption in TEST

After binding, the synthetic worker drains on stdin EOF even if status delivery fails. It writes verified.bin after native media verification. On startup with --synthetic-engine, a single eligible interrupted journal entry can be reconciled. NEXT pins the job and evidence files. Duluka --verify-synthetic independently decodes recording.mp4 and checks timing and markers. NEXT checks both IDs and records Partial (controller_interrupted). This never resumes capture.

Missing or unsafe evidence, invalid media and unresolved LaunchIntent remain Unknown. If the worker is still finalizing after the bounded startup wait, a later restart is required. Simultaneous worker loss and physical device recovery remain outside this test.

Release regression passed 37 ordinary tests and both explicit NVENC tests. Full 60/60, Stop 28/28. p12_controller_crash_recheck terminated only the sandbox controller during Recording, rejected a damaged MP4, then restored the original bytes and confirmed Partial with the original session across two launches.

    cargo test --release --offline --locked --test standalone p12_ -- --ignored --nocapture --test-threads=1


## P12 simultaneous crash acceptance — 29 December 2026 ICT

The remaining P12 checkbox is now verified in an isolated process test with the real synthetic NVENC Worker (no screen/audio). The disposable Controller is explicitly assigned to a fresh unnamed Windows Job Object; verified job members are the exact sandbox Controller, exact Worker and its job-owned Windows console host. After the actual Recording state and pending MP4 are confirmed, the Job is terminated. On two fresh launches: Unknown, canStart=false, explicit Start rejected, byte-identical original journal, one original job output directory, no verified.bin and no recording.mp4/Saved. No unrelated processes were terminated. The test is intentionally ignored by default; the owned synthetic regression runner opts in explicitly using NEXT_P12_WORKER. No Product/installed integration is certified.

CLI also strips the owner-derived productionOutput binding from a configuration echo, retaining the authority boundary for Product Gallery path selection. No production runtime changes.
