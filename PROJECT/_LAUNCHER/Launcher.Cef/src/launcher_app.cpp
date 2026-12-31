// launcher_app.cpp - see launcher_app.h.
#include "launcher_app.h"

#include "include/cef_app.h"
#include "include/cef_browser.h"
#include "include/cef_command_line.h"
#include "include/cef_frame.h"
#include "include/cef_v8.h"
#include "include/wrapper/cef_helpers.h"

#include "launcher_client.h"
#include "launcher_main.h"
#include "launcher_script.h"
#include "launcher_supervisor.h"
#include "launcher_util.h"
#include "launcher_win.h"

LauncherApp::LauncherApp() {
  // The production page contract (osc vendor.js crimson.cefService) calls
  // window.cefQuery / window.cefQueryCancel — the router defaults. Set
  // explicitly so the contract is visible in source.
  router_config_.js_query_function = "cefQuery";
  router_config_.js_cancel_function = "cefQueryCancel";
}

void LauncherApp::OnBeforeCommandLineProcessing(
    const CefString& browser_type, CefRefPtr<CefCommandLine> command_line) {
  if (!GetLaunchParams()->gpu_accel) {
    command_line->AppendSwitch("disable-gpu");
    launcherutil::LogLine("nv-gpu-accel=false -> --disable-gpu");
  }
}

void LauncherApp::OnContextInitialized() {
  CEF_REQUIRE_UI_THREAD();

  LauncherLaunchParams* params = GetLaunchParams();

  HWND hwnd = launcherwin::CreateLauncherWindow(
      GetModuleHandleW(NULL), params->show_window, params->width,
      params->height, L"NEXT Launcher", params->native_frame, params->isolated_preview);
  if (!hwnd) {
    // Parenting the browser to a NULL HWND used to leave an invisible,
    // unmanaged browser and a message loop that ran forever (no window,
    // no exit). Fail fast instead: log the true cause and let the
    // freshly-posted quit end the loop started by CefInitialize.
    launcherutil::LogLine(
        "CreateLauncherWindow failed - skipping CreateBrowser, quitting");
    CefQuitMessageLoop();
    return;
  }
  launcherwin::SetCloseRequestCallback([]() {
    if (LauncherClient::active_client_) {
      LauncherClient::active_client_->RequestClose();
    }
  });

  CefRefPtr<LauncherClient> client = new LauncherClient(params, hwnd);
  client->query_handler()->SetSupervisor(LauncherSupervisor::Get());

  CefWindowInfo info;
  RECT client_rect = {};
  GetClientRect(hwnd, &client_rect);
  CefRect bounds(0, 0, client_rect.right, client_rect.bottom);
  info.SetAsChild(hwnd, bounds);
  info.runtime_style = CEF_RUNTIME_STYLE_ALLOY;
  CefBrowserSettings settings;
  if (!CefBrowserHost::CreateBrowser(info, client.get(), params->url, settings,
                                     nullptr, nullptr)) {
    launcherutil::LogLine("CreateBrowser failed");
    DestroyWindow(hwnd);
    CefQuitMessageLoop();
  }
}

void LauncherApp::OnWebKitInitialized() {
  CEF_REQUIRE_RENDERER_THREAD();
  renderer_router_ = CefMessageRouterRendererSide::Create(router_config_);
}

void LauncherApp::OnContextCreated(CefRefPtr<CefBrowser> browser,
                                   CefRefPtr<CefFrame> frame,
                                   CefRefPtr<CefV8Context> context) {
  CEF_REQUIRE_RENDERER_THREAD();
  if (renderer_router_.get()) {
    renderer_router_->OnContextCreated(browser, frame, context);
  }
  // Augmentation runs in every frame at context creation.
  frame->ExecuteJavaScript(LauncherAugmentationSource(),
                           "nvidia-launcher://augment", 0);
}

void LauncherApp::OnContextReleased(CefRefPtr<CefBrowser> browser,
                                    CefRefPtr<CefFrame> frame,
                                    CefRefPtr<CefV8Context> context) {
  CEF_REQUIRE_RENDERER_THREAD();
  if (renderer_router_.get()) {
    renderer_router_->OnContextReleased(browser, frame, context);
  }
}

bool LauncherApp::OnProcessMessageReceived(CefRefPtr<CefBrowser> browser,
                                           CefRefPtr<CefFrame> frame, CefProcessId source_process,
                                           CefRefPtr<CefProcessMessage> message) {
  CEF_REQUIRE_RENDERER_THREAD();
  if (renderer_router_.get()) {
    return renderer_router_->OnProcessMessageReceived(browser, frame, source_process,
                                                      message);
  }
  return false;
}
