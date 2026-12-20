// launcher_supervisor.cpp - see launcher_supervisor.h.
#include "launcher_supervisor.h"

#include <stdio.h>

#include <windows.h>

#include "launcher_util.h"
#include "launcher_shutdown_policy.h"
#include "overlay_control_client.h"

using launcherutil::LogLine;

namespace {

// Process image names WITHOUT .exe — Process.GetProcessesByName parity.
const wchar_t* kShadowPlay = L"NVIDIA ShadowPlay";
const wchar_t* kNotifier = L"NVIDIA Notifier";
// Per-user owner of the Node API helper and the CEF host. The NEXT Container
// service runs as LocalService in Session 0 and is not visible from here.
const wchar_t* kContainerUser = L"NEXT Container User";
const wchar_t* kWebHelper = L"NEXT WBHelper";
bool NextUi() { return launcherutil::ReadConfigString(L"Overlay", L"OverlayUi") == "next"; }
const wchar_t* OscImage() { return NextUi() ? L"NEXT OSC128" : L"NEXT OSC"; }

// The WinForm TCP hub uses NvBackend.exe; the older NVIDIA Backend.exe path
// remains a compatibility candidate.
const wchar_t* kHub = L"NvBackend";

std::wstring RootP(const wchar_t* folder, const wchar_t* file);

bool HubRunning() {
  const std::wstring candidates[] = {
      RootP(L"NvBackend", L"NvBackend.exe"),
      RootP(L"NvBackend", L"NVIDIA Backend.exe"),
      RootP(L"", L"NVIDIA Backend.exe"),
  };
  for (size_t i = 0; i < sizeof(candidates) / sizeof(candidates[0]); ++i) {
    const std::wstring& path = candidates[i];
    const size_t slash = path.find_last_of(L'\\');
    const size_t dot = path.find_last_of(L'.');
    const std::wstring name = path.substr(
        slash == std::wstring::npos ? 0 : slash + 1,
        (dot == std::wstring::npos ? path.size() : dot) -
            (slash == std::wstring::npos ? 0 : slash + 1));
    if (launcherutil::ProcessRunningFromPath(name.c_str(), path)) return true;
  }
  return false;
}

bool BackendRunning() {
  // Port-open alone may belong to an unrelated or half-ready local service.
  // The bundled Web Helper must exist and the HTTP static entry must answer.
  return launcherutil::ProcessRunningFromPath(
             kWebHelper, RootP(L"Overlay On-Screen Control\\NEXT WBHelper",
                               L"NEXT WBHelper.exe")) &&
         launcherutil::HttpGetLocal(59011, L"/");
}

std::wstring OscExePath() {
  if (NextUi()) return RootP(L"Overlay On-Screen Control\\NEXT OSC128", L"NEXT OSC128.exe");
  return RootP(L"Overlay On-Screen Control\\NEXT OSC73", L"NEXT OSC.exe");
}

std::wstring ContainerUserExePath() {
  return RootP(L"NEXT Container", L"NEXT Container User.exe");
}

bool OscRunning() {
  // Landing HTTP 200 proves the UI host responds, not that Hook/CEF pixels
  // are actually drawing in a game; keep those readiness concepts separate.
  return launcherutil::ProcessRunningFromPath(OscImage(), OscExePath()) &&
         launcherutil::HttpGetLocal(59013, L"/");
}

void StartIfMissing(const wchar_t* name, const std::wstring& exe_path,
                    const std::wstring& args = L"") {
  if (!launcherutil::FileExists(exe_path)) {
    LogLine(std::string("service executable missing: ") +
            launcherutil::WideToUtf8(exe_path));
    return;
  }
  const size_t slash = exe_path.find_last_of(L'\\');
  const size_t dot = exe_path.find_last_of(L'.');
  const std::wstring image_name = exe_path.substr(
      slash == std::wstring::npos ? 0 : slash + 1,
      (dot == std::wstring::npos ? exe_path.size() : dot) -
          (slash == std::wstring::npos ? 0 : slash + 1));
  if (launcherutil::ProcessRunningFromPath(image_name.c_str(), exe_path)) {
    LogLine(std::string("adopt running: ") + launcherutil::WideToUtf8(name));
    return;
  }
  launcherutil::StartProcess(exe_path, args);
}

std::wstring RootP(const wchar_t* folder, const wchar_t* file) {
  return launcherutil::JoinPath(
      launcherutil::JoinPath(launcherutil::GetRootDir(), folder), file);
}

LauncherModuleState ProcessModule(const wchar_t* name,
                                  const std::wstring& path) {
  LauncherModuleState state(true);
  state.installed = launcherutil::FileExists(path);
  state.running = launcherutil::ProcessRunningFromPath(name, path);
  return state;
}

LauncherModuleState InstalledModule(bool installed) {
  LauncherModuleState state;
  state.installed = installed;
  return state;
}

std::string ModuleJson(const LauncherModuleState& state) {
  return "{\"installed\":" + std::string(state.installed ? "true" : "false") +
         ",\"processTracking\":" +
         std::string(state.process_tracking ? "true" : "false") +
         ",\"running\":" +
         std::string(state.process_tracking && state.running ? "true" : "false") +
         "}";
}

// First existing hub exe wins: staged name, legacy name, then the layout
// root (dev bin contract).
std::wstring ResolveHubExe() {
  const std::wstring candidates[] = {
      RootP(L"NvBackend", L"NvBackend.exe"),
      RootP(L"NvBackend", L"NVIDIA Backend.exe"),
      RootP(L"", L"NVIDIA Backend.exe"),
  };
  for (size_t i = 0; i < 3; ++i) {
    if (launcherutil::FileExists(candidates[i])) return candidates[i];
  }
  return candidates[0];
}

}  // namespace

std::string LauncherState::ToJson() const {
  // Overlay API label contract (Main.vb IF_APP_Tick):
  //   !shadowplay || overlay_ready -> "OVERLAY API" else "Loading..."
  const char* overlay_label =
      (!shadowplay || overlay_ready) ? "OVERLAY API" : "LOADING";
  std::string o = "{";
  o += "\"overlayApi\":{\"running\":" + std::string(shadowplay ? "true" : "false") +
       ",\"ready\":" + std::string(overlay_ready ? "true" : "false") +
       ",\"label\":\"" + overlay_label + "\"}";
  o += ",\"notifierApi\":{\"running\":" + std::string(notifier ? "true" : "false") + "}";
  o += ",\"nvApi\":{\"running\":" + std::string(nv_api ? "true" : "false") + "}";
  o += ",\"lanes\":{\"container\":" + std::string(container ? "true" : "false") +
       ",\"webHelper\":" + std::string(web_helper ? "true" : "false") +
       ",\"cefOverlay\":" + std::string(cef_overlay ? "true" : "false") + "}";
  o += ",\"overlayUi\":\"" + std::string(NextUi() ? "next" : "legacy") + "\"";
  o += ",\"overlayEnabled\":" + std::string(overlay_enabled ? "true" : "false");
  o += ",\"engineOverlay\":" + std::string(engine_overlay ? "true" : "false");
  o += ",\"modules\":{\"Capture\":" + ModuleJson(modules.capture);
  o += ",\"Graphics\":" + ModuleJson(modules.graphics);
  o += ",\"Overlay\":" + ModuleJson(modules.overlay);
  o += ",\"NodeApi\":" + ModuleJson(modules.node_api);
  o += ",\"Container\":" + ModuleJson(modules.container);
  o += ",\"Adapter\":" + ModuleJson(modules.adapter);
  o += ",\"Hook\":" + ModuleJson(modules.hook);
  o += ",\"Ansel\":" + ModuleJson(modules.ansel);
  o += ",\"Helper\":" + ModuleJson(modules.helper);
  o += ",\"Ffmpeg\":" + ModuleJson(modules.ffmpeg);
  o += ",\"Config\":" + ModuleJson(modules.config) + "}";
  o += "}";
  return o;
}

LauncherSupervisor* LauncherSupervisor::Get() {
  static LauncherSupervisor* s = new LauncherSupervisor();
  return s;
}

LauncherState LauncherSupervisor::Snapshot() {
  LauncherState st;
  st.engine_overlay = true;
  st.overlay_enabled =
      launcherutil::ReadConfigBool(L"OSC", L"Enabled", false);
  st.cef_overlay = OscRunning();
  st.web_helper = BackendRunning();
  st.nv_api = st.engine_overlay ? st.web_helper : HubRunning();
  st.shadowplay = st.overlay_enabled &&
                  (launcherutil::ProcessRunning(kShadowPlay) ||
                   (st.engine_overlay && st.cef_overlay));
  st.overlay_ready = st.engine_overlay
                         ? (st.web_helper && st.cef_overlay)
                         : launcherutil::FileExists(RootP(L"Flags", L"Ready"));
  st.notifier = launcherutil::ProcessRunning(kNotifier);
  // The container lane is the per-user owner this Launcher starts and keeps
  // alive; service liveness is not probed from here.
  st.container = launcherutil::ProcessRunningFromPath(kContainerUser,
                                                      ContainerUserExePath());

  // Report only exact files/processes owned by this product root. These
  // inventory fields deliberately do not reuse HTTP readiness as process
  // presence, and never inspect configuration contents or load native DLLs.
  st.modules.capture = ProcessModule(
      L"NvCapture", RootP(L"NVIDIA Capture", L"NvCapture.exe"));
  st.modules.graphics = ProcessModule(
      L"NvGraphics", RootP(L"NVIDIA Graphics", L"NvGraphics.exe"));
  st.modules.overlay = ProcessModule(OscImage(), OscExePath());
  st.modules.node_api = ProcessModule(
      kWebHelper, RootP(L"Overlay On-Screen Control\\NEXT WBHelper",
                       L"NEXT WBHelper.exe"));
  st.modules.container.installed = launcherutil::FileExists(
      RootP(L"NEXT Container", L"NEXT Container.exe"));
  st.modules.container.running = st.container;
  st.modules.adapter = ProcessModule(
      L"OSC Adapter",
      RootP(L"NEXT Adapter", L"OSC Adapter.exe"));
  const LauncherModuleState adapter_x86 = ProcessModule(
      L"OSC Adapter",
      RootP(L"NEXT Adapter\\x86", L"OSC Adapter.exe"));
  st.modules.adapter.installed =
      st.modules.adapter.installed || adapter_x86.installed;
  st.modules.adapter.running =
      st.modules.adapter.running || adapter_x86.running;
  st.modules.hook = InstalledModule(launcherutil::FileExists(
      RootP(L"NEXT Adapter", L"OSC Adapter Hook.dll")) ||
      launcherutil::FileExists(
          RootP(L"NEXT Adapter\\x86", L"OSC Adapter Hook.dll")));
  st.modules.ansel = InstalledModule(launcherutil::FileExists(
      RootP(L"NEXT Adapter", L"Ansel Adapter.dll")));
  st.modules.helper = ProcessModule(
      L"NEXT SPHelper", RootP(L"NEXT Container", L"NEXT SPHelper.exe"));
  st.modules.ffmpeg = InstalledModule(launcherutil::FileExists(
      RootP(L"NVIDIA Capture\\FFmpeg", L"ffmpeg.exe")) &&
      launcherutil::FileExists(
          RootP(L"NVIDIA Capture\\FFmpeg", L"ffprobe.exe")));
  st.modules.config = InstalledModule(
      launcherutil::FileExists(launcherutil::ConfigPath()));
  return st;
}

void LauncherSupervisor::Start(bool supervise, PushFn push) {
  supervise_ = supervise;
  push_ = push;
  stop_ = 0;
  if (supervise_) StartBaseChain();
  // Engine mode persisted as CEF: bring the genuine chain up at boot too
  // (the engine chain otherwise starts only on the mode toggle).
  if (supervise_ &&
      launcherutil::ReadConfigBool(L"OSC", L"Enabled", false)) {
    StartEngineOverlayChainAsync();
  }
  poll_thread_ = CreateThread(NULL, 0, PollTramp, this, 0, NULL);
}

void LauncherSupervisor::Stop() {
  InterlockedExchange(&stop_, 1);
  if (poll_thread_) {
    WaitForSingleObject(poll_thread_, 2500);
    CloseHandle(poll_thread_);
    poll_thread_ = NULL;
  }
  if (chain_thread_) {
    // The chain thread is bounded by the :59001 wait (<=10s); detach-safe.
    CloseHandle(chain_thread_);
    chain_thread_ = NULL;
  }
}

unsigned long LauncherSupervisor::PollTramp(void* self) {
  static_cast<LauncherSupervisor*>(self)->PollLoop();
  return 0;
}

unsigned long LauncherSupervisor::ChainTramp(void* self) {
  static_cast<LauncherSupervisor*>(self)->StartEngineOverlayChain();
  return 0;
}

void LauncherSupervisor::PollLoop() {
  // 1s tick = Main.vb IF_APP.Interval. First snapshot goes out immediately
  // so the page paints real state without a startup blink.
  int tick = 0;
  while (!stop_) {
    LauncherState st = Snapshot();
    std::string json = st.ToJson();
    if (json != last_pushed_ && push_) {
      last_pushed_ = json;
      push_(json);
    }
    // Slow lane housekeeping (every 5s): keep the per-user chain owner alive.
    if (supervise_ && (++tick % 5) == 0) {
      if (!launcherutil::ProcessRunningFromPath(kContainerUser,
                                                ContainerUserExePath())) {
        LogLine("NEXT Container User lost - restarting");
        StartIfMissing(kContainerUser, ContainerUserExePath());
      }
    }
    for (int i = 0; i < 10 && !stop_; ++i) Sleep(100);
  }
}

void LauncherSupervisor::StartBaseChain() {
  // NEXT Container User runs in this desktop session and owns the managed
  // helper/presenter. The NEXT Container service is installed separately and
  // exits at once without --service, so it is never started from here.
  StartIfMissing(kContainerUser, ContainerUserExePath());
}

void LauncherSupervisor::StartEngineOverlayChain() {
  const auto should_run_cef = []() {
    return launcherutil::ReadConfigBool(L"OSC", L"Enabled", false);
  };
  // A background chain can outlive a power/mode toggle. Abort stale starts.
  if (!should_run_cef() || stop_) return;
  LogLine("engine overlay chain: begin");
  // NEXT Container User is the sole owner of the Node API helper and CEF host.
  StartIfMissing(kContainerUser, ContainerUserExePath());
  if (!launcherutil::WaitForTcpPort(59011, 15000)) {
    LogLine("NEXT Container API backend did not become ready on port 59011");
    return;
  }
  if (!should_run_cef() || stop_) return;
  if (!launcherutil::WaitForTcpPort(59013, 15000)) {
    LogLine("NEXT Container CEF host did not become ready on port 59013");
    return;
  }
  if (!should_run_cef() || stop_) return;
  LogLine("NEXT Container-managed API and CEF host ready (presenter remains hidden)");
  LogLine("engine overlay chain: done");
}

void LauncherSupervisor::StartEngineOverlayChainAsync() {
  if (chain_thread_) {
    if (WaitForSingleObject(chain_thread_, 0) == WAIT_OBJECT_0) {
      CloseHandle(chain_thread_);
      chain_thread_ = NULL;
    } else {
      LogLine("engine overlay chain already running");
      return;
    }
  }
  chain_thread_ = CreateThread(NULL, 0, ChainTramp, this, 0, NULL);
  // The thread self-terminates after the chain; the handle is reaped in
  // Stop() or on the next chain request once done.
  if (WaitForSingleObject(chain_thread_, 0) == WAIT_OBJECT_0) {
    CloseHandle(chain_thread_);
    chain_thread_ = NULL;
  }
}

void LauncherSupervisor::StopCefOverlay() {
  if (stop_ || launcherutil::ReadConfigBool(L"OSC", L"Enabled", false))
    return;
  // Container relays intent to the Node backend. Closing input must not
  // hide, stop, or restart the OSC presenter.
  if (!overlay_control::Send("overlay.close")) {
    LogLine("Container did not acknowledge Overlay close");
  }
}

bool LauncherSupervisor::SendOpenOverlay() {
  if (stop_ || !launcherutil::ReadConfigBool(L"OSC", L"Enabled", false)) {
    LogLine("OPEN OVERLAY rejected: system disabled or stopping");
    return false;
  }
  // Do not send directly to the presenter or fall back to /show.
  // Receive phase only: acknowledgement means accepted, not displayed.
  return overlay_control::Send("overlay.open");
}


void LauncherSupervisor::InstallerExit() {
  // A failed config write must not trigger a kill pass: the supervisor would
  // see power still enabled and could respawn the child service family.
  if (!launcherutil::WriteConfigBool(L"OSC", L"Enabled", false)) {
    LogLine("installer exit aborted: could not persist overlay disabled");
    return;
  }
  std::size_t count = 0;
  const auto* owned = launcher_shutdown::OwnedExecutables(&count);
  for (std::size_t i = 0; i < count; ++i) {
    launcherutil::StopOwnedProcessFromPath(
        owned[i].image_name, RootP(L"", owned[i].relative_path));
  }
  LogLine("installer exit finished: exact-path graceful/forced stop pass");
}
