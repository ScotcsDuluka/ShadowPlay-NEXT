static std::wstring ReadImeCompositionString(HIMC context, DWORD index) {
    if (!context) return {};
    const LONG byteCount = ImmGetCompositionStringW(context, index, nullptr, 0);
    if (byteCount <= 0 || byteCount % static_cast<LONG>(sizeof(wchar_t)) != 0)
        return {};
    std::wstring value(static_cast<std::size_t>(byteCount / sizeof(wchar_t)), L'\0');
    const LONG copied = ImmGetCompositionStringW(
        context, index, value.data(), static_cast<DWORD>(byteCount));
    if (copied < 0) return {};
    value.resize(static_cast<std::size_t>(copied) / sizeof(wchar_t));
    return value;
}

static void ForwardImeComposition(HWND hwnd, CefRefPtr<CefBrowserHost> host,
    LPARAM flags) {
    if (!hwnd || !host) return;
    HIMC context = ImmGetContext(hwnd);
    if (!context) return;

    if (flags & GCS_RESULTSTR) {
        const std::wstring committed =
            ReadImeCompositionString(context, GCS_RESULTSTR);
        if (!committed.empty()) {
            host->ImeCommitText(
                CefString(committed), CefRange::InvalidRange(), -1);
            g_ime_result_committed = true;
        }
    }

    if (flags & GCS_COMPSTR) {
        const std::wstring composition =
            ReadImeCompositionString(context, GCS_COMPSTR);
        if (composition.empty()) {
            host->ImeCancelComposition();
        } else {
            std::vector<CefCompositionUnderline> underlines;
            CefCompositionUnderline underline{};
            underline.range = CefRange(
                0, static_cast<std::uint32_t>(composition.size()));
            underline.color = 0xFF000000u;
            underline.background_color = 0x00000000u;
            underline.thick = 1;
            underline.style = CEF_CUS_SOLID;
            underlines.push_back(underline);

            LONG cursor = ImmGetCompositionStringW(
                context, GCS_CURSORPOS, nullptr, 0);
            if (cursor < 0) cursor = static_cast<LONG>(composition.size());
            cursor = (std::min)(
                cursor, static_cast<LONG>(composition.size()));
            const CefRange selection(
                static_cast<std::uint32_t>(cursor),
                static_cast<std::uint32_t>(cursor));
            host->ImeSetComposition(
                CefString(composition), underlines,
                CefRange::InvalidRange(), selection);
        }
    }

    ImmReleaseContext(hwnd, context);
}

static void SetCefMouseButtonFlag(CefMouseEvent& event,
    osc::MouseButton button, bool pressed) {
    int flag = 0;
    switch (button) {
    case osc::MouseButton::Left: flag = EVENTFLAG_LEFT_MOUSE_BUTTON; break;
    case osc::MouseButton::Right: flag = EVENTFLAG_RIGHT_MOUSE_BUTTON; break;
    case osc::MouseButton::Middle: flag = EVENTFLAG_MIDDLE_MOUSE_BUTTON; break;
    }
    if (pressed) event.modifiers |= flag;
    else event.modifiers &= ~flag;
}

static void ApplyCefMouseFlags(CefMouseEvent& event, WPARAM flags) {
    event.modifiers &= ~(EVENTFLAG_LEFT_MOUSE_BUTTON |
        EVENTFLAG_RIGHT_MOUSE_BUTTON | EVENTFLAG_MIDDLE_MOUSE_BUTTON);
    if (flags & MK_LBUTTON) event.modifiers |= EVENTFLAG_LEFT_MOUSE_BUTTON;
    if (flags & MK_RBUTTON) event.modifiers |= EVENTFLAG_RIGHT_MOUSE_BUTTON;
    if (flags & MK_MBUTTON) event.modifiers |= EVENTFLAG_MIDDLE_MOUSE_BUTTON;
}

static CefMouseEvent MkMouse(LPARAM l, bool screenCoordinates = false,
    WPARAM mouseFlags = 0) {
    CefMouseEvent e{};
    POINT pt{ GET_X_LPARAM(l), GET_Y_LPARAM(l) };
    // WM_MOUSEWHEEL carries screen coordinates; ordinary client mouse messages do not.
    if (screenCoordinates && g_hwnd)
        ScreenToClient(g_hwnd, &pt);
    // พิกัดจอ → พิกัด view ผ่านตำแหน่ง/ขนาดภาพที่วางลงจอ (รองรับ crop กลางจอ)
    const int displayWidth = g_disp_w.load(std::memory_order_acquire);
    const int displayHeight = g_disp_h.load(std::memory_order_acquire);
    if (displayWidth > 0 && displayHeight > 0) {
        const int destinationX = g_dst_x.load(std::memory_order_relaxed);
        const int destinationY = g_dst_y.load(std::memory_order_relaxed);
        int x = (int)((LONGLONG)(pt.x - destinationX) * g_view_w / displayWidth);
        int y = (int)((LONGLONG)(pt.y - destinationY) * g_view_h / displayHeight);
        // Keep out-of-bounds coordinates while dragging outside the HWND.
        e.x = x;
        e.y = y;
    } else {
        e.x = pt.x; e.y = pt.y;
    }
    if (GetKeyState(VK_SHIFT) < 0)   e.modifiers |= EVENTFLAG_SHIFT_DOWN;
    if (GetKeyState(VK_CONTROL) < 0) e.modifiers |= EVENTFLAG_CONTROL_DOWN;
    if (GetKeyState(VK_MENU) < 0)    e.modifiers |= EVENTFLAG_ALT_DOWN;
    ApplyCefMouseFlags(e, mouseFlags);
    last_click_x = pt.x; last_click_y = pt.y;
    return e;
}

static void ReleaseDesktopPointerCapture(bool releaseNativeCapture) {
    const bool hadButtons = g_desktop_pointer.any();
    const auto released = g_desktop_pointer.releaseAll();
    if (hadButtons && g_browser) {
        auto host = g_browser->GetHost();
        auto event = MkMouse(MAKELPARAM(last_click_x, last_click_y));
        event.modifiers &= ~(EVENTFLAG_LEFT_MOUSE_BUTTON |
            EVENTFLAG_RIGHT_MOUSE_BUTTON | EVENTFLAG_MIDDLE_MOUSE_BUTTON);
        if (released[0] > 0)
            host->SendMouseClickEvent(event, MBT_LEFT, true, released[0]);
        if (released[1] > 0)
            host->SendMouseClickEvent(event, MBT_RIGHT, true, released[1]);
        if (released[2] > 0)
            host->SendMouseClickEvent(event, MBT_MIDDLE, true, released[2]);
    }
    if (hadButtons && releaseNativeCapture && g_hwnd && GetCapture() == g_hwnd)
        ReleaseCapture();
}

static auto DesktopCefButton(osc::MouseButton button) {
    switch (button) {
    case osc::MouseButton::Left: return MBT_LEFT;
    case osc::MouseButton::Right: return MBT_RIGHT;
    case osc::MouseButton::Middle: return MBT_MIDDLE;
    }
    return MBT_LEFT;
}

static void SendDesktopMouseDown(HWND hwnd, CefRefPtr<CefBrowserHost> host,
    const CefMouseEvent& event, osc::MouseButton button, int clickCount) {
    const bool firstButton = !g_desktop_pointer.any();
    g_desktop_pointer.press(button, clickCount);
    if (firstButton)
        SetCapture(hwnd);
    CefMouseEvent downEvent = event;
    SetCefMouseButtonFlag(downEvent, button, true);
    host->SendMouseClickEvent(downEvent, DesktopCefButton(button), false, clickCount);
}

static void SendDesktopMouseUp(HWND hwnd, CefRefPtr<CefBrowserHost> host,
    const CefMouseEvent& event, osc::MouseButton button) {
    const int clickCount = g_desktop_pointer.release(button);
    if (clickCount <= 0)
        return;
    CefMouseEvent upEvent = event;
    SetCefMouseButtonFlag(upEvent, button, false);
    host->SendMouseClickEvent(upEvent, DesktopCefButton(button), true, clickCount);
    if (!g_desktop_pointer.any() && GetCapture() == hwnd)
        ReleaseCapture();
}

static bool g_tracking_mouse_leave = false;

// The exact #/base route passes input through; all other routes capture input.
static bool GetHookGameClientBounds(RECT& bounds);
static CefMouseEvent MkMousePt(POINT s) {
    CefMouseEvent e{};
    RECT gameClient{};
    if (GetHookGameClientBounds(gameClient)) {
        const int clientWidth = gameClient.right - gameClient.left;
        const int clientHeight = gameClient.bottom - gameClient.top;
        const int x = static_cast<int>(
            static_cast<LONGLONG>(s.x - gameClient.left) * g_view_w / clientWidth);
        const int y = static_cast<int>(
            static_cast<LONGLONG>(s.y - gameClient.top) * g_view_h / clientHeight);
        e.x = x < 0 ? 0 : (x >= g_view_w ? g_view_w - 1 : x);
        e.y = y < 0 ? 0 : (y >= g_view_h ? g_view_h - 1 : y);
    } else {
        const int displayWidth = g_disp_w.load(std::memory_order_acquire);
        const int displayHeight = g_disp_h.load(std::memory_order_acquire);
        if (displayWidth > 0 && displayHeight > 0) {
            const RECT desktop=OscRenderScreenRect();s.x-=desktop.left;s.y-=desktop.top;
            const int destinationX = g_dst_x.load(std::memory_order_relaxed);
            const int destinationY = g_dst_y.load(std::memory_order_relaxed);
            int x = (int)((LONGLONG)(s.x - destinationX) * g_view_w / displayWidth);
            int y = (int)((LONGLONG)(s.y - destinationY) * g_view_h / displayHeight);
            e.x = x < 0 ? 0 : (x >= g_view_w ? g_view_w - 1 : x);
            e.y = y < 0 ? 0 : (y >= g_view_h ? g_view_h - 1 : y);
        } else { e.x = s.x; e.y = s.y; }
    }
    if (GetKeyState(VK_SHIFT) < 0)   e.modifiers |= EVENTFLAG_SHIFT_DOWN;
    if (GetKeyState(VK_CONTROL) < 0) e.modifiers |= EVENTFLAG_CONTROL_DOWN;
    if (GetKeyState(VK_MENU) < 0)    e.modifiers |= EVENTFLAG_ALT_DOWN;
    return e;
}
struct HookGameWindowSearch {
    DWORD gamePid = 0;
    HWND bestWindow = nullptr;
    RECT clientBounds{};
    LONGLONG bestArea = 0;
};

static BOOL CALLBACK FindHookGameWindow(HWND hwnd, LPARAM parameter) {
    auto* search = reinterpret_cast<HookGameWindowSearch*>(parameter);
    if (!search || !IsWindowVisible(hwnd) || IsIconic(hwnd) || GetWindow(hwnd, GW_OWNER))
        return TRUE;

    DWORD windowPid = 0;
    GetWindowThreadProcessId(hwnd, &windowPid);
    if (windowPid != search->gamePid)
        return TRUE;

    RECT client{};
    if (!GetClientRect(hwnd, &client) || client.right <= client.left ||
        client.bottom <= client.top)
        return TRUE;

    POINT topLeft{ client.left, client.top };
    POINT bottomRight{ client.right, client.bottom };
    if (!ClientToScreen(hwnd, &topLeft) || !ClientToScreen(hwnd, &bottomRight))
        return TRUE;

    const LONGLONG width = bottomRight.x - topLeft.x;
    const LONGLONG height = bottomRight.y - topLeft.y;
    const LONGLONG area = width * height;
    if (width <= 0 || height <= 0 || area <= search->bestArea)
        return TRUE;

    search->bestWindow = hwnd;
    search->clientBounds = RECT{ topLeft.x, topLeft.y, bottomRight.x, bottomRight.y };
    search->bestArea = area;
    return TRUE;
}

// In hooked-game mode, the global mouse hook must use the game's client area,
// not the monitor-sized desktop OSC HWND. The published adapter PID identifies
// the actual D3D consumer, so this also follows the active game window in windowed mode.
static bool GetHookGameClientBounds(RECT& bounds) {
    if (!g_game_focused.load(std::memory_order_acquire))
        return false;

    const auto* info = osc::d3d11_frame_publisher::GetConsumerAdapterInfo();
    if (!info || info->magic != osc_frame_bridge::ConsumerAdapterMagic ||
        info->version != osc_frame_bridge::ConsumerAdapterVersion ||
        info->ownerProcessId <= 0)
        return false;

    const DWORD gamePid = static_cast<DWORD>(info->ownerProcessId);
    static std::atomic<DWORD> cachedPid{ 0 };
    static std::atomic<HWND> cachedWindow{ nullptr };

    HWND cached = cachedPid.load(std::memory_order_acquire) == gamePid
        ? cachedWindow.load(std::memory_order_acquire) : nullptr;
    if (cached && IsWindow(cached) && IsWindowVisible(cached) && !IsIconic(cached)) {
        DWORD windowPid = 0;
        GetWindowThreadProcessId(cached, &windowPid);
        RECT client{};
        if (windowPid == gamePid && GetClientRect(cached, &client) &&
            client.right > client.left && client.bottom > client.top) {
            POINT topLeft{ client.left, client.top };
            POINT bottomRight{ client.right, client.bottom };
            if (ClientToScreen(cached, &topLeft) && ClientToScreen(cached, &bottomRight)) {
                bounds = RECT{ topLeft.x, topLeft.y, bottomRight.x, bottomRight.y };
                if (bounds.right > bounds.left && bounds.bottom > bounds.top)
                    return true;
            }
        }
    }

    HookGameWindowSearch search{};
    search.gamePid = gamePid;
    EnumWindows(FindHookGameWindow, reinterpret_cast<LPARAM>(&search));
    if (!search.bestWindow)
        return false;

    cachedPid.store(gamePid, std::memory_order_release);
    cachedWindow.store(search.bestWindow, std::memory_order_release);
    bounds = search.clientBounds;
    return bounds.right > bounds.left && bounds.bottom > bounds.top;
}

static bool MapDisplayRectToGameClient(const RECT& displayRect,
    const RECT& gameClient, RECT& mapped) {
    const int displayWidth = g_disp_w.load(std::memory_order_acquire);
    const int displayHeight = g_disp_h.load(std::memory_order_acquire);
    if (displayWidth <= 0 || displayHeight <= 0)
        return false;

    const int destinationX = g_dst_x.load(std::memory_order_relaxed);
    const int destinationY = g_dst_y.load(std::memory_order_relaxed);
    const LONGLONG clientWidth = gameClient.right - gameClient.left;
    const LONGLONG clientHeight = gameClient.bottom - gameClient.top;

    mapped.left = gameClient.left + static_cast<LONG>(
        static_cast<LONGLONG>(displayRect.left - destinationX) * clientWidth / displayWidth);
    mapped.top = gameClient.top + static_cast<LONG>(
        static_cast<LONGLONG>(displayRect.top - destinationY) * clientHeight / displayHeight);
    mapped.right = gameClient.left + static_cast<LONG>(
        static_cast<LONGLONG>(displayRect.right - destinationX) * clientWidth / displayWidth);
    mapped.bottom = gameClient.top + static_cast<LONG>(
        static_cast<LONGLONG>(displayRect.bottom - destinationY) * clientHeight / displayHeight);
    return mapped.right > mapped.left && mapped.bottom > mapped.top;
}

static bool ScreenInUiRects(POINT s) {
    // Notifier pixels may remain visible while the panel is closed, but they
    // must never make the closed overlay an input target.
    if (!IsOverlayInputEnabled())
        return false;
    const bool clickthrough = IsOverlayInputClickThrough();
#ifdef SHADOWPLAY_CBT1
    // Desktop notifier pixels remain visible when closed, but do not own input.
    // Keep the existing in-game routing and the matching release of an already
    // captured drag. This only blocks starting a new desktop capture.
    if (clickthrough && !g_game_focused.load(std::memory_order_acquire))
        return false;
#endif
    if (g_game_focused.load(std::memory_order_acquire)) {
        RECT gameClient{};
        if (!GetHookGameClientBounds(gameClient) || !PtInRect(&gameClient, s))
            return false;

        if (!clickthrough) {
            if (!g_ui_open_snapshot.load(std::memory_order_acquire))
                return false;
            std::lock_guard<std::mutex> lock(g_ui_rects_mutex);
            // Main OSC routes currently publish an empty rect list: capture is
            // still limited to the actual game client, never the whole monitor.
            if (g_ui_rects.empty())
                return true;
            return std::any_of(g_ui_rects.begin(), g_ui_rects.end(),
                [&](const RECT& rect) {
                    RECT mapped{};
                    return MapDisplayRectToGameClient(rect, gameClient, mapped) &&
                        PtInRect(&mapped, s) != FALSE;
                });
        }

        std::lock_guard<std::mutex> lock(g_notifier_rects_mutex);
        return std::any_of(g_notifier_rects.begin(), g_notifier_rects.end(),
            [&](const RECT& rect) {
                RECT mapped{};
                return MapDisplayRectToGameClient(rect, gameClient, mapped) &&
                    PtInRect(&mapped, s) != FALSE;
            });
    }

    if (!clickthrough) {
        if (!g_ui_open_snapshot.load(std::memory_order_acquire) || !g_hwnd)
            return false;
        RECT windowRect{};
        return GetWindowRect(g_hwnd, &windowRect) &&
            PtInRect(&windowRect, s) != FALSE;
    }

    const int displayWidth = g_disp_w.load(std::memory_order_acquire);
    const int displayHeight = g_disp_h.load(std::memory_order_acquire);
    if (displayWidth <= 0 || displayHeight <= 0) return false;
    const int destinationX = g_dst_x.load(std::memory_order_relaxed);
    const int destinationY = g_dst_y.load(std::memory_order_relaxed);
    const RECT desktop=OscRenderScreenRect();s.x-=desktop.left;s.y-=desktop.top;
    RECT overlay_rect{
        destinationX - 1,
        destinationY - 1,
        destinationX + (std::max)(1, displayWidth) + 1,
        destinationY + displayHeight + 1
    };
    if (!PtInRect(&overlay_rect, s)) return false;

    std::lock_guard<std::mutex> lock(g_notifier_rects_mutex);
    return std::any_of(g_notifier_rects.begin(), g_notifier_rects.end(),
        [&](const RECT& rect) { return PtInRect(&rect, s) != FALSE; });
}
static HHOOK g_mouse_hook = nullptr;
static HHOOK g_keyboard_hook = nullptr;
static bool g_swallowed_keyboard_keys[256]{};
// ★ บทเรียน 06:36 — hook ต้องอยู่เธรดเฉพาะ (มี pump ของตัวเอง) เพราะ LL hook
//   อุดตันทั้งระบบเมื่อเธรดเจ้าของไม่ปั๊มข้อความ (CEF UI thread ตันตอน CreateBrowserSync)
//   event ที่โดน UI จะส่งเข้า CEF ผ่าน post-task ไม่เรียกตรง
struct HookEv { int kind; int data; int x; int y; };  // kind = WM_*
// dispatch บน UI thread (ผ่าน CefTask — CefPostTask รุ่นนี้ไม่รับ lambda)
class HookEventTask : public CefTask {
public:
    HookEv ev{};
    void Execute() override {
        const bool releaseEvent = ev.kind == WM_LBUTTONUP ||
            ev.kind == WM_RBUTTONUP || ev.kind == WM_MBUTTONUP;
        if ((!IsOverlayInputEnabled() && !releaseEvent) ||
            !g_browser || !g_browser->GetHost())
            return;
        POINT pt{ ev.x, ev.y };
        CefMouseEvent e = MkMousePt(pt);
        auto host = g_browser->GetHost();
        switch (ev.kind) {
        case WM_MOUSEMOVE:    host->SendMouseMoveEvent(e, false); break;
        case WM_LBUTTONDOWN:
            host->SetFocus(true);
            host->SendMouseClickEvent(e, MBT_LEFT, false, 1);
            break;
        case WM_LBUTTONUP:    host->SendMouseClickEvent(e, MBT_LEFT, true, 1); break;
        case WM_RBUTTONDOWN:  host->SendMouseClickEvent(e, MBT_RIGHT, false, 1); break;
        case WM_RBUTTONUP:    host->SendMouseClickEvent(e, MBT_RIGHT, true, 1); break;
        case WM_MBUTTONDOWN:  host->SendMouseClickEvent(e, MBT_MIDDLE, false, 1); break;
        case WM_MBUTTONUP:    host->SendMouseClickEvent(e, MBT_MIDDLE, true, 1); break;
        case WM_MOUSEWHEEL:   host->SendMouseWheelEvent(e, 0, ev.data); break;
        }
    }
    IMPLEMENT_REFCOUNTING(HookEventTask);
};
static LRESULT CALLBACK LowLevelMouseProc(int code, WPARAM w, LPARAM l) {
    static bool capturedLeft = false;
    static bool capturedRight = false;
    static bool capturedMiddle = false;
    if (code == HC_ACTION && g_browser) {
        if (!g_game_focused.load(std::memory_order_acquire) &&
            IsOverlayInputEnabled())
            return CallNextHookEx(nullptr, code, w, l);
        MSLLHOOKSTRUCT* m = (MSLLHOOKSTRUCT*)l;
        const bool overUi = ScreenInUiRects(m->pt);
        if (!overUi &&
            (w == WM_LBUTTONDOWN || w == WM_RBUTTONDOWN || w == WM_MBUTTONDOWN))
            g_overlay_keyboard_capture.store(false, std::memory_order_release);
        // ★ เมาส์ต้องขยับได้เสมอ: WM_MOUSEMOVE ห้ามกืน (return 1 = เคอร์เซอร์แข็ง)
        if (w == WM_MOUSEMOVE) {
            if (overUi) {
                static ULONGLONG last_mv = 0;
                ULONGLONG now = GetTickCount64();
                if (now - last_mv >= 16) {           // throttle 60/s
                    last_mv = now;
                    HookEv ev{ (int)w, 0, m->pt.x, m->pt.y };
                    auto t = new HookEventTask();
                    t->ev = ev;
                    CefPostTask(TID_UI, t);
                }
            }
            return CallNextHookEx(nullptr, code, w, l);   // ผ่านเสมอ
        }
        bool* capturedButton = nullptr;
        bool isButtonDown = false;
        switch (w) {
        case WM_LBUTTONDOWN: capturedButton = &capturedLeft; isButtonDown = true; break;
        case WM_LBUTTONUP: capturedButton = &capturedLeft; break;
        case WM_RBUTTONDOWN: capturedButton = &capturedRight; isButtonDown = true; break;
        case WM_RBUTTONUP: capturedButton = &capturedRight; break;
        case WM_MBUTTONDOWN: capturedButton = &capturedMiddle; isButtonDown = true; break;
        case WM_MBUTTONUP: capturedButton = &capturedMiddle; break;
        }
        const bool shouldCapture = overUi ||
            (capturedButton && !isButtonDown && *capturedButton);
        // Keep the matching button-up paired when a drag leaves the overlay.
        if (shouldCapture) {
            HookEv ev{ (int)w, 0, m->pt.x, m->pt.y };
            if (w == WM_MOUSEWHEEL) ev.data = GET_WHEEL_DELTA_WPARAM(m->mouseData);
            auto t = new HookEventTask();
            t->ev = ev;
            if (!CefPostTask(TID_UI, t)) {
                if (capturedButton && isButtonDown) *capturedButton = false;
                Log("[input] failed to queue captured mouse event to CEF");
                return CallNextHookEx(nullptr, code, w, l);
            }
            if (capturedButton)
                *capturedButton = isButtonDown;
            static bool logged_game_capture = false;
            if (!logged_game_capture &&
                g_game_focused.load(std::memory_order_acquire)) {
                logged_game_capture = true;
                Log("[input] first in-game mouse event forwarded to CEF");
            }
            return 1;   // กลืนคลิก — ไม่ให้ตกลงเกม
        }
    }
    return CallNextHookEx(nullptr, code, w, l);
}
static LRESULT CALLBACK LowLevelKeyboardProc(int code, WPARAM w, LPARAM l);
static DWORD WINAPI HookThreadProc(LPVOID) {
    g_mouse_hook = SetWindowsHookExW(WH_MOUSE_LL, LowLevelMouseProc, GetModuleHandleW(nullptr), 0);
    if (!g_mouse_hook) {
        Log("[ui] ERROR: low-level mouse hook installation failed err=" + std::to_string(GetLastError()));
        return 1;
    }
    g_keyboard_hook = SetWindowsHookExW(
        WH_KEYBOARD_LL, LowLevelKeyboardProc, GetModuleHandleW(nullptr), 0);
    if (!g_keyboard_hook)
        Log("[input] keyboard capture unavailable err=" + std::to_string(GetLastError()));
    else
        Log("[input] low-level keyboard hook installed (overlay-click scoped)");
    Log("[ui] low-level mouse hook installed (dedicated thread)");
    MSG m;
    while (GetMessageW(&m, nullptr, 0, 0) > 0) { TranslateMessage(&m); DispatchMessageW(&m); }
    if (g_keyboard_hook) {
        UnhookWindowsHookEx(g_keyboard_hook);
        g_keyboard_hook = nullptr;
    }
    if (g_mouse_hook) {
        UnhookWindowsHookEx(g_mouse_hook);
        g_mouse_hook = nullptr;
    }
    return 0;
}

static void ForwardKey(UINT msg, WPARAM w, LPARAM l) {
    const bool keyRelease = msg == WM_KEYUP || msg == WM_SYSKEYUP;
    if ((!IsOverlayInputEnabled() && !keyRelease) || !g_browser)
        return;
    CefKeyEvent e{};
    e.windows_key_code = (int)w;
    e.native_key_code = (int)l;
    e.is_system_key = (GetKeyState(VK_MENU) < 0);
    if (GetKeyState(VK_SHIFT) < 0)   e.modifiers |= EVENTFLAG_SHIFT_DOWN;
    if (GetKeyState(VK_CONTROL) < 0) e.modifiers |= EVENTFLAG_CONTROL_DOWN;
    if (GetKeyState(VK_MENU) < 0)    e.modifiers |= EVENTFLAG_ALT_DOWN;
    if (msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN) {
        e.type = KEYEVENT_RAWKEYDOWN;
        g_browser->GetHost()->SendKeyEvent(e);
        // ตัวอักษร (ข้อความ) ส่ง WM_CHAR แยก
    } else if (msg == WM_KEYUP || msg == WM_SYSKEYUP) {
        e.type = KEYEVENT_KEYUP;
        g_browser->GetHost()->SendKeyEvent(e);
    } else if (msg == WM_CHAR || msg == WM_SYSCHAR) {
        e.type = KEYEVENT_CHAR;
        e.character = (char16_t)w;
        e.unmodified_character = (char16_t)w;
        g_browser->GetHost()->SendKeyEvent(e);
    }
}

class HookKeyboardEventTask : public CefTask {
public:
    UINT message = 0;
    WPARAM key = 0;
    LPARAM keyData = 0;
    void Execute() override {
        const bool keyRelease = message == WM_KEYUP || message == WM_SYSKEYUP;
        if ((!IsOverlayInputEnabled() && !keyRelease) ||
            !g_browser || !g_browser->GetHost())
            return;
        ForwardKey(message, key, keyData);
    }
    IMPLEMENT_REFCOUNTING(HookKeyboardEventTask);
};

static LRESULT CALLBACK LowLevelKeyboardProc(int code, WPARAM w, LPARAM l) {
    if (code == HC_ACTION && g_browser) {
        const auto* key = reinterpret_cast<const KBDLLHOOKSTRUCT*>(l);
        const bool keyDown = w == WM_KEYDOWN || w == WM_SYSKEYDOWN;
        const bool keyUp = w == WM_KEYUP || w == WM_SYSKEYUP;
        if ((keyDown || keyUp) && key->vkCode < std::size(g_swallowed_keyboard_keys)) {
            const bool hookActive =
                g_game_focused.load(std::memory_order_acquire) &&
                IsOverlayInputEnabled();
            const bool wasSwallowed = keyUp && g_swallowed_keyboard_keys[key->vkCode];
            if (!hookActive && !wasSwallowed)
                return CallNextHookEx(nullptr, code, w, l);

            const bool capture =
                g_overlay_keyboard_capture.load(std::memory_order_acquire);
            const bool swallow = keyDown ? hookActive && capture : wasSwallowed;
            if (!swallow) {
                if (keyDown)
                    g_swallowed_keyboard_keys[key->vkCode] = false;
                return CallNextHookEx(nullptr, code, w, l);
            }

            const bool altDown = (GetAsyncKeyState(VK_MENU) & 0x8000) != 0;
            const bool protectedShortcut =
                key->vkCode == VK_LWIN || key->vkCode == VK_RWIN ||
                (altDown && (key->vkCode == VK_TAB || key->vkCode == VK_F4));
            if (protectedShortcut) {
                if (keyDown) g_swallowed_keyboard_keys[key->vkCode] = false;
                return CallNextHookEx(nullptr, code, w, l);
            }

            LPARAM keyData = static_cast<LPARAM>(key->scanCode << 16);
            if (key->flags & LLKHF_EXTENDED) keyData |= (1LL << 24);
            if (keyUp) keyData |= (1LL << 30) | (1LL << 31);
            auto* task = new HookKeyboardEventTask();
            task->message = static_cast<UINT>(w);
            task->key = key->vkCode;
            task->keyData = keyData;
            CefPostTask(TID_UI, task);

            g_swallowed_keyboard_keys[key->vkCode] = keyDown && swallow;
            if (keyDown && key->vkCode != VK_SHIFT &&
                key->vkCode != VK_CONTROL && key->vkCode != VK_MENU) {
                BYTE keyboardState[256]{};
                if (GetKeyboardState(keyboardState)) {
                    WCHAR characters[4]{};
                    const int count = ToUnicodeEx(
                        key->vkCode, key->scanCode, keyboardState,
                        characters, static_cast<int>(std::size(characters)), 0,
                        GetKeyboardLayout(0));
                    for (int i = 0; i < count; ++i) {
                        auto* characterTask = new HookKeyboardEventTask();
                        characterTask->message = WM_CHAR;
                        characterTask->key = characters[i];
                        characterTask->keyData = keyData;
                        CefPostTask(TID_UI, characterTask);
                    }
                }
            }
            if (swallow)
                return 1;
        }
    }
    return CallNextHookEx(nullptr, code, w, l);
}

// ★ ผูก DComp target/visual กับหน้าต่าง "หลังโชว์" — DWM จะจับ visual tree ถูกต้อง
