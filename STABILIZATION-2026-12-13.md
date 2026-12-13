# Stabilization progress — 2026-12-13

Working branch: `fix/stabilize-20261213` (local only, NOT pushed). `Stable` untouched.
Read this first in a new session, then `git log --oneline -8` on the branch.
Mixed-case tree: `git add` needs the EXACT case git status prints (`PROJECT/...` for NodeAPI, `Project/...` for Launcher/Adapter).

## Findings (from CBT1 runtime Logs, 2026-12-13)

| # | Area | Evidence | State |
|---|------|----------|-------|
| 1 | Game filter | `ReShade preset transition failed` x20, `transition prevented` x12 (04:50-05:24) | duplicate `reorder_techniques` call REMOVED (commit 3a3db190d2); deeper transition investigation OPEN |
| 2 | Game filter UI | `NvCamera timed out` x27 + `isSLI of null` crash, last at 04:43 | RESOLVED ELSEWHERE: guard `u?u.isSLI:void 0` present in source AND deployed copy (deployed 04:58, no errors after) |
| 3 | Backend | NvContainer 503 `NVCONTAINER_UNAVAILABLE` 03:45-03:47 (screenshot + MainView, 27 each) | ROOT NARROWED, see "59012" below |
| 4 | UI shell | `UI shell recovery` x21; `OSC activation failed after retries` x4 (16:43-16:45) | OPEN |
| 5 | UI stutter | 7-9 frames >100ms per 120 at 04:51-05:47 and 17:30 | OPEN |
| 6 | Log flood | 20,428 ARIA lines/hour; gpu-notifier error every 3s for hours | LOG SIDE FIXED (commit 321dd4c017: log-once per episode + `$mdAriaProvider.disableWarnings()`); failure root = finding 3 |
| 7 | Hook Mode | no hook errors in NVIDIA OSC.log; needs a symptom + the hook's own log | UNVERIFIED |

## ROOT: NvContainer control API is down while nvcontainer.exe runs (live-probed 2026-12-13 evening)

- `netstat`: 59011 (NodeAPI/OSC web, PID 9516) and 59013 (OSC presenter, PID 30352) LISTEN.
- **59012: NO LISTENER.** nvcontainer.exe PIDs 4184/10880 hold no listening TCP ports at all.
- `curl http://127.0.0.1:59012/v1/gpu/running-profile-paths` → 000 (nothing there); the same URL via NodeAPI 59011 → 502.
- NodeAPI `index.js:30` defaults `containerControlApiPort = 59012` (env `NV_CONTAINER_CONTROL_API_PORT` can override); every OSC GPU/notification/screenshot request proxies to it. This explains findings 3, 6-failures and likely part of 4.

## Build: FIXED AND PROVEN

- Config had moved 17:33 to `Build/Build-DEV/Config-Build/Build-DEV` but 6 consumers still pointed at `Build\Config-Build\Build-DEV`. All 6 now read the map via `Scripts/CBT1.BuildPaths.ps1` (`Get-Cbt1BuildPaths`): build-dev.ps1, Build-CBT1Shell.ps1, Directory.Build.props, Launcher.vcxproj, Launcher Bootstrap.vcxproj, NVIDIA OSC.vcxproj.
- `Directory.Build.props` CBT1 import: `Exists()` guard removed — a moved/missing map now fails loudly.
- The CBT1 config (build-paths.json, cbt1.version.props, cbt1-cpp.targets, dev-layout.json, version.json, `*.Build` marker) + Build/BUILD-LAYOUT.md are now TRACKED in git (were swallowed by `build/` in .gitignore).
- PROVEN: `D:\ShadowPlay-NEXT\Build-Validation\CBT1-Shell-20261213-182758` — all 5 modules exit=0 (Launcher.dll, Launcher.exe, NVIDIA OSC.exe, NvContainer.dll, NVIDIA Web Helper.dll, all v4.10.1001.1), offline tests 57/57, `launcherOfflineTestsExit=0`. First attempt failed on a Substring bug in the shared-copy loop (mixed relative/absolute) — fixed in 3a3db190d2.

## Next steps, in order

1. **Why is 59012 not listening while nvcontainer.exe runs?** Read the container's own logs (Logs/ + wherever nvcontainer writes), check startup order and whether the control host module failed; check configuredControlPort vs env override. Findings 3, 4, 6 all hinge on this.
2. Game filter `transition prevented` (finding 1) — UI-side guard in ansel-game-filter.js; needs repro + that log.
3. `UI shell recovery` x21 (finding 4) — likely a symptom of 59012 outages; re-check after step 1.
4. Stutter windows (finding 5) correlate with game-filter editing sessions — re-check after finding 1 lands.
5. Extend `Test-CBT1Layout.ps1` to fail on any stale `Build\Config-Build\Build-DEV` literal in consumers.
6. Update the "Next" paragraph in `Build/BUILD-LAYOUT.md` (still says wiring is pending).
7. Restage the runtime so the osc-ui fixes reach the live overlay (only via the normal lane; never hand-edit the live runtime).
8. `build.bat` with no args = `-Module All`, still always throws until Capture/FFmpeg leave `PROJECT/Close Project/`. Owner decision, not a bug.

## Rules

- `AGENTS.md` still applies (no push, no reset/clean, no real capture without a privacy-cleared scene).
- Someone else edits this tree concurrently (`.bak-freestyle-*` files, `PROJECT-MAP-CURRENT-2026-12-13.md` is not mine): commit only your own paths.
