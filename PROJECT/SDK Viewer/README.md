# SDK Viewer

Run SDK Viewer.exe from any folder on Windows 10 (1709 or later) or 11. Use the x64 build on 64-bit Windows. The x86 build is for 32-bit Windows and was exercised under WOW64. The dashboard requires no NEXT installation. Click the GPU name to cycle through cards, or Always on top to pin the window. The standalone window is a normal desktop window. Exclusive fullscreen presentation is outside its scope.

## Data sources

- Windows supplies physical memory use, processor busy time and estimated active CPU frequency. The estimate uses processor performance as a percentage of nominal frequency. CPU readings need two samples.
- Windows DXGI, D3DKMT and PDH provide the cross-vendor path for Intel, AMD and NVIDIA. The code matches adapter LUIDs and uses the busiest aggregate engine. Dedicated video memory and shared system memory are distinct. Some drivers expose node 0 frequency, memory clock or temperature. WDDM power percentages are never reported as watts.
- If present, the NVIDIA driver supplies optional NVML readings for NVIDIA cards, including board power, fan percentage and v2 memory accounting. Windows and NVML can report different usable memory totals and utilization intervals. No driver DLLs ship with this program.
- Missing values appear as N/A. Zero is a valid measurement. Only the NVIDIA dual-card configuration and the forced Windows path on that configuration have been tested on physical hardware. Retest on actual Intel, AMD and mixed systems. Restart after changing the GPU configuration.
- Game metrics require a participating application or the optional live PresentMon adapter. No process injection, desktop recording or FrameView service is used. Displayed FPS of arbitrary applications and vendor-specific latency counters are outside this build.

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

For a future DEV package, place SDK Viewer/SDK Viewer.exe and NEXT Helper/NEXT Helper.exe under the same NEXT Overlay root. Use the matching Helper build. The DEV PerfMon bridge requests inventory and samples through a same-origin POST to /__crimson/sdk-stats. In --overlay mode, NEXT Helper renews the session pulse on each request. After two missed polling intervals the main sampler waits for a pulse, interval selection or window reveal. It exits after about six seconds without requests. Optional provider workers have their own schedules. Standalone SDK clients should keep a normal Viewer open. An explicitly opened window stays open. Native PerfMon displays its supported fields. The standalone dashboard also displays memory and the custom metric.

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
## CPU details and SDK

Click CPU details in the dashboard header. Use Show cores / Show threads and Next to inspect the rows. Busy is Windows processor time. Base is the Windows power API maximum nominal MHz for the first processor. Active MHz estimates frequency from PDH processor performance relative to that base. Effective MHz estimates average cycles per elapsed time by multiplying active MHz by busy fraction. It can be inaccurate on hybrid systems and is unavailable without valid counters. Core usage is mean sibling utilization and active MHz is busy-weighted. The overall estimate requires all logical processors. These estimates do not directly measure hardware cycles.

Include include/next_cpu.hpp and call next_stats::CpuReader::read with a CpuSnapshot. The separate Cpu.1 mapping expires after 1800 ms. Stats.1 remains unchanged. The 1696-byte snapshot holds up to 128 logical rows. Group and core identify siblings, core 255 means unknown. Use coreRows with a 128-element CpuThread array for core averages. Vendor 1 means Intel, 2 AMD, 0 unknown. A negative reading or a missing topology count is unavailable.

With --wmi, optional package 0 measurements can come from LibreHardwareMonitor (1), OpenHardwareMonitor (2) or an external CpuPublisher (3). Keep one publisher alive and publish measured CpuSensors in Celsius, watts, volts and RPM. The collector prefers a fresh external packet as a whole for up to 2500 ms. Leave unavailable fields at -1. No driver is installed. WMI detection may take 15 seconds. Only explicitly labeled CPU fans qualify. ACPI thermal zones are excluded.

The current NEXT Helper recognizes provider IDs 1 through 3 for physical sensors. IDs 4 and 5 require a future Helper update. NEXT Helper forwards cpuUtil, cpuClock and optional cpuTemp through NvPerfMon. Additional fields include cpuModel, cpuManufacturer, cpuCores, cpuThreads, cpuSockets, cpuL2KiB, cpuL3KiB, cpuBaseClock, cpuEffectiveMHz, cpuPower, cpuVoltage, cpuFanRpm and cpuLogical. Unsupported values are omitted. Use sdk-test.exe --cpu-read with a running Viewer for an IPC check.

## Standalone power and timing

The default collector queries Windows Energy Metering Interface v2 once at startup for RAPL_Package0_PKG. With this channel it reads cumulative picowatt-hours and 100 ns timestamps each sample. Watts = delta energy * 0.036 / delta time. Missing meters, counter resets, unchanged energy and long gaps produce N/A. The first two valid readings establish a rate. Package 0 excludes separate DRAM channels. Tested on i5-10400F only. AMD systems require a matching meter or provider.

Click the cyan interval in the header to cycle 250, 500 (default), 1000 and 1500 ms. The setting lasts for this session. Start with "SDK Viewer.exe" --interval=1000 or add --overlay for background operation. To change a running collector, include next_interval.hpp and call next_stats::setUpdateInterval(1000). Success means the request was signaled. Observe CpuSnapshot.tick to confirm cadence. The upper limit leaves margin before the 1800 ms reader expiry. Sampling may take longer under load. The 60-point charts span 60 samples.

No external application or DLL is required for the Windows meter (provider 4). The Viewer detects running LibreHardwareMonitor and OpenHardwareMonitor processes every 15 seconds. The legacy --wmi flag remains accepted. For an in-process hardware provider use --sensor-dll="D:\Sensors\MyProvider.dll" on startup with a trusted absolute path and matching bitness. The DLL runs with Viewer privileges. It must export DulukaReadCpuV1 as specified by next_sensor_provider.h and return promptly. The worker polls it once per second independently of the UI. Do not use --wmi and --sensor-dll together.

The example tests/emi_provider.cpp demonstrates the DLL ABI using the same real Windows energy counter. It adds no additional sensors. An external CpuPublisher packet takes priority over the selected DLL (5) or WMI (1/2). Built-in EMI can fill missing package power while retaining the primary provider ID. No temperature, voltage or fan RPM is inferred from power, CPU load, fan targets or unverified thermal zones.


## CPU temperature

The main dashboard and CPU details show CPU temperature in Celsius. A fresh external CPU publisher or provider DLL takes priority. With no DLL, running LibreHardwareMonitor and OpenHardwareMonitor applications can supply CPU package or AMD control temperature through WMI. No driver is installed by the Viewer.

If temperature is still missing, the Viewer checks for the Core Temp v2 shared mapping (retry every five seconds when absent). On single-socket machines it reports the hottest core as Core Max, not package temperature. Shared temperature uses the existing cpuTemp field and external provider ID 3 when no other provider is active. Fahrenheit and distance to TjMax are supported separately. Ambiguous combined modes, invalid readings and missing sensors show N/A. The mapping provides no timestamp, so a stalled producer cannot be distinguished from stable readings. Sensor refresh depends on the monitoring application.
## NEXT Hardware.dll

Run Run-Hardware.cmd from either architecture folder to explicitly enable the matching DLL for a new Viewer process. Close any existing Viewer first. Keep the EXE and DLL in a trusted folder. The normal EXE remains independent. No installation, elevation, service changes or driver loading are performed by this DLL.

The C ABI is in include/next_sensor_provider.h. Resolve DulukaReadCpuV1 with GetProcAddress. Call on one worker thread, about once a second. Stop polling before unloading. A negative value means unavailable. This provider reads Windows EMI package power after two samples and CPU readings from running LibreHardwareMonitor/OpenHardwareMonitor WMI providers. The Viewer retains its own Core Temp fallback. Power from this plugin updates once per second even when the Viewer refreshes more frequently. Use the EXE alone for native EMI at the selected cadence.

Optional int __cdecl NextPawnStatusV1(void) only checks service status. It returns -1 for unknown, 0 absent, 1 installed but not running or 2 running. No direct PawnIO temperature backend or driver is bundled.
## PawnIO read-only companion (Intel package temperature)

SDK CPU Sensors.exe is an optional x64 companion. Start SDK Viewer first,
then explicitly approve elevation of the companion in Windows if PawnIO
denies ordinary user access. It uses the locally installed PawnIOLib.dll,
the official signed IntelMSR 0.2.11 module, and only the fixed temperature
register reads. It does not alter driver security, load unsigned modules,
write hardware, install a service or elevate the Viewer/Overlay. Samples
are published once per second through the existing local CpuPublisher.
The process exits when the Viewer is absent for 30 seconds. Unsupported
hardware, refused access or invalid readings stay unavailable. The SDK
Viewer and NEXT Overlay continue to work without the companion.