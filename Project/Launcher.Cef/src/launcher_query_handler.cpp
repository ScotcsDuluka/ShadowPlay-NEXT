// launcher_query_handler.cpp - see launcher_query_handler.h.
#include "launcher_query_handler.h"

#include <shellapi.h>

#include <sstream>
#include <thread>

#include "include/cef_browser.h"
#include "include/cef_frame.h"
#include "include/cef_task.h"

#include "launcher_json.h"
#include "launcher_main.h"
#include "launcher_module_actions.h"
#include "launcher_supervisor.h"
#include "launcher_util.h"
#include "launcher_win.h"

namespace {

volatile LONG g_exit_all_started = 0;

// Launcher and OSC share an explicit locale list: only the bundled OSC
// dictionaries. Never accept a caller-controlled path. The two UIs do not
// share browser cookies/origins.
bool IsLauncherLanguageSupported(const std::string& language) {
  const size_t dash = language.find('-');
  if (dash != 2 || language.size() < 5 || language.size() > 6) return false;
  for (size_t i = 0; i < language.size(); ++i) {
    if (i == dash) continue;
    const char c = language[i];
    if (i < dash ? (c < 'a' || c > 'z') : (c < 'A' || c > 'Z'))
      return false;
  }
  const std::wstring osc_root = launcherutil::JoinPath(
      launcherutil::GetRootDir(),
      L"Overlay On-Screen Control\\OSC\\NEXT ShadowPlay\\osc");
  const std::wstring locale_path = launcherutil::JoinPath(
      launcherutil::JoinPath(osc_root, L"l10n"),
      launcherutil::Utf8ToWide(language + ".json"));
  const DWORD attrs = GetFileAttributesW(locale_path.c_str());
  return attrs != INVALID_FILE_ATTRIBUTES && !(attrs & FILE_ATTRIBUTE_DIRECTORY);
}

bool SaveLauncherLanguage(const std::string& language, bool* published) {
  *published = false;
  if (!IsLauncherLanguageSupported(language)) return false;
  if (launcherutil::ReadConfigString(L"Language", L"Locale") != language &&
      !launcherutil::WriteConfigString(L"Language", L"Locale", language))
    return false;
  // The OSC page reads the language state as /launcher-language.json. It is
  // user data in the roaming folder (it used to sit in the osc web root);
  // NodeAPI serves the file from there.
  const std::wstring roaming = launcherutil::GetRoamingDataDir();
  if (roaming.empty()) return true;
  const std::wstring target =
      launcherutil::JoinPath(roaming, L"launcher-language.json");
  launcherutil::EnsureParentDir(target);
  const std::wstring temp = target + L"." + std::to_wstring(GetCurrentProcessId()) + L".tmp";
  const std::string json = "{\"language\":\"" + language + "\"}\n";
  HANDLE file = CreateFileW(temp.c_str(), GENERIC_WRITE, 0, NULL,
                            CREATE_ALWAYS, FILE_ATTRIBUTE_NORMAL, NULL);
  if (file == INVALID_HANDLE_VALUE) return true;
  DWORD written = 0;
  const bool ok = WriteFile(file, json.data(),
                            static_cast<DWORD>(json.size()), &written, NULL) != 0 &&
                  written == json.size() && FlushFileBuffers(file) != 0;
  CloseHandle(file);
  if (!ok || !MoveFileExW(temp.c_str(), target.c_str(),
                           MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH)) {
    DeleteFileW(temp.c_str());
    return true;
  }
  *published = true;
  return true;
}


// EXIT ALL runs the process shutdown in a worker and posts the final window
// close back to CEF's UI thread after the owned processes have been handled.
class QueryHandlerUiTask : public CefTask {
 public:
  explicit QueryHandlerUiTask(void (*callback)()) : callback_(callback) {}
  void Execute() override {
    if (callback_) callback_();
  }

 private:
  void (*callback_)();
  IMPLEMENT_REFCOUNTING(QueryHandlerUiTask);
};

void RespondOk(CefRefPtr<CefMessageRouterBrowserSide::Callback> callback,
               const std::string& response) {
  callback->Success(response);
}

void RespondFail(CefRefPtr<CefMessageRouterBrowserSide::Callback> callback,
                 int code, const std::string& message) {
  callback->Failure(code, message);
}

}  // namespace

LauncherQueryHandler::LauncherQueryHandler(HWND host_wnd)
    : host_wnd_(host_wnd) {}

LauncherQueryHandler::~LauncherQueryHandler() {}

void LauncherQueryHandler::FireInitialPush() {
  if (initial_push_cb_ && supervisor_) {
    initial_push_cb_(supervisor_->Snapshot().ToJson());
  }
}

bool LauncherQueryHandler::OnQuery(CefRefPtr<CefBrowser> browser,
                                   CefRefPtr<CefFrame> frame, int64 query_id,
                                   const CefString& request, bool persistent,
                                   CefRefPtr<Callback> callback) {
  // Privileged CEF bridge is usable ONLY from our own ephemeral loopback
  // static page. --url testing overrides and child/remote frames are untrusted.
  const auto* launch = GetLaunchParams();
  const std::string frame_url = frame ? frame->GetURL().ToString() : "";
  if (!frame || !frame->IsMain() || !launch ||
      frame_url != launch->trusted_url) {
    RespondFail(callback, -4, "untrusted launcher page");
    return true;
  }
  const std::string request_str = request.ToString();

  // Malformed-request ladder — parity with ShareQueryHandler::OnQuery.
  launcherjson::JVal req;
  if (!launcherjson::Parse(request_str, &req)) {
    RespondFail(callback, -3, "bad request json");
    return true;
  }
  if (req.type != launcherjson::JVal::kObj) {
    RespondFail(callback, -3, "request not object");
    return true;
  }
  const std::string cmd = launcherjson::GetStr(req, "command");
  if (cmd.empty()) {
    RespondFail(callback, -3, "no command");
    return true;
  }

  if (cmd == "LAUNCHER_IMPORT_BACKGROUND") {
    std::wstring image_path;
    const auto selected = launchermodules::PickBackground(host_wnd_, &image_path);
    if (!selected.ok) {
      RespondOk(callback, selected.cancelled
          ? "{\"ok\":false,\"cancelled\":true}"
          : "{\"ok\":false,\"error\":\"background selection failed\"}");
      return true;
    }
    std::thread([callback, image_path]() {
      const auto result = launchermodules::RunInstalledScript(
          L"import-background.ps1", L"-ImageFile", image_path);
      launcherutil::LogLine(std::string("background import ") +
          (result.ok ? "success" : result.message));
      RespondOk(callback, result.ok ? "{\"ok\":true}"
                                    : "{\"ok\":false,\"error\":\"background import failed\"}");
    }).detach();
    return true;
  }

  if (cmd == "LAUNCHER_INSTALL_APPEARANCE") {
    std::wstring file;
    const auto selection = launchermodules::PickPackage(host_wnd_, &file);
    if (!selection.ok) {
      RespondOk(callback, selection.cancelled
          ? "{\"ok\":false,\"cancelled\":true}"
          : "{\"ok\":false,\"error\":\"file selection failed\"}");
      return true;
    }
    std::thread([callback, file]() {
      const auto result = launchermodules::RunInstalledScript(
          L"install-appearance-module.ps1", L"-Package", file);
      launcherutil::LogLine(std::string("appearance install ") +
          (result.ok ? "success" : result.message));
      RespondOk(callback, result.ok ? "{\"ok\":true}"
                                    : "{\"ok\":false,\"error\":\"package installation failed\"}");
    }).detach();
    return true;
  }

  if (cmd == "LAUNCHER_UNINSTALL_APPEARANCE") {
    const std::string id = launcherjson::GetStr(req, "id");
    if (!launchermodules::ValidModuleId(id)) {
      RespondFail(callback, -3, "invalid appearance module id");
      return true;
    }
    std::thread([callback, id]() {
      const auto result = launchermodules::RunInstalledScript(
          L"uninstall-appearance-module.ps1", L"-Id",
          launcherutil::Utf8ToWide(id));
      launcherutil::LogLine(std::string("appearance remove ") +
          (result.ok ? "success" : result.message));
      RespondOk(callback, result.ok ? "{\"ok\":true}"
                                    : "{\"ok\":false,\"error\":\"module removal failed\"}");
    }).detach();
    return true;
  }

  if (cmd == "LAUNCHER_GET_LANGUAGE") {
    const auto lang = launcherutil::ReadConfigString(L"Language", L"Locale");
    RespondOk(callback, IsLauncherLanguageSupported(lang)
        ? "{\"language\":\"" + lang + "\"}" : "{\"language\":null}");
    return true;
  }

  if (cmd == "LAUNCHER_SET_LANGUAGE") {
    const std::string lang = launcherjson::GetStr(req, "language");
    bool published = false;
    const bool ok = SaveLauncherLanguage(lang, &published);
    RespondOk(callback, ok ? (published ? "{\"ok\":true,\"published\":true}"
                                        : "{\"ok\":true,\"published\":false}")
                           : "{\"ok\":false}");
    return true;
  }

  if (cmd == "LAUNCHER_GET_STATE") {
    // Snapshot performs process and loopback-port probes. Keep that work off
    // the CEF UI thread so a slow Windows process/socket query cannot stall
    // painting or input.
    LauncherSupervisor* supervisor = supervisor_;
    std::thread([supervisor, callback]() {
      RespondOk(callback, supervisor ? supervisor->Snapshot().ToJson()
                                     : std::string("{}"));
    }).detach();
    return true;
  }

  if (cmd == "LAUNCHER_SET_OVERLAY_UI") {
    const auto value = launcherjson::GetStr(req, "value");
    const bool ok = (value == "legacy" || value == "next") &&
        !launcherutil::ReadConfigBool(L"OSC", L"Enabled", true) &&
        launcherutil::WriteConfigString(L"Overlay", L"OverlayUi", value);
    RespondOk(callback, ok ? "{\"ok\":true}" : "{\"ok\":false}");
    return true;
  }
  if (cmd == "LAUNCHER_SET_OVERLAY") {
    // Power toggle for the complete selected overlay engine. The WinForm
    // hub or NEXT Container owns starting/stopping its engine's service family.
    const bool value = launcherjson::GetBool(req, "value");
    const bool ok = launcherutil::WriteConfigBool(
        L"OSC", L"Enabled", value);
    LauncherSupervisor* supervisor = supervisor_;
    if (ok && supervisor) {
      if (value) {
        supervisor->StartEngineOverlayChainAsync();
      } else {
        // A hung OSC HTTP handler must not block the CEF message loop.
        std::thread([supervisor]() { supervisor->StopCefOverlay(); }).detach();
      }
    }
    RespondOk(callback, ok ? "{\"ok\":true}" : "{\"ok\":false}");
    return true;
  }

  if (cmd == "LAUNCHER_OPEN_OVERLAY") {
    auto* supervisor = supervisor_;
    std::thread([supervisor, callback]() {
      const bool ok = supervisor && supervisor->SendOpenOverlay();
      RespondOk(callback, ok ? "{\"ok\":true}" : "{\"ok\":false}");
    }).detach();
    return true;
  }

  if (cmd == "LAUNCHER_OPEN_OBT3") {
    // Legacy OBT3 banner link (Main.vb OBT3_Click).
    HINSTANCE r = ShellExecuteW(NULL, L"open",
                                L"https://scotcsduluka.github.io/"
                                L"NVIDIA-Shadowplay/obt3.html",
                                NULL, NULL, SW_SHOWNORMAL);
    RespondOk(callback, reinterpret_cast<INT_PTR>(r) > 32 ? "{\"ok\":true}"
                                                          : "{\"ok\":false}");
    return true;
  }

  if (cmd == "LAUNCHER_OPEN_ACCOUNT_PORTAL") {
    // Credentials and sessions stay in the HTTPS browser account portal.
    // Never pass passwords/tokens through the old CEF 73 native bridge.
    // The destination is fixed, not supplied by an untrusted JS request.
    HINSTANCE r = ShellExecuteW(NULL, L"open",
                                L"https://aorus-desktop.taile6314b.ts.net/portal",
                                NULL, NULL, SW_SHOWNORMAL);
    RespondOk(callback, reinterpret_cast<INT_PTR>(r) > 32 ? "{\"ok\":true}"
                                                          : "{\"ok\":false}");
    return true;
  }

  if (cmd == "LAUNCHER_DRAG") {
    launcherwin::BeginWindowDrag(host_wnd_);
    RespondOk(callback, "{\"ok\":true}");
    return true;
  }

  if (cmd == "LAUNCHER_MINIMIZE") {
    launcherwin::Minimize(host_wnd_);
    RespondOk(callback, "{\"ok\":true}");
    return true;
  }

  if (cmd == "LAUNCHER_CLOSE") {
    // Plain close: processes keep running (Main.vb RadioButton1 contract).
    RespondOk(callback, "{\"ok\":true}");
    if (request_close_cb_) request_close_cb_();
    return true;
  }

  if (cmd == "LAUNCHER_EXIT_ALL") {
    // The browser can still receive input while cleanup runs; only start one
    // shutdown worker so repeated clicks cannot race multiple kill passes.
    if (InterlockedCompareExchange(&g_exit_all_started, 1, 0) != 0) {
      RespondOk(callback, "{\"ok\":true}");
      return true;
    }
    // Installer-mode exit: do process/file I/O away from the CEF UI thread,
    // then post the close back to CEF after cleanup has actually finished.
    LauncherSupervisor* supervisor = supervisor_;
    void (*close_callback)() = request_close_cb_;
    RespondOk(callback, "{\"ok\":true}");
    if (supervisor) {
      std::thread([supervisor, close_callback]() {
        // Stop the poll/watch thread first so it cannot respawn NEXT Container
        // while InstallerExit is shutting down the owned process family.
        supervisor->Stop();
        supervisor->InstallerExit();
        if (close_callback) {
          CefPostTask(TID_UI, new QueryHandlerUiTask(close_callback));
        }
      }).detach();
    } else if (close_callback) {
      close_callback();
    }
    return true;
  }

  RespondFail(callback, -1, "unknown command: " + cmd);
  return true;
}
