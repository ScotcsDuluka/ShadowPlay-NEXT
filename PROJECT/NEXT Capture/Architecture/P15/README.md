# P15 · Overlay recording state and verified results

29 December 2026 ICT · [Roadmap](../05-Roadmap.md) · [Gateway restart](../P14/README.md)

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
