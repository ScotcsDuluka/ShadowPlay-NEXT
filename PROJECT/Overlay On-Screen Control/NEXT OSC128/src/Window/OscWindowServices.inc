
static int NotificationSafeOverlayWidth(int monitor_width) {
    // A monitor-sized top-level HWND puts Windows in QUNS_BUSY and suppresses notifications.
    return monitor_width > 1 ? monitor_width - 1 : monitor_width;
}

static bool SetForegroundWithInput(HWND target) {
    if (!target || !IsWindow(target)) return false;

    HWND focusTarget = target;
    if (target == g_hwnd && g_browser) {
        const auto browserHost = g_browser->GetHost();
        HWND browserWindow = browserHost ? browserHost->GetWindowHandle() : nullptr;
        if (browserWindow && IsWindow(browserWindow) &&
            (browserWindow == target || IsChild(target, browserWindow))) {
            focusTarget = browserWindow;
        } else {
            HWND child = FindWindowExW(target, nullptr, L"Chrome_WidgetWin_1", nullptr);
            if (child) focusTarget = child;
        }
    }

    const DWORD currentThread = GetCurrentThreadId();
    const DWORD targetThread = GetWindowThreadProcessId(target, nullptr);
    const DWORD focusThread = focusTarget == target
        ? targetThread : GetWindowThreadProcessId(focusTarget, nullptr);
    HWND foreground = GetForegroundWindow();
    const DWORD foregroundThread = foreground
        ? GetWindowThreadProcessId(foreground, nullptr) : 0;

    bool attachedForeground = false;
    bool attachedTarget = false;
    bool attachedFocus = false;
    if (foregroundThread && foregroundThread != currentThread)
        attachedForeground = AttachThreadInput(
            currentThread, foregroundThread, TRUE) != FALSE;
    if (targetThread && targetThread != currentThread &&
        targetThread != foregroundThread)
        attachedTarget = AttachThreadInput(
            currentThread, targetThread, TRUE) != FALSE;
    if (focusThread && focusThread != currentThread &&
        focusThread != targetThread && focusThread != foregroundThread)
        attachedFocus = AttachThreadInput(
            currentThread, focusThread, TRUE) != FALSE;

    BringWindowToTop(target);
    const bool foregroundSet = SetForegroundWindow(target) != FALSE ||
        GetForegroundWindow() == target;
    bool focusOwned = true;
    if (target == g_hwnd) {
        SetActiveWindow(target);
        if (g_browser) g_browser->GetHost()->SetFocus(true);
        SetFocus(focusTarget);
        const HWND focused = GetFocus();
        focusOwned = focused == focusTarget ||
            (focused && IsChild(focusTarget, focused));
    }

    if (attachedFocus)
        AttachThreadInput(currentThread, focusThread, FALSE);
    if (attachedTarget)
        AttachThreadInput(currentThread, targetThread, FALSE);
    if (attachedForeground)
        AttachThreadInput(currentThread, foregroundThread, FALSE);

    return foregroundSet && GetForegroundWindow() == target && focusOwned;
}

static bool RestorePreviousForeground() {
    if (!g_prev_fore || !IsWindow(g_prev_fore) || g_prev_fore == g_hwnd) {
        g_prev_fore = nullptr;
        return true;
    }
    const HWND foreground = GetForegroundWindow();
    if (foreground != g_hwnd && foreground != nullptr) {
        g_prev_fore = nullptr;
        return true;
    }
    // Desktop: the current foreground owner can usually return activation
    // directly. Keep the existing attached-input and retry path as fallback.
    if (!g_game_focused.load(std::memory_order_acquire) &&
        foreground == g_hwnd && SetForegroundWindow(g_prev_fore) &&
        GetForegroundWindow() == g_prev_fore) {
        Log("[focus] previous foreground restored directly");
        g_prev_fore = nullptr;
        return true;
    }
    if (!SetForegroundWithInput(g_prev_fore)) return false;
    Log("[focus] previous foreground restored via fallback");
    g_prev_fore = nullptr;
    return true;
}

// A DComp HWND needs WS_EX_LAYERED as well as WS_EX_TRANSPARENT for cross-process
// hit-test pass-through. Keep its region intact: SetWindowRgn also clips visible pixels.
static void SetClickThrough(bool on) {
    if (!g_hwnd) return;
    LONG_PTR ex = GetWindowLongPtrW(g_hwnd, GWL_EXSTYLE);
    LONG_PTR want = ex;
    if (on) {
        want |= WS_EX_TRANSPARENT | WS_EX_NOACTIVATE;
        if (g_gpu_ok) want |= WS_EX_LAYERED;
    } else {
        want &= ~(WS_EX_TRANSPARENT | WS_EX_NOACTIVATE);
        if (g_gpu_ok) want &= ~WS_EX_LAYERED;
    }
    if (want == ex) return;
    SetLastError(ERROR_SUCCESS);
    LONG_PTR previous = SetWindowLongPtrW(g_hwnd, GWL_EXSTYLE, want);
    DWORD error = GetLastError();
    if (previous == 0 && error != ERROR_SUCCESS) {
        Log("[window] SetWindowLongPtr(GWL_EXSTYLE) FAILED err=" + std::to_string(error));
        return;
    }
    if (!SetWindowPos(g_hwnd, nullptr, 0, 0, 0, 0,
        SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED)) {
        Log("[window] SWP_FRAMECHANGED FAILED err=" + std::to_string(GetLastError()));
    }
    Log(std::string("[win] URL-route-selected input styles ") +
        (on ? "enabled (layered cross-process click-through)" : "disabled (interactive)"));
}

static void ReleaseDesktopPointerCapture(bool releaseNativeCapture = true);

static void ApplyOpenShareInputMode() {
    const bool clickthrough = IsOverlayInputClickThrough();
    const bool changed = !g_input_mode_initialized || g_applied_clickthrough != clickthrough;
    if (changed && clickthrough)
        ReleaseDesktopPointerCapture(true);
    g_input_mode_initialized = true;
    g_applied_clickthrough = clickthrough;
#ifdef SHADOWPLAY_CBT1
    const bool desktop = !g_game_focused.load(std::memory_order_acquire);
    // Passive OSD/toasts stay visible, but are not input targets.
    if (desktop && clickthrough && IsWindowEnabled(g_hwnd)) EnableWindow(g_hwnd,FALSE);
#endif
    if (changed) SetClickThrough(clickthrough);
#ifdef SHADOWPLAY_CBT1
    if ((!desktop || !clickthrough) && !IsWindowEnabled(g_hwnd)) EnableWindow(g_hwnd,TRUE);
#endif
    // Visibility is a separate presentation state. A closed/empty page should
    // not leave a monitor-sized topmost HWND resident over the desktop.
    if (g_clickthrough_hwnd && IsWindowVisible(g_clickthrough_hwnd))
        ShowWindow(g_clickthrough_hwnd, SW_HIDE);
    if (g_hwnd)
        PostMessageW(g_hwnd, WM_OSC_PRESENTATION_SYNC, 0, 0);
}

static void BindDcompTarget();

// WasHidden/Invalidate are OSR-only CEF APIs. Native child-HWND browsers
// receive ordinary Win32 visibility and repaint notifications instead.
static void OscInvalidateWindowlessBrowser() {
    if (g_cfg.windowed || !g_browser) return;
    auto host = g_browser->GetHost();
    if (host) host->Invalidate(PET_VIEW);
}
static void OscWakeWindowlessBrowser() {
    if (g_cfg.windowed || !g_browser) return;
    auto host = g_browser->GetHost();
    if (!host) return;
    host->WasHidden(false);
    host->Invalidate(PET_VIEW);
}

static void ApplyPresentationVisibility() {
    if (!g_hwnd || !IsWindow(g_hwnd))
        return;

    const bool hasPixels =
        g_surface_has_content.load(std::memory_order_acquire);
    // OSR renderer remains available; desktop HWND is gated by actual alpha.
    // Do not sleep CEF when alpha is empty: that prevents the next damage event.
    // Preserve a fullscreen game's foreground while the Hook Mode stable gate
    // is transitioning. Hook rendering is published into the game separately.
    const bool hookPresentation = kHookModeEnabled &&
        (g_game_focused.load(std::memory_order_acquire) || IsHookGameForeground());

    // No WasHidden(true), no idle repaint or periodic frame request here.
    // Chromium delivers real damage frames on its own.

    const bool nativeContentVisible =
        g_ui_open_snapshot.load(std::memory_order_acquire) ||
        OscPassiveVisualDemand();
    const bool showDesktopHost =
        g_remote_overlay_enabled.load(std::memory_order_acquire) &&
        (g_cfg.windowed ? nativeContentVisible : hasPixels) && !hookPresentation;
    if (!showDesktopHost) {
        OscCloseNativeGallery();
        if (IsWindowVisible(g_hwnd))
            ShowWindow(g_hwnd, SW_HIDE);
    } else {
        const RECT screen = OscRenderScreenRect();
        const int width = screen.right - screen.left;
        const int height = screen.bottom - screen.top;
        if (width > 0 && height > 0) {
            SetWindowPos(g_hwnd, HWND_TOPMOST,
                screen.left, screen.top, width, height,
                SWP_NOACTIVATE | SWP_NOOWNERZORDER);
        }
        if (!IsWindowVisible(g_hwnd)) {
            ShowWindow(g_hwnd, IsOverlayInputClickThrough()
                ? SW_SHOWNOACTIVATE : SW_SHOW);
            if (g_ui_open_snapshot.load(std::memory_order_acquire) &&
                OscTransitionTraceEnabled() && IsWindowVisible(g_hwnd))
                OscTransitionTrace("hwnd_visible", g_transition_sample.load(std::memory_order_acquire));
            if (!g_cfg.windowed && g_dcomp_dev) {
                if (!g_dcomp_bound) BindDcompTarget();
                else g_dcomp_dev->Commit();
            }
        }
        if (g_pending_interactive_activation.exchange(false,
                std::memory_order_acq_rel) &&
            IsOverlayInputEnabled()) {
            SetTimer(g_hwnd, 2, 500, nullptr);
            g_osc_activation_attempts = 10;
            if (SetForegroundWithInput(g_hwnd))
                g_osc_activation_attempts = 0;
            else
                Log("[focus] activation pending after alpha-visible frame");
        }
    }

    if (g_clickthrough_hwnd && IsWindowVisible(g_clickthrough_hwnd))
        ShowWindow(g_clickthrough_hwnd, SW_HIDE);
}

static bool SetFullOverlayRegion() {
    if (!g_hwnd) return false;
    RECT bounds{};
    if (!GetWindowRect(g_hwnd, &bounds)) {
        Log("[window] GetWindowRect for hit-test region FAILED err=" +
            std::to_string(GetLastError()));
        return false;
    }
    HRGN full = CreateRectRgn(0, 0, bounds.right - bounds.left, bounds.bottom - bounds.top);
    if (!full) {
        Log("[window] CreateRectRgn(full) FAILED err=" + std::to_string(GetLastError()));
        return false;
    }
    if (SetWindowRgn(g_hwnd, full, TRUE)) return true;
    DWORD error = GetLastError();
    DeleteObject(full);
    Log("[window] restore fullscreen hit-test region FAILED err=" + std::to_string(error));
    return false;
}

static void ParseDisplayRects(const std::string& req) {
    // ดึง array หลัง "displayRects": [ {...}, ... ]
    size_t p = req.find("\"displayRects\"");
    if (p == std::string::npos) return;
    size_t ab = req.find('[', p);
    if (ab == std::string::npos) return;
    size_t ae = req.find(']', ab);
    if (ae == std::string::npos) ae = req.size();
    std::string body = req.substr(ab, ae - ab);
    std::vector<RECT> parsedRects;
    bool open = false;
    size_t pos = 0;
    while ((pos = body.find('{', pos)) != std::string::npos) {
        size_t cb = body.find('}', pos);
        if (cb == std::string::npos) break;
        std::string obj = body.substr(pos, cb - pos);
        pos = cb + 1;
        auto num = [&](const char* k)->double {
            size_t q = obj.find(k); if (q == std::string::npos) return -1e9;
            return atof(obj.c_str() + q + strlen(k));
        };
        double x = num("\"x\":"), y = num("\"y\":"), w = num("\"width\":"), h = num("\"height\":");
        if (x <= -1e8 || y <= -1e8) continue;
        if (w <= -1e8 || h <= -1e8) { w = 1; h = 1; }
        RECT r{};
        const int displayWidth = g_disp_w.load(std::memory_order_acquire);
        const int displayHeight = g_disp_h.load(std::memory_order_acquire);
        const int destinationX = g_dst_x.load(std::memory_order_relaxed);
        const int destinationY = g_dst_y.load(std::memory_order_relaxed);
        if (displayWidth > 0 && displayHeight > 0 && g_view_w > 0 && g_view_h > 0) {
            r.left = destinationX + static_cast<LONG>((LONGLONG)x * displayWidth / g_view_w);
            r.top = destinationY + static_cast<LONG>((LONGLONG)y * displayHeight / g_view_h);
            r.right = destinationX + static_cast<LONG>((LONGLONG)(x + w) * displayWidth / g_view_w);
            r.bottom = destinationY + static_cast<LONG>((LONGLONG)(y + h) * displayHeight / g_view_h);
        } else {
            r.left = destinationX + (LONG)(x * g_css_scale);
            r.top = destinationY + (LONG)(y * g_css_scale);
            r.right = destinationX + (LONG)((x + w) * g_css_scale);
            r.bottom = destinationY + (LONG)((y + h) * g_css_scale);
        }
        if (r.right > r.left && r.bottom > r.top) {
            parsedRects.push_back(r);
            open = true;
        }
    }

    const size_t rectCount = parsedRects.size();
    {
        std::lock_guard<std::mutex> lock(g_ui_rects_mutex);
        g_ui_rects.swap(parsedRects);
    }
    if (g_ui_open_snapshot.load(std::memory_order_acquire) != open)
        Log(std::string("[ui] displayRects: ") + (open ? (std::to_string(rectCount) + " rects") : "empty"));
    // ★ state machine (สเปก OWNER): rects = ขอบเขตคลิกเท่านั้น — ห้ามแตะสถานะเด็ดขาด!
    //   (บั๊ก 10:4x: rects ตอนบูตพาง g_ui_open=true → hook กลืนคลิกทั้งจอทันทีที่เปิดโปรแกรม
    //   ทั้งที่ overlay ยังไม่แสดง — สถานะเปิด/ปิด = WIN_OPEN_OSC / WIN_CLOSE_OSC เท่านั้น)
}

static void RequestNotifierFrameRefresh();

static void ParseNotifierRects(const std::string& req) {
    size_t p = req.find("\"displayRects\"");
    if (p == std::string::npos) return;
    size_t ab = req.find('[', p);
    if (ab == std::string::npos) return;
    size_t ae = req.find(']', ab);
    if (ae == std::string::npos) ae = req.size();
    std::string body = req.substr(ab, ae - ab);
    std::vector<RECT> rects;
    size_t pos = 0;
    while ((pos = body.find('{', pos)) != std::string::npos) {
        size_t cb = body.find('}', pos);
        if (cb == std::string::npos) break;
        std::string obj = body.substr(pos, cb - pos);
        pos = cb + 1;
        auto num = [&](const char* key)->double {
            size_t q = obj.find(key);
            return q == std::string::npos ? -1e9 : atof(obj.c_str() + q + strlen(key));
        };
        double x = num("\"x\":"), y = num("\"y\":");
        double w = num("\"width\":"), h = num("\"height\":");
        if (x <= -1e8 || y <= -1e8 || w <= 0 || h <= 0) continue;
        RECT r{};
        const int displayWidth = g_disp_w.load(std::memory_order_acquire);
        const int displayHeight = g_disp_h.load(std::memory_order_acquire);
        const int destinationX = g_dst_x.load(std::memory_order_relaxed);
        const int destinationY = g_dst_y.load(std::memory_order_relaxed);
        if (displayWidth > 0 && displayHeight > 0 && g_view_w > 0 && g_view_h > 0) {
            r.left = destinationX + (LONG)((LONGLONG)x * displayWidth / g_view_w);
            r.top = destinationY + (LONG)((LONGLONG)y * displayHeight / g_view_h);
            r.right = destinationX + (LONG)((LONGLONG)(x + w) * displayWidth / g_view_w);
            r.bottom = destinationY + (LONG)((LONGLONG)(y + h) * displayHeight / g_view_h);
        } else {
            r.left = (LONG)(x * g_css_scale);
            r.top = (LONG)(y * g_css_scale);
            r.right = (LONG)((x + w) * g_css_scale);
            r.bottom = (LONG)((y + h) * g_css_scale);
        }
        if (r.right > r.left && r.bottom > r.top) rects.push_back(r);
    }
    const bool hasVisibleCards = !rects.empty();
    {
        std::lock_guard<std::mutex> lock(g_notifier_rects_mutex);
        g_notifier_rects = std::move(rects);
    }
    const bool wasVisible = g_notifier_overlay_visible.exchange(
        hasVisibleCards, std::memory_order_acq_rel);
    if (wasVisible != hasVisibleCards) {
        OscPassiveVisibilityTransition(hasVisibleCards);
        OscWakeWindowlessBrowser();
        Log(std::string("[adapter-bridge] notifier visibility -> ") +
            (hasVisibleCards ? "visible" : "hidden") +
            (g_game_focused.load(std::memory_order_acquire)
                ? " (game focused)" : " (game unfocused)"));
        if (g_hwnd)
            PostMessageW(g_hwnd, WM_OSC_PRESENTATION_SYNC, 0, 0);
    }
    if (hasVisibleCards && !wasVisible)
        StartAdapterFrameBurst("notifier shown");
    if (hasVisibleCards && !wasVisible &&
        g_game_focused.load(std::memory_order_acquire)) {
        RequestNotifierFrameRefresh();
    } else if (!hasVisibleCards &&
        !g_ui_open_snapshot.load(std::memory_order_acquire) &&
        g_game_focused.load(std::memory_order_acquire)) {
        osc::d3d11_frame_publisher::PublishMetadata(true);
    }
}

static void SetOsdVisibility(bool visible) {
    const bool before = g_osd_overlay_visible.exchange(visible, std::memory_order_acq_rel);
    if (before == visible) return;
    OscPassiveVisibilityTransition(visible);
    Log(std::string("[presentation] native OSD -> ") + (visible ? "visible" : "hidden"));
    OscWakeWindowlessBrowser();
    if (g_hwnd) PostMessageW(g_hwnd, WM_OSC_PRESENTATION_SYNC, 0, 0);
    if (g_game_focused.load(std::memory_order_acquire)) {
        if (visible) { StartAdapterFrameBurst("native OSD shown"); RequestNotifierFrameRefresh(); }
        else osc::d3d11_frame_publisher::PublishMetadata();
    }
}

static void ClearNotifierRects() {
    {
        std::lock_guard<std::mutex> lock(g_notifier_rects_mutex);
        g_notifier_rects.clear();
        g_notifier_overlay_visible.store(false, std::memory_order_release);
    }
    OscWakeWindowlessBrowser();
    if (g_hwnd)
        PostMessageW(g_hwnd, WM_OSC_PRESENTATION_SYNC, 0, 0);
}

// view-scale state: ตำแหน่ง/ขนาดภาพที่ถูกวางลงจอ (ใช้แมพเมาส์จอ↔view)
static std::atomic<double> g_ui_adjust{ 1.0 };   // ปรับสดด้วย Ctrl+ลูกเมาส์

static void UpdateDisplayGeometry(int rasterWidth, int rasterHeight) {
    const RECT screen=OscRenderScreenRect();
    const int screenWidth = screen.right-screen.left;
    const int screenHeight = screen.bottom-screen.top;
    if (rasterWidth <= 0 || rasterHeight <= 0 || screenWidth <= 0 ||
        screenHeight <= 0)
        return;

    const double scale = (static_cast<double>(screenWidth) / rasterWidth) *
        g_cfg.ui_scale * g_ui_adjust.load(std::memory_order_relaxed);
    const int displayWidth = static_cast<int>(rasterWidth * scale);
    const int displayHeight = static_cast<int>(rasterHeight * scale);
    const int destinationX = (screenWidth - displayWidth) / 2;
    const int destinationY = (screenHeight - displayHeight) / 2;
    g_dst_x.store(destinationX, std::memory_order_relaxed);
    g_dst_y.store(destinationY, std::memory_order_relaxed);
    g_disp_w.store(displayWidth, std::memory_order_release);
    g_disp_h.store(displayHeight, std::memory_order_release);
}

// ★ สูตร zoom ของ Share.exe แท้ (วัดสดผ่าน CDP :9222 ของ Share วันที่ 2026-10-07 —
//   ตรง log แท้ [offscreen_window.cpp(1081)] setting zoom to: -0.732395):
//   fit = min(W/1920.0, H/1080.0) · level = log(fit)/log(1.2)
// ★ สรุปการทดลอง (2026-10-07 ลึก): zoom path = เส้นทางเดียวกับแท้ — ring 3px แบบแท้
//   (DSF path ทดลองแล้ว: outline คำนวณ 2.28571 → วาด 2px = บางกว่าแท้ จึงยกเลิก)
//   ส่วน "เหลื่อม 1px ตอน hover" แก้ที่ CSS โดยฉีด outline แทน border-swap (ดู injection)
static void ApplyGenuineZoomOnUi(bool force_log) {
    CEF_REQUIRE_UI_THREAD();
    if (!g_browser) return;
    static double last = 999.0;
    const bool hookMode = g_game_focused.load(std::memory_order_acquire);
    int w = GetSystemMetrics(SM_CXSCREEN), h = GetSystemMetrics(SM_CYSCREEN);
    RECT dx9Preview{};
    if (!hookMode && !g_cfg.windowed && !OscDx9WindowedGpuRect(dx9Preview)) {
        const RECT selected = OscRenderScreenRect();
        w = selected.right - selected.left;
        h = selected.bottom - selected.top;
    }
    if (w <= 0 || h <= 0) return;
    const double previousDsf = g_render_dsf;
    const int previousWidth = g_view_w, previousHeight = g_view_h;
    double fit = (double)w / 1920.0;
    double fh = (double)h / 1080.0;
    if (fh < fit) fit = fh;
    // ★ 2026-10-20 OWNER สั่ง: กลับมา "จำลอง Share.exe แท้ของ NVIDIA" ทุกโหมด
    //   สูตรเดียวกับของแท้ (วัดสดผ่าน CDP 2026-10-07: log แท้
    //   [offscreen_window.cpp(1081)] setting zoom to: -0.732395):
    //   view = ขนาดจอ (css = device px) · dsf = 1.0 · SetZoomLevel(fit) เป็นตัวย่อเดียว
    //   ตัดระบบ dsf/desktop-branch ทั้งหมด — path เดียว ไม่มีทางแยก เหมือนแท้เป๊ะ
    //   (โน้ต: ตัวหนังสือ raster ที่ 87.5% = เหมือนของแท้ทุกประการ — ของแท้ก็นุ่มเท่ากัน)
    g_render_dsf = 1.0;
    g_view_w = w;
    g_view_h = h;
    const double level = log(fit) / log(1.2);
    g_css_scale = fit;               // แมพ rect หน้าเว็บ (css px) → พิกเซลจอ
    auto host = g_browser->GetHost();
    if (std::abs(host->GetZoomLevel() - level) > 0.000001)
        host->SetZoomLevel(level);
    const bool viewportChanged = !g_cfg.windowed && (previousDsf != g_render_dsf ||
        previousWidth != g_view_w || previousHeight != g_view_h);
    if (viewportChanged) {
        if (!hookMode && !OscDx9WindowedGpuRect(dx9Preview))
            host->NotifyScreenInfoChanged();
        host->WasResized();
    }
    if (force_log) OscInvalidateWindowlessBrowser();
    if (force_log || level != last) {
        last = level;
        Log(std::string("[zoom] ") + (hookMode ? "hook" : "desktop") +
            " mode: fit=" + std::to_string(fit) +
            " level=" + std::to_string(level) +
            " dsf=" + std::to_string(g_render_dsf) +
            " view=" + std::to_string(g_view_w) + "x" + std::to_string(g_view_h) +
            " cssScale=" + std::to_string(g_css_scale));
    }
}

class ApplyGenuineZoomTask : public CefTask {
    bool force_log_;
public:
    explicit ApplyGenuineZoomTask(bool force_log) : force_log_(force_log) {}
    void Execute() override { ApplyGenuineZoomOnUi(force_log_); }
    IMPLEMENT_REFCOUNTING(ApplyGenuineZoomTask);
};

static void ApplyGenuineZoom(bool force_log = false) {
    // OnLoadingStateChange is inside Chromium navigation dispatch. Unwind it
    // before touching zoom/screen geometry; focus/watchdog callers also enter
    // here from the native window thread with CEF's multi-threaded message loop.
    if (!CefPostTask(TID_UI, new ApplyGenuineZoomTask(force_log)))
        Log("[zoom] failed to schedule geometry update on CEF UI thread");
}

// The only live-preview route for classic D3D9: external DWM composition over
// a verified WINDOWED target. Never enable on a fullscreen/exclusive window.
// Runs on our OSC HWND thread; the CEF callback + DesktopPresent worker retain
// their existing GPU-shared frame path. No game CPU Bridge frame is published.
static void OscUpdateClassicD3D9GpuPreview() {
    if (!OscDx9WindowedPreviewRequested() || !g_hwnd)
        return;
    HWND game=nullptr;
    RECT bounds{};
    DWORD previousGameForegroundPid=0;
    if(g_prev_fore && IsWindow(g_prev_fore))
        GetWindowThreadProcessId(g_prev_fore,&previousGameForegroundPid);
    const bool eligible=OscEligibleClassicD3D9GpuWindow(
        game,bounds,previousGameForegroundPid) &&
        !g_game_focused.load(std::memory_order_acquire);
    const bool wasActive=
        g_dx9_windowed_gpu_active.load(std::memory_order_acquire);
    if (eligible) {
        RECT previous{};
        const bool hadBounds=OscDx9WindowedGpuRect(previous);
        const bool changed=!hadBounds || g_dx9_windowed_gpu_target!=game ||
            !EqualRect(&previous,&bounds);
        if (!changed)return;
        const int width=bounds.right-bounds.left;
        const int height=bounds.bottom-bounds.top;
        if (!SetWindowPos(g_hwnd,HWND_TOPMOST,
                bounds.left,bounds.top,width,height,
                SWP_NOACTIVATE|SWP_NOOWNERZORDER)) {
            Log("[dx9-windowed-gpu] SetWindowPos FAILED err=" +
                std::to_string(GetLastError()));
            return;
        }
        {
            std::lock_guard<std::mutex> lock(g_dx9_windowed_gpu_mutex);
            g_dx9_windowed_gpu_bounds=bounds;
            g_dx9_windowed_gpu_target=game;
        }
        g_dx9_windowed_gpu_active.store(true,std::memory_order_release);
        if (!wasActive) {
            // Retire any stale in-game CPU bridge image before showing the
            // out-of-process DWM overlay. Do not enqueue any CPU readback.
            // This prevents drawing the previous fullscreen Hook frame behind
            // the newly active GPU window compositor.
            const bool hidden=osc::d3d11_frame_publisher::PublishMetadata(true);
            Log(hidden
                ? "[dx9-windowed-gpu] retired stale CPU Hook frame; GPU DComp route active"
                : "[dx9-windowed-gpu] CPU Hook retirement pending (mapping unavailable)");
        }
        // The D3D9 preview follows the same alpha-derived presentation state.
        if (g_hwnd)
            PostMessageW(g_hwnd, WM_OSC_PRESENTATION_SYNC, 0, 0);
        OscInvalidateWindowlessBrowser();
        ApplyGenuineZoom(true);
        Log("[dx9-windowed-gpu] active: DWM GPU compositor -> classic D3D9 client "+
            std::to_string(bounds.left)+","+std::to_string(bounds.top)+" "+
            std::to_string(width)+"x"+std::to_string(height));
        return;
    }
    if (!wasActive)return;
    g_dx9_windowed_gpu_active.store(false,std::memory_order_release);
    {
        std::lock_guard<std::mutex> lock(g_dx9_windowed_gpu_mutex);
        g_dx9_windowed_gpu_bounds={};
        g_dx9_windowed_gpu_target=nullptr;
    }
    // Restore ordinary desktop geometry on focus loss, game exit, or switch
    // to the existing fullscreen Hook mode. Never cover unrelated windows.
    OscRefreshDesktopMonitor();
    if (!g_game_focused.load(std::memory_order_acquire)) {
        const RECT monitor=OscRenderScreenRect();
        SetWindowPos(g_hwnd,HWND_TOPMOST,monitor.left,monitor.top,
            monitor.right-monitor.left,
            monitor.bottom-monitor.top,SWP_NOACTIVATE|SWP_NOOWNERZORDER);
    }
    OscInvalidateWindowlessBrowser();
    ApplyGenuineZoom(true);
    Log("[dx9-windowed-gpu] inactive: game focus/window/capability changed; desktop restored");
}

// buffer premultiplied ถาวร — เฟรมที่แล้วค้างไว้ อัปเดตเฉพาะ dirty rects ของเฟรมนี้
// ⚠ เคารพขอบเขต x ให้เป๊ะ: บัฟเฟอร์ของ CEF ใช้ได้เฉพาะใน dirty rect —
// อ่านเกินออกไป = ดึงพิกเซลเก่ามาทับ = UI สองสถานะซ้อนกัน (บทเรียน 06:2x)
static void PremultRect(const unsigned char* src, unsigned char* dst, int w,
    int x0, int x1, int y0, int y1) {
    for (int y = y0; y < y1; y++) {
        unsigned char* d = dst + ((size_t)w * y + x0) * 4;
        const unsigned char* s = src + ((size_t)w * y + x0) * 4;
        for (int i = 0; i < x1 - x0; i++) {
            unsigned char a = s[i * 4 + 3];
            d[i * 4 + 0] = (unsigned char)(s[i * 4 + 0] * a / 255);
            d[i * 4 + 1] = (unsigned char)(s[i * 4 + 1] * a / 255);
            d[i * 4 + 2] = (unsigned char)(s[i * 4 + 2] * a / 255);
            d[i * 4 + 3] = a;
        }
    }
}

