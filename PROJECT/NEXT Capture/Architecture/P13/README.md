# P13 · Native recording preparation and acceptance

Status: safe synthetic tests and explicitly approved 3-second video-only desktop acceptance passed. System loopback native tone and fully decoded MP4 acceptance passed after media-origin fix; microphone/exclusive/recovery remain pending.

## Timing and ownership
- TimedMux buffers a single encoded video packet to assign its duration from the next real PTS. It rejects non-monotonic time and holds longer than 250 ms, rather than inventing a new frame. Native Media Foundation MP4 remains the only mux. No FFmpeg.
- Each PCM track retains its original session-relative timestamp; bounded 2-second per-lane queue; trim only samples beyond final session stop. Disabled lanes remain disabled. Explicit source failures and audio drift are rejected.
- Synthetic variable timing uses 16.667 / 50 ms intervals, 60 real NVENC encoded test-owned textures; PCM from two independent fake endpoints passes through the actual Audio timeline manager. Full native decode: 60/60 video, 2 AAC tracks, video end 2.000 s, audio end 2.0053332 s (5.33 ms). This is not evidence that actual WASAPI endpoints are functioning.
- Desktop source may be stored with Mux in one Engine resource bundle. A QPC-based cadence limits average input to 30 fps, drops extra acquired frames before GPU composition, does not count duplicate frames as new. ACCESS_LOST recovery is bounded to two attempts, same target, same encoder and session, source generation advances only on success.
- Exact target validation additionally uses CCD active paths; reject ambiguous clones, remote/indirect/virtual/unknown output technologies, changed adapter/monitor identity, and non-identity rotation. No fallback to another display.
- Separate isolated Duluka-Capture-LiveTest harness supports list-targets / preflight (metadata only). Actual run requires explicit --run-cleared-scene PLAN, duration 500–5000 ms and new absolute output. Separate --audio-cleared required for explicit selected endpoint(s). No default microphone/system capture. This harness is not deployed and not reachable from normal NEXT Capture CLI/Overlay.
- Media inspector can confirm native decoded count/timing but cannot certify privacy or scene identity; live scene acceptance must verify the user-approved changing marker as well.

## Live acceptance gate
Before invoking the live harness, obtain user's explicit confirmation of selected physical display, privacy-cleared neutral changing scene, and scope. First run video-only for 3 seconds, both audio inputs off. Verify decoded frame count, real source identity, timing, bounded hold, output. Only then separately ask for audio endpoints and a privacy-cleared test-audio scope; do not enable device defaults or record user conversations. Test mode transition/recovery after authorization. Do not claim live/FullScreen Exclusive verification after synthetic tests.

Artifacts: Build/Build-Validation/NEXT-Capture-P13-20261228.


## Live video-only acceptance (04:59–05:00 ICT)
The owner explicitly confirmed privacy-cleared Output 0 for a 3-second recording with both audio inputs off. CCD eligibility rejected the rotated 1080×1920 output and virtual/unverified 1280×800 output; only 1680×1050 LUID 0000000000013372 passed. Actual isolated harness produced 90 real DXGI frames, all 90 decoded by Media Foundation, 2.9760666 seconds, maximum prior-frame duration 47.7614ms, no audio tracks, no source recreation. No game injection or mode change. Source identity and decoded media verified; specific changing-scene marker not independently certified. Output Live-Video-Only-1/recording.mp4; live-video-result.log. Do not repeat capture without fresh scope.

## Live system audio test (05:11 ICT)
Owner explicitly cleared the same display and FxSound Speakers for a 3-second video/system-only run; no microphone. The selected endpoint was checked against current default and metadata preflight. Native decode: 90/90 video frames, one AAC system audio track, video end 2.9976999s, audio end 3.0048748s; 7.1749ms sync offset. No screen/game capture outside the agreed run, no FFmpeg. Output Live-System-Audio-1/recording.mp4, live-system-audio-result.log.
Read-only native PCM tone check: nonzero stereo RMS 0.063477; only one stereo window (two downmixed windows) out of 29 reached the strict 997Hz dominance threshold. Therefore the transport/MP4/A-V timing pass, but continuous owned test-tone evidence FAILS. No further audio capture without fresh consent. Next use exact-endpoint native render fixture instead of default SoundPlayer to isolate routing/processing; do not silently relax the gate.

## Native tone and media origin acceptance (05:15–05:19 ICT)
Second separately authorized native test used exact FxSound render endpoint via a low-amplitude WASAPI render fixture, same approved display, mic disabled. Direct audio tone was present in 29/29 stereo PCM windows. Video pending file failed duration/count gate (read-only decode 68 frames/end 3.0163332s); deliberately not published.
Fix: once the first real video frame arrives, set one immutable container media origin (the session/QPC clock is not reset). Subtract this origin from video and audio PTS, trim pre-roll PCM samples before the first video frame at sample boundaries, and trim only trailing PCM after the final video horizon. Full decoded synthetic tests at 0, 120.0000ms and 120.0123ms delayed first video all pass 60/60 frames and two AAC tracks; 5.3332ms A/V offset. Retain expected frame/time evidence before media verification, even if verification rejects.
Third separately approved 3-second video/system-only run: real NVENC/DXGI video 71/71 decoded, 1680×1050; native AAC stereo 29/29 windows dominated by 997Hz in both channels, RMS 0.027973. Input submitted 71, media origin 43.966ms; decoded end 3.0144999s, audio end 3.0327499s, difference 18.25ms (within 40ms gate); max sample hold 78.0357ms. Verified and published recording.mp4 in Live-System-Audio-3-OriginFix. Exact output, session and stream evidence in live-origin-fix-result.log and live-origin-fix-proof.log. Captured frames variably timed, do not claim fixed 30 FPS on this scene. No microphone, mode changes or forced recovery; no deployment.

## P13 recovery budget and owned-source acceptance (28 December 2026)

- DXGI Desktop `ACCESS_LOST` now enters a session-scoped `RecoveryBudget` (maximum two reopen attempts per recording, 25 ms minimum retry delay, immutable 200 ms interruption deadline). Only a successful exact-target reopen before the deadline can advance the source generation. Failed reopen never replenishes the budget; target/LUID/monitor/rotation mismatch, protected content and other non-recoverable errors remain fatal. The prior-frame hold still has its independent 250 ms media bound. No alternative monitor/API, new session, encoder, audio timeline or mux is started.
- A completed `ReleaseFrame` is attempted on all acquired-frame paths; a protected/invalid frame error cannot be masked by an additional release failure and accidentally converted into a recoverable interruption.
- Validation uses only owned synthetic BGRA textures and synthetic PCM fixtures. The actual session clock, D3D11/NVENC path, native AAC/MP4 mux and media inspector were exercised after one modeled source loss, one failed reopen and one successful reopen. Source generation 1→2, same SessionId and session resources, stale generation rejected, two attempts total; 60/60 decoded video frames and two decoded AAC tracks. Video end 2.100 s, audio end 2.112 s (12 ms); maximum prior-frame duration 133.3334 ms. This is not a physical DXGI ACCESS_LOST or fullscreen-exclusive acceptance.
- Release workspace tests 33 passed, no failures; 6 opt-in tests skipped in normal run. Dedicated native same-session recovery and variable-timing media regression passed; native NVENC cleanup/reopen on installed NVIDIA adapters passed. Release Worker build passed. Physical recovery, microphone and fullscreen-exclusive switching still require an independently authorized privacy-cleared test. No changes to deployment or live source authorization.

Evidence: `Build/Build-Validation/NEXT-Capture-P13-Recovery-20261228` (`workspace-tests-final.log`, `synthetic-recovery-proof.log`, `variable-timing-regression.log`, `nvenc-cleanup-regression.log`, `worker-build.log`). Reproduce with `cargo test -p duluka-media --test variable_timing --release --offline --locked native_same_session_source_recovery -- --ignored --nocapture --test-threads=1` from Duluka Capture, and an absolute `NEXT_P13_PROOF_DIR` in the validation tree. No screen/microphone/loopback acquisition.

Actual NEXT Capture CLI regression with newly built Worker: complete 60/60, manual Stop 27/27, restored completed journal after restart without new Worker launch. See `actual-cli-regression.log` and `next-capture-build.log` in the same validation directory. No deploy.

## Portable TEST validation (2026-12-29 ICT)

Run Test-Portable.ps1 in a separate PowerShell process with absolute -TargetDir (local Cargo cache), -EvidenceDir (Build-Validation) and -Dumpbin (MSVC x64 executable). The script enables static CRT only for this build. Standard builds are unchanged. Original Worker imported VCRUNTIME140 and VCRUNTIME140_1. The three static-build executables import only Windows DLLs directly. NVENC loads nvEncodeAPI64.dll through System32 at runtime. Windows Media Foundation and compatible NVIDIA drivers remain required.

Evidence in Build/Build-Validation/NEXT-Capture-P13-Portable-1228 includes imports.json with SHA256, synthetic.log, check.json and a hash-checked three-file Capture-TEST/NEXT Capture folder. Ordinary tests 37 passed. Windows-only PATH synthetic tests 2 passed (60/60, Stop 24/24, crash recovery and completed restart). Plain --check reported Idle, no active job, engine unavailable as expected without synthetic opt-in. This development host still has installed runtimes. Clean-host and physical media acceptance remain open.

Legacy NVIDIA Capture/tests comparison
- verify-nvenc-runtime.ps1 exercised synthetic FFmpeg NVENC. New native Worker covers synthetic encode, MP4 and full decode. No FFmpeg invoked.
- verify-record-idle-contract.ps1 checked cross-component idle. Controller-only Idle passed. Container and UI parity pending.
- smoke-safety-gate.ps1 checked live refusal and prepare-only behavior. Synthetic-only TEST isolation does not establish live gate parity. Legacy scripts were inspected only.

