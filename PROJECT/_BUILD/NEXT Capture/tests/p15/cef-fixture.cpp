// Isolated CEF128 OSR test browser for the P15 synthetic bridge. No NEXT host
// mutex, game renderer, capture API, production endpoint or user profile.
#include <windows.h>
#include <shellapi.h>
#include <filesystem>
#include <fstream>
#include <string>
#include <regex>
#include <chrono>
#include "include/cef_app.h"
#include "include/cef_browser.h"
#include "include/cef_client.h"
#include "include/cef_render_handler.h"
#include "include/cef_request_handler.h"
#include "include/cef_resource_request_handler.h"
#include "include/cef_task.h"
#include "include/wrapper/cef_helpers.h"

namespace fs = std::filesystem;

class ClosePoll final : public CefTask {
public:
    ClosePoll(CefRefPtr<CefBrowser> b, fs::path root)
        : browser_(b), root_(std::move(root)), deadline_(std::chrono::steady_clock::now()+std::chrono::seconds(60)) {}
    void Execute() override {
        CEF_REQUIRE_UI_THREAD();
        if (!browser_ || !browser_->IsValid()) return;
        if (fs::exists(root_/"close.flag") || std::chrono::steady_clock::now() >= deadline_) {
            browser_->GetHost()->CloseBrowser(true);
            browser_ = nullptr;
            return;
        }
        CefPostDelayedTask(TID_UI, this, 250);
    }
private:
    CefRefPtr<CefBrowser> browser_;
    fs::path root_;
    std::chrono::steady_clock::time_point deadline_;
    IMPLEMENT_REFCOUNTING(ClosePoll);
};

class Client final : public CefClient, public CefRenderHandler, public CefLifeSpanHandler,
                     public CefRequestHandler, public CefResourceRequestHandler {
public:
    Client(std::string origin, fs::path root) : origin_(std::move(origin)), root_(std::move(root)) {}
    CefRefPtr<CefRenderHandler> GetRenderHandler() override { return this; }
    CefRefPtr<CefLifeSpanHandler> GetLifeSpanHandler() override { return this; }
    CefRefPtr<CefRequestHandler> GetRequestHandler() override { return this; }
    void GetViewRect(CefRefPtr<CefBrowser>, CefRect& rect) override { rect = CefRect(0,0,1280,720); }
    void OnPaint(CefRefPtr<CefBrowser>, PaintElementType type, const RectList&, const void*, int w, int h) override {
        if (type == PET_VIEW && w > 0 && h > 0 && !painted_) {
            painted_ = true;
            std::ofstream(root_/"paint.txt") << w << "x" << h << "\n";
        }
    }
    void OnAfterCreated(CefRefPtr<CefBrowser> browser) override {
        CefPostDelayedTask(TID_UI, new ClosePoll(browser, root_), 250);
    }
    void OnBeforeClose(CefRefPtr<CefBrowser>) override { CefQuitMessageLoop(); }
    bool OnBeforeBrowse(CefRefPtr<CefBrowser>, CefRefPtr<CefFrame>, CefRefPtr<CefRequest> r, bool, bool) override {
        return !Allowed(r->GetURL().ToString());
    }
    CefRefPtr<CefResourceRequestHandler> GetResourceRequestHandler(CefRefPtr<CefBrowser>, CefRefPtr<CefFrame>,
        CefRefPtr<CefRequest>, bool, bool, const CefString&, bool&) override { return this; }
    ReturnValue OnBeforeResourceLoad(CefRefPtr<CefBrowser>, CefRefPtr<CefFrame>, CefRefPtr<CefRequest> r,
        CefRefPtr<CefCallback>) override { return Allowed(r->GetURL().ToString()) ? RV_CONTINUE : RV_CANCEL; }
private:
    bool Allowed(const std::string& url) const {
        // A slash must follow the exact test origin; never match a host suffix.
        return url.rfind(origin_ + "/", 0) == 0 || url == "about:blank" ||
               url.rfind("data:",0)==0 || url.rfind("blob:"+origin_+"/",0)==0;
    }
    std::string origin_;
    fs::path root_;
    bool painted_ = false;
    IMPLEMENT_REFCOUNTING(Client);
};

class App final : public CefApp, public CefBrowserProcessHandler {
public:
    App(std::string url, std::string origin, fs::path root)
        : url_(std::move(url)), origin_(std::move(origin)), root_(std::move(root)) {}
    CefRefPtr<CefBrowserProcessHandler> GetBrowserProcessHandler() override { return this; }
    void OnBeforeCommandLineProcessing(const CefString&, CefRefPtr<CefCommandLine> c) override {
        c->AppendSwitchWithValue("remote-debugging-address", "127.0.0.1");
        c->AppendSwitch("disable-background-networking");
        c->AppendSwitch("disable-component-update");
        c->AppendSwitch("disable-sync");
        c->AppendSwitch("disable-extensions");
    }
    void OnContextInitialized() override {
        CEF_REQUIRE_UI_THREAD();
        CefWindowInfo win; win.SetAsWindowless(nullptr);
        CefBrowserSettings settings; settings.windowless_frame_rate = 60;
        if (!CefBrowserHost::CreateBrowser(win, new Client(origin_,root_), url_, settings, nullptr, nullptr)) {
            std::ofstream(root_/"error.txt") << "CreateBrowser failed\n";
            CefQuitMessageLoop();
        }
    }
private:
    std::string url_, origin_;
    fs::path root_;
    IMPLEMENT_REFCOUNTING(App);
};

int WINAPI wWinMain(HINSTANCE instance, HINSTANCE, PWSTR, int) {
    CefMainArgs main_args(instance);
    // Child renderer/GPU/utility process is handled before parent-only argument validation.
    CefRefPtr<CefApp> child_app = new App("", "", fs::path());
    const int child = CefExecuteProcess(main_args, child_app, nullptr);
    if (child >= 0) return child;
    int argc = 0; LPWSTR* argv = CommandLineToArgvW(GetCommandLineW(), &argc);
    if (!argv || argc != 4) { if (argv) LocalFree(argv); return 2; }
    std::wstring url(argv[1]), port(argv[2]); fs::path root(argv[3]); LocalFree(argv);
    std::wsmatch match;
    if (!std::regex_match(url,match,std::wregex(L"(http://127\\.0\\.0\\.1:([0-9]{1,5}))/next-overlay/osc/")) ||
        !std::regex_match(port,std::wregex(L"[0-9]{1,5}")) || !root.is_absolute() || !fs::is_directory(root) ||
        !fs::is_regular_file(root/"p15-owned-test.marker")) return 3;
    const int helper_port=std::stoi(match[2]), debug_port=std::stoi(port);
    if (helper_port < 49152 || helper_port > 65535 || debug_port < 49152 || debug_port > 65535 ||
        helper_port==debug_port || (helper_port>=59012&&helper_port<=59015) || (debug_port>=59012&&debug_port<=59015)) return 4;
    CefRefPtr<App> app = new App(CefString(url).ToString(),CefString(match[1].str()).ToString(),root);
    CefSettings settings;
    settings.no_sandbox=true; // matches existing local Windows CEF SDK link; only test loopback is permitted.
    settings.windowless_rendering_enabled=true;
    settings.remote_debugging_port=debug_port;
    settings.log_severity=LOGSEVERITY_WARNING;
    CefString(&settings.log_file)=(root/"cef.log").wstring();
    CefString(&settings.root_cache_path)=(root/"profile").wstring();
    CefString(&settings.cache_path)=(root/"profile"/"cache").wstring();
    if(!CefInitialize(main_args,settings,app,nullptr)) return 5;
    CefRunMessageLoop();
    CefShutdown();
    return fs::exists(root/"paint.txt") ? 0 : 6;
}
