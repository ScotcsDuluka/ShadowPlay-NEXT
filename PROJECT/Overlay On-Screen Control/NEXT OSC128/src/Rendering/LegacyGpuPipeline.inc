#include "OscOpeningVisibilityPolicy.h"
// CEF OnAcceleratedPaint ส่ง shared D3D11 texture มา → เปิดใน device ของเรา
// → premultiply ด้วย pixel shader → วาดลง swapchain (alpha premultiplied)
// → DComp ผูกกับหน้าต่างเดิม → DWM จัดการต่อ — CPU ~0
static ID3D11Device* g_gpu_dev = nullptr;
// Read-only GPU diagnostics. Never infer CEF's adapter solely from its PID:
// a successful shared texture open only proves compositor compatibility.
static std::atomic<ULONGLONG> g_last_cef_gpu_shared_tick{ 0 };
static std::atomic<ULONGLONG> g_last_cef_cpu_paint_tick{ 0 };
static ID3D11DeviceContext* g_gpu_ctx = nullptr;
static IDXGISwapChain1* g_gpu_swap = nullptr;
static HANDLE g_desktop_frame_latency_event = nullptr;
static ID3D11RenderTargetView* g_gpu_rtv = nullptr;
static ID3D11PixelShader* g_gpu_ps = nullptr;        // premul (upload path)
static ID3D11PixelShader* g_gpu_ps_pass = nullptr;   // passthrough (shared path)
static ID3D11VertexShader* g_gpu_vs = nullptr;
static ID3D11VertexShader* g_gpu_vs_shared = nullptr;
static ID3D11SamplerState* g_gpu_samp = nullptr;
static bool g_gpu_ok = false;           // Desktop compositor path ใช้ได้
static bool g_gpu_capture_device_ready = false; // Native FrameSink texture import/publish device
static std::atomic<bool> g_gpu_frame{ false };

// Window visibility is derived from the actual CEF surface alpha.
static std::atomic<bool> g_surface_has_content{ false };
static std::atomic<bool> g_pending_interactive_activation{ false };

struct OscVisibilityReadbackSlot {
    ID3D11Buffer* staging = nullptr;
    bool pending = false;
    std::uint64_t serial = 0;
    std::uint64_t queuedUs = 0;
    std::uint64_t transitionId = 0;
};
static ID3D11ComputeShader* g_visibility_cs = nullptr;
static ID3D11Buffer* g_visibility_params = nullptr;
static ID3D11Buffer* g_visibility_result = nullptr;
static ID3D11UnorderedAccessView* g_visibility_result_uav = nullptr;
static OscVisibilityReadbackSlot g_visibility_readback[3]{};
static unsigned g_visibility_probe_next = 0;
static std::uint64_t g_visibility_probe_serial = 0;
static std::uint64_t g_visibility_applied_serial = 0;
static ULONGLONG g_visibility_last_probe_ms = 0;
// Pending latest-frame reduction; all non-atomic fields guarded by GPU mutex.
static bool g_visibility_deferred = false;
static std::atomic<bool> g_visibility_work_needed{ false };
static std::atomic<bool> g_visibility_probe_ready{ false };
static std::atomic<ULONGLONG> g_visibility_open_until_ms{ 0 };
static bool g_gpu_shared = false;       // ขอ shared texture จาก CEF (เต็ม GPU)
static ULONGLONG g_page_loaded_ms = 0;  // เฝ้า: shared ไม่ยิงใน 8 วิ → สลับโหมด upload
static ID3D11Texture2D* g_up_tex = nullptr;   // texture รับ upload (โหมดกึ่ง GPU)
static ID3D11ShaderResourceView* g_up_srv = nullptr;
static int g_up_w = 0, g_up_h = 0;
static bool g_up_initialized = false;
static IDCompositionDevice* g_dcomp_dev = nullptr;
static IDCompositionTarget* g_dcomp_target = nullptr;
static IDCompositionVisual* g_dcomp_visual = nullptr;
static IDXGIDevice2* g_dxgi_dev2 = nullptr;
static bool g_dcomp_bound = false;
static ID3D11Texture2D* g_own_rt = nullptr;   // RT ของเรา (back buffer ของ swapchain เครื่องนี้ bind=0 วาดไม่ได้)
static int g_own_w = 0, g_own_h = 0;
// Temporary hard gate: legacy Hook Mode is offline while the in-game path is rebuilt.
// Keep the implementation intact so the replacement can be developed against it.
static constexpr bool kHookModeEnabled = false;
static std::atomic<bool> g_game_focused{ false };
// Classic D3D9 external DWM compositor preview. No Hook or CPU readback.
// Only enabled explicitly on the OSC HOST process, never by GPU UI alone.
static std::atomic<bool> g_dx9_windowed_gpu_active{ false };
static std::atomic<bool> g_dx9_windowed_gpu_user_requested{ false };
static std::atomic<bool> g_dx9_windowed_gpu_explicit_cpu{ false };
static std::mutex g_dx9_windowed_gpu_mutex;
static RECT g_dx9_windowed_gpu_bounds{};
static HWND g_dx9_windowed_gpu_target = nullptr; // HWND/UI thread only
static bool OscDx9WindowedPreviewRequested() {
    static const bool requested = [] {
        char flag[4]{};
        return GetEnvironmentVariableA(
            "OSC_DX9_WINDOWED_GPU_COMPOSITOR_PREVIEW",
            flag, sizeof(flag)) == 1 && flag[0] == '1';
    }();
    return requested ||
        g_dx9_windowed_gpu_user_requested.load(std::memory_order_acquire);
}
static bool OscDx9WindowedGpuRect(RECT& rect) {
    if (!g_dx9_windowed_gpu_active.load(std::memory_order_acquire))
        return false;
    std::lock_guard<std::mutex> lock(g_dx9_windowed_gpu_mutex);
    rect = g_dx9_windowed_gpu_bounds;
    return rect.right > rect.left && rect.bottom > rect.top;
}
// Remote service gating is distinct from the native alpha/panel state.
static std::atomic<bool> g_remote_overlay_enabled{ true };
static std::atomic<bool> g_ui_open_snapshot{ false };
static std::atomic<bool> g_notifier_overlay_visible{ false };
static std::atomic<bool> g_osd_overlay_visible{ false };
// Native OSD (Statistics, performance, indicators) and toast demand are independent of interactive panel state.
static bool OscPassiveVisualDemand() noexcept {
    return g_remote_overlay_enabled.load(std::memory_order_acquire) &&
        (g_notifier_overlay_visible.load(std::memory_order_acquire) ||
           g_osd_overlay_visible.load(std::memory_order_acquire));
}
// CEF reports cursor handles on its UI thread. Apply them only from the HWND
// thread through WM_SETCURSOR to avoid Windows replacing the CSS cursor.
static bool OscAnyVisualIntent() noexcept {
    return g_remote_overlay_enabled.load(std::memory_order_acquire) &&
        (g_ui_open_snapshot.load(std::memory_order_acquire) || OscPassiveVisualDemand());
}
static std::atomic<HCURSOR> g_cef_cursor{ nullptr };
static std::atomic<bool> g_cef_cursor_hidden{ false };
static bool OscFramePublisherOverlayVisible() {
    if (!g_remote_overlay_enabled.load(std::memory_order_acquire)) return false;
    if (g_surface_has_content.load(std::memory_order_acquire))
        return true;
    // Native child-HWND capture has no Desktop alpha-probe compositor.
    // The interactive panel and independent passive surfaces provide its publish gate instead.
    return g_cfg.windowed &&
        (g_ui_open_snapshot.load(std::memory_order_acquire) ||
         OscPassiveVisualDemand());
}

static constexpr UINT WM_OSC_DESKTOP_MONITOR = WM_APP + 0x43;
static std::mutex g_desktop_monitor_mutex;
static std::wstring g_desktop_monitor_device;
static RECT g_desktop_monitor_rect{};
struct OscMonitorEntry { std::wstring device, name; RECT rect{}; bool primary=false; };
static BOOL CALLBACK OscEnumMonitor(HMONITOR monitor,HDC,LPRECT,LPARAM parameter) {
    MONITORINFOEXW info{}; info.cbSize=sizeof(info);
    if(!GetMonitorInfoW(monitor,&info)) return TRUE;
    DISPLAY_DEVICEW display{};display.cb=sizeof(display);
    EnumDisplayDevicesW(info.szDevice,0,&display,0);
    auto* entries=reinterpret_cast<std::vector<OscMonitorEntry>*>(parameter);
    entries->push_back({info.szDevice,display.DeviceString,info.rcMonitor,(info.dwFlags&MONITORINFOF_PRIMARY)!=0});
    return TRUE;
}
static std::vector<OscMonitorEntry> OscDesktopMonitors() {
    std::vector<OscMonitorEntry> entries;
    EnumDisplayMonitors(nullptr,nullptr,OscEnumMonitor,reinterpret_cast<LPARAM>(&entries));
    return entries;
}
static void OscRefreshDesktopMonitor() {
    auto entries=OscDesktopMonitors();
    std::lock_guard<std::mutex> lock(g_desktop_monitor_mutex);
    const OscMonitorEntry* chosen=nullptr;
    for(const auto& entry:entries) {
        if(entry.primary&&!chosen)chosen=&entry;
        if(!g_desktop_monitor_device.empty()&&entry.device==g_desktop_monitor_device){chosen=&entry;break;}
    }
    g_desktop_monitor_rect=chosen?chosen->rect:RECT{0,0,GetSystemMetrics(SM_CXSCREEN),GetSystemMetrics(SM_CYSCREEN)};
    DEVMODEW mode{};mode.dmSize=sizeof(mode);
    const int refresh=chosen&&EnumDisplaySettingsW(chosen->device.c_str(),ENUM_CURRENT_SETTINGS,&mode)&&osc::IsValidDesktopFps(mode.dmDisplayFrequency)?static_cast<int>(mode.dmDisplayFrequency):0;
    g_desktop_monitor_refresh.store(refresh,std::memory_order_release);
}
static RECT OscRenderScreenRect() {
    RECT game{};
    if (OscDx9WindowedGpuRect(game))
        return game;
    if(g_game_focused.load(std::memory_order_acquire))return RECT{0,0,GetSystemMetrics(SM_CXSCREEN),GetSystemMetrics(SM_CYSCREEN)};
    std::lock_guard<std::mutex> lock(g_desktop_monitor_mutex);
    if(g_desktop_monitor_rect.right>g_desktop_monitor_rect.left)return g_desktop_monitor_rect;
    return RECT{0,0,GetSystemMetrics(SM_CXSCREEN),GetSystemMetrics(SM_CYSCREEN)};
}

static constexpr UINT WM_OSC_FOCUS_MODE = WM_APP + 0x41;
static constexpr UINT WM_OSC_GPU_FRAME_READY = WM_APP + 0x42;
static constexpr UINT WM_OSC_PRESENTATION_SYNC = WM_APP + 0x44;
static constexpr UINT WM_OSC_CURSOR_REFRESH = WM_APP + 0x45;
static constexpr UINT WM_OSC_VISIBILITY_WORK = WM_APP + 0x46;
static constexpr UINT WM_OSC_SERVICE_GATE = WM_APP + 0x47;
static void OscRequestVisibilityReadback() {
    if (!g_visibility_work_needed.exchange(true,std::memory_order_acq_rel) && g_hwnd)
        PostMessageW(g_hwnd,WM_OSC_VISIBILITY_WORK,0,0);
}
static constexpr UINT kSurfaceVisibilityTimerId = 7;
static constexpr UINT kOpeningVisibilityTimerId = 8;
// Only the HWND message thread creates/cancels this transient timer.
// The existing 50ms GPU readback timer remains the steady fallback.
static bool g_open_visibility_timer = false;

static bool OscOpeningVisibilityActive(ULONGLONG now) {
    return g_visibility_probe_ready.load(std::memory_order_acquire) &&
        osc::OpeningVisibilityPending(now,
            g_visibility_open_until_ms.load(std::memory_order_acquire),
            OscAnyVisualIntent(),
            g_surface_has_content.load(std::memory_order_acquire));
}
static void OscSyncOpeningVisibilityTimer(HWND hwnd) {
    if (!hwnd) return;
    if (OscOpeningVisibilityActive(GetTickCount64())) {
        if (!g_open_visibility_timer)
            g_open_visibility_timer = SetTimer(hwnd, kOpeningVisibilityTimerId,
                osc::kOpeningVisibilityIntervalMs, nullptr) != 0;
    } else if (g_open_visibility_timer) {
        KillTimer(hwnd, kOpeningVisibilityTimerId);
        g_open_visibility_timer = false;
    }
}
static void OscBeginOpeningVisibility(HWND hwnd, bool open) {
    g_visibility_open_until_ms.store(
        open ? osc::OpeningVisibilityDeadline(GetTickCount64()) : 0,
        std::memory_order_release);
    OscSyncOpeningVisibilityTimer(hwnd);
}

// All visibility-bearing surfaces use the same bounded opening probe.
// CEF query threads publish intent; only the HWND thread owns the timer.
static void OscPassiveVisibilityTransition(bool added) {
    if (added && !g_surface_has_content.load(std::memory_order_acquire)) {
        g_visibility_open_until_ms.store(osc::OpeningVisibilityDeadline(GetTickCount64()),std::memory_order_release);
        Log("[presentation] passive opening acceleration armed");
    } else if (!OscAnyVisualIntent()) {
        g_visibility_open_until_ms.store(0,std::memory_order_release);
    }
    if (g_hwnd) PostMessageW(g_hwnd, WM_OSC_PRESENTATION_SYNC, 0, 0);
}

static void OscSetSurfaceHasContent(bool hasContent, const char* source) {
    const bool previous = g_surface_has_content.exchange(
        hasContent, std::memory_order_acq_rel);
    // A genuine positive CEF alpha observation ends the opening acceleration.
    if (hasContent) g_visibility_open_until_ms.store(0, std::memory_order_release);
    if (previous == hasContent) return;
    if (hasContent && g_ui_open_snapshot.load(std::memory_order_acquire) &&
        OscTransitionTraceEnabled())
        OscTransitionTrace("alpha_visible", g_transition_sample.load(std::memory_order_acquire));
    Log(std::string("[presentation] alpha content -> ") +
        (hasContent ? "visible" : "empty") +
        " source=" + (source ? source : "unknown"));
    if (g_hwnd)
        PostMessageW(g_hwnd, WM_OSC_PRESENTATION_SYNC, 0, 0);
}
static std::atomic<bool> g_first_composite_seen{ false };
static std::atomic<bool> g_first_composite_message_queued{ false };
// CEF copies every pooled frame into a Host-owned texture during its callback.
// Desktop shared rendering and swap-chain access are coalesced by the worker.
// All pending shared-view and queue operations hold the publisher GPU mutex.
static osc::DesktopFrameQueue g_desktop_frames;
static ID3D11ShaderResourceView* g_desktop_pending_shared_srv = nullptr;
static int g_desktop_pending_shared_w = 0;
static int g_desktop_pending_shared_h = 0;
static std::uint64_t g_desktop_shared_queued = 0;
static std::uint64_t g_desktop_shared_drawn = 0;
static void OscSetPendingSharedDrawLocked(ID3D11ShaderResourceView* srv, int w, int h) {
    if (srv != g_desktop_pending_shared_srv) {
        if (srv) srv->AddRef();
        if (g_desktop_pending_shared_srv) g_desktop_pending_shared_srv->Release();
        g_desktop_pending_shared_srv = srv;
    }
    g_desktop_pending_shared_w = w;
    g_desktop_pending_shared_h = h;
}
static void OscResetDesktopQueueLocked() {
    g_desktop_frames.Reset();
    OscSetPendingSharedDrawLocked(nullptr, 0, 0);
}
static std::mutex g_desktop_present_queue_mutex;
static HANDLE g_desktop_present_frame_event = nullptr; // auto-reset
static HANDLE g_desktop_present_stop_event = nullptr;  // manual-reset
static HANDLE g_desktop_present_thread = nullptr;
static std::atomic<bool> g_desktop_present_shutting_down{ false };

static ULONGLONG g_adapter_frame_burst_deadline = 0;
static bool g_adapter_frame_burst_force_until_deadline = false;
static constexpr UINT AdapterFrameBurstTimerId = 7;
static constexpr ULONGLONG AdapterFrameBurstDurationMs = 10000;
static constexpr UINT AdapterFrameBurstIntervalMs = 16;

static void StartAdapterFrameBurst(const char* reason,
    bool forceUntilDeadline = false) {
    if (!g_hwnd) return;
    const ULONGLONG now = GetTickCount64();
    const bool burstAlreadyForced =
        g_adapter_frame_burst_deadline > now &&
        g_adapter_frame_burst_force_until_deadline;
    const bool overlayVisible =
        g_ui_open_snapshot.load(std::memory_order_acquire) ||
        OscPassiveVisualDemand();
    if (!forceUntilDeadline && !burstAlreadyForced && !overlayVisible)
        return;

    g_adapter_frame_burst_force_until_deadline =
        forceUntilDeadline || burstAlreadyForced;
    g_adapter_frame_burst_deadline = now + AdapterFrameBurstDurationMs;
    SetTimer(g_hwnd, AdapterFrameBurstTimerId,
        AdapterFrameBurstIntervalMs, nullptr);
    Log(std::string("[adapter-bridge] 60fps frame refresh burst started for 10s: ") +
        reason);
}

struct HookFullscreenWindowSearch {
    DWORD gamePid = 0;
    bool fullscreen = false;
};

static BOOL CALLBACK FindFullscreenHookGameWindow(HWND hwnd, LPARAM parameter) {
    auto* search = reinterpret_cast<HookFullscreenWindowSearch*>(parameter);
    if (!search || !IsWindowVisible(hwnd) || IsIconic(hwnd) ||
        GetWindow(hwnd, GW_OWNER))
        return TRUE;

    DWORD windowPid = 0;
    GetWindowThreadProcessId(hwnd, &windowPid);
    if (windowPid != search->gamePid)
        return TRUE;

    const LONG_PTR style = GetWindowLongPtrW(hwnd, GWL_STYLE);
    if ((style & (WS_CAPTION | WS_THICKFRAME | WS_BORDER)) != 0)
        return TRUE;

    RECT client{};
    if (!GetClientRect(hwnd, &client) || client.right <= client.left ||
        client.bottom <= client.top)
        return TRUE;

    POINT topLeft{ client.left, client.top };
    POINT bottomRight{ client.right, client.bottom };
    if (!ClientToScreen(hwnd, &topLeft) ||
        !ClientToScreen(hwnd, &bottomRight))
        return TRUE;

    const HMONITOR monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
    MONITORINFO monitorInfo{ sizeof(monitorInfo) };
    if (!monitor || !GetMonitorInfoW(monitor, &monitorInfo))
        return TRUE;

    // Hook Mode accepts borderless/exclusive-style fullscreen only:
    // the game's client area must cover the complete physical monitor.
    // A maximized ordinary window still has a caption/frame and is rejected above.
    constexpr LONG edgeTolerance = 1;
    const RECT& screen = monitorInfo.rcMonitor;
    if (topLeft.x > screen.left + edgeTolerance ||
        topLeft.y > screen.top + edgeTolerance ||
        bottomRight.x < screen.right - edgeTolerance ||
        bottomRight.y < screen.bottom - edgeTolerance)
        return TRUE;

    search->fullscreen = true;
    return FALSE;
}

static bool IsHookGameFullscreen(DWORD gamePid) {
    if (!gamePid)
        return false;

    HookFullscreenWindowSearch search{};
    search.gamePid = gamePid;
    EnumWindows(FindFullscreenHookGameWindow,
        reinterpret_cast<LPARAM>(&search));
    return search.fullscreen;
}

struct OscDx9WindowedGpuSearch {
    DWORD pid=0;
    HWND hwnd=nullptr;
    RECT client{};
    LONGLONG largestArea=0;
};

static BOOL CALLBACK OscFindDx9WindowedGpuHwnd(HWND hwnd, LPARAM parameter) {
    auto* found=reinterpret_cast<OscDx9WindowedGpuSearch*>(parameter);
    if(!found || !IsWindowVisible(hwnd) || IsIconic(hwnd) ||
       GetWindow(hwnd,GW_OWNER) ||
       (GetWindowLongPtrW(hwnd,GWL_STYLE)&WS_CHILD))
        return TRUE;
    DWORD pid=0;
    GetWindowThreadProcessId(hwnd,&pid);
    if(pid!=found->pid) return TRUE;
    RECT rc{};
    if(!GetClientRect(hwnd,&rc)) return TRUE;
    POINT first{rc.left,rc.top},last{rc.right,rc.bottom};
    if(!ClientToScreen(hwnd,&first) || !ClientToScreen(hwnd,&last))
        return TRUE;
    const LONG width=last.x-first.x, height=last.y-first.y;
    if(width<160 || height<100) return TRUE;
    // DWM top-level GPU composition is NOT a Fullscreen Exclusive overlay.
    // Even a fullscreen-sized borderless HWND must use the existing Hook route.
    MONITORINFO monitor{sizeof(monitor)};
    const HMONITOR nearest=MonitorFromWindow(hwnd,MONITOR_DEFAULTTONEAREST);
    if(!nearest || !GetMonitorInfoW(nearest,&monitor)) return TRUE;
    const RECT& mr=monitor.rcMonitor;
    constexpr LONG tolerance=2;
    if(first.x<=mr.left+tolerance && first.y<=mr.top+tolerance &&
       last.x>=mr.right-tolerance && last.y>=mr.bottom-tolerance)
        return TRUE;
    const LONGLONG area=static_cast<LONGLONG>(width)*height;
    if(area>found->largestArea) {
        found->hwnd=hwnd;
        found->client=RECT{first.x,first.y,last.x,last.y};
        found->largestArea=area;
    }
    return TRUE;
}

static bool OscEligibleClassicD3D9GpuWindow(HWND& hwnd,RECT& bounds,
    DWORD previousGameForegroundPid) {
    hwnd=nullptr;
    if(!OscDx9WindowedPreviewRequested() ||
       g_dx9_windowed_gpu_explicit_cpu.load(std::memory_order_acquire) ||
       !g_gpu_ok || !g_gpu_shared || !g_dcomp_bound || g_cfg.windowed ||
       !g_last_cef_gpu_shared_tick.load(std::memory_order_acquire))
        return false;
    // Explicit renderer identity is mandatory; never guess from an EXE name.
    const auto* consumer=osc::d3d11_frame_publisher::GetConsumerAdapterInfo();
    if(!consumer || consumer->magic!=osc_frame_bridge::ConsumerAdapterMagic ||
       consumer->version!=osc_frame_bridge::ConsumerAdapterVersion ||
       consumer->ownerProcessId<=0 ||
       osc_frame_bridge::LoadConsumerRenderApi(*consumer)!=
           osc_frame_bridge::ConsumerRenderApiD3D9)
        return false;
    const DWORD gamePid=static_cast<DWORD>(consumer->ownerProcessId);
    if(IsHookGameFullscreen(gamePid))return false;
    HWND foreground=GetForegroundWindow();
    if(foreground)foreground=GetAncestor(foreground,GA_ROOT);
    DWORD foregroundPid=0;
    if(foreground)GetWindowThreadProcessId(foreground,&foregroundPid);
    const bool gameForeground=foregroundPid==gamePid;
    const bool oscInteractive=foreground==g_hwnd &&
        g_ui_open_snapshot.load(std::memory_order_acquire) &&
        (g_dx9_windowed_gpu_active.load(std::memory_order_acquire) ||
         previousGameForegroundPid==gamePid);
    if(!gameForeground && !oscInteractive)return false;
    OscDx9WindowedGpuSearch found{};
    found.pid=gamePid;
    EnumWindows(OscFindDx9WindowedGpuHwnd,reinterpret_cast<LPARAM>(&found));
    if(!found.hwnd)return false;
    hwnd=found.hwnd;
    bounds=found.client;
    return true;
}

static bool IsHookGameForeground() {
    if (!kHookModeEnabled) return false;
    const auto* consumerAdapterInfo = osc::d3d11_frame_publisher::GetConsumerAdapterInfo();
    if (!consumerAdapterInfo ||
        consumerAdapterInfo->magic != osc_frame_bridge::ConsumerAdapterMagic ||
        consumerAdapterInfo->version != osc_frame_bridge::ConsumerAdapterVersion)
        return false;

    const LONG gamePid = consumerAdapterInfo->ownerProcessId;
    if (gamePid <= 0)
        return false;

    if (!IsHookGameFullscreen(static_cast<DWORD>(gamePid)))
        return false;

    return osc_frame_bridge::IsGameOrNvidiaOverlayForeground(
        static_cast<std::uint32_t>(gamePid));
}

static bool IsHookGameForegroundStable() {
    static std::mutex mutex;
    static bool initialized = false;
    static bool stableState = false;
    static bool candidateState = false;
    static ULONGLONG candidateSince = 0;
    constexpr ULONGLONG transitionDelayMs = 200;

    const bool foreground = IsHookGameForeground();
    const ULONGLONG now = GetTickCount64();
    std::lock_guard<std::mutex> lock(mutex);
    if (!initialized) {
        initialized = true;
        stableState = foreground;
        candidateState = foreground;
        candidateSince = now;
        return stableState;
    }
    if (foreground == stableState) {
        candidateState = foreground;
        candidateSince = now;
        return stableState;
    }
    if (foreground != candidateState) {
        candidateState = foreground;
        candidateSince = now;
        return stableState;
    }
    if (now - candidateSince >= transitionDelayMs)
        stableState = candidateState;
    return stableState;
}

// วาดลง RT ของเราเสมอ แล้ว copy ลง back buffer — บังคับทุกเส้นทางผ่านนี้
static bool EnsureOwnRT(int w, int h) {
    if (g_own_rt && g_own_w == w && g_own_h == h) return true;
    if (g_own_rt) { g_own_rt->Release(); g_own_rt = nullptr; g_gpu_rtv->Release(); g_gpu_rtv = nullptr; }
    D3D11_TEXTURE2D_DESC td{};
    td.Width = w; td.Height = h; td.MipLevels = 1; td.ArraySize = 1;
    // ★ TYPELESS (10:5x): shared texture ของ CEF เป็น TYPELESS — CopyResource
    //   ต้องการ format ตรงกัน ไม่งั้นเฟลเงียบ → ownRT ไม่เคยมีเนื้อหา = จอโปร่งตลอด
    td.Format = DXGI_FORMAT_B8G8R8A8_TYPELESS; td.SampleDesc.Count = 1;
    td.Usage = D3D11_USAGE_DEFAULT;
    td.BindFlags = D3D11_BIND_RENDER_TARGET | D3D11_BIND_SHADER_RESOURCE;
    if (FAILED(g_gpu_dev->CreateTexture2D(&td, nullptr, &g_own_rt))) return false;
    // RTV บังคับ UNORM (typeless ต้องระบุ view format จริง)
    D3D11_RENDER_TARGET_VIEW_DESC rd{};
    rd.Format = DXGI_FORMAT_B8G8R8A8_UNORM;
    rd.ViewDimension = D3D11_RTV_DIMENSION_TEXTURE2D;
    if (FAILED(g_gpu_dev->CreateRenderTargetView(g_own_rt, &rd, &g_gpu_rtv))) return false;
    g_own_w = w; g_own_h = h;
    return true;
}
enum class OscPresentResult { Presented, Busy, Failed, Queued };
static bool OscQueueDesktopPresentFrame(ID3D11ShaderResourceView* sharedSrv = nullptr, int w = 0, int h = 0);
static OscPresentResult PresentCurrentBackBuffer(bool forceNonBlocking,
    std::uint64_t* presentStartUsOut = nullptr);

// Called under the GPU mutex, after the desktop worker has waited for DXGI.
// Never queue a CEF shared handle: GPU command ordering protects our persistent ownRT.
static bool CopyOwnRTToSwap(int w, int h) {
    if (!g_gpu_swap || !g_own_rt) return false;
    ID3D11Texture2D* back = nullptr;
    if (FAILED(g_gpu_swap->GetBuffer(0, __uuidof(ID3D11Texture2D), (void**)&back)) || !back)
        return false;
    RECT dx9Preview{};
    if (!g_cfg.windowed && !g_game_focused.load(std::memory_order_acquire) &&
        !OscDx9WindowedGpuRect(dx9Preview)) {
        D3D11_TEXTURE2D_DESC backDesc{};
        back->GetDesc(&backDesc);
        if (w != static_cast<int>(backDesc.Width) || h != static_cast<int>(backDesc.Height)) {
            back->Release();
            back = nullptr;
            if (w <= 0 || h <= 0) return false;
            // This path already holds the present/GPU mutex. Resize only on a new
            // frame size, and never copy between differently sized textures.
            static ULONGLONG lastAttempt = 0;
            static int lastWidth = 0, lastHeight = 0;
            const auto now = GetTickCount64();
            if (w == lastWidth && h == lastHeight && now - lastAttempt < 250)
                return false;
            lastAttempt = now; lastWidth = w; lastHeight = h;
            DXGI_SWAP_CHAIN_DESC1 desc{};
            if (FAILED(g_gpu_swap->GetDesc1(&desc))) return false;
            const HRESULT resized = g_gpu_swap->ResizeBuffers(
                0, static_cast<UINT>(w), static_cast<UINT>(h), DXGI_FORMAT_UNKNOWN, desc.Flags);
            if (FAILED(resized)) {
                Log("[desktop-display] swapchain resize failed hr=" + std::to_string(static_cast<long>(resized)));
                return false;
            }
            lastWidth = lastHeight = 0;
            Log("[desktop-display] swapchain resized to " + std::to_string(w) + "x" + std::to_string(h));
            if (FAILED(g_gpu_swap->GetBuffer(0, __uuidof(ID3D11Texture2D), (void**)&back)) || !back)
                return false;
        }
    }

    if(!g_game_focused.load(std::memory_order_acquire)&&g_dcomp_visual&&w>0&&h>0) {
        const RECT screen=OscRenderScreenRect();
        RECT gpuWindow{};
        const bool dx9WindowedGpu = OscDx9WindowedGpuRect(gpuWindow);
        const float scaleX=static_cast<float>(screen.right-screen.left)/w;
        // The DComp visual always contains full CEF content. Restrict it to
        // the verified classic-DX9 client in opt-in windowed GPU mode.
        const float scaleY=dx9WindowedGpu ?
            static_cast<float>(screen.bottom-screen.top)/h : scaleX;
        const float offsetY=dx9WindowedGpu ? 0.0f :
            (static_cast<float>(screen.bottom-screen.top)-h*scaleY)*0.5f;
        static float previousScaleX=-1,previousScaleY=-1,previousOffset=-1;
        if(scaleX!=previousScaleX||scaleY!=previousScaleY||offsetY!=previousOffset) {
            const D2D_MATRIX_3X2_F transform{scaleX,0,0,scaleY,0,offsetY};
            if(SUCCEEDED(g_dcomp_visual->SetTransform(transform))) {
                previousScaleX=scaleX;previousScaleY=scaleY;previousOffset=offsetY;
            }
        }
    }
    const auto copyStartUs = OscPerfNowUs();
    g_gpu_ctx->CopyResource(back, g_own_rt);
    const auto copyCallUs = OscPerfNowUs() - copyStartUs;
    back->Release();
    g_osc_perf.copyCalls.fetch_add(1, std::memory_order_relaxed);
    OscPerfAccumulate(g_osc_perf.copyCallTotalUs, g_osc_perf.copyCallMaxUs, copyCallUs);
    return true;
}

static OscPresentResult PresentToSwap(int w, int h, bool deferDesktopPresent = false) {
    if (g_game_focused.load(std::memory_order_acquire)) {
        // Upload fallback must also leave the hidden desktop swap chain alone.
        g_gpu_frame.store(true, std::memory_order_release);
        return OscPresentResult::Queued;
    }
    if (deferDesktopPresent &&
        !g_game_focused.load(std::memory_order_acquire)) {
        if (OscQueueDesktopPresentFrame())
            return OscPresentResult::Queued;
        // Keep Desktop pacing in one place; retry worker creation on the next
        // paint rather than presenting synchronously outside its frame limit.
        return OscPresentResult::Failed;
    }
    if (!CopyOwnRTToSwap(w, h)) return OscPresentResult::Failed;
    return PresentCurrentBackBuffer(false);
}

static OscPresentResult PresentCurrentBackBuffer(bool forceNonBlocking,
    std::uint64_t* presentStartUsOut) {
    const bool hookMode = g_game_focused.load(std::memory_order_acquire);
    if (forceNonBlocking && hookMode)
        return OscPresentResult::Failed;

    const bool nonBlockingPresent =
        forceNonBlocking || (hookMode && OscNonBlockingPresentEnabled());
    static std::atomic<int> lastPresentPolicy{ -1 };
    const bool desktopVsync = forceNonBlocking && g_cfg.desktop_vsync;
    const int presentPolicy = forceNonBlocking ? (desktopVsync ? 4 : 3) :
        (hookMode ? (nonBlockingPresent ? 2 : 1) : 0);
    const int previousPolicy = lastPresentPolicy.exchange(
        presentPolicy, std::memory_order_relaxed);
    if (presentPolicy != previousPolicy) {
        const char* policyName = forceNonBlocking ?
            (desktopVsync ? "desktop/worker-vsync" : "desktop/worker-nonblocking") :
            (hookMode ? (nonBlockingPresent ? "hook/nonblocking" : "hook/normal-present") :
                "desktop/normal-present");
        Log(std::string("[gpu] Present policy=") + policyName);
    }

    const auto presentStartUs = OscPerfNowUs();
    const HRESULT hp = g_gpu_swap->Present(desktopVsync ? 1u : 0u,
        nonBlockingPresent ? DXGI_PRESENT_DO_NOT_WAIT : 0);
    if (presentStartUsOut) *presentStartUsOut = presentStartUs;
    const auto presentUs = OscPerfNowUs() - presentStartUs;
    if (nonBlockingPresent && hp == DXGI_ERROR_WAS_STILL_DRAWING) {
        // Desktop retries the same copied buffer until accepted. New CEF paints
        // continue updating ownRT and will be coalesced into the next copy.
        OscPerfRecordPresent(presentUs, 0, !forceNonBlocking,
            forceNonBlocking, false);
        return OscPresentResult::Busy;
    }

    static ULONGLONG last_hr_log = 0;
    const ULONGLONG now = GetTickCount64();
    if (FAILED(hp) && now - last_hr_log > 3000) {
        last_hr_log = now;
        char b[80];
        snprintf(b, sizeof(b), "[gpu] Present FAILED hr=0x%08lX", (unsigned long)hp);
        Log(b);
    }

    unsigned long long commitUs = 0;
    if (g_dcomp_dev) {
        const auto commitStartUs = OscPerfNowUs();
        g_dcomp_dev->Commit();
        commitUs = OscPerfNowUs() - commitStartUs;
    }
    OscPerfRecordPresent(presentUs, commitUs, false, false, SUCCEEDED(hp));
    static bool pres_log = false;
    if (!pres_log) {
        pres_log = true;
        Log("[gpu] composite PRESENT ok (own-rt + copy)");
    }
    if (SUCCEEDED(hp)) g_gpu_frame.store(true);
    return SUCCEEDED(hp) ? OscPresentResult::Presented : OscPresentResult::Failed;
}

static const char* kQuadVS =
    "struct VSOut { float4 pos : SV_Position; float2 uv : TEXCOORD; };"
    "VSOut VS(uint id : SV_VertexID) {"
    "  VSOut o;"
    "  float2 p = float2((id << 1) & 2, id & 2);"
    "  o.uv = p;"
    "  o.pos = float4(p.x * 2 - 1, 1 - p.y * 2, 0, 1);"
    "  return o; }";
static const char* kSharedQuadVS =
    "struct VSOut { float4 pos : SV_Position; float2 uv : TEXCOORD; };"
    "VSOut VS(uint id : SV_VertexID) {"
    "  VSOut o;"
    "  float2 p = float2((id << 1) & 2, id & 2);"
    "  o.uv = p;"
    "  o.pos = float4(p.x * 2 - 1, 1 - p.y * 2, 0, 1);"
    "  return o; }";
static const char* kPremulPS =
    "Texture2D tex : register(t0); SamplerState samp : register(s0);"
    "float4 PS(float4 pos : SV_Position, float2 uv : TEXCOORD) : SV_Target {"
    "  float4 c = tex.Sample(samp, uv);"
    "  return float4(c.rgb * c.a, c.a); }";   // สำหรับ OnPaint (straight alpha)
static const char* kTestPS =
    "float4 PS(float4 pos : SV_Position, float2 uv : TEXCOORD) : SV_Target {"
    "  return float4(1, 0, 0, 1); }";   // วินิจฉัย: แดงล้วน ไม่แตะ texture
static const char* kPassPS =
    "Texture2D tex : register(t0); SamplerState samp : register(s0);"
    "float4 PS(float4 pos : SV_Position, float2 uv : TEXCOORD) : SV_Target {"
    "  return tex.Sample(samp, uv); }";

// Asynchronous GPU alpha scan: inspect the shared CEF surface on-GPU, then
// read back only a 32-bit occupancy result. The render callback never waits.
static void ReleaseSurfaceVisibilityProbe() {
    for (auto& slot : g_visibility_readback) {
        if (slot.staging) { slot.staging->Release(); slot.staging = nullptr; }
        slot.pending = false;
        slot.serial = 0;
    }
    if (g_visibility_result_uav) { g_visibility_result_uav->Release(); g_visibility_result_uav = nullptr; }
    if (g_visibility_result) { g_visibility_result->Release(); g_visibility_result = nullptr; }
    if (g_visibility_params) { g_visibility_params->Release(); g_visibility_params = nullptr; }
    if (g_visibility_cs) { g_visibility_cs->Release(); g_visibility_cs = nullptr; }
    g_visibility_probe_ready = false;
    g_visibility_probe_next = 0;
    g_visibility_probe_serial = 0;
    g_visibility_applied_serial = 0;
    g_visibility_last_probe_ms = 0;
    g_visibility_deferred = false;
    g_visibility_work_needed.store(false,std::memory_order_release);
}

static bool InitSurfaceVisibilityProbe() {
    static const char* shader =
        "Texture2D<float4> Source : register(t0);"
        "RWByteAddressBuffer Result : register(u0);"
        "cbuffer Params : register(b0) { uint Width; uint Height; float AlphaThreshold; uint Reserved; };"
        "groupshared uint GroupHasContent;"
        "[numthreads(16,16,1)]"
        "void CSMain(uint3 id : SV_DispatchThreadID, uint3 tid : SV_GroupThreadID) {"
        "  if (tid.x == 0 && tid.y == 0) GroupHasContent = 0;"
        "  GroupMemoryBarrierWithGroupSync();"
        "  if (id.x < Width && id.y < Height) {"
        "    float alpha = Source.Load(int3(id.xy, 0)).a;"
        "    if (alpha > AlphaThreshold) { uint ignored; InterlockedOr(GroupHasContent, 1, ignored); }"
        "  }"
        "  GroupMemoryBarrierWithGroupSync();"
        "  if (tid.x == 0 && tid.y == 0 && GroupHasContent != 0) {"
        "    uint ignored; Result.InterlockedOr(0, 1, ignored);"
        "  }"
        "}";

    ID3DBlob* bytecode = nullptr;
    ID3DBlob* errors = nullptr;
    HRESULT hr = D3DCompile(shader, strlen(shader), nullptr, nullptr, nullptr,
        "CSMain", "cs_5_0", D3DCOMPILE_OPTIMIZATION_LEVEL3, 0,
        &bytecode, &errors);
    if (FAILED(hr)) {
        if (errors) {
            Log(std::string("[presentation] alpha probe compile failed: ") +
                (const char*)errors->GetBufferPointer());
            errors->Release();
        } else {
            Log("[presentation] alpha probe compile failed hr=" +
                std::to_string((long)hr));
        }
        if (bytecode) bytecode->Release();
        return false;
    }
    hr = g_gpu_dev->CreateComputeShader(
        bytecode->GetBufferPointer(), bytecode->GetBufferSize(), nullptr,
        &g_visibility_cs);
    bytecode->Release();
    if (errors) errors->Release();
    if (FAILED(hr)) {
        ReleaseSurfaceVisibilityProbe();
        Log("[presentation] alpha probe shader creation failed");
        return false;
    }

    D3D11_BUFFER_DESC paramsDesc{};
    paramsDesc.ByteWidth = 16;
    paramsDesc.Usage = D3D11_USAGE_DEFAULT;
    paramsDesc.BindFlags = D3D11_BIND_CONSTANT_BUFFER;
    hr = g_gpu_dev->CreateBuffer(&paramsDesc, nullptr, &g_visibility_params);
    if (FAILED(hr)) {
        ReleaseSurfaceVisibilityProbe();
        Log("[presentation] alpha probe constant buffer creation failed");
        return false;
    }

    D3D11_BUFFER_DESC resultDesc{};
    resultDesc.ByteWidth = 4;
    resultDesc.Usage = D3D11_USAGE_DEFAULT;
    resultDesc.BindFlags = D3D11_BIND_UNORDERED_ACCESS;
    resultDesc.MiscFlags = D3D11_RESOURCE_MISC_BUFFER_ALLOW_RAW_VIEWS;
    hr = g_gpu_dev->CreateBuffer(&resultDesc, nullptr, &g_visibility_result);
    if (FAILED(hr)) {
        ReleaseSurfaceVisibilityProbe();
        Log("[presentation] alpha probe result buffer creation failed");
        return false;
    }

    D3D11_UNORDERED_ACCESS_VIEW_DESC uavDesc{};
    uavDesc.Format = DXGI_FORMAT_R32_TYPELESS;
    uavDesc.ViewDimension = D3D11_UAV_DIMENSION_BUFFER;
    uavDesc.Buffer.NumElements = 1;
    uavDesc.Buffer.Flags = D3D11_BUFFER_UAV_FLAG_RAW;
    hr = g_gpu_dev->CreateUnorderedAccessView(
        g_visibility_result, &uavDesc, &g_visibility_result_uav);
    if (FAILED(hr)) {
        ReleaseSurfaceVisibilityProbe();
        Log("[presentation] alpha probe UAV creation failed");
        return false;
    }

    D3D11_BUFFER_DESC stagingDesc{};
    stagingDesc.ByteWidth = 4;
    stagingDesc.Usage = D3D11_USAGE_STAGING;
    stagingDesc.CPUAccessFlags = D3D11_CPU_ACCESS_READ;
    for (auto& slot : g_visibility_readback) {
        hr = g_gpu_dev->CreateBuffer(&stagingDesc, nullptr, &slot.staging);
        if (FAILED(hr)) {
            ReleaseSurfaceVisibilityProbe();
            Log("[presentation] alpha probe staging buffer creation failed");
            return false;
        }
    }

    g_visibility_probe_ready = true;
    // Arm the readback timer only when an actual CEF frame is queued.
    Log("[presentation] GPU alpha probe ready (frame-driven)");
    return true;
}

static void OscPollSurfaceVisibilityProbeLocked() {
    if (!g_visibility_probe_ready || !g_gpu_ctx) return;

    bool hasNewest = false;
    bool newestVisible = false;
    std::uint64_t newestSerial = g_visibility_applied_serial;
    for (auto& slot : g_visibility_readback) {
        if (!slot.pending || !slot.staging) continue;
        D3D11_MAPPED_SUBRESOURCE mapped{};
        const HRESULT hr = g_gpu_ctx->Map(
            slot.staging, 0, D3D11_MAP_READ, D3D11_MAP_FLAG_DO_NOT_WAIT, &mapped);
        if (hr == DXGI_ERROR_WAS_STILL_DRAWING) continue;
        if (FAILED(hr)) {
            slot.pending = false;
            Log("[presentation] alpha readback failed hr=" +
                std::to_string((long)hr));
            continue;
        }
        const std::uint32_t value =
            *static_cast<const std::uint32_t*>(mapped.pData);
        g_gpu_ctx->Unmap(slot.staging, 0);
        slot.pending = false;
        if (slot.transitionId && OscTransitionTraceEnabled()) {
            Log("[alpha-probe] id=" + std::to_string(slot.transitionId) +
                " serial=" + std::to_string(slot.serial) + " visible=" +
                std::to_string(value != 0) + " age_us=" +
                std::to_string(OscPerfNowUs() - slot.queuedUs) +
                " qpc_us=" + std::to_string(OscPerfNowUs()));
        }
        if (slot.serial > newestSerial) {
            newestSerial = slot.serial;
            newestVisible = value != 0;
            hasNewest = true;
        }
    }
    if (hasNewest) {
        g_visibility_applied_serial = newestSerial;
        OscSetSurfaceHasContent(newestVisible, "GPU alpha");
    }
}

static void OscQueueSurfaceVisibilityProbeLocked(
    ID3D11ShaderResourceView* source, int width, int height) {
    if (!g_visibility_probe_ready || !source || width <= 0 || height <= 0)
        return;

    OscPollSurfaceVisibilityProbeLocked();
    const ULONGLONG now = GetTickCount64();
    // Coalesce real CEF callbacks at 60 Hz while hidden/revealing, 30 Hz
    // while visibly steady. Always finish the latest skipped frame.
    const auto interval = g_surface_has_content.load(std::memory_order_acquire) && OscAnyVisualIntent() ? 33u : 16u;
    if (g_visibility_last_probe_ms && now - g_visibility_last_probe_ms < interval) {
        g_visibility_deferred=true; OscRequestVisibilityReadback(); return;
    }

    int selected = -1;
    for (unsigned n = 0; n < _countof(g_visibility_readback); ++n) {
        const unsigned index =
            (g_visibility_probe_next + n) % _countof(g_visibility_readback);
        if (!g_visibility_readback[index].pending &&
            g_visibility_readback[index].staging) {
            selected = static_cast<int>(index);
            break;
        }
    }
    if (selected < 0) {g_visibility_deferred=true; OscRequestVisibilityReadback(); return;}

    const UINT clear[4] = { 0, 0, 0, 0 };
    g_gpu_ctx->ClearUnorderedAccessViewUint(g_visibility_result_uav, clear);
    struct VisibilityParams { UINT width, height; float threshold; UINT reserved; };
    const VisibilityParams constants{
        static_cast<UINT>(width), static_cast<UINT>(height), 0.0f, 0
    };
    g_gpu_ctx->UpdateSubresource(
        g_visibility_params, 0, nullptr, &constants, 0, 0);
    g_gpu_ctx->CSSetShader(g_visibility_cs, nullptr, 0);
    g_gpu_ctx->CSSetShaderResources(0, 1, &source);
    g_gpu_ctx->CSSetUnorderedAccessViews(
        0, 1, &g_visibility_result_uav, nullptr);
    g_gpu_ctx->CSSetConstantBuffers(0, 1, &g_visibility_params);
    g_gpu_ctx->Dispatch(
        (static_cast<UINT>(width) + 15u) / 16u,
        (static_cast<UINT>(height) + 15u) / 16u, 1u);
    ID3D11ShaderResourceView* nullSrv = nullptr;
    ID3D11UnorderedAccessView* nullUav = nullptr;
    ID3D11Buffer* nullBuffer = nullptr;
    g_gpu_ctx->CSSetShaderResources(0, 1, &nullSrv);
    g_gpu_ctx->CSSetUnorderedAccessViews(0, 1, &nullUav, nullptr);
    g_gpu_ctx->CSSetConstantBuffers(0, 1, &nullBuffer);
    g_gpu_ctx->CSSetShader(nullptr, nullptr, 0);

    auto& slot = g_visibility_readback[selected];
    g_gpu_ctx->CopyResource(slot.staging, g_visibility_result);
    slot.pending = true;
    slot.serial = ++g_visibility_probe_serial;
    slot.transitionId = OscTransitionTraceEnabled() && OscOpeningVisibilityActive(now)
        ? g_transition_sample.load(std::memory_order_acquire) : 0;
    slot.queuedUs = slot.transitionId ? OscPerfNowUs() : 0;
    g_visibility_probe_next =
        (static_cast<unsigned>(selected) + 1u) % _countof(g_visibility_readback);
    g_visibility_last_probe_ms = now;
    g_visibility_deferred=false;
    OscRequestVisibilityReadback();
}       // shared texture ของ CEF = premultiplied มาแล้ว ห้ามซ้ำ

static bool DrawSharedTexture(ID3D11ShaderResourceView* srv,
    int w, int h) {
    if (!srv || !g_gpu_vs_shared || !g_gpu_ps_pass || !EnsureOwnRT(w, h))
        return false;

    D3D11_VIEWPORT vp{ 0, 0, (float)w, (float)h, 0, 1 };
    g_gpu_ctx->OMSetRenderTargets(1, &g_gpu_rtv, nullptr);
    g_gpu_ctx->RSSetViewports(1, &vp);
    g_gpu_ctx->PSSetShaderResources(0, 1, &srv);
    g_gpu_ctx->PSSetSamplers(0, 1, &g_gpu_samp);
    g_gpu_ctx->VSSetShader(g_gpu_vs_shared, nullptr, 0);
    g_gpu_ctx->PSSetShader(g_gpu_ps_pass, nullptr, 0);
    g_gpu_ctx->IASetPrimitiveTopology(D3D11_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
    g_gpu_ctx->Draw(3, 0);
    ID3D11ShaderResourceView* null_srv = nullptr;
    g_gpu_ctx->PSSetShaderResources(0, 1, &null_srv);
    return true;
}

// Native CEF Hook capture needs a D3D11 device/context, not a desktop swap chain,
// DirectComposition target, shaders, or alpha-visibility probe.
static bool GpuCaptureDeviceInit() {
    if (g_gpu_dev && g_gpu_ctx) {
        g_gpu_capture_device_ready = true;
        return true;
    }

    UINT flags = D3D11_CREATE_DEVICE_BGRA_SUPPORT;
    D3D_FEATURE_LEVEL featureLevel{};
    const HRESULT hr = D3D11CreateDevice(nullptr, D3D_DRIVER_TYPE_HARDWARE,
        nullptr, flags, nullptr, 0, D3D11_SDK_VERSION,
        &g_gpu_dev, &featureLevel, &g_gpu_ctx);
    if (FAILED(hr) || !g_gpu_dev || !g_gpu_ctx) {
        if (g_gpu_ctx) { g_gpu_ctx->Release(); g_gpu_ctx = nullptr; }
        if (g_gpu_dev) { g_gpu_dev->Release(); g_gpu_dev = nullptr; }
        Log("[gpu-capture] D3D11 device creation failed hr=" +
            std::to_string(static_cast<long>(hr)));
        return false;
    }

    ID3D11Multithread* multithread = nullptr;
    if (SUCCEEDED(g_gpu_ctx->QueryInterface(
            __uuidof(ID3D11Multithread),
            reinterpret_cast<void**>(&multithread)))) {
        multithread->SetMultithreadProtected(TRUE);
        multithread->Release();
    }

    g_gpu_capture_device_ready = true;
    Log("[gpu-capture] Native FrameSink D3D11 device ready (no Desktop compositor)");
    return true;
}

// Opt-in desktop-only A/B switches. Never touch global GPU or Windows VSync.
static bool GpuCompositorInit(HWND hwnd, int w, int h) {
    UINT flags = D3D11_CREATE_DEVICE_BGRA_SUPPORT;
    D3D_FEATURE_LEVEL fl;
    HRESULT hr = D3D11CreateDevice(nullptr, D3D_DRIVER_TYPE_HARDWARE, nullptr, flags,
        nullptr, 0, D3D11_SDK_VERSION, &g_gpu_dev, &fl, &g_gpu_ctx);
    if (FAILED(hr)) { Log("[gpu] device FAILED hr=" + std::to_string((long)hr)); return false; }
    {
        // [FIX-B] publish worker Maps staging textures off-thread while the
        // UI thread composites; driver-side locking must be enabled.
        ID3D11Multithread* mt = nullptr;
        if (SUCCEEDED(g_gpu_ctx->QueryInterface(
                __uuidof(ID3D11Multithread),
                reinterpret_cast<void**>(&mt)))) {
            mt->SetMultithreadProtected(TRUE);
            mt->Release();
        }
    }
    Log("[gpu] device OK");

    IDXGIDevice2* dxgiDev = nullptr; IDXGIFactory2* fac = nullptr;
    IDXGISwapChain1* swap = nullptr; ID3D11PixelShader* ps = nullptr;
    ID3D11VertexShader* vs = nullptr; ID3D11VertexShader* shared_vs = nullptr;
    ID3D11SamplerState* samp = nullptr;

    if (FAILED(hr = g_gpu_dev->QueryInterface(__uuidof(IDXGIDevice2), (void**)&dxgiDev)))
        { Log("[gpu] step QI dxgiDev hr=" + std::to_string((long)hr)); goto fail; }
    {
        // ไดรเวอร์บางตัวคืน factory รุ่น base — GetParent ทีละชั้น (device→adapter→factory) แล้ว QI
        IDXGIAdapter* ad = nullptr;
        if (FAILED(hr = dxgiDev->GetParent(__uuidof(IDXGIAdapter), (void**)&ad)))
            { Log("[gpu] step adapter hr=" + std::to_string((long)hr)); goto fail; }
        IDXGIFactory* f1 = nullptr;
        if (FAILED(hr = ad->GetParent(__uuidof(IDXGIFactory), (void**)&f1)))
            { ad->Release(); Log("[gpu] step factory1 hr=" + std::to_string((long)hr)); goto fail; }
        ad->Release();
        hr = f1->QueryInterface(__uuidof(IDXGIFactory2), (void**)&fac);
        f1->Release();
        if (FAILED(hr)) { Log("[gpu] step factory2 QI hr=" + std::to_string((long)hr)); goto fail; }
    }
    {
        DXGI_SWAP_CHAIN_DESC1 sc{}; sc.Width = w; sc.Height = h;
        sc.Format = DXGI_FORMAT_B8G8R8A8_UNORM; sc.SampleDesc.Count = 1;
        // ★ 3 buffers (เดิม 2): วัดผลจริง 2026-10-20 — เมื่อ DWM ยังถือ buffer เก่าอยู่
        //   (เครื่องยุ่ง/เกมโหลด) GetBuffer+CopyResource ใน CEF callback บล็อก 40-136ms
        //   (log: comp_max≈pres_max≈cb_max) = สะดุดเห็นได้ชัด buffer ที่ 3 ให้ DXGI มี
        //   ตัวสำรองพองานยังไม่เสร็จ โดยไม่เพิ่มเวลาแฝงจริง (DWM sync จังหวะสร้างเอง)
        sc.BufferCount = 3; sc.SwapEffect = DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL;
        sc.AlphaMode = DXGI_ALPHA_MODE_PREMULTIPLIED;
        sc.Flags = DXGI_SWAP_CHAIN_FLAG_FRAME_LATENCY_WAITABLE_OBJECT;
        hr = fac->CreateSwapChainForComposition(g_gpu_dev, &sc, nullptr, &swap);
        if (FAILED(hr)) {
            // Keep the existing composition path on drivers without waitable support.
            sc.Flags = 0;
            if (swap) { swap->Release(); swap = nullptr; }
            hr = fac->CreateSwapChainForComposition(g_gpu_dev, &sc, nullptr, &swap);
        }
        if (FAILED(hr))
            { Log("[gpu] step swapchain hr=" + std::to_string((long)hr)); goto fail; }
        if (sc.Flags) {
            IDXGISwapChain2* swap2 = nullptr;
            if (SUCCEEDED(swap->QueryInterface(__uuidof(IDXGISwapChain2),
                    reinterpret_cast<void**>(&swap2)))) {
                constexpr UINT maxFrameLatency = 2U;
                if (SUCCEEDED(swap2->SetMaximumFrameLatency(maxFrameLatency)))
                    g_desktop_frame_latency_event = swap2->GetFrameLatencyWaitableObject();
                Log("[gpu] DXGI maximum frame latency=" +
                    std::to_string(maxFrameLatency));
                swap2->Release();
            }
        }
        Log(g_desktop_frame_latency_event ?
            "[gpu] desktop frame pacing=DXGI waitable" :
            "[gpu] desktop frame pacing=worker retry fallback");
        Log("[gpu] swapchain OK (premultiplied)");
    }
    {   // DComp: ผูก swapchain เข้าหน้าต่าง
        IDCompositionDevice* dcompDev = nullptr;
        if (FAILED(hr = DCompositionCreateDevice(dxgiDev, __uuidof(IDCompositionDevice), (void**)&dcompDev)))
            { Log("[gpu] step dcomp dev hr=" + std::to_string((long)hr)); goto fail; }
        // ★ ห้ามสร้าง target ที่นี่ (บทเรียน 10:2x): CreateTargetForHwnd ต่อ hwnd ได้ "ครั้งเดียว"
        //   ตลอดชีวิตหน้าต่าง — สร้างที่ boot แล้ว BindDcompTarget ตอนโชว์จะ FAILED ตลอด
        //   → visual ไม่เคยถูกผูก = GPU path วาดไม่ลงจอ — ให้ BindDcompTarget สร้างครั้งเดียวตอนโชว์
        g_dcomp_dev = dcompDev;
        g_dxgi_dev2 = dxgiDev; dxgiDev->AddRef();
        Log("[gpu] dcomp device ready (target จะสร้างตอนโชว์)");
        dxgiDev->Release();
    }
    {   // shaders
        ID3DBlob* vb = nullptr; ID3DBlob* pb = nullptr; ID3DBlob* err = nullptr;
        if (FAILED(hr = D3DCompile(kQuadVS, strlen(kQuadVS), nullptr, nullptr, nullptr, "VS", "vs_5_0", 0, 0, &vb, &err)))
            { if (err) { Log(std::string("[gpu] VS compile: ") + (char*)err->GetBufferPointer()); err->Release(); } goto fail; }
        if (FAILED(hr = D3DCompile(kPremulPS, strlen(kPremulPS), nullptr, nullptr, nullptr, "PS", "ps_5_0", 0, 0, &pb, &err)))
            { if (vb) vb->Release(); if (err) { Log(std::string("[gpu] PS compile: ") + (char*)err->GetBufferPointer()); err->Release(); } goto fail; }
        hr = g_gpu_dev->CreateVertexShader(vb->GetBufferPointer(), vb->GetBufferSize(), nullptr, &vs);
        if (SUCCEEDED(hr)) hr = g_gpu_dev->CreatePixelShader(pb->GetBufferPointer(), pb->GetBufferSize(), nullptr, &ps);
        vb->Release(); pb->Release();
        if (FAILED(hr)) { Log("[gpu] create shaders hr=" + std::to_string((long)hr)); goto fail; }
        ID3DBlob* shared_vb = nullptr; ID3DBlob* shared_err = nullptr;
        if (FAILED(hr = D3DCompile(kSharedQuadVS, strlen(kSharedQuadVS), nullptr, nullptr, nullptr,
                "VS", "vs_5_0", 0, 0, &shared_vb, &shared_err))) {
            if (shared_err) {
                Log(std::string("[gpu] shared VS compile: ") + (char*)shared_err->GetBufferPointer());
                shared_err->Release();
            }
            goto fail;
        }
        hr = g_gpu_dev->CreateVertexShader(shared_vb->GetBufferPointer(),
            shared_vb->GetBufferSize(), nullptr, &shared_vs);
        shared_vb->Release();
        if (shared_err) shared_err->Release();
        if (FAILED(hr)) { Log("[gpu] create shared VS hr=" + std::to_string((long)hr)); goto fail; }
        if (GetEnvironmentVariableA("OSC_PSTEST", nullptr, 0) > 0) {
            ID3DBlob* pt = nullptr; ID3DBlob* et = nullptr;
            if (SUCCEEDED(D3DCompile(kTestPS, strlen(kTestPS), nullptr, nullptr, nullptr, "PS", "ps_5_0", 0, 0, &pt, &et))) {
                if (g_gpu_ps_pass) g_gpu_ps_pass->Release();
                g_gpu_dev->CreatePixelShader(pt->GetBufferPointer(), pt->GetBufferSize(), nullptr, &g_gpu_ps_pass);
                g_gpu_ps = g_gpu_ps_pass;   // ทับทั้งสองเส้นทาง
                Log("[diag] OSC_PSTEST=1 → solid red PS");
            }
            if (pt) pt->Release(); if (et) et->Release();
        }
        {   // passthrough PS สำหรับ shared texture (premultiplied แล้ว)
            ID3DBlob* pb2 = nullptr; ID3DBlob* err2 = nullptr;
            if (SUCCEEDED(D3DCompile(kPassPS, strlen(kPassPS), nullptr, nullptr, nullptr, "PS", "ps_5_0", 0, 0, &pb2, &err2)))
                g_gpu_dev->CreatePixelShader(pb2->GetBufferPointer(), pb2->GetBufferSize(), nullptr, &g_gpu_ps_pass);
            else if (err2) Log(std::string("[gpu] pass PS compile: ") + (char*)err2->GetBufferPointer());
            if (pb2) pb2->Release();
            if (err2) err2->Release();
        }
        D3D11_SAMPLER_DESC sd{}; sd.Filter = D3D11_FILTER_MIN_MAG_LINEAR_MIP_POINT;
        sd.AddressU = sd.AddressV = sd.AddressW = D3D11_TEXTURE_ADDRESS_CLAMP;
        sd.ComparisonFunc = D3D11_COMPARISON_NEVER; sd.MaxLOD = D3D11_FLOAT32_MAX;
        if (FAILED(hr = g_gpu_dev->CreateSamplerState(&sd, &samp))) { Log("[gpu] sampler hr=" + std::to_string((long)hr)); goto fail; }
    }
    g_gpu_swap = swap; g_gpu_vs = vs; g_gpu_vs_shared = shared_vs;
    g_gpu_ps = ps; g_gpu_samp = samp;
    g_visibility_probe_ready = InitSurfaceVisibilityProbe();
    if (!g_visibility_probe_ready)
        Log("[presentation] shared texture will be disabled; CPU alpha fallback selected");
    dxgiDev->Release(); fac->Release();
    g_gpu_ok = true;
    Log("[gpu] D3D11 compositor ready (shared texture + DComp premultiplied)");
    return true;
fail:
    if (g_desktop_frame_latency_event) {
        CloseHandle(g_desktop_frame_latency_event);
        g_desktop_frame_latency_event = nullptr;
    }
    if (swap) swap->Release(); if (ps) ps->Release(); if (vs) vs->Release();
    if (shared_vs) shared_vs->Release(); if (samp) samp->Release();
    if (fac) fac->Release(); if (dxgiDev) dxgiDev->Release();
    Log("[gpu] init FAILED → fallback CPU path");
    return false;
}

// ★ สถานะ OSC (ย้ายขึ้นบน — ให้ GpuComposite/GPUDUMP ใช้ได้)
static std::vector<RECT> g_ui_rects;          // hit-test bounds in display coordinates
static std::mutex g_ui_rects_mutex;
static std::vector<RECT> g_notifier_rects;   // การ์ดที่กดได้ขณะหน้า base คลิกทะลุ
static std::mutex g_notifier_rects_mutex;
static double g_css_scale = 1.0;             // css px → จอ px (zoom แท้ fit)
static std::atomic<int> g_disp_w{ 0 }, g_disp_h{ 0 }, g_dst_x{ 0 }, g_dst_y{ 0 };
static bool g_ui_open = false;
static std::atomic<bool> g_overlay_keyboard_capture{ false };
static std::atomic<bool> g_route_clickthrough{ true };
static std::atomic<bool> g_panel_input{ false };
static osc::DesktopPointer g_desktop_pointer;
static bool g_applied_clickthrough = false;
static bool g_input_mode_initialized = false;
static HWND g_prev_fore = nullptr;           // หน้าต่างที่ถือโฟกัสก่อนเปิด OSC (คืนตอนปิด)
static int g_foreground_restore_attempts = 0;
static int g_osc_activation_attempts = 0;

// The base route is click-through while the OSC is closed (notifier-only).
// Once the user opens the OSC, it must accept input even if the page returns
// to the base hash while Hook Mode is switching focus away from the HWND.
static bool IsOverlayPanelOpen() {
    return g_remote_overlay_enabled.load(std::memory_order_acquire) && g_ui_open_snapshot.load(std::memory_order_acquire);
}

static bool IsOverlayInputEnabled() {
    if (!IsOverlayPanelOpen())
        return false;

#ifdef SHADOWPLAY_CBT1
    // Hook Mode follows the native panel state; Desktop waits for the page's
    // explicit enableInput acknowledgement before accepting native input.
    if (g_game_focused.load(std::memory_order_acquire))
        return true;
    return g_panel_input.load(std::memory_order_acquire);
#else
    return true;
#endif
}

static bool IsOverlayInputClickThrough() {
    return !IsOverlayInputEnabled();
}

// วาด shared texture ของ CEF ลง swapchain (เรียกจาก OnAcceleratedPaint — เธรด UI ของ CEF)
// Latest frame owned by HOST128, never a CEF pool texture. Access is
// serialized by d3d11_frame_publisher::Mutex() including timer/retry readers.
static ID3D11Texture2D* g_shared_tex = nullptr;
static ID3D11ShaderResourceView* g_shared_srv = nullptr;
static D3D11_TEXTURE2D_DESC g_shared_desc{};

// Called by the HWND thread under the publisher mutex. The retained SRV
// is our own newest complete CEF texture, never a recycled CEF pool handle.
static bool OscDrainVisibilityWorkLocked() {
    OscPollSurfaceVisibilityProbeLocked();
    if (g_visibility_deferred && g_shared_srv && g_visibility_probe_ready.load(std::memory_order_acquire))
        OscQueueSurfaceVisibilityProbeLocked(g_shared_srv,static_cast<int>(g_shared_desc.Width),static_cast<int>(g_shared_desc.Height));
    if (g_visibility_deferred) return true;
    for (const auto& slot:g_visibility_readback) if(slot.pending)return true;
    g_visibility_work_needed.store(false,std::memory_order_release);
    return false;
}

static ID3D11Device* OscHostGpuDevice() { return g_gpu_dev; }
static ID3D11DeviceContext* OscHostGpuContext() { return g_gpu_ctx; }
static ID3D11Texture2D* OscHostSharedTexture() { return g_shared_tex; }
static HWND OscHostWindow() { return g_hwnd; }
static UINT OscHostViewWidth() { return g_view_w > 0 ? static_cast<UINT>(g_view_w) : 0; }
static UINT OscHostViewHeight() { return g_view_h > 0 ? static_cast<UINT>(g_view_h) : 0; }
static bool OscHostGameFocused() { return g_game_focused.load(std::memory_order_acquire); }
static bool OscHostOverlayVisible() { return OscFramePublisherOverlayVisible(); }
static void OscHostD3D11PublisherLog(const std::string& message) { Log(message); }

// Native FrameSink buffers are consumed directly by the Hook publisher.
// Do not create an SRV or run Desktop alpha/composition work on this path.
// CEF 128 (Chromium 6613) returns the pool resource when the callback
// ends: open every callback, submit a GPU copy to a Host-owned texture,
// and release the imported resource before returning to CEF. Never retain
// a numeric HANDLE as identity and never read the pool from a timer.
static void LogSlowGpuStage(const char* stage, unsigned long long start) { const auto us = OscPerfNowUs() - start; if (us >= 20000) Log(std::string("[gpu-stall] ") + stage + " us=" + std::to_string(us)); }

static bool CaptureCefOwnedTexture(uint64_t shared_handle,
    bool nativeCapture, int& width, int& height) {
    if (!g_gpu_dev || !g_gpu_ctx || !shared_handle)
        return false;

    ID3D11Texture2D* imported = nullptr;
    ID3D11Device1* device1 = nullptr;
    const HANDLE handle = reinterpret_cast<HANDLE>(static_cast<uintptr_t>(shared_handle));
    const auto importStartUs = OscPerfNowUs();
    HRESULT hr = E_FAIL;
    if (SUCCEEDED(g_gpu_dev->QueryInterface(
            __uuidof(ID3D11Device1), reinterpret_cast<void**>(&device1)))) {
        hr = device1->OpenSharedResource1(handle, __uuidof(ID3D11Texture2D),
            reinterpret_cast<void**>(&imported));
        device1->Release();
    }
    if (FAILED(hr)) {
        hr = g_gpu_dev->OpenSharedResource(handle, __uuidof(ID3D11Texture2D),
            reinterpret_cast<void**>(&imported));
    }
    LogSlowGpuStage("import", importStartUs);
    if (FAILED(hr) || !imported) {
        if (imported) imported->Release();
        static int failures = 0;
        if (failures++ < 8) Log("[gpu] CEF shared resource open failed");
        return false;
    }
    const auto releaseImport = [](ID3D11Texture2D* texture) { texture->Release(); };
    const std::unique_ptr<ID3D11Texture2D, decltype(releaseImport)> source(imported, releaseImport);
    D3D11_TEXTURE2D_DESC desc{};
    source->GetDesc(&desc);
    DXGI_FORMAT viewFormat = desc.Format;
    if (viewFormat == DXGI_FORMAT_B8G8R8A8_TYPELESS)
        viewFormat = DXGI_FORMAT_B8G8R8A8_UNORM;
    else if (viewFormat == DXGI_FORMAT_R8G8B8A8_TYPELESS)
        viewFormat = DXGI_FORMAT_R8G8B8A8_UNORM;
    const bool bgra = viewFormat == DXGI_FORMAT_B8G8R8A8_UNORM;
    if (!desc.Width || !desc.Height || desc.ArraySize != 1 ||
        desc.MipLevels != 1 || desc.SampleDesc.Count != 1 ||
        desc.SampleDesc.Quality != 0 ||
        (!bgra && (nativeCapture || viewFormat != DXGI_FORMAT_R8G8B8A8_UNORM))) {
        static int failures = 0;
        if (failures++ < 8) Log("[gpu] unsupported CEF texture descriptor");
        return false;
    }
    if (!nativeCapture && (static_cast<int>(desc.Width) != width ||
        static_cast<int>(desc.Height) != height)) {
        static int failures = 0;
        if (failures++ < 8) Log("[gpu] CEF texture size mismatch");
        return false;
    }
    // Reuse only our own texture/SRV with matching descriptor. Source handles
    // can be recycled even when adjacent numeric values are identical.
    if (!g_shared_tex || !g_shared_srv ||
        g_shared_desc.Width != desc.Width || g_shared_desc.Height != desc.Height ||
        g_shared_desc.Format != desc.Format) {
        const auto allocationStartUs = OscPerfNowUs();
        D3D11_TEXTURE2D_DESC ownedDesc = desc;
        ownedDesc.Usage = D3D11_USAGE_DEFAULT;
        ownedDesc.BindFlags = D3D11_BIND_SHADER_RESOURCE;
        ownedDesc.CPUAccessFlags = 0;
        ownedDesc.MiscFlags = 0;
        ID3D11Texture2D* owned = nullptr;
        if (FAILED(g_gpu_dev->CreateTexture2D(&ownedDesc, nullptr, &owned)) || !owned)
            return false;
        D3D11_SHADER_RESOURCE_VIEW_DESC sd{};
        sd.Format = viewFormat;
        sd.ViewDimension = D3D11_SRV_DIMENSION_TEXTURE2D;
        sd.Texture2D.MipLevels = 1;
        ID3D11ShaderResourceView* srv = nullptr;
        if (FAILED(g_gpu_dev->CreateShaderResourceView(owned, &sd, &srv)) || !srv) {
            owned->Release();
            return false;
        }
        if (g_shared_srv) g_shared_srv->Release();
        if (g_shared_tex) g_shared_tex->Release();
        g_shared_tex = owned;
        g_shared_srv = srv;
        g_shared_desc = ownedDesc;
        LogSlowGpuStage("allocate", allocationStartUs);
        Log("[gpu] Host-owned CEF frame allocated " + std::to_string(desc.Width) +
            "x" + std::to_string(desc.Height));
    }
    // OnAcceleratedPaint supplies the full texture. Copy on the same GPU,
    // not through CPU staging; flush submission before CEF may recycle it.
    const auto copyStartUs = OscPerfNowUs();
    g_gpu_ctx->CopyResource(g_shared_tex, source.get());
    LogSlowGpuStage("cef-copy", copyStartUs);
    const auto flushStartUs = OscPerfNowUs();
    g_gpu_ctx->Flush();
    LogSlowGpuStage("cef-flush", flushStartUs);
    width = static_cast<int>(desc.Width);
    height = static_cast<int>(desc.Height);
    g_last_cef_gpu_shared_tick.store(GetTickCount64(), std::memory_order_relaxed);
    return true;
}

static OscPresentResult GpuAcquireNativeSharedTexture(
    uint64_t shared_handle, int& width, int& height) {
    if (!g_gpu_capture_device_ready ||
        !CaptureCefOwnedTexture(shared_handle, true, width, height))
        return OscPresentResult::Failed;
    g_gpu_frame.store(true, std::memory_order_release);
    return OscPresentResult::Queued;
}

static OscPresentResult GpuComposite(uint64_t shared_handle, int w, int h,
    const std::vector<CefRect>& dirty_rects) {
    if (!g_gpu_ok) return OscPresentResult::Failed;
    // ★ วัดจังหวะเฟรม (12:1x): มาติด ๆ 16ms = scheduler ปกติ / ระเบิดชุด = begin-frame สะดุด
    {
        static ULONGLONG last = 0; static int b1 = 0, b2 = 0, b3 = 0, b4 = 0, n = 0;
        ULONGLONG now = GetTickCount64();
        ULONGLONG d = last ? now - last : 0; last = now;
        if (d) {
            n++;
            if (d <= 20) b1++; else if (d <= 40) b2++; else if (d <= 100) b3++; else b4++;
        }
        if (n >= 120) {
            char b[140]; snprintf(b, sizeof(b), "[rhythm] <=20ms:%d 21-40:%d 41-100:%d >100:%d (ของ 120 เฟรมล่าสุด)", b1, b2, b3, b4);
            Log(b); b1 = b2 = b3 = b4 = 0; n = 0;
        }
    }
    if (!CaptureCefOwnedTexture(shared_handle, false, w, h))
        return OscPresentResult::Failed;
    ID3D11Texture2D* tex = g_shared_tex;
    ID3D11ShaderResourceView* srv = g_shared_srv;
    // ★ วินิจฉัย: อ่านพิกเซลจริงจาก shared texture — เฉพาะ OSC_GPUDUMP=1
    //   [P2#7 Copilot] อ่านเป็น y*RowPitch + x*4 พร้อม bounds check (เดิมสลับแกน+อ่านเกิน)
    {
        static int dumped = 0;
        static const bool pdOn = []() {
            char pdg[4] = { 0 };
            return GetEnvironmentVariableA("OSC_GPUDUMP", pdg, 4) > 0 && pdg[0] == '1';
        }();
        dumped++;
        if (pdOn && (dumped < 3 || dumped % 300 == 0)) {
            ID3D11Texture2D* t2 = nullptr;
            if (FAILED(tex->QueryInterface(__uuidof(ID3D11Texture2D), (void**)&t2)) || !t2) { return OscPresentResult::Failed; }  // cache เป็นเจ้าของ — ห้าม release
            D3D11_TEXTURE2D_DESC sd2{};
            t2->GetDesc(&sd2);
            D3D11_TEXTURE2D_DESC st = sd2;
            st.Usage = D3D11_USAGE_STAGING; st.BindFlags = 0; st.CPUAccessFlags = D3D11_CPU_ACCESS_READ; st.MiscFlags = 0;
            ID3D11Texture2D* staging = nullptr;
            if (SUCCEEDED(g_gpu_dev->CreateTexture2D(&st, nullptr, &staging))) {
                g_gpu_ctx->CopyResource(staging, tex);
                D3D11_MAPPED_SUBRESOURCE mp{};
                if (SUCCEEDED(g_gpu_ctx->Map(staging, 0, D3D11_MAP_READ, 0, &mp))) {
                    unsigned char* px = (unsigned char*)mp.pData;
                    int midx = sd2.Width / 2, midy = sd2.Height / 2;
                    int px_x = 840, px_y = 959;   // จุด pill: x=840, y=959 (y*RowPitch + x*4)
                    if (px_y >= sd2.Height) px_y = sd2.Height - 1;
                    if (px_x >= sd2.Width) px_x = sd2.Width - 1;
                    size_t mid = (size_t)midy * mp.RowPitch + (size_t)midx * 4;
                    size_t pill = (size_t)px_y * mp.RowPitch + (size_t)px_x * 4;
                    char buf[220];
                    snprintf(buf, sizeof(buf), "[gpu] tex %ux%u fmt=%d px0=%02X%02X%02X%02X pxmid=%02X%02X%02X%02X pill=%02X%02X%02X%02X",
                        sd2.Width, sd2.Height, (int)sd2.Format,
                        px[0], px[1], px[2], px[3], px[mid], px[mid+1], px[mid+2], px[mid+3],
                        px[pill], px[pill+1], px[pill+2], px[pill+3]);
                    Log(buf);
                    g_gpu_ctx->Unmap(staging, 0);
                }
                staging->Release();
            }
            t2->Release();
        }
    }

    if ((int)g_shared_desc.Width != w || (int)g_shared_desc.Height != h) {
        Log("[gpu] shared texture size mismatch");
        return OscPresentResult::Failed;
    }
    const auto probeStartUs = OscPerfNowUs();
    OscQueueSurfaceVisibilityProbeLocked(srv, w, h);
    LogSlowGpuStage("alpha-probe", probeStartUs);
    if (g_game_focused.load(std::memory_order_acquire)) {
        // The hook consumes the original CEF texture. It needs neither ownRT
        // allocation nor a draw/copy/Present on the hidden desktop swap chain.
        g_gpu_frame.store(true, std::memory_order_release);
        return OscPresentResult::Queued;
    }
    // ★ tex/srv = cache ของ g_shared_tex/g_shared_srv — ห้าม release ต่อ frame (12:1x)
    // Only queue our retained SRV, never a CEF pool handle. Render the newest
    // frame after DXGI capacity/pacing allows a real copy. CPU fallback keeps
    // its existing ownRT path. No FPS or quality reduction.
    // The first visible frame and the closing transition use the original
    // immediate draw path. While steady-visible, coalesce on actual Present.
    const bool transitionDraw = OscOpeningVisibilityActive(GetTickCount64()) ||
        (!g_ui_open_snapshot.load(std::memory_order_acquire) &&
         g_surface_has_content.load(std::memory_order_acquire) &&
         !OscPassiveVisualDemand());
    if (transitionDraw) {
        const auto transitionStartUs = OscPerfNowUs();
        if (!DrawSharedTexture(srv, w, h)) return OscPresentResult::Failed;
        LogSlowGpuStage("transition-draw", transitionStartUs);
        return PresentToSwap(w, h, true);
    }
    const auto queueStartUs = OscPerfNowUs();
    const bool queued = OscQueueDesktopPresentFrame(srv, w, h);
    LogSlowGpuStage("queue-shared", queueStartUs);
    return queued ? OscPresentResult::Queued : OscPresentResult::Failed;
}

// โหมดกึ่ง GPU (fallback): CEF ส่ง BGRA มาทาง CPU ครั้งเดียว → upload → shader premultiply
// ไม่มี SetDIBits/UpdateLayeredWindow/premultiply-loop เลย — GDI=0
static void GpuUploadComposite(const void* bgra, int w, int h,
    const std::vector<CefRect>& dirty_rects) {
    if (!g_gpu_ok) return;
    if (!g_up_tex || g_up_w != w || g_up_h != h) {
        if (g_up_srv) { g_up_srv->Release(); g_up_srv = nullptr; }
        if (g_up_tex) { g_up_tex->Release(); g_up_tex = nullptr; }
        D3D11_TEXTURE2D_DESC td{};
        td.Width = w; td.Height = h; td.MipLevels = 1; td.ArraySize = 1;
        td.Format = DXGI_FORMAT_B8G8R8A8_UNORM; td.SampleDesc.Count = 1;
        td.Usage = D3D11_USAGE_DEFAULT; td.BindFlags = D3D11_BIND_SHADER_RESOURCE;
        if (FAILED(g_gpu_dev->CreateTexture2D(&td, nullptr, &g_up_tex))) {
            static int ctf = 0; if (ctf++ < 3) Log("[gpu] upload CreateTexture2D FAILED"); return;
        }
        g_up_w = w; g_up_h = h;
        g_up_initialized = false;
    }
    if (!g_up_initialized) {
        g_gpu_ctx->UpdateSubresource(g_up_tex, 0, nullptr, bgra, w * 4, 0);
        g_up_initialized = true;
    } else {
        bool updated = false;
        for (const CefRect& rect : dirty_rects) {
            int left = (std::max)(0, rect.x);
            int top = (std::max)(0, rect.y);
            int right = (int)(std::min)((LONGLONG)w,
                (LONGLONG)rect.x + rect.width);
            int bottom = (int)(std::min)((LONGLONG)h,
                (LONGLONG)rect.y + rect.height);
            if (right <= left || bottom <= top) continue;
            D3D11_BOX box{
                (UINT)left, (UINT)top, 0,
                (UINT)right, (UINT)bottom, 1
            };
            const unsigned char* source = (const unsigned char*)bgra +
                ((size_t)top * w + left) * 4;
            g_gpu_ctx->UpdateSubresource(g_up_tex, 0, &box, source,
                w * 4, 0);
            updated = true;
        }
        if (!updated) return;
    }
    // ★ วินิจฉัย: พิกเซลแรกของ buffer ที่ CEF ส่งมา (ครั้งเดียว)
    {
        static int up_dumped = 0;
        up_dumped++;
        if (up_dumped < 3 || up_dumped == 300 || up_dumped == 1200 || up_dumped == 3000) {
            const unsigned char* b = (const unsigned char*)bgra;
            size_t mid = ((size_t)h / 2) * (size_t)w * 4 + (size_t)(w / 2) * 4;
            char buf[120];
            snprintf(buf, sizeof(buf), "[gpu] OnPaint buf %dx%d px0=%02X%02X%02X%02X pxmid=%02X%02X%02X%02X",
                w, h, b[0], b[1], b[2], b[3], b[mid], b[mid+1], b[mid+2], b[mid+3]);
            Log(buf);
        }
    }
    if (!g_up_srv && FAILED(g_gpu_dev->CreateShaderResourceView(g_up_tex, nullptr, &g_up_srv))) {
        static int usf = 0; if (usf++ < 3) Log("[gpu] upload SRV FAILED"); return;
    }

    if (EnsureOwnRT(w, h)) {
        D3D11_VIEWPORT vp{ 0, 0, (float)w, (float)h, 0, 1 };
        g_gpu_ctx->OMSetRenderTargets(1, &g_gpu_rtv, nullptr);
        g_gpu_ctx->RSSetViewports(1, &vp);
        g_gpu_ctx->PSSetShaderResources(0, 1, &g_up_srv);
        g_gpu_ctx->PSSetSamplers(0, 1, &g_gpu_samp);
        g_gpu_ctx->VSSetShader(g_gpu_vs, nullptr, 0);
        g_gpu_ctx->PSSetShader(g_gpu_ps, nullptr, 0);
        g_gpu_ctx->IASetPrimitiveTopology(D3D11_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
        g_gpu_ctx->Draw(3, 0);
        ID3D11ShaderResourceView* nullSrv = nullptr;
        g_gpu_ctx->PSSetShaderResources(0, 1, &nullSrv);
        PresentToSwap(w, h, true);
    }
}

// Desktop Present worker ---------------------------------------------------------
// CEF updates ownRT. Wait for swap-chain capacity OUTSIDE the GPU mutex, then
// copy the latest ownRT and Present. Busy retries preserve the copied buffer.
static DWORD WINAPI OscDesktopPresentWorkerProc(LPVOID) {
    HANDLE waits[2] = { g_desktop_present_stop_event, g_desktop_present_frame_event };
    struct PacingTimer {
        HANDLE handle = CreateWaitableTimerExW(nullptr, nullptr,
            CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, TIMER_ALL_ACCESS);
        PacingTimer() {
            if (!handle) handle = CreateWaitableTimerW(nullptr, FALSE, nullptr);
        }
        ~PacingTimer() { if (handle) CloseHandle(handle); }
    } pacingTimer;
    osc::DesktopFpsLimiter fpsLimiter;
    std::uint64_t lastPresentStartUs = 0;
    bool latencyPermit = false;
    bool useLatencyEvent = g_desktop_frame_latency_event != nullptr;
    for (;;) {
        const DWORD wait = WaitForMultipleObjects(2, waits, FALSE, INFINITE);
        if (wait == WAIT_OBJECT_0 || wait == WAIT_FAILED) break;
        if (g_game_focused.load(std::memory_order_acquire)) continue;

        ULONGLONG retryStartedMs = GetTickCount64();
        int consecutiveBusy = 0;   // ★ backoff: ยิ่ง Busy ซ้ำ ยิ่งยืดช่วงรอ (ลดการชิง mutex)
        for (;;) {
            if (WaitForSingleObject(g_desktop_present_stop_event, 0) == WAIT_OBJECT_0)
                return 0;
            if (g_game_focused.load(std::memory_order_acquire))
                break;

            bool needsCopy = false;
            {
                std::lock_guard<std::mutex> gpuLock(osc::d3d11_frame_publisher::Mutex());
                if (g_game_focused.load(std::memory_order_acquire) ||
                    !g_desktop_frames.HasPendingFrame()) break;
                needsCopy = g_desktop_frames.NeedsCopy();
            }
            const bool softwarePacing=OscDesktopSoftwarePacing();
            const auto remainingUs = softwarePacing ? fpsLimiter.RemainingUs(OscPerfNowUs()) : 0;
            if (remainingUs) {
                DWORD pacedWait = WAIT_FAILED;
                if (pacingTimer.handle) {
                    LARGE_INTEGER due{};
                    due.QuadPart = -static_cast<LONGLONG>(remainingUs * 10);
                    if (SetWaitableTimer(pacingTimer.handle, &due, 0, nullptr, nullptr, FALSE)) {
                        HANDLE pacingWaits[3] = { waits[0], waits[1], pacingTimer.handle };
                        pacedWait = WaitForMultipleObjects(3, pacingWaits, FALSE, INFINITE);
                    }
                }
                if (pacedWait == WAIT_FAILED) {
                    pacedWait = WaitForMultipleObjects(2, waits, FALSE,
                        static_cast<DWORD>((remainingUs + 999) / 1000));
                }
                if (pacedWait == WAIT_OBJECT_0 || pacedWait == WAIT_FAILED)
                    return 0;
                // A new paint/rate change wakes this wait to recompute the
                // deadline. The pacing timer (index 2) or a fallback timeout
                // means the deadline has been reached: present in THIS pass.
                // Looping back would re-arm a microsecond-scale timer and add
                // one more wake to every frame.
                if (pacedWait == WAIT_OBJECT_0 + 1)
                    continue;
            }
            if (needsCopy && useLatencyEvent && !latencyPermit) {
                if (WaitForSingleObject(g_desktop_frame_latency_event, 0) == WAIT_OBJECT_0) {
                    // Capacity was granted while pacing; do not serialize this
                    // present behind a blocking wait for the same permit.
                    latencyPermit = true;
                } else {
                    HANDLE capacityWaits[2] = {
                        g_desktop_present_stop_event, g_desktop_frame_latency_event };
                    const auto capacityStartUs = OscPerfNowUs();
                    const DWORD capacity = WaitForMultipleObjects(2, capacityWaits, FALSE, 50);
                    g_osc_perf.capacityWaits.fetch_add(1, std::memory_order_relaxed);
                    OscPerfAccumulate(g_osc_perf.capacityWaitTotalUs,
                        g_osc_perf.capacityWaitMaxUs, OscPerfNowUs() - capacityStartUs);
                    if (capacity == WAIT_OBJECT_0) return 0;
                    if (capacity == WAIT_FAILED) {
                        Log("[gpu] desktop capacity wait failed; using nonblocking retry fallback");
                        useLatencyEvent = false;
                        continue;
                    }
                    if (capacity == WAIT_TIMEOUT) continue;
                    latencyPermit = true;
                }
            }

            OscPresentResult result = OscPresentResult::Failed;
            std::uint64_t presentStartUs = 0;
            {
                std::lock_guard<std::mutex> gpuLock(osc::d3d11_frame_publisher::Mutex());
                if (g_game_focused.load(std::memory_order_acquire) ||
                    !g_desktop_frames.HasPendingFrame())
                    break;
                if (g_desktop_frames.NeedsCopy()) {
                    if (g_desktop_pending_shared_srv) {
                        const auto drawStartUs = OscPerfNowUs();
                        if (!DrawSharedTexture(g_desktop_pending_shared_srv,
                                g_desktop_pending_shared_w, g_desktop_pending_shared_h)) {
                            OscResetDesktopQueueLocked();
                            break;
                        }
                        ++g_desktop_shared_drawn;
                        LogSlowGpuStage("worker-draw", drawStartUs);
                    }
                    if (!CopyOwnRTToSwap(g_own_w, g_own_h)) {
                        OscResetDesktopQueueLocked();
                        break;
                    }
                    g_desktop_frames.MarkCopied();
                    OscSetPendingSharedDrawLocked(nullptr, 0, 0);
                }
                result = PresentCurrentBackBuffer(true, &presentStartUs);
                if (result == OscPresentResult::Presented) {
                    if (OscTransitionTraceEnabled())
                        OscTransitionTrace("next_present_accepted",
                            g_transition_present.exchange(0, std::memory_order_acq_rel));
                    g_desktop_frames.MarkPresented();
                    if(softwarePacing)fpsLimiter.MarkPresented(presentStartUs, OscEffectiveDesktopFps());
                    else fpsLimiter.Reset();
                    latencyPermit = false;
                    if (lastPresentStartUs && presentStartUs > lastPresentStartUs) {
                        const auto gapUs = presentStartUs - lastPresentStartUs;
                        OscPerfAccumulate(g_osc_perf.presentGapTotalUs,
                            g_osc_perf.presentGapMaxUs, gapUs);
                        if (gapUs > 5000)
                            g_osc_perf.presentGapOver5ms.fetch_add(
                                1, std::memory_order_relaxed);
                    }
                    lastPresentStartUs = presentStartUs;
                } else if (result == OscPresentResult::Failed) {
                    OscResetDesktopQueueLocked();
                }
            }

            if (result == OscPresentResult::Presented) {
                consecutiveBusy = 0;
                retryStartedMs = GetTickCount64();
                if (g_hwnd && !g_first_composite_seen.load(std::memory_order_acquire) &&
                    !g_first_composite_message_queued.exchange(true, std::memory_order_acq_rel)) {
                    if (!PostMessageW(g_hwnd, WM_OSC_GPU_FRAME_READY, 0, 0))
                        g_first_composite_message_queued.store(false, std::memory_order_release);
                }
                // A newer CEF frame may already be pending. The generation check
                // above also absorbs stale auto-reset signals without duplicate Presents.
                continue;
            }
            if (result == OscPresentResult::Failed)
                break;

            if (GetTickCount64() - retryStartedMs >= 1500) {
                g_osc_perf.presentBusyDrops.fetch_add(1, std::memory_order_relaxed);
                {
                    std::lock_guard<std::mutex> gpuLock(osc::d3d11_frame_publisher::Mutex());
                    OscResetDesktopQueueLocked();
                }
                Log("[gpu] desktop Present retry timed out after 1500ms; pending frame dropped");
                break;
            }

            // New CEF frames update ownRT only. Retry the already-copied buffer.
            // ★ 2026-10-20: วัดผลจริง — GPU ติดช่วงสั้น retry 2ms โอเค แต่ GPU ติดนาน
            //   (WAS_STILL_DRAWING ยาว) วน 500 ครั้ง/วินาที = 5,443 retries ใน log ที่
            //   แต่ละครั้งแย่ง publisher mutex กับ CEF callback (ที่ต้องใช้ composite)
            //   → หน่วงไล่ระดับ 2→5→8ms (event สัญญาณเฟรมใหม่ปลุกได้ทันทีเสมอ)
            const DWORD busyWaitMs =
                consecutiveBusy < 3 ? 2 : (consecutiveBusy < 6 ? 5 : 8);
            if (result == OscPresentResult::Busy &&
                consecutiveBusy < 100) ++consecutiveBusy;
            const DWORD retryWait = WaitForMultipleObjects(2, waits, FALSE, busyWaitMs);
            if (retryWait == WAIT_OBJECT_0 || retryWait == WAIT_FAILED)
                return 0;
            if (retryWait == WAIT_OBJECT_0 + 1) {
                // เฟรมใหม่มาถึงระหว่างรอ — รีเซ็ต backoff เพื่อไล่ตามจังหวะ CEF
                consecutiveBusy = 0;
            }
            // WAIT_TIMEOUT and a new-frame signal both retry the current back buffer.
        }
    }
    return 0;
}

static bool OscStartDesktopPresentWorker() {
    if (g_desktop_present_shutting_down.load(std::memory_order_acquire))
        return false;
    std::lock_guard<std::mutex> lock(g_desktop_present_queue_mutex);
    if (g_desktop_present_shutting_down.load(std::memory_order_acquire))
        return false;
    if (g_desktop_present_thread)
        return true;

    if (!g_desktop_present_frame_event)
        g_desktop_present_frame_event = CreateEventW(nullptr, FALSE, FALSE, nullptr);
    if (!g_desktop_present_stop_event)
        g_desktop_present_stop_event = CreateEventW(nullptr, TRUE, FALSE, nullptr);
    if (!g_desktop_present_frame_event || !g_desktop_present_stop_event) {
        Log("[gpu] desktop Present worker event creation failed");
        if (g_desktop_present_frame_event) {
            CloseHandle(g_desktop_present_frame_event);
            g_desktop_present_frame_event = nullptr;
        }
        if (g_desktop_present_stop_event) {
            CloseHandle(g_desktop_present_stop_event);
            g_desktop_present_stop_event = nullptr;
        }
        return false;
    }

    ResetEvent(g_desktop_present_stop_event);
    g_desktop_present_thread = CreateThread(
        nullptr, 0, OscDesktopPresentWorkerProc, nullptr, 0, nullptr);
    if (!g_desktop_present_thread) {
        Log("[gpu] desktop Present worker thread creation failed err=" +
            std::to_string(GetLastError()));
        CloseHandle(g_desktop_present_frame_event);
        CloseHandle(g_desktop_present_stop_event);
        g_desktop_present_frame_event = nullptr;
        g_desktop_present_stop_event = nullptr;
        return false;
    }
    Log("[gpu] desktop Present worker started (paced latest-frame copy + nonblocking Present)");
    return true;
}

static bool OscQueueDesktopPresentFrame(ID3D11ShaderResourceView* sharedSrv, int w, int h) {
    if (g_desktop_present_shutting_down.load(std::memory_order_acquire))
        return true;
    if (!OscStartDesktopPresentWorker())
        return false;

    std::lock_guard<std::mutex> lock(g_desktop_present_queue_mutex);
    if (g_desktop_present_shutting_down.load(std::memory_order_acquire))
        return true;
    // Caller owns the publisher GPU mutex, as do all worker queue accesses.
    // A CPU-fallback ownRT frame replaces any pending shared draw.
    OscSetPendingSharedDrawLocked(sharedSrv, w, h);
    g_desktop_frames.QueueFrame();
    if (sharedSrv && ++g_desktop_shared_queued % 120 == 0) {
        Log("[gpu-coalesce] shared_queued=" + std::to_string(g_desktop_shared_queued) +
            " shared_drawn=" + std::to_string(g_desktop_shared_drawn));
    }
    if (!g_desktop_present_frame_event ||
        !SetEvent(g_desktop_present_frame_event)) {
        OscResetDesktopQueueLocked();
        Log("[gpu] desktop Present worker signal failed err=" +
            std::to_string(GetLastError()));
        return false;
    }
    return true;
}

static void OscStopDesktopPresentWorker() {
    g_desktop_present_shutting_down.store(true, std::memory_order_release);
    HANDLE thread = nullptr;
    {
        std::lock_guard<std::mutex> lock(g_desktop_present_queue_mutex);
        thread = g_desktop_present_thread;
        if (g_desktop_present_stop_event)
            SetEvent(g_desktop_present_stop_event);
        if (!thread) {
            if (g_desktop_present_frame_event) {
                CloseHandle(g_desktop_present_frame_event);
                g_desktop_present_frame_event = nullptr;
            }
            if (g_desktop_present_stop_event) {
                CloseHandle(g_desktop_present_stop_event);
                g_desktop_present_stop_event = nullptr;
            }
            if (g_desktop_frame_latency_event) {
                CloseHandle(g_desktop_frame_latency_event);
                g_desktop_frame_latency_event = nullptr;
            }
            return;
        }
    }

    const DWORD wait = WaitForSingleObject(thread, 2000);
    if (wait != WAIT_OBJECT_0) {
        Log("[gpu] desktop Present worker did not stop within 2000ms; keeping handles valid");
        return;
    }

    std::lock_guard<std::mutex> gpuLock(osc::d3d11_frame_publisher::Mutex());
    OscResetDesktopQueueLocked();
    std::lock_guard<std::mutex> lock(g_desktop_present_queue_mutex);
    if (g_desktop_present_thread == thread) {
        CloseHandle(g_desktop_present_thread);
        g_desktop_present_thread = nullptr;
    }
    if (g_desktop_present_frame_event) {
        CloseHandle(g_desktop_present_frame_event);
        g_desktop_present_frame_event = nullptr;
    }
    if (g_desktop_present_stop_event) {
        CloseHandle(g_desktop_present_stop_event);
        g_desktop_present_stop_event = nullptr;
    }
    if (g_desktop_frame_latency_event) {
        CloseHandle(g_desktop_frame_latency_event);
        g_desktop_frame_latency_event = nullptr;
    }
}

// ═══ display rects from QUERY_OSC_SET_DISPLAY_RECTS (page UI hit-test bounds) ═══
// หน้าบอก host ว่า UI อยู่ตรงไหน (พิกัด CSS) → host เก็บเป็น rect จอ
// Cross-process pass-through still requires a layered per-pixel-alpha surface.

// ★ สั่ง visibility จากเธรดอื่น (CEF/HTTP) ผ่าน message — หน้าต่างเป็นของเธรด CEF UI
static const UINT WM_OSC_VIS = WM_APP + 2;
static const UINT WM_OSC_ROUTE = WM_APP + 3;
static const UINT WM_OSC_PICKER_MODE = WM_APP + 4;
static const UINT WM_OSC_PANEL_INPUT = WM_APP + 24;
