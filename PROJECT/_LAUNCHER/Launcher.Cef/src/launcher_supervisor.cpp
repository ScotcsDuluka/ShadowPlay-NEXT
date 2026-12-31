// launcher_supervisor.cpp - see launcher_supervisor.h.
#include "launcher_supervisor.h"

#include <stdio.h>

#include <windows.h>
#include <winsvc.h>
#include <vector>
#pragma comment(lib,"advapi32.lib")

#include "launcher_util.h"
#include "launcher_shutdown_policy.h"
#include "overlay_control_client.h"
#include "launcher_overlay_access_runtime.h"

using launcherutil::LogLine;

namespace {

// Process image names WITHOUT .exe — Process.GetProcessesByName parity.
// The desktop owner supervises the single CEF128 overlay chain.
const wchar_t* kContainerUser = L"NEXT Container User";
const wchar_t* kOverlayBackend = L"NEXT Backend";
const wchar_t* kOverlayHelper = L"NEXT Helper";
bool LegacyUi() { return launcherutil::ReadConfigString(L"Overlay",L"OverlayUi") == "legacy"; }
const wchar_t* OscImage() { return LegacyUi() ? L"NEXT OSC" : L"NEXT OSC128"; }
std::wstring RootP(const wchar_t* folder, const wchar_t* file);

bool BackendRunning() {
  if (LegacyUi()) return launcherutil::ProcessRunningFromPath(L"NEXT WBHelper",RootP(L"Overlay On-Screen Control\\NEXT WBHelper",L"NEXT WBHelper.exe")) && launcherutil::HttpGetLocal(59011,L"/Backend/v.1.0/health");
  // The independent Overlay Backend and Helper must both belong to this
  // product root and answer their own health endpoints.
  return launcherutil::ProcessRunningFromPath(
             kOverlayBackend,
             RootP(L"Overlay On-Screen Control\\OSC\\NEXT Overlay\\Backend\\NEXT Backend",
                   L"NEXT Backend.exe")) &&
         launcherutil::ProcessRunningFromPath(
             kOverlayHelper,
             RootP(L"Overlay On-Screen Control\\OSC\\NEXT Overlay\\NEXT Helper",
                   L"NEXT Helper.exe")) &&
         launcherutil::HttpGetLocal(59015, L"/health") &&
         launcherutil::HttpGetLocal(59014, L"/health");
}

std::wstring OscExePath() {
  if (LegacyUi()) return RootP(L"Overlay On-Screen Control\\NEXT OSC73", L"NEXT OSC.exe");
  return RootP(L"Overlay On-Screen Control\\NEXT OSC128", L"NEXT OSC128.exe");
}

std::wstring ContainerUserExePath() {
  return RootP(L"NEXT Container", L"NEXT Container User.exe");
}

// Read-only SCM gate: do not start a desktop chain against a foreign,
 // unavailable or previous-package service while installer/UAC is pending.
bool CurrentContainerServiceReady() {
  SC_HANDLE scm=OpenSCManagerW(nullptr,nullptr,SC_MANAGER_CONNECT);
  if(!scm)return false;
  SC_HANDLE svc=OpenServiceW(scm,L"NEXT Container",SERVICE_QUERY_CONFIG|SERVICE_QUERY_STATUS);
  if(!svc){CloseServiceHandle(scm);return false;}
  SERVICE_STATUS status={}; DWORD needed=0;
  QueryServiceConfigW(svc,nullptr,0,&needed);
  bool ready=false;
  if(needed>=sizeof(QUERY_SERVICE_CONFIGW)&&needed<=128*1024){
    std::vector<BYTE> bytes(needed);
    auto* q=reinterpret_cast<QUERY_SERVICE_CONFIGW*>(bytes.data());
    const std::wstring expected=L"\""+RootP(L"NEXT Container",L"NEXT Container.exe")+L"\" --service";
    ready=QueryServiceConfigW(svc,q,needed,&needed)&&QueryServiceStatus(svc,&status)&&
      q->dwServiceType==SERVICE_WIN32_OWN_PROCESS&&status.dwCurrentState==SERVICE_RUNNING&&
      q->lpBinaryPathName&&_wcsicmp(q->lpBinaryPathName,expected.c_str())==0&&
      q->lpServiceStartName&&_wcsicmp(q->lpServiceStartName,L"NT AUTHORITY\\LocalService")==0;
  }
  CloseServiceHandle(svc);CloseServiceHandle(scm);return ready;
}
bool OscRunning() {
  // CBT1 uses :59013 as a control listener, not a static HTTP site.
  // A 404 at "/" is expected; exact process plus an open listener is liveness.
  return launcherutil::ProcessRunningFromPath(OscImage(), OscExePath()) &&
         launcherutil::IsTcpPortOpen(59013);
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
  o += ",\"overlayUi\":\"" + std::string(LegacyUi() ? "legacy" : "next") + "\"";
  o += ",\"overlayEnabled\":" + std::string(overlay_enabled ? "true" : "false");
  o += ",\"engineOverlay\":" + std::string(engine_overlay ? "true" : "false");
  o += ",\"modules\":{\"Capture\":" + ModuleJson(modules.capture);
  o += ",\"Graphics\":" + ModuleJson(modules.graphics);
  o += ",\"Overlay\":" + ModuleJson(modules.overlay);
  o += ",\"NodeApi\":" + ModuleJson(modules.node_api); // compatibility key: actual NEXT Backend
  o += ",\"OverlayHelper\":" + ModuleJson(modules.overlay_helper);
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
  st.nv_api = st.web_helper;
  st.shadowplay = st.overlay_enabled && st.cef_overlay;
  st.overlay_ready = st.overlay_enabled && st.web_helper && st.cef_overlay;
  // No separate notifier executable exists in the CEF128 lane.
  st.notifier = false;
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
  st.modules.node_api = LegacyUi() ? ProcessModule(L"NEXT WBHelper",RootP(L"Overlay On-Screen Control\\NEXT WBHelper",L"NEXT WBHelper.exe")) : ProcessModule(kOverlayBackend, RootP(L"Overlay On-Screen Control\\OSC\\NEXT Overlay\\Backend\\NEXT Backend", L"NEXT Backend.exe"));
  st.modules.overlay_helper = ProcessModule(kOverlayHelper, RootP(L"Overlay On-Screen Control\\OSC\\NEXT Overlay\\NEXT Helper", L"NEXT Helper.exe"));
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
      if (CurrentContainerServiceReady() && !launcherutil::ProcessRunningFromPath(kContainerUser,
                                                ContainerUserExePath())) {
        LogLine("NEXT Container User lost - restarting");
        StartIfMissing(kContainerUser, ContainerUserExePath());
      }
    }
    for (int i = 0; i < 10 && !stop_; ++i) Sleep(100);
  }
}

void LauncherSupervisor::StartBaseChain() {
  // Installer validates the package, owns all SCM/task changes, and requests
  // normal Windows approval only if necessary. A healthy installation is quiet.
  launcherutil::StartProcess(RootP(L"NEXT Container",L"NEXT Container.exe"),L"--auto-setup");
  if(CurrentContainerServiceReady())StartIfMissing(kContainerUser,ContainerUserExePath());
}
void LauncherSupervisor::StartEngineOverlayChain() {
  const auto should_run_cef = []() {
    return launcherutil::ReadConfigBool(L"OSC", L"Enabled", false);
  };
  // A background chain can outlive a power/mode toggle. Abort stale starts.
  if (!should_run_cef() || stop_ || launchoverlay::ReadOverlayAccess()!=launchoverlay::OverlayAccess::Product) return;
  LogLine("engine overlay chain: begin");
  // NEXT Container User owns the independent Overlay Backend and CEF host.
  if(!CurrentContainerServiceReady()){LogLine("NEXT Container service setup pending or unavailable");return;}
  StartIfMissing(kContainerUser, ContainerUserExePath());
  if (!launcherutil::WaitForTcpPort(LegacyUi() ? 59011 : 59015, 15000)) {
    LogLine("NEXT Overlay Backend did not become ready on port 59015");
    return;
  }
  if (!should_run_cef() || stop_) return;
  if (!launcherutil::WaitForTcpPort(59013, 15000)) {
    LogLine("NEXT Container CEF host did not become ready on port 59013");
    return;
  }
  if (!should_run_cef() || stop_) return;
  LogLine("NEXT Overlay Backend and CEF host ready (presenter remains hidden)");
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
  if (stop_ || !launcherutil::ReadConfigBool(L"OSC", L"Enabled", false) || launchoverlay::ReadOverlayAccess()!=launchoverlay::OverlayAccess::Product) {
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
