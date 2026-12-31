# Launcher.Cef — original MP4 opening video

## Current source and playback (2026-10-30)
- The current original is repository-root `Loading.mp4`, copied byte-for-byte to `ui/media/Loading.mp4` and deployed to `Resources/launcher/media/Loading.mp4`.
- The Launcher opens that MP4 directly with Windows MFPlay in a native child window above CEF, muted, with its original aspect ratio. The dashboard loads behind it.
- After playback ends and the dashboard is ready, the video slides up while the dashboard rises into view. If page loading is delayed, the transition has a bounded wait.
- MFPlay clears its video surface at end of playback. The transition therefore holds a still of the MP4's last frame; its filename includes the MP4's SHA-256 so a different video cannot display a stale frame. Playback itself still uses the original MP4 directly. If a matching still is missing, the outgoing area is black and the dashboard remains usable.
- On end, missing media components, file errors, or a stalled player, the intro closes and the dashboard remains accessible. Escape also closes the intro.
- CEF's HTML dashboard no longer runs a second WebM intro. Custom `--url` and `--hidden` runs skip the native intro.
- The current MP4 is 3840×2160 H.264/AAC, 60 fps, about 2.15 seconds of video. The Launcher window displays it scaled to its dimensions.

## CEF 73 compatibility and earlier WebM approach
- OSC and Launcher use shared CEF 73 `libcef.dll`. Actual read-only CEF probe returned:
  `video/mp4 = maybe`, `H264 = ''`, `AAC = ''`, `VP8 WebM = probably`.
- The earlier HTML intro used an offline-transcoded `Loading.webm` for CEF 73; it is no longer used for Launcher playback.
- Native `launcher_http_server.cpp` now serves `video/webm` and `video/mp4` MIME types.
- The assets remain in the existing `ui/` bundle deployment.

## Validation / deployment
On 2026-10-30, the native Launcher was tested with `--no-supervise` and the deployed original MP4. Its SHA-256 matched the repository-root MP4 (`62609fcfd809fbd9203511f20c07924d1749e9fc30c9afb23ecebe888524f767`). The native log recorded opening that path, `playing`, and `ended`; a capture of the actual Launcher window showed the video. After playback, the Quick Launcher rendered and its Core navigation was clicked successfully. Separate test-owned native host checks covered missing and invalid files, resize, Escape, early close, and a 12-second clip.

```powershell
$base='C:\My Project\NVIDIA-Shadowplay\Project\Launcher.Cef'
node --check "$base\ui\intro.js"
node "$base\tests\intro-video.test.cjs"
node "$base\tests\quick-ui.test.cjs"
node "$base\tests\command-center-ui.test.cjs"
node "$base\tests\language-coverage.test.cjs"
$env:CEF_ROOT='C:\My Project\cef-sdk\cef73'
& "$base\deploy-launcher.ps1" -NoBuild
```
The deployment script builds/stages Launcher-only resources with backups; **do not restart or overwrite the shared CEF 73 runtime**.

After updating `ui/media/Loading.mp4`, run `prepare-intro-frame.ps1` before deployment. It extracts the final video frame with the existing FFmpeg tools, creates the SHA-256-keyed still, and refuses to overwrite a differing file or use a source that changed during extraction.

### Real renderer result — AORUS-DESKTOP (2026-10-29)

- Native Release build succeeded for `Launcher.vcxproj` and `Launcher Bootstrap.vcxproj` (CEF 73 SDK).
- Launcher-only deploy succeeded: `LAUNCHER_STAGE_PASS: 7 changed artifacts`, backed up under `Build/DeploymentBackups/launcher-20261029-215620-967`.
- Started real product Launcher with `--no-supervise --self-exit-ms=14000 --remote-debugging-port=59357` (no Capture/OSC actions).
- CDP observed currentSrc `http://127.0.0.1:52703/media/Loading.webm`, readyState=4, error=null, duration=2.517, and progression from `playing` to `ended`.
- `window.__launcherIntroState`: `{started:true, finished:true, reason:'ended'}` and `body.className === 'quick-mode'`, with Quick Launcher native controls present.
- Tested CEF 73 directly: MP4 H264/AAC unsupported, VP8 WebM `probably`; source MP4 retained unchanged.
- Intro lifecycle regression + existing Quick UI/Command Center/language tests passed.

The intro fade (`intro-leaving`) finishes 400ms after video ends. No production CEF runtime files were modified.
