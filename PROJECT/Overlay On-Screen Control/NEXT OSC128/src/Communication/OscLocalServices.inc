static HWND CreateClickThroughWindow(int width, int height) {
    WNDCLASSW wc{};
    wc.lpfnWndProc = DefWindowProcW;
    wc.hInstance = GetModuleHandleW(nullptr);
    wc.lpszClassName = L"DulukaOscClickThrough";
    if (!RegisterClassW(&wc) && GetLastError() != ERROR_CLASS_ALREADY_EXISTS) {
        Log("[click-through] RegisterClass FAILED err=" + std::to_string(GetLastError()));
        return nullptr;
    }

    const int window_width = NotificationSafeOverlayWidth(width);
    HWND hwnd = CreateWindowExW(
        WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_TOPMOST,
        wc.lpszClassName, L"NEXT OSC Click Through", WS_POPUP,
        0, 0, window_width, height, nullptr, nullptr, wc.hInstance, nullptr);
    if (!hwnd) {
        Log("[click-through] CreateWindowEx FAILED err=" + std::to_string(GetLastError()));
        return nullptr;
    }

    HDC mem = CreateCompatibleDC(nullptr);
    if (!mem) {
        Log("[click-through] CreateCompatibleDC FAILED err=" + std::to_string(GetLastError()));
        DestroyWindow(hwnd);
        return nullptr;
    }

    BITMAPINFO bi{};
    bi.bmiHeader.biSize = sizeof(BITMAPINFOHEADER);
    bi.bmiHeader.biWidth = window_width;
    bi.bmiHeader.biHeight = -height;
    bi.bmiHeader.biPlanes = 1;
    bi.bmiHeader.biBitCount = 32;
    bi.bmiHeader.biCompression = BI_RGB;
    void* pixels = nullptr;
    HBITMAP bitmap = CreateDIBSection(mem, &bi, DIB_RGB_COLORS, &pixels, nullptr, 0);
    if (!bitmap || !pixels) {
        DWORD error = GetLastError();
        if (bitmap) DeleteObject(bitmap);
        DeleteDC(mem);
        DestroyWindow(hwnd);
        Log("[click-through] CreateDIBSection FAILED err=" + std::to_string(error));
        return nullptr;
    }
    memset(pixels, 0, (size_t)window_width * height * 4);
    HGDIOBJ old = SelectObject(mem, bitmap);
    if (!old || old == HGDI_ERROR) {
        DWORD error = GetLastError();
        DeleteObject(bitmap);
        DeleteDC(mem);
        DestroyWindow(hwnd);
        Log("[click-through] SelectObject FAILED err=" + std::to_string(error));
        return nullptr;
    }

    POINT dst{ 0, 0 };
    POINT src{ 0, 0 };
    SIZE size{ window_width, height };
    BLENDFUNCTION blend{ AC_SRC_OVER, 0, 255, AC_SRC_ALPHA };
    BOOL updated = UpdateLayeredWindow(hwnd, nullptr, &dst, &size, mem, &src,
        0, &blend, ULW_ALPHA);
    DWORD error = updated ? ERROR_SUCCESS : GetLastError();
    SelectObject(mem, old);
    DeleteObject(bitmap);
    DeleteDC(mem);
    if (!updated) {
        DestroyWindow(hwnd);
        Log("[click-through] UpdateLayeredWindow FAILED err=" + std::to_string(error));
        return nullptr;
    }

    SetWindowPos(hwnd, HWND_TOPMOST, 0, 0, window_width, height,
        SWP_NOACTIVATE | SWP_SHOWWINDOW);
    Log("[click-through] transparent layered proxy ready");
    return hwnd;
}

// ================= page server :<page_port> (เสิร์ฟ osc\ แบบ Share แท้) =================
static void ServeClient(SOCKET c) {
    // รับหัว + body ให้ครบตาม Content-Length (query บางตัว payload หลัก KB)
    std::string req;
    char buf[4096];
    for (;;) {
        int n = recv(c, buf, sizeof(buf), 0);
        if (n <= 0) break;
        req.append(buf, (size_t)n);
        size_t hdrend = req.find("\r\n\r\n");
        if (hdrend == std::string::npos) { if (req.size() > 65536) break; continue; }
        size_t clen = 0;
        size_t cl = req.find("Content-Length:");
        if (cl == std::string::npos) cl = req.find("content-length:");
        if (cl != std::string::npos) clen = (size_t)atoll(req.c_str() + cl + 15);
        if (req.size() >= hdrend + 4 + clen) break;
        if (req.size() > 512 * 1024) break;   // กันล้น
    }
    if (req.empty()) { closesocket(c); return; }
    size_t sp1 = req.find(' '), sp2 = req.find(' ', sp1 + 1);
    if (sp1 == std::string::npos || sp2 == std::string::npos) { closesocket(c); return; }
    bool is_post = req.rfind("POST", 0) == 0;
    std::string path = req.substr(sp1 + 1, sp2 - sp1 - 1);
    size_t qm = path.find('?'); if (qm != std::string::npos) path = path.substr(0, qm);

    if (is_post && path == "/cefquery") {
        // ทางเข้า cefQuery ของ shim — body = request JSON ดิบ, header บอก persistent
        size_t hdrend = req.find("\r\n\r\n");
        std::string body = (hdrend != std::string::npos) ? req.substr(hdrend + 4) : "";
        bool persistent = req.find("X-OSC-PERSISTENT: 1") != std::string::npos;
        std::string resp;
        HandleOscQuery(body, persistent, [&resp](const std::string& r) { resp = r; });
        std::string out = "HTTP/1.1 200 OK\r\nAccess-Control-Allow-Origin: *\r\nConnection: close\r\n"
            "Content-Length: " + std::to_string(resp.size()) + "\r\n\r\n" + resp;
        send(c, out.c_str(), (int)out.size(), 0); closesocket(c);
        return;
    }

    if (path == "/close-event") {
        // long-poll: ค้างจนกว่า host จะยิง close event (หรือ timeout = ตอบ 204 ให้วนใหม่)
        DWORD w = g_close_event ? WaitForSingleObject(g_close_event, 25000) : WAIT_TIMEOUT;
        if (w == WAIT_OBJECT_0) {
            ResetEvent(g_close_event);
            const char* r = "HTTP/1.1 200 OK\r\nAccess-Control-Allow-Origin: *\r\nConnection: close\r\n"
                "Content-Length: 13\r\n\r\nclose message";
            send(c, r, (int)strlen(r), 0);
        } else {
            const char* r = "HTTP/1.1 204 No Content\r\nAccess-Control-Allow-Origin: *\r\nConnection: close\r\n"
                "Content-Length: 0\r\n\r\n";
            send(c, r, (int)strlen(r), 0);
        }
        closesocket(c);
        return;
    }

    if (path == "/toggle" || path == "/show" || path == "/hide") {
#ifdef SHADOWPLAY_CBT1
        const char* disabled = "HTTP/1.1 409 Conflict\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
        send(c, disabled, static_cast<int>(strlen(disabled)), 0); closesocket(c);
        return;
#endif
        // ★ [P1#1 Copilot] ส่ง intent เข้า UI thread เท่านั้น — สถานะ/JS/ขยายย่อ
        //   ตัดสินใจที่ WM_OSC_VIS handler (เจ้าของสถานะคนเดียว)
        //   repeats กันที่ helper ด้วย MOD_NOREPEAT (ไม่ใช้ time debounce แล้ว)
        int intent = (path == "/show") ? 1 : (path == "/hide") ? 0 : 2;
        // Wait for the HWND owner to apply the native state, instead of
        // reporting 200 before the message can even be posted.
        DWORD_PTR ignored = 0;
        const bool dispatched = g_hwnd &&
            SendMessageTimeoutW(g_hwnd, WM_OSC_VIS, intent, 1,
                SMTO_ABORTIFHUNG | SMTO_BLOCK, 1200, &ignored) != 0;
        const bool applied = dispatched &&
            (intent == 2 || g_ui_open_snapshot.load(std::memory_order_acquire) == (intent == 1));
        const char* r = applied
            ? "HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok"
            : "HTTP/1.1 503 Service Unavailable\r\nContent-Length: 0\r\n\r\n";
        send(c, r, (int)strlen(r), 0);
        closesocket(c);
        Log("[toggle] " + path + " intent=" + std::to_string(intent) +
            " applied=" + (applied ? "true" : "false"));
        return;
    }

    // NEXT Helper (:59014) is the only Overlay web server. The local host
    // listeners retain their native IPC/control endpoints, no legacy files.
    const char* missing = "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
    send(c, missing, static_cast<int>(strlen(missing)), 0);
    closesocket(c);
}

static DWORD WINAPI ServerThread(LPVOID) {
    WSADATA wd; WSAStartup(MAKEWORD(2, 2), &wd);
    SOCKET s = socket(AF_INET, SOCK_STREAM, 0);
    int one = 1; setsockopt(s, SOL_SOCKET, SO_REUSEADDR, (char*)&one, sizeof(one));
    sockaddr_in a{}; a.sin_family = AF_INET;
    a.sin_addr.s_addr = htonl(INADDR_LOOPBACK);
    a.sin_port = htons((u_short)g_cfg.page_port);
    if (bind(s, (sockaddr*)&a, sizeof(a)) != 0 || listen(s, 16) != 0) {
        Log("[pages] bind FAILED err=" + std::to_string(WSAGetLastError()));
        return 0;
    }
    Log("[pages] native OSC API listening at http://localhost:" + std::to_string(g_cfg.page_port));
    for (;;) {
        SOCKET c = accept(s, nullptr, nullptr);
        if (c == INVALID_SOCKET) continue;
        // ★ หนึ่ง connection ต่อ thread: /close-event เป็น long-poll 25 วิ
        //   ถ้า serve แบบ serial ใน accept loop ทุก resource (js/css/font) ต่อคิว
        //   หลังมัน = หน้าโหลดช้า/ฟอนต์ timeout (อาการที่เจอ)
        CloseHandle(CreateThread(nullptr, 0, [](LPVOID p) -> DWORD {
            SOCKET cs = (SOCKET)(intptr_t)p;
            ServeClient(cs);
            return 0;
        }, (LPVOID)(intptr_t)c, 0, nullptr));
    }
}

// แยก thread สำหรับ toggle (อีก port) — reuse ServeClient ผ่าน listener ที่สอง
static DWORD WINAPI ToggleListener(LPVOID) {
    SOCKET s = socket(AF_INET, SOCK_STREAM, 0);
    int one = 1; setsockopt(s, SOL_SOCKET, SO_REUSEADDR, (char*)&one, sizeof(one));
    sockaddr_in a{}; a.sin_family = AF_INET;
    a.sin_addr.s_addr = htonl(INADDR_LOOPBACK);
    a.sin_port = htons((u_short)g_cfg.toggle_port);
    if (bind(s, (sockaddr*)&a, sizeof(a)) != 0 || listen(s, 8) != 0) {
        Log("[toggle] bind FAILED err=" + std::to_string(WSAGetLastError()));
        return 0;
    }
    Log("[toggle] listening on 127.0.0.1:" + std::to_string(g_cfg.toggle_port));
    for (;;) {
        SOCKET c = accept(s, nullptr, nullptr);
        if (c == INVALID_SOCKET) continue;
        ServeClient(c);   // จัดการ /toggle|/show|/hide ให้
    }
}

// ================= app =================
