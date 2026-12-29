class OscApp : public CefApp, public CefBrowserProcessHandler, public CefRenderProcessHandler {
public:
    CefRefPtr<CefBrowserProcessHandler> GetBrowserProcessHandler() override { return this; }
    void OnBeforeChildProcessLaunch(CefRefPtr<CefCommandLine> cmd) override {
        // ★ anti-backgrounding: renderer ต้องไม่ถูก throttle (OSR overlay วาด/นับเวลาตลอด)
        cmd->AppendSwitch("disable-background-timer-throttling");
        cmd->AppendSwitch("disable-renderer-backgrounding");
        cmd->AppendSwitch("disable-backgrounding-occluded-windows");
        if (!g_game_focused.load(std::memory_order_acquire) &&
            HasFlag(L"desktop-no-vsync.test.flag"))
            cmd->AppendSwitch("disable-gpu-vsync");
    }
    CefRefPtr<CefRenderProcessHandler> GetRenderProcessHandler() override { return this; }

    // ---- render side ของ message router ----
    // ⚠ ชั่วคราว: ปิด (bisect — รอบที่ paint วิ่งยังไม่มี router ฝั่งนี้) เปิดคืนเมื่อรู้สาเหตุ
    static bool RouterEnabled() { static bool v = true; return v; }  // ★ เปิดแล้ว (10:5x — สาเหตุ crash รู้แล้ว = v8 snapshot)
    static CefRefPtr<CefMessageRouterRendererSide>& Router() {
        static CefRefPtr<CefMessageRouterRendererSide> r;
        if (!r) {
            CefMessageRouterConfig cfg;
            cfg.js_query_function = "__nativecefQuery";
            cfg.js_cancel_function = "__nativecefQueryCancel";
            r = CefMessageRouterRendererSide::Create(cfg);
        }
        return r;
    }
    void OnContextCreated(CefRefPtr<CefBrowser> browser, CefRefPtr<CefFrame> frame,
        CefRefPtr<CefV8Context> context) override {
        if (RouterEnabled()) Router()->OnContextCreated(browser, frame, context);
    }
    void OnContextReleased(CefRefPtr<CefBrowser> browser, CefRefPtr<CefFrame> frame,
        CefRefPtr<CefV8Context> context) override {
        if (RouterEnabled()) Router()->OnContextReleased(browser, frame, context);
    }
    // [FIX-B] the page never sends QUERY_OSC_SET_KEYBOARD_CAPTURE (0 events in
    //   the whole log), so the low-level keyboard hook never swallowed keys and
    //   every keystroke typed while the overlay was open in-game leaked into
    //   the game. CEF 73 has no CefFocusHandler::OnFocusedNodeEditable, so the
    //   renderer reports focused-node editability over IPC instead.
    void OnFocusedNodeChanged(CefRefPtr<CefBrowser> browser,
        CefRefPtr<CefFrame> frame, CefRefPtr<CefDOMNode> node) override {
        const bool editable = node && node->IsEditable();
        static bool lastEditable = false;
        if (editable == lastEditable) return;
        lastEditable = editable;
        if (!browser || !frame) return;
        CefRefPtr<CefProcessMessage> msg =
            CefProcessMessage::Create("osc:keyboard-capture");
        if (msg && msg->GetArgumentList()->SetBool(0, editable))
            frame->SendProcessMessage(PID_BROWSER, msg);
    }
    // CEF 128: ข้อความส่งผ่านเฟรม และ callback ของ render handler มีพารามิเตอร์ frame
    bool OnProcessMessageReceived(CefRefPtr<CefBrowser> browser, CefRefPtr<CefFrame> frame,
        CefProcessId source, CefRefPtr<CefProcessMessage> message) override {
        if (message && message->GetName() == "osc:keyboard-capture") {
            const bool capture = message->GetArgumentList() &&
                message->GetArgumentList()->GetBool(0);
            const bool was = g_overlay_keyboard_capture.exchange(
                capture, std::memory_order_acq_rel);
            if (was != capture)
                Log(std::string("[input] keyboard capture ") +
                    (capture ? "enabled (focused text control)" :
                        "released (game hotkeys pass through)"));
            return true;
        }
        if (RouterEnabled()) return Router()->OnProcessMessageReceived(browser, frame, source, message);
        return false;
    }
    void OnBeforeCommandLineProcessing(const CefString&, CefRefPtr<CefCommandLine> cmd) override {
    // ★ bisect 2026-10-07 (renderer TERMINATED status=2 วน): รันใน child ด้วย —
    //   dumb host (ไม่ append สวิตช์ใด ๆ) เสถียร → gate ทีละก้อนหาตัวการ
    //   OSC_NOSWITCH=1 ข้ามทั้งหมด · OSC_NOGPU_SW=1 ตัด enable-gpu/use-angle ·
    //   OSC_NOHR=1 ตัด host-resolver-rules · OSC_NOPREREAD=1 ตัด no-pre-read-main-dll
    char nosw[4] = { 0 };
    if (GetEnvironmentVariableA("OSC_NOSWITCH", nosw, 4) > 0 && nosw[0] == '1') return;
    // ★ anti-backgrounding (2026-10-07): OSR หน้าถูก Chromium มองเป็น background —
    //   timers/rAF โดน throttle → open sequence ของหน้า timeout → หน้าปิดเองใน ~2 วิ
    //   (พิสูจน์: เปิดผ่าน CDP ที่แนบอยู่ = อยู่ได้ยาว ไม่มี CDP = ปิดเอง 2 วิ)
    cmd->AppendSwitch("disable-background-timer-throttling");
    cmd->AppendSwitch("disable-renderer-backgrounding");
    cmd->AppendSwitch("disable-backgrounding-occluded-windows");
    if (!g_game_focused.load(std::memory_order_acquire) &&
        HasFlag(L"desktop-no-vsync.test.flag")) {
        cmd->AppendSwitch("disable-gpu-vsync");
        Log("[desktop-ab] CEF disable-gpu-vsync requested");
    }
        // ★ ชุดที่พิสูจน์แล้วว่า "วาดได้ + renderer เสถียร" บนเครื่องนี้:
        //   no-pre-read + host-resolver-rules — ส่วน GPU เลื่อนขั้นเป็น ANGLE→D3D11
        //   เพื่อ 60fps (จากเดิม disable-gpu = raster ด้วย CPU อย่างเดียว = กระตุก)
        char npr[4] = { 0 };
        if (!(GetEnvironmentVariableA("OSC_NOPREREAD", npr, 4) > 0 && npr[0] == '1'))
            cmd->AppendSwitch("no-pre-read-main-dll");
        // ★ เกม exclusive fullscreen ทำ CEF GPU process CHECK ตาย → software render
        bool sw = HasFlag(L"sw-render.flag");
        if (sw) {
            static bool swlog = false;
            if (!swlog) { swlog = true; Log("[gpu] sw-render.flag → disable-gpu (เกม fullscreen?)"); }
        }
        // กันเหนียว: child ต้องมี --lang เสมอ (CHECK ใน chrome_main_delegate.cc:1382)
        if (!cmd->HasSwitch("lang")) cmd->AppendSwitchWithValue("lang", "en-US");
        // ★ V8 sandbox abort (mov r15d,reason; ud2) ตอน CefInitialize: มี DLL อื่น
        //   แย่ง address space จนจอง sandbox 1TB ไม่ได้ → ปิด sandbox ของ V8
        char ns[4] = { 0 };
        DWORD nslen = GetEnvironmentVariableA("OSC_NOV8SB", ns, 4);
        if (nslen > 0 && ns[0] == '1')
            cmd->AppendSwitchWithValue("js-flags", "--no-sandbox");
        // วินิจฉัย: env OSC_NOGPU=1 → ตัด GPU ออก (จับชนกับ CEF ของแท้)
        char ng[4] = { 0 };
        DWORD nglen = GetEnvironmentVariableA("OSC_NOGPU", ng, 4);
        char sp[4] = { 0 };
        DWORD splen = GetEnvironmentVariableA("OSC_SINGLE", sp, 4);
        if (splen > 0 && sp[0] == '1') {
            cmd->AppendSwitch("single-process");   // วินิจฉัย: ข้ามการ spawn child
            Log("[cmd] OSC_SINGLE=1 → single-process");
        }
        if (sw || g_cfg.ui_renderer == osc::RendererChoice::Cpu ||
            (nglen > 0 && ng[0] == '1')) {
            // ปิด GPU ทั้งเชิงม้า + display compositor (เกม exclusive จะ CHECK ตาย)
            cmd->AppendSwitch("disable-gpu");
            cmd->AppendSwitch("disable-gpu-compositing");
        } else {
            char gsw[4] = { 0 };
            if (!(GetEnvironmentVariableA("OSC_NOGPU_SW", gsw, 4) > 0 && gsw[0] == '1')) {
                cmd->AppendSwitch("enable-gpu");   // OSR shared texture ต้องการ GPU compositing จริง
                cmd->AppendSwitchWithValue("use-angle", "d3d11");

                // CEF can GPU-composite a shared texture while still CPU-rasterizing
                // page tiles. Force Chromium 73's Skia GPU raster path when GPU is
                // enabled; set OSC_NO_GPU_RASTER=1 to roll back if a driver/page regresses.
                char noGpuRaster[4] = { 0 };
                DWORD noGpuRasterLen = GetEnvironmentVariableA(
                    "OSC_NO_GPU_RASTER", noGpuRaster, sizeof(noGpuRaster));
                if (!(noGpuRasterLen > 0 && noGpuRaster[0] == '1')) {
                    cmd->AppendSwitch("force-gpu-rasterization");
                }
            }
        }
    // NEXT OSC128: UI ของ NVIDIA App ติดต่อ endpoint ของ NVIDIA (remote config, telemetry) ตอนบูต
    // ทุกชื่อโดเมน fail ทันที ยกเว้น loopback (OSC_NOHR=1 ข้าม — สำหรับทดสอบเท่านั้น)
    char hr[4] = { 0 };
    if (!(GetEnvironmentVariableA("OSC_NOHR", hr, 4) > 0 && hr[0] == '1'))
        cmd->AppendSwitchWithValue("host-resolver-rules",
            "MAP * ~NOTFOUND, EXCLUDE localhost, EXCLUDE 127.0.0.1");
    }
    void OnContextInitialized() override {
        CEF_REQUIRE_UI_THREAD();
        OscClient::CreateRouter();
        OscLoadDesktopMonitor();

        const RECT renderScreen=OscRenderScreenRect();
        int w = GetSystemMetrics(SM_CXSCREEN), h = GetSystemMetrics(SM_CYSCREEN);
        if (!g_cfg.windowed && !g_game_focused.load(std::memory_order_acquire)) {
            w = renderScreen.right - renderScreen.left;
            h = renderScreen.bottom - renderScreen.top;
        }
        // This host is a true fullscreen presentation surface while content is visible.
        // Its hidden state, rather than a one-pixel gap, keeps notifications available.
        int overlay_w = w;
        if (g_cfg.design_w > 0 && g_cfg.design_h > 0) {
            // Canvas UI ฐานออกแบบ (เช่น 1920×1080 = UI scale 1.0) — host ย่อ/ขยายให้พอดีจอ
            g_view_w = g_cfg.design_w;
            g_view_h = g_cfg.design_h;
        } else if (g_cfg.design_w > 0) {
            // กว้างตาม design (UI 1.0) + สูงตามสัดส่วนจอจริง — จอ 16:10 ได้ 1920×1200
            // (บังคับ 1920×1080 บนจอ 16:10 = ภาพยืดแนวตั้ง ~11% — บทเรียน 06:41)
            g_view_w = g_cfg.design_w;
            g_view_h = (int)((LONGLONG)g_cfg.design_w * h / w);
        } else {
            // โหมด zoom path (เหมือนแท้): view = ขนาดจอ · zoom เป็นตัว scale เดียว
            g_render_dsf = 1.0;
            g_view_w = (int)(w * g_cfg.render_scale);
            g_view_h = (int)(h * g_cfg.render_scale);
        }

        WNDCLASSW wc{}; wc.lpfnWndProc = WndProc;
        wc.style = CS_DBLCLKS;
        wc.hInstance = GetModuleHandleW(nullptr);
        wc.hCursor = LoadCursor(nullptr, IDC_ARROW);
        wc.lpszClassName = L"DulukaOscNative";
        RegisterClassW(&wc);
        // Create topmost for the entire process lifetime, retaining its full visible region.
        g_hwnd = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_TOPMOST,
            L"DulukaOscNative", L"NEXT OSC", WS_POPUP,
            renderScreen.left, renderScreen.top, overlay_w, h, nullptr, nullptr, wc.hInstance, nullptr);
        g_game_focused.store(IsHookGameForegroundStable(), std::memory_order_release);
        // ★ บทเรียน 03:57 — DComp กับ LAYERED ขัดกัน (DWM ใช้เลเยอร์ GDI ทับ visual)
        //   และ LAYERED ก็ทำให้ DComp มองไม่เห็น → โมเดลใหม่ไม่พึ่งการซ่อนหน้าต่างแล้ว
        //   Click-through/input mode follows the main-frame URL, not the open/closed command.
        // GPU display uses DComp; the main HWND becomes layered only on #/base.
        if (g_cfg.windowed) {
            // Keep the Native child-HWND presentation path. Hook capture gets only
            // a lightweight D3D11 import device; never create a Desktop swap chain/DComp.
            const bool captureReady = GpuCaptureDeviceInit();
            Log(std::string("[gpu] windowed mode → CEF native render; Hook texture device ") +
                (captureReady ? "ready" : "unavailable"));
        } else if (g_cfg.desktop_renderer == osc::RendererChoice::Cpu ||
            (g_cfg.desktop_renderer == osc::RendererChoice::Auto && g_cfg.gdi_compositor)) {
            // โหมด GDI: layered window + UpdateLayeredWindow (เส้นทางที่พิสูจน์แล้วว่าแสดงผล)
            SetWindowLongW(g_hwnd, GWL_EXSTYLE,
                GetWindowLongW(g_hwnd, GWL_EXSTYLE) | WS_EX_LAYERED);
            g_clickthrough_hwnd = CreateClickThroughWindow(w, h);
            Log(g_clickthrough_hwnd
                ? "[gpu] compositor=gdi → ULW path with URL-driven click-through proxy"
                : "[gpu] compositor=gdi → ULW path (proxy unavailable; using layered hit-testing)");
        } else {
            g_clickthrough_hwnd = CreateClickThroughWindow(w, h);
            if (!g_clickthrough_hwnd || !GpuCompositorInit(g_hwnd, w, h)) {
                if (g_clickthrough_hwnd) {
                    DestroyWindow(g_clickthrough_hwnd);
                    g_clickthrough_hwnd = nullptr;
                }
                SetWindowLongW(g_hwnd, GWL_EXSTYLE,
                    GetWindowLongW(g_hwnd, GWL_EXSTYLE) | WS_EX_LAYERED);
                Log("[gpu] hybrid init failed → layered CPU fallback");
            } else {
                // A resized DComp host must not expose an opaque GDI backing surface.
                SetWindowLongPtrW(g_hwnd,GWL_EXSTYLE,GetWindowLongPtrW(g_hwnd,GWL_EXSTYLE)|WS_EX_NOREDIRECTIONBITMAP);
                ShowWindow(g_hwnd, SW_HIDE);
                Log("[gpu] hybrid ready: DComp surface with route-driven layered pass-through");
            }
        }
        if (!g_clickthrough_hwnd) {
            // Keep the host hidden at boot; presentation sync reveals it only
            // after the page or a notifier reports visible content.
            SetWindowPos(g_hwnd, HWND_TOPMOST,
                renderScreen.left, renderScreen.top, overlay_w, h, SWP_NOACTIVATE);
        }
        PostMessageW(g_hwnd,WM_OSC_DESKTOP_MONITOR,0,0);
        ApplyOpenShareInputMode(); // OpenShare starts closed; input mode follows its state.
        Log("[window] boot: click-through until OpenShare opens");
        SetTimer(g_hwnd, 1, 30000, nullptr);   // เฝ้าระวัง: หน้าค้าง about:blank → กู้คืนเอง
        SetTimer(g_hwnd, 5, 100, nullptr);     // focus can change while the CEF surface is idle

        // zoom แท้กำหนด scale css→จอ (ใช้แปลง display rects)
        {
            double fit = (double)w / 1920.0, fh = (double)h / 1080.0;
            if (fh < fit) fit = fh;
            g_css_scale = g_game_focused.load(std::memory_order_acquire) ? fit : 1.0;
        }

        // ★ บทเรียน 06:25 — ห้าม CreateBrowserSync ใน OnContextInitialized
        //   (CEF เองเตือน: "Always execute asynchronously ... during app initialization")
        //   init ของ global browser context แข่งกัน → NOTREACHED ud2 ~25-50%
        StoreLoad();   // โหลดครั้งเดียวตอนบูต — READ หลังจากนี้เป็น memory-only
        // Apply saved CPU-only policy before the first Host frame publish.
        if (const auto* api = osc::hook_transport::Find("d3d9ex"))
            osc::d3d11_frame_publisher::SetD3D9ExCpuOnly(
                OscHookSavedMode(*api) == "cpu");
        if (const auto* api = osc::hook_transport::Find("d3d9")) {
            const std::string saved=OscHookSavedMode(*api);
            g_dx9_windowed_gpu_explicit_cpu.store(
                saved=="cpu",std::memory_order_release);
            g_dx9_windowed_gpu_user_requested.store(
                saved=="gpu",std::memory_order_release);
        }
        CefPostDelayedTask(TID_UI, new CreateBrowserTask(), 400);
    }
    IMPLEMENT_REFCOUNTING(OscApp);
};

// ================= main =================
#ifdef SHADOWPLAY_CBT1
static HMODULE g_sharedCefModule = nullptr;
static std::filesystem::path g_sharedCefDirectory;

// The executable lives under AppRoot\Overlay On-Screen Control\NEXT OSC128.
// Do not fall back to a CEF DLL beside the host or elsewhere on PATH.
static bool PrepareSharedCef() {
    auto dir = std::filesystem::path(GetExecutablePath()).parent_path();
    auto overlay = dir.parent_path();
    if (_wcsicmp(dir.filename().c_str(), L"NEXT OSC128") ||
        _wcsicmp(overlay.filename().c_str(), L"Overlay On-Screen Control")) return false;
    // NEXT OSC128 and Launcher share the CEF128 runtime.
    g_sharedCefDirectory = overlay.parent_path() / L"Runtime" / L"CEF128";
    if (!SetDllDirectoryW(g_sharedCefDirectory.c_str())) return false;
    const auto library = g_sharedCefDirectory / L"libcef.dll";
    g_sharedCefModule = LoadLibraryExW(library.c_str(), nullptr,
        LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32);
    return g_sharedCefModule != nullptr;
}

static FARPROC WINAPI SharedCefDelayHook(unsigned event, PDelayLoadInfo info) {
    if (event != dliNotePreLoadLibrary || _stricmp(info->szDll, "libcef.dll"))
        return nullptr;
    // CEF can be referenced by static initializers, before wWinMain runs.
    // Resolve the fixed path here too, without depending on runtime globals.
    wchar_t path[32768]{};
    auto n = GetModuleFileNameW(nullptr, path, _countof(path));
    if (n == 0 || n >= _countof(path)) return nullptr;
    for (int i = 0; i < 3; ++i) {
        auto sep = wcsrchr(path, L'\\');
        if (!sep) return nullptr;
        *sep = L'\0';
    }
    if (wcscat_s(path, L"\\Runtime\\CEF128\\libcef.dll")) return nullptr;
    return reinterpret_cast<FARPROC>(LoadLibraryExW(path, nullptr,
        LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32));
}
extern "C" const PfnDliHook __pfnDliNotifyHook2 = SharedCefDelayHook;
#endif

int WINAPI wWinMain(HINSTANCE hInst, HINSTANCE, PWSTR commandLine, int) {
#ifdef SHADOWPLAY_CBT1
    if (!PrepareSharedCef()) return 20;
    if (commandLine && wcscmp(commandLine, L"--check-cef-runtime") == 0)
        return cef_version_info(0) > 0 ? 0 : 21;
#else
    (void)commandLine;
#endif
    // ★ บทเรียน 2026-10-07 (renderer TERMINATED status=2 วนทุกโหมด/ทุกหน้า — แก้ด้วย
    //   stub page + windowed test): child process ห้ามรันโค้ดของเราก่อน CefExecuteProcess!
    //   เดิม LoadConfig/LogInit/VEH รันใน renderer ด้วย — VEH จับ 0xE06D7363 (C++
    //   exception ที่ Chromium โยนเองตอนบูต) แล้วสร้าง std::string + เขียนไฟล์ระหว่าง
    //   exception dispatch (heap/loader lock ถูกถือ) → deadlock → renderer โดน kill
    //   (ตายเงียบ — ไม่มี [crash] ใน log เพราะตายก่อนเขียนสำเร็จ) · dumb host ไม่มี
    //   โค้ดก่อน CefInitialize = เสถียรเสมอ จึงจบเส้นทาง child ที่บรรทัดแรก
    timeBeginPeriod(1);   // timer ละเอียด 1ms — ยิง begin frame ตาม Hz จอได้
    CefMainArgs args(hInst);
    CefRefPtr<OscApp> app = new OscApp();
    if (CefExecuteProcess(args, app.get(), nullptr) >= 0) return 0;

    // CEF renderer/GPU/utility processes return above; only the main overlay
    // process owns this mutex, shared by every staged copy of NEXT OSC.exe.
    HANDLE instance_mutex = CreateMutexW(
        nullptr, TRUE, L"Local\\NVIDIA.ShadowPlay.OSC");
    if (!instance_mutex) {
        Log("[instance] mutex creation failed: " + std::to_string(GetLastError()));
        return 1;
    }
    if (GetLastError() == ERROR_ALREADY_EXISTS) {
        CloseHandle(instance_mutex);
        return 0;
    }

#if defined(OSC_NEXT_HOST_PROOF)
    next_host_proof::enabled = (commandLine && wcscmp(commandLine,L"--next-owned-host-frame-proof")==0) || next_host_proof::ConsumeOneShot();
#endif
#if defined(OSC_NEXT_VISUAL_HOST_PROOF)
    next_visual_host_proof::enabled = next_visual_host_proof::ConsumeOneShot();
#endif

    LoadConfig();
    LogInit();
#if defined(OSC_NEXT_VISUAL_SL_TEST)
    next_visual_sl_test::ConsumeOneShot();
#endif
    // A missing or unreadable OSC.json used to run on in silence; say which file was expected.
    if (!g_config_error.empty())
        Log(std::string("[cfg] ERROR: OSC.json not loaded (") + g_config_error + "): " +
            std::string(g_osc_config_path.begin(), g_osc_config_path.end()) +
            " - running on built-in defaults");
    if (g_config_created)
        Log(std::string("[cfg] first run: default OSC.json written to ") +
            std::string(g_osc_config_path.begin(), g_osc_config_path.end()));
    osc::d3d9_frame_publisher::SetVisibilityProvider(&OscFramePublisherOverlayVisible);
    osc::d3d11_frame_publisher::Initialize(osc::d3d11_frame_publisher::HostBindings{
        &OscHostGpuDevice, &OscHostGpuContext, &OscHostSharedTexture, &OscHostWindow,
        &OscHostViewWidth, &OscHostViewHeight, &OscHostGameFocused,
        &OscHostOverlayVisible, &OscHostD3D11PublisherLog
    });
    AddVectoredExceptionHandler(1, CrashVecHandler);

    // flag จากรอบก่อน: shared texture ไม่เวิร์กบนเครื่องนี้ → ใช้ GPU-assisted upload
    {
        g_gpu_shared = GetFileAttributesW(AppFlagPath(L"gpu-off.flag").c_str()) == INVALID_FILE_ATTRIBUTES;
        if (!g_gpu_shared) Log("[gpu] gpu-off.flag พบ → โหมด GPU-assisted upload");
    }
    // ★ fallback chain: บูตก่อน crash ตอนสร้าง browser (เกม fullscreen) → software รอบนี้
    if (HasFlag(L"boot-pending.flag")) {
        ClearFlag(L"boot-pending.flag");
        TouchFlag(L"sw-render.flag");
        Log("[gpu] บูตก่อนพังตอนสร้าง browser → สลับ software render รอบนี้");
    }
    g_close_event = CreateEventW(nullptr, FALSE, FALSE, nullptr);   // auto-reset: กันสถานะค้างทำหน้าใหม่ปิดทันที

    CefSettings settings;
    // จับ C++ terminate (0xe06d7363) — เขียนเหตุผลก่อนตาย
    std::set_terminate([]() {
        Log("[crash] std::terminate — unhandled C++ exception");
        std::abort();
    });
    // OSR + handler ครบแล้ว (Phase B) — เปิดได้ (จำบทเรียน: เปิดก่อนมี handler = crash-loop)
    settings.windowless_rendering_enabled = !g_cfg.windowed;   // ★ windowed = CEF render เอง (GPU)
    settings.background_color = CefColorSetARGB(0, 0, 0, 0);
    settings.log_severity = LOGSEVERITY_WARNING;
    // ★ bisect 2026-10-07: OSC_NOLOGFILE=1 = ไม่ตั้ง log_file (ลูกไม่ได้รับ --log-file)
    {
        char nlf[4] = { 0 };
        if (!(GetEnvironmentVariableA("OSC_NOLOGFILE", nlf, 4) > 0 && nlf[0] == '1')) {
            // Beside the host's own log in the local data folder, never in the app tree.
            const auto cefLogDirectory = std::filesystem::path(g_cfg.log_file).parent_path();
            std::error_code cefLogError;
            std::filesystem::create_directories(cefLogDirectory, cefLogError);
            CefString(&settings.log_file) = (cefLogDirectory / L"OSC-cef.log").wstring().c_str();
        }
    }
    settings.no_sandbox = true;               // ทางการ: ปิด sandbox ระดับ settings (switch มาช้าเกิน)
    // ★ บทเรียน 06:20 — ไม่ตั้ง locale = child (utility/renderer) ไม่มี --lang
    //   → chrome_main_delegate CHECK ตาย → CreateBrowserSync FATAL ตาม (ud2 ตั้งแต่ 29 ก.ย. 04:14)
    //   (bisect: OSC_NOLOCALE=1 = ไม่ตั้ง — ทดสอบฝั่งกุญแจ)
    {
        char nlc[4] = { 0 };
        if (!(GetEnvironmentVariableA("OSC_NOLOCALE", nlc, 4) > 0 && nlc[0] == '1'))
            CefString(&settings.locale) = "en-US";
    }
    {
        char mz[4] = { 0 };
        if (GetEnvironmentVariableA("OSC_MIN", mz, 4) > 0 && mz[0] == '1') {
            settings.remote_debugging_port = 0;
            Log("[cfg] OSC_MIN=1 → remote debugging off");
        } else {
            settings.remote_debugging_port = g_cfg.debug_port;   // วินิจฉัย: /json
        }
    }
    // ★ สูตร CefSharp: CEF วิ่งเธรดของตัวเอง (MTML) แอปปั๊มข้อความเอง — ทุก CEF ที่ "ผ่าน" บนเครื่องนี้เป็นแบบนี้
    settings.multi_threaded_message_loop = true;
    // ★ บทเรียน 05:43 — ลบ CefCache ทิ้งระหว่างรัน = CreateBrowserSync IMMEDIATE_CRASH
    //   (cache dir หาย mid-day แล้ว CEF 138 ไม่กู้เอง) — OSC_NEWCACHE=1 ทดสอบ cache ใหม่
    // ★ path รวมศูนย์ที่ OSC.json (cachePath/subprocessPath) — เดิม hardcode ชี้ dir
    //   เก่า "NEXT OSC Native" ซึ่งมี CefCache ปน CEF 138 (พิษต่อ 73 — บทเรียน 06:5x
    //   renderer crash-loop) — deploy ใหม่ = build\...\Overlay OSC\NEXT OSC\ + cache เปล่า
    {
        char nc[4] = { 0 };
        std::wstring cache = g_cfg.cache_path;
        if (GetEnvironmentVariableA("OSC_NEWCACHE", nc, 4) > 0 && nc[0] == '1') {
            cache += L"2";
            Log("[cfg] OSC_NEWCACHE=1 → ใช้ cache สำรอง (ต่อท้าย 2)");
        }
        CefString(&settings.cache_path) = cache.c_str();
    }
#ifdef SHADOWPLAY_CBT1
    CefString(&settings.resources_dir_path) = g_sharedCefDirectory.c_str();
    const auto locales = g_sharedCefDirectory / L"locales";
    CefString(&settings.locales_dir_path) = locales.c_str();
#endif
    CefString(&settings.browser_subprocess_path) = g_cfg.subprocess_path.c_str();
    if (!CefInitialize(args, settings, app.get(), nullptr)) return 1;
    Log("[main] initialized — MTML + own pump");

    HANDLE hook_thread = CreateThread(nullptr, 0, HookThreadProc, nullptr, 0, nullptr);
    if (!hook_thread) {
        Log("[ui] ERROR: could not start low-level mouse hook thread err=" + std::to_string(GetLastError()));
        CefShutdown();
        return 1;
    }
    CloseHandle(hook_thread);
    CreateThread(nullptr, 0, ServerThread, nullptr, 0, nullptr);
    CreateThread(nullptr, 0, ToggleListener, nullptr, 0, nullptr);

    // โชว์หลังหน้าโหลดพอสมควร (เหมือนแท้: overlay โผล่เมื่อพร้อม) — เริ่มซ่อน รอ Alt+Z
#ifdef SHADOWPLAY_CBT1
    std::thread backendWatch(WatchBackendOpenShare);
#endif
    MSG m;
    while (GetMessageW(&m, nullptr, 0, 0)) {
        TranslateMessage(&m);
        DispatchMessageW(&m);
    }
#ifdef SHADOWPLAY_CBT1
    g_backend_watch_running.store(false);
    backendWatch.join();
#endif
#if defined(OSC_NEXT_HOST_PROOF)
    next_host_proof::Stop();
#endif
#if defined(OSC_NEXT_VISUAL_HOST_PROOF)
    next_visual_host_proof::Stop();
#endif
#if defined(OSC_NEXT_VISUAL_SL_TEST)
    next_visual_sl_test::Stop();
#endif
    OscStopDesktopPresentWorker();
    CefShutdown();
    return 0;
}
