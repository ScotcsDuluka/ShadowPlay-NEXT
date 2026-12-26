# SDK Viewer

Run SDK Viewer.exe from any folder on Windows 10 (1709 or later) or 11. Use the x64 build on 64-bit Windows. The x86 build is for 32-bit Windows and was exercised under WOW64. The dashboard requires no NEXT installation. Click the GPU name to cycle through cards, or Always on top to pin the window. The standalone window is a normal desktop window. Exclusive fullscreen presentation is outside its scope.

## Data sources

- Windows supplies physical memory use, processor busy time and estimated effective CPU frequency. The estimate uses processor performance as a percentage of nominal frequency. CPU readings need two samples.
- Windows DXGI, D3DKMT and PDH provide the cross-vendor path for Intel, AMD and NVIDIA. The code matches adapter LUIDs and uses the busiest aggregate engine. Dedicated video memory and shared system memory are distinct. Some drivers expose node 0 frequency, memory clock or temperature. WDDM power percentages are never reported as watts.
- If present, the NVIDIA driver supplies optional NVML readings for NVIDIA cards, including board power, fan percentage and v2 memory accounting. Windows and NVML can report different usable memory totals and utilization intervals. No driver DLLs ship with this program.
- Missing values appear as N/A. Zero is a valid measurement. Only the NVIDIA dual-card configuration and the forced Windows path on that configuration have been tested on physical hardware. Retest on actual Intel, AMD and mixed systems. Restart after changing the GPU configuration.
- Game metrics require a participating application or the optional live PresentMon adapter. No process injection, desktop recording or FrameView service is used. Displayed FPS of arbitrary applications, CPU temperature and vendor-specific latency counters are outside this build.

## Publishing from C++17

Include the header in one producer per local Windows session. Hold the publisher on a single thread for the lifetime of the app. Supply measured intervals in milliseconds. No SDK import library is required.

```cpp
#include "include/next_stats.hpp"
next_stats::Publisher stats;
void onPresented(float frameMs, float renderMs) {
    stats.frame(frameMs, renderMs);
}
```

The rolling window holds up to 1024 frame intervals. The 1% low needs at least 100 samples and uses the reciprocal of the mean of the slowest 1%. For precomputed values, call stats.publish with a next_stats::Metrics structure several times per second instead. Optional custom is a nonnegative number with a short ASCII label. Use -1 for unknown measurements. The most recent publisher wins. Packets expire after two seconds. The local shared-memory transport is intended for non-sensitive telemetry and provides no identity guarantee.

## Integration and validation

From a clean Windows command prompt with Visual Studio C++ tools and a recent Windows SDK installed, run build.cmd or build.cmd x86. The output is under Production/Build/Build-Validation/SDK-Viewer. Run sdk-test.exe --windows-only to exercise the non-NVML path. The /MT runtime is linked into the executable.

For a future DEV package, place SDK Viewer/SDK Viewer.exe and NEXT Helper/NEXT Helper.exe under the same NEXT Overlay root. Use the matching Helper build. The DEV PerfMon bridge requests inventory and samples through a same-origin POST to /__crimson/sdk-stats. The hidden collector exits after six seconds without requests. An explicitly opened window stays open. Native PerfMon displays its supported fields. The standalone dashboard also displays memory and the custom metric.

To test the loopback path, set NEXT_SDK_TEST_DIR to the validation output directory and run the following from NEXT Helper with the local statistics channel idle. This starts an isolated reader and a synthetic publisher for about eight seconds. It leaves the active Build-DEV runtime untouched.

```powershell
cargo test --release --locked --bin NEXT-Helper live_viewer_and_publisher -- --ignored --nocapture
```

## Source layout

Build from Production/PROJECT/SDK Viewer. The icon is local to src/NV.ico. The SDK directory under NEXT Overlay is only a runtime packaging location. The x86 output is in SDK-Viewer/x86.

## Reading telemetry in another program

Copy both headers and include next_reader.hpp. Keep SDK Viewer open in the same interactive session. Read at about 500 ms intervals. No NEXT Helper, CEF, HTTP or ShadowPlay installation is required.

    next_stats::Reader reader;
    next_stats::Snapshot sample;
    if (reader.read(sample)) {
        // CPU percent in sample.cpu, adapters in sample.gpu[0..count).
        // sample.game.pid is zero when no fresh game data exists.
    }

An unavailable, busy or expired mapping clears the result and returns false. Snapshot TTL is 1800 ms. Game TTL is 2000 ms. Treat negative or nonfinite measurements as unavailable. The session-local transport is untrusted. Do not use PID as proof of identity.

DXGI sets the GPU order (up to eight adapters). WDDM reports shared memory independently of NVML. On NVIDIA, a successful PCI bus/device/function lookup in domain zero lets NVML override individual supported values. Nonzero PCI domains and linked adapters need independent verification. Use x64 on 64-bit Windows for access to 64-bit drivers. The x86 build on this test machine used Windows counters only.

## Optional PresentMon input

Open SDK Viewer first. Use a separately installed [PresentMon console](https://github.com/GameTechDev/PresentMon/blob/main/README-ConsoleApplication.md) with ETW permissions. Replace 1234 in both positions with the target PID. Run from the matching architecture folder in cmd.exe with PresentMon.exe on PATH.

    PresentMon.exe --process_id 1234 --output_stdout --no_console_stats --v1_metrics --terminate_on_proc_exit | sdk-presentmon.exe 1234

Only use a live stream with a single publisher. The adapter chooses the first chain with a positive interval. To select another, append its exact SwapChainAddress to sdk-presentmon.exe after the PID. Restart for a new chain or process. CSV must contain ProcessID, SwapChainAddress and MsBetweenPresents. Output represents application Present cadence. It cannot establish displayed FPS, render latency or PC latency. Stream buffering can delay samples. PresentMon is not bundled. Validation has used controlled CSV input only.