# Stabilization progress — 2026-12-13

Working branch: `fix/stabilize-20261213` (local only, NOT pushed). `Stable` untouched.
Read this first in a new session, then `git log --oneline -5` on the branch.

## Findings (from CBT1 runtime Logs, 2026-12-13)

| # | Area | Evidence | State |
|---|------|----------|-------|
| 1 | Game filter | `ReShade preset transition failed` x20, `transition prevented` x12 (04:50-05:24) | NOT DONE |
| 2 | Game filter UI | `NvCamera timed out` x27 + `TypeError: Cannot read property 'isSLI' of null` at app.js:18 | NOT DONE |
| 3 | Backend | NvContainer 503 `NVCONTAINER_UNAVAILABLE` 03:45-03:47 (screenshot + MainView, 27 each) | NOT DONE |
| 4 | UI shell | `UI shell recovery` x21; `OSC activation failed after retries` x4 (16:43-16:45) | NOT DONE |
| 5 | UI stutter | 7-9 frames >100ms per 120 at 04:51-05:47 and 17:30 | NOT DONE |
| 6 | Log flood | 20,428 `ARIA: Attribute` lines in hour 05; `[gpu-notifier] could not read NvGraphics` every 3s | NOT DONE |
| 7 | Hook Mode | no hook errors in NVIDIA OSC.log; needs a symptom + the hook's own log | UNVERIFIED |

## Build: DONE in code, NOT yet proven by a build run

Root causes found:
- Config moved 17:33 to `Build/Build-DEV/Config-Build/Build-DEV` but 6 consumers still pointed at `Build\Config-Build\Build-DEV`.
- The config (layout map, version authority, `.Build` marker) was gitignored by `build/` — existed only on disk.

Changed:
- `Scripts/CBT1.BuildPaths.ps1` (new): `Get-Cbt1BuildPaths` — the single resolver for the map.
- `Scripts/build-dev.ps1`, `Scripts/Build-CBT1Shell.ps1`: read config root from the map.
- `Directory.Build.props`: new path, `Exists()` guard removed so a moved map fails loudly.
- `Launcher.vcxproj`, `Launcher Bootstrap.vcxproj`, `NVIDIA OSC.vcxproj`: new `cbt1-cpp.targets` path.
- `.gitignore`: the 6 config files + `Build/BUILD-LAYOUT.md` are now trackable; rest of `Build/` stays ignored.

## Next steps, in order

1. **Prove the build**: run the Shell lane to a fresh D: folder and read `Shell-Build-Manifest.json`
   (every module `exit=0`, `launcherOfflineTestsExit=0`, versions 4.10.1001.1).
   ```
   .\Scripts\build-dev.ps1 -Module Shell -Dest D:\ShadowPlay-NEXT\Build-Validation\CBT1-Shell-<UTC timestamp>
   ```
   Last known good run was `CBT1-Shell-Verified-20261213-101442`, BEFORE the config move.
2. Extend `Scripts/Test-CBT1Layout.ps1` to grep consumers for a stale `Build\Config-Build\Build-DEV` / `Build/Config-Build/Build-DEV` literal.
3. Update the "Next" paragraph in `Build/BUILD-LAYOUT.md` (it still says wiring is pending).
4. Then findings 1 → 6 above. Finding 1 has a one-line fix: `AnselAdapter.cpp` `reorder()` calls `runtime->reorder_techniques` twice (the second call is an unindented duplicate).
5. `build.bat` with no args = `-Module All`, which always throws until Capture/FFmpeg leave `PROJECT/Close Project/`. That is an owner decision, not a bug.

## Rules

- `AGENTS.md` still applies (no push, no reset/clean, no real capture without a privacy-cleared scene).
- Someone else edits this tree concurrently (`.bak-freestyle-*` files, `PROJECT-MAP-CURRENT-2026-12-13.md`): commit only your own paths.
- `git add` is case-sensitive on index paths here: use `Project/...` exactly as `git status` prints it.
