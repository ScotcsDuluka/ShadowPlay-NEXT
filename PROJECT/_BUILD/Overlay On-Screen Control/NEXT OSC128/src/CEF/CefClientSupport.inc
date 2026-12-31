class OscDevToolsClient : public CefClient,
                          public CefLifeSpanHandler {
public:
    CefRefPtr<CefLifeSpanHandler> GetLifeSpanHandler() override { return this; }
    void OnBeforeClose(CefRefPtr<CefBrowser>) override {
        g_devtools_open = false;
        g_devtools_close_grace_until = GetTickCount64() + 10000;
        Log("[devtools] window closed");
    }
    IMPLEMENT_REFCOUNTING(OscDevToolsClient);
};

static void OpenDevTools(CefRefPtr<CefBrowser> browser);

class OpenDevToolsTask : public CefTask {
public:
    explicit OpenDevToolsTask(CefRefPtr<CefBrowser> browser) : browser_(browser) {}
    void Execute() override { OpenDevTools(browser_); }
private:
    CefRefPtr<CefBrowser> browser_;
    IMPLEMENT_REFCOUNTING(OpenDevToolsTask);
};

static void OpenDevTools(CefRefPtr<CefBrowser> browser) {
    if (!browser) return;
    CefRefPtr<CefBrowserHost> host = browser->GetHost();
    g_devtools_open = true;
    if (g_hwnd) SetTimer(g_hwnd, 4, 500, nullptr);
    CefWindowInfo window_info;
    window_info.SetAsPopup(nullptr, "NEXT OSC DevTools");
    CefBrowserSettings settings;
    host->ShowDevTools(window_info, new OscDevToolsClient(),
        settings, CefPoint());
    Log(host->HasDevTools()
        ? "[devtools] shown from keyboard shortcut"
        : "[devtools] requested from keyboard shortcut");
}

// ================= client + OSR render handler =================
// ★ NEXT OSC128: UI ของ NVIDIA App ติดต่อ NVIDIA (remote config, telemetry, CDN) ตอนบูต
//   ไม่ให้คำขอใดออกนอก loopback — host-resolver-rules ตัดชื่อโดเมน ตัวนี้ตัดที่เหลือ
//   (IP ตรง, พอร์ตอื่น) ยกเว้น scheme ของ host เอง · OSC_OPENNET=1 ปิดกฎนี้ (ทดสอบเท่านั้น)
static bool OscUrlAllowed(const CefString& url) {
    std::string u = url.ToString();
    std::transform(u.begin(), u.end(), u.begin(), [](unsigned char c) { return (char)std::tolower(c); });
    static const bool openNet = [] {
        char v[4] = {0};
        return GetEnvironmentVariableA("OSC_OPENNET", v, 4) > 0 && v[0] == '1';
    }();
    if (openNet) return true;
    for (const char* p : {"http://localhost:", "http://127.0.0.1:", "https://nvfile/", "about:", "data:", "blob:"})
        if (u.compare(0, strlen(p), p) == 0) return true;
    Log("[net] blocked " + u.substr(0, 160));
    return false;
}

class LoopbackOnlyRequestHandler : public CefResourceRequestHandler {
public:
    ReturnValue OnBeforeResourceLoad(CefRefPtr<CefBrowser>, CefRefPtr<CefFrame>,
        CefRefPtr<CefRequest> request, CefRefPtr<CefCallback>) override {
        return OscUrlAllowed(request->GetURL()) ? RV_CONTINUE : RV_CANCEL;
    }
    IMPLEMENT_REFCOUNTING(LoopbackOnlyRequestHandler);
};

// ★ สร้าง browser หลัง init เสร็จสนิท (เรียกผ่าน CefPostDelayedTask)
static HCURSOR OscFallbackCursor(cef_cursor_type_t type) {
    LPCWSTR resource = IDC_ARROW;
    switch (type) {
    case CT_NONE: return nullptr;
    case CT_CROSS:
    case CT_CELL:
        resource = IDC_CROSS; break;
    case CT_HAND:
    case CT_GRAB:
    case CT_GRABBING:
    case CT_DND_LINK:
        resource = IDC_HAND; break;
    case CT_IBEAM:
    case CT_VERTICALTEXT:
        resource = IDC_IBEAM; break;
    case CT_WAIT:
        resource = IDC_WAIT; break;
    case CT_PROGRESS:
        resource = IDC_APPSTARTING; break;
    case CT_HELP:
        resource = IDC_HELP; break;
    case CT_EASTRESIZE:
    case CT_WESTRESIZE:
    case CT_EASTWESTRESIZE:
    case CT_COLUMNRESIZE:
        resource = IDC_SIZEWE; break;
    case CT_NORTHRESIZE:
    case CT_SOUTHRESIZE:
    case CT_NORTHSOUTHRESIZE:
    case CT_ROWRESIZE:
        resource = IDC_SIZENS; break;
    case CT_NORTHEASTRESIZE:
    case CT_SOUTHWESTRESIZE:
    case CT_NORTHEASTSOUTHWESTRESIZE:
        resource = IDC_SIZENESW; break;
    case CT_NORTHWESTRESIZE:
    case CT_SOUTHEASTRESIZE:
    case CT_NORTHWESTSOUTHEASTRESIZE:
        resource = IDC_SIZENWSE; break;
    case CT_MOVE:
    case CT_MIDDLEPANNING:
    case CT_EASTPANNING:
    case CT_NORTHPANNING:
    case CT_NORTHEASTPANNING:
    case CT_NORTHWESTPANNING:
    case CT_SOUTHPANNING:
    case CT_SOUTHEASTPANNING:
    case CT_SOUTHWESTPANNING:
    case CT_WESTPANNING:
    case CT_MIDDLE_PANNING_VERTICAL:
    case CT_MIDDLE_PANNING_HORIZONTAL:
    case CT_DND_MOVE:
        resource = IDC_SIZEALL; break;
    case CT_NODROP:
    case CT_NOTALLOWED:
    case CT_DND_NONE:
        resource = IDC_NO; break;
    case CT_ZOOMIN:
    case CT_ZOOMOUT:
        resource = IDC_HELP; break;
    case CT_POINTER:
    case CT_CONTEXTMENU:
    case CT_ALIAS:
    case CT_COPY:
    case CT_DND_COPY:
    case CT_CUSTOM:
    default:
        resource = IDC_ARROW; break;
    }
    return LoadCursorW(nullptr, resource);
}

static HCURSOR OscCurrentCursor() {
    if (g_cef_cursor_hidden.load(std::memory_order_acquire))
        return nullptr;
    HCURSOR cursor = g_cef_cursor.load(std::memory_order_acquire);
    return cursor ? cursor : LoadCursorW(nullptr, IDC_ARROW);
}

