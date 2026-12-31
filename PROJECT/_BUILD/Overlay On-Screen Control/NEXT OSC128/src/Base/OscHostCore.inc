// ================= config (แบบง่าย: หา "key": ค่า ใน json) =================
struct OscConfig {
    std::wstring log_file;
    double render_scale = 1.0;
    int design_w = 0, design_h = 0;   // Canvas UI ฐานออกแบบ (1920×1080 = UI 1.0) — 0 = ตามจอ×renderScale
    bool show_on_boot = false;
    bool topmost = true;
    int page_port = 3000;
    int toggle_port = 59003;
    int frame_rate = 60;      // CEF OSR default 30 = กระตุก — ตั้งให้เต็มจอปกติ
    double ui_scale = 1.0;    // คูณเข้า fit ของสูตร zoom แท้ (1.0 = ตรง binary เป๊ะ)
    std::wstring cache_path;
    std::wstring subprocess_path;
    int debug_port = 59099;
    bool windowed = true;          // ★ สเปก OWNER (10:5x): ให้ CEF จัดการ render เอง (GPU native)
    int max_fps = 60;
    int hook_max_fps = 60;
    bool desktop_vsync = false;
    bool show_fps = true;          // ★ FPS meter บน overlay (นับเฟรมที่แสดงจริง)
    bool gdi_compositor = false;   // true = UpdateLayeredWindow (แสดงผลชัวร์) แทน DComp
    int render_mode = 0;           // "renderMode": 0=auto (GPU หลัก) 1=บังคับ gpu 2=บังคับ cpu
    osc::RendererChoice ui_renderer = osc::RendererChoice::Auto;
    osc::RendererChoice desktop_renderer = osc::RendererChoice::Auto;
    osc::RendererChoice bg_renderer = osc::RendererChoice::Auto;
    // Phase 0: requested adapter only. Do not silently force CEF/Host onto it.
    std::string gpu_adapter = "auto";
};
static OscConfig g_cfg;
static std::wstring g_build_root;
static std::wstring g_osc_config_path;
// The three data roots of this tree (OscDataPaths.h); the app root is g_build_root.
static osc::DataPaths g_data;
// 2026-12-20 (Build-Manager lane): why OSC.json could not be read when it could
// not. Reported once the log is open. 2026-12-21: OSC.json is user data in the
// roaming data folder; on first run the built-in default is written there.
static std::string g_config_error;
static bool g_config_created = false;
// The built-in default OSC.json (RCDATA in app.rc).
static constexpr int kDefaultConfigResource = 101;
static std::atomic<int> g_desktop_fps_limit{ 60 };
static std::atomic<int> g_hook_fps_limit{ 60 };
static std::atomic<int> g_desktop_monitor_refresh{ 0 };
// Retain the configured preference; with desktop VSync use the measured monitor rate.
static int OscEffectiveDesktopFps() noexcept {
    return osc::EffectiveDesktopFps(g_desktop_fps_limit.load(std::memory_order_acquire),g_cfg.desktop_vsync,g_desktop_monitor_refresh.load(std::memory_order_acquire));
}
static bool OscDesktopSoftwarePacing() noexcept {return osc::NeedsDesktopSoftwarePacing(g_desktop_fps_limit.load(std::memory_order_acquire),g_cfg.desktop_vsync,g_desktop_monitor_refresh.load(std::memory_order_acquire));}
static std::atomic<bool> g_config_save_pending{ false };
static osc::RendererChoice g_desired_ui_renderer = osc::RendererChoice::Auto;
static osc::RendererChoice g_desired_desktop_renderer = osc::RendererChoice::Auto;
static osc::RendererChoice g_desired_bg_renderer = osc::RendererChoice::Auto;
static std::string g_desired_gpu_adapter = "auto";
static osc::RendererPolicy g_active_renderer_policy{ false, false, true };
static std::atomic<bool> g_active_ui_gpu{ true };

static std::wstring GetExecutablePath() {
    std::wstring path(32768, L'\0');
    DWORD length = GetModuleFileNameW(nullptr, path.data(), static_cast<DWORD>(path.size()));
    if (length == 0 || length >= static_cast<DWORD>(path.size())) return L"";
    path.resize(length);
    return path;
}

// A root Windows did not answer for falls back to the temp folder, so a log or
// a cache path is never relative to the working directory.
static std::wstring OrTemp(const std::wstring& root) {
    if (!root.empty()) return root;
    wchar_t temp[MAX_PATH] = {};
    GetTempPathW(MAX_PATH, temp);
    return osc::JoinPath(temp, L"ShadowPlay NEXT OSC data");
}

static void InitBuildPaths() {
    const auto executable_dir = std::filesystem::path(GetExecutablePath()).parent_path();
    // Fixed layout: <app root>\Overlay On-Screen Control\NEXT OSC128\NEXT OSC128.exe.
    // The program files come from the app root; settings, logs, cache and host
    // state from the data roots, never from the app tree.
    g_data = osc::ResolveDataPaths(executable_dir);
    g_build_root = g_data.app_root;
    const auto root = std::filesystem::path(g_build_root);
    // NEXT Helper serves the independent Overlay UI; this host owns its CEF128 cache.
    g_cfg.subprocess_path = (root / L"Overlay On-Screen Control" / L"NEXT OSC128" / L"NEXT OSC128.exe").wstring();
    const auto local = std::filesystem::path(OrTemp(g_data.local));
    g_cfg.log_file = (local / L"Logs" / L"NEXT OSC128.log").wstring();
    g_cfg.cache_path = (local / L"Cache" / L"OSC128").wstring();
    SetAppDataDir((local / L"OSC").wstring());
}

// The default OSC.json is compiled in; it is written once, when the user has none yet.
static bool WriteDefaultConfig(std::string* error) {
    const HMODULE module = GetModuleHandleW(nullptr);
    const HRSRC resource = FindResourceW(module, MAKEINTRESOURCEW(kDefaultConfigResource), RT_RCDATA);
    const HGLOBAL loaded = resource ? LoadResource(module, resource) : nullptr;
    const char* bytes = loaded ? static_cast<const char*>(LockResource(loaded)) : nullptr;
    const DWORD size = resource ? SizeofResource(module, resource) : 0;
    if (!bytes || !size) { *error = "the built-in default config is missing from the program"; return false; }
    std::error_code ec;
    std::filesystem::create_directories(std::filesystem::path(g_osc_config_path).parent_path(), ec);
    const std::wstring temporary = g_osc_config_path + L".init.tmp";
    HANDLE file = CreateFileW(temporary.c_str(), GENERIC_WRITE, 0, nullptr, CREATE_ALWAYS, FILE_ATTRIBUTE_NORMAL, nullptr);
    if (file == INVALID_HANDLE_VALUE) { *error = "Cannot create the default OSC.json (" + std::to_string(GetLastError()) + ")"; return false; }
    DWORD written = 0;
    const bool saved = WriteFile(file, bytes, size, &written, nullptr) && written == size && FlushFileBuffers(file);
    const DWORD writeError = GetLastError();
    CloseHandle(file);
    // No replace: an instance that created the file first keeps its own.
    if (!saved || !MoveFileExW(temporary.c_str(), g_osc_config_path.c_str(), MOVEFILE_WRITE_THROUGH)) {
        *error = "Cannot save the default OSC.json (" + std::to_string(saved ? GetLastError() : writeError) + ")";
        DeleteFileW(temporary.c_str());
        return false;
    }
    return true;
}

static std::wstring CfgStr(const std::string& json, const char* key) {
    std::string pat = "\"" + std::string(key) + "\"";
    size_t p = json.find(pat);
    if (p == std::string::npos) return L"";
    p = json.find(':', p + pat.size());
    if (p == std::string::npos) return L"";
    size_t q1 = json.find('"', p);
    if (q1 == std::string::npos) return L"";
    size_t q2 = json.find('"', q1 + 1);
    if (q2 == std::string::npos) return L"";
    std::string v = json.substr(q1 + 1, q2 - q1 - 1);
    // unescape JSON: \\ → \ , \" → " (ตัวอื่น ๆ พอผ่านได้)
    std::wstring w; w.reserve(v.size());
    for (size_t i = 0; i < v.size(); i++) {
        if (v[i] == '\\' && i + 1 < v.size()) {
            char nx = v[i + 1];
            if (nx == '\\' || nx == '"' || nx == '/') { w.push_back((wchar_t)nx); i++; continue; }
            w.push_back(L'\\');   // escape แปลก ๆ — คง backslash ไว้
            continue;
        }
        w.push_back((wchar_t)(unsigned char)v[i]);
    }
    return w;
}
static double CfgNum(const std::string& json, const char* key, double def) {
    std::string pat = "\"" + std::string(key) + "\"";
    size_t p = json.find(pat);
    if (p == std::string::npos) return def;
    p = json.find(':', p + pat.size());
    if (p == std::string::npos) return def;
    return atof(json.c_str() + p + 1);
}
static void LoadConfig() {
    InitBuildPaths();
    g_osc_config_path = (std::filesystem::path(OrTemp(g_data.roaming)) / L"OSC.json").wstring();
    std::string json, configError;
    if (!osc::ReadConfigFile(g_osc_config_path, json, configError)) {
        // First run: give the user the built-in default to edit (and the file
        // the FPS and renderer settings are written back to).
        if (GetFileAttributesW(g_osc_config_path.c_str()) == INVALID_FILE_ATTRIBUTES &&
            WriteDefaultConfig(&configError) &&
            osc::ReadConfigFile(g_osc_config_path, json, configError)) {
            g_config_created = true;
        } else {
            g_config_error = configError.empty() ? "missing or unreadable" : configError;
            return;
        }
    }
    // Paths are not read from the file: the page and the subprocess come from
    // the app root, the log and the cache from the data folder, so a user file
    // of an older build can never point at a stale layout.
    g_cfg.render_scale = CfgNum(json, "renderScale", 1.0);
    if (g_cfg.render_scale < 0.25 || g_cfg.render_scale > 1.0) g_cfg.render_scale = 1.0;
    g_cfg.design_w = (int)CfgNum(json, "designWidth", 0);
    g_cfg.design_h = (int)CfgNum(json, "designHeight", 0);
    g_cfg.page_port = (int)CfgNum(json, "pagePort", 3000);
    g_cfg.toggle_port = (int)CfgNum(json, "toggle", 59003);
    g_cfg.frame_rate = (int)CfgNum(json, "frameRate", 60);
    if (g_cfg.frame_rate < 10 || g_cfg.frame_rate > 120) g_cfg.frame_rate = 60;
    g_cfg.ui_scale = CfgNum(json, "uiScale", 1.0);
    if (g_cfg.ui_scale < 0.5 || g_cfg.ui_scale > 2.0) g_cfg.ui_scale = 1.0;
    g_cfg.show_on_boot = CfgNum(json, "showOnBoot", 0) != 0;
    g_cfg.debug_port = (int)CfgNum(json, "debugPort", 59099);
    g_cfg.gdi_compositor = CfgStr(json, "compositor") == L"gdi";
    g_cfg.windowed = CfgNum(json, "windowed", 1) != 0;
    g_cfg.desktop_vsync = CfgNum(json, "desktopVsync", 0) != 0;
    const double savedFps = CfgNum(json, "maxFps", 60);
    g_cfg.max_fps = osc::IsValidDesktopFps(savedFps) ? static_cast<int>(savedFps) : 60;
    g_desktop_fps_limit.store(g_cfg.max_fps, std::memory_order_release);
    const double savedHookFps=CfgNum(json,"hookMaxFps",60);
    g_cfg.hook_max_fps=osc::IsValidHookFps(savedHookFps)?static_cast<int>(savedHookFps):60;
    g_hook_fps_limit.store(g_cfg.hook_max_fps,std::memory_order_release);
    osc::next_frame_publisher::SetOwnedLaneFpsLimit(g_cfg.hook_max_fps);
    g_cfg.show_fps = CfgNum(json, "showFps", 1) != 0;
    std::wstring renderModeStr = CfgStr(json, "renderMode");
    if (renderModeStr == L"gpu") g_cfg.render_mode = 1;
    else if (renderModeStr == L"cpu") g_cfg.render_mode = 2;
    else g_cfg.render_mode = 0;
    auto readRenderer = [&json](const char* key, osc::RendererChoice& choice) {
        const auto value = CfgStr(json, key);
        osc::ParseRendererChoice(std::string(value.begin(), value.end()), choice);
    };
    readRenderer("uiRenderer", g_cfg.ui_renderer);
    readRenderer("desktopRenderer", g_cfg.desktop_renderer);
    readRenderer("bgRenderer", g_cfg.bg_renderer);
    const auto requestedGpu = CfgStr(json, "gpuAdapter");
    bool validGpuAdapter = requestedGpu == L"auto";
    if (requestedGpu.size() == 17 && requestedGpu[8] == L':') {
        validGpuAdapter = true;
        for (size_t i = 0; i < requestedGpu.size(); ++i) {
            const wchar_t c = requestedGpu[i];
            if (i == 8) continue;
            if (!((c >= L'0' && c <= L'9') ||
                  (c >= L'A' && c <= L'F') ||
                  (c >= L'a' && c <= L'f'))) {
                validGpuAdapter = false;
                break;
            }
        }
    }
    if (validGpuAdapter) {
        g_cfg.gpu_adapter.clear();
        // Only ASCII hex/colon or the literal "auto" is accepted.
        for (wchar_t c : requestedGpu)
            g_cfg.gpu_adapter.push_back(static_cast<char>(c));
    }
    g_desired_gpu_adapter = g_cfg.gpu_adapter;
    g_desired_ui_renderer = g_cfg.ui_renderer;
    g_desired_desktop_renderer = g_cfg.desktop_renderer;
    g_desired_bg_renderer = g_cfg.bg_renderer;
}

static HANDLE g_log = INVALID_HANDLE_VALUE;
static void LogInit() {
    std::error_code error;
    std::filesystem::create_directories(std::filesystem::path(g_cfg.log_file).parent_path(), error);
    g_log = CreateFileW(g_cfg.log_file.c_str(), FILE_APPEND_DATA,
        FILE_SHARE_READ | FILE_SHARE_WRITE, nullptr, OPEN_ALWAYS, 0, nullptr);
}

void Log(const char* msg) {
    HANDLE f = g_log;
    if (f == INVALID_HANDLE_VALUE || !msg) return;
    SYSTEMTIME st; GetLocalTime(&st);
    char line[1200];
    int n = snprintf(line, sizeof(line), "%04d-%02d-%02d %02d:%02d:%02d %s\r\n",
        st.wYear, st.wMonth, st.wDay, st.wHour, st.wMinute, st.wSecond, msg);
    if (n <= 0) return;
    const DWORD bytesToWrite = static_cast<DWORD>(
        n < static_cast<int>(sizeof(line)) ? n : sizeof(line) - 1);
    DWORD written = 0;
    WriteFile(f, line, bytesToWrite, &written, nullptr);
}
static void Log(const std::string& msg) {
    Log(msg.c_str());
}

// ═══ RENDER MODE (สเปก OWNER: GPU เป็นหลัก, fallback ต้องรายงานเสมอ — หลักการ 4.3) ═══
// GPU_SHARED = CEF shared D3D11 texture เต็ม GPU (OnAcceleratedPaint) — โหมดหลัก
// GPU_UPLOAD = CPU paint + GPU upload/shader (CompositeFrame/GpuUploadComposite)
// CPU_GDI    = GDI UpdateLayeredWindow (ทางสุดท้าย เมื่อ GPU ใช้ไม่ได้จริง)
static constexpr int OscRmGpuShared = 0;
static constexpr int OscRmGpuUpload = 1;
static constexpr int OscRmCpuGdi = 2;
static std::atomic<int> g_render_state{ OscRmGpuShared };
static const char* OscRenderStateName(int s) {
    switch (s) {
        case OscRmGpuShared: return "GPU_SHARED";
        case OscRmGpuUpload: return "GPU_UPLOAD";
        default: return "CPU_GDI";
    }
}
static void SetRenderState(int s, const char* reason) {
    const int prev = g_render_state.exchange(s, std::memory_order_relaxed);
    if (prev != s)
        Log(std::string("[mode] SWITCH ") + OscRenderStateName(prev) + " -> " +
            OscRenderStateName(s) + " reason=" + reason);
}
static void LogRenderMode(const char* event, const std::string& detail) {
    Log(std::string("[mode] ") + event + " RENDER_MODE=" +
        OscRenderStateName(g_render_state.load(std::memory_order_relaxed)) +
        (detail.empty() ? std::string() : (" " + detail)));
}

// Low-overhead OSC producer telemetry. Durations are CPU-side elapsed time;
// CopyResource timing measures command submission, not completion on the GPU.
struct OscPerfCounters {
    std::atomic<unsigned long long> viewCallbacks{ 0 };
    std::atomic<unsigned long long> emptyDirtyRects{ 0 };
    std::atomic<unsigned long long> skippedEmptyRects{ 0 };
    std::atomic<unsigned long long> rateLimitedPaints{ 0 };
    std::atomic<unsigned long long> processedPaints{ 0 };
    std::atomic<unsigned long long> callbackTotalUs{ 0 };
    std::atomic<unsigned long long> callbackMaxUs{ 0 };
    std::atomic<unsigned long long> compositeCalls{ 0 };
    std::atomic<unsigned long long> compositeTotalUs{ 0 };
    std::atomic<unsigned long long> compositeMaxUs{ 0 };
    std::atomic<unsigned long long> publishCalls{ 0 };
    std::atomic<unsigned long long> publishTotalUs{ 0 };
    std::atomic<unsigned long long> publishMaxUs{ 0 };
    std::atomic<unsigned long long> presentCalls{ 0 };
    std::atomic<unsigned long long> presentSuccesses{ 0 };
    std::atomic<unsigned long long> presentBusyRetries{ 0 };
    std::atomic<unsigned long long> copyCalls{ 0 };
    std::atomic<unsigned long long> copyCallTotalUs{ 0 };
    std::atomic<unsigned long long> copyCallMaxUs{ 0 };
    std::atomic<unsigned long long> presentTotalUs{ 0 };
    std::atomic<unsigned long long> presentMaxUs{ 0 };
    std::atomic<unsigned long long> presentBusyDrops{ 0 };
    std::atomic<unsigned long long> commitTotalUs{ 0 };
    std::atomic<unsigned long long> commitMaxUs{ 0 };
    // Desktop worker pacing telemetry: where the interval goes.
    std::atomic<unsigned long long> capacityWaits{ 0 };
    std::atomic<unsigned long long> capacityWaitTotalUs{ 0 };
    std::atomic<unsigned long long> capacityWaitMaxUs{ 0 };
    std::atomic<unsigned long long> presentGapTotalUs{ 0 };
    std::atomic<unsigned long long> presentGapMaxUs{ 0 };
    std::atomic<unsigned long long> presentGapOver5ms{ 0 };
};
static OscPerfCounters g_osc_perf;

static unsigned long long OscPerfNowUs() {
    static const double ticksPerSecond = []() {
        LARGE_INTEGER frequency{};
        if (!QueryPerformanceFrequency(&frequency) || frequency.QuadPart <= 0)
            return 1.0;
        return static_cast<double>(frequency.QuadPart);
    }();
    LARGE_INTEGER counter{};
    if (!QueryPerformanceCounter(&counter))
        return GetTickCount64() * 1000ULL;
    return static_cast<unsigned long long>(
        static_cast<double>(counter.QuadPart) * 1000000.0 / ticksPerSecond);
}

static bool OscTransitionTraceEnabled() {
#if defined(OSC_DIAG_TRANSITIONS)
    return true;
#else
    static const bool enabled = []() {
        char value[8] = {};
        return GetEnvironmentVariableA("OSC_TRACE_TRANSITIONS", value, sizeof(value)) > 0
            && value[0] == '1';
    }();
    return enabled;
#endif
}
static std::atomic<unsigned long long> g_transition_sample{ 0 };
static std::atomic<unsigned long long> g_transition_paint{ 0 };
static std::atomic<unsigned long long> g_transition_present{ 0 };
static void OscTransitionTrace(const char* event, unsigned long long id) {
    if (!id || !OscTransitionTraceEnabled()) return;
    Log(std::string("[transition-perf] event=") + event + " id=" +
        std::to_string(id) + " qpc_us=" + std::to_string(OscPerfNowUs()));
}

static void OscPerfAccumulate(
    std::atomic<unsigned long long>& total,
    std::atomic<unsigned long long>& maximum,
    unsigned long long elapsedUs) {
    total.fetch_add(elapsedUs, std::memory_order_relaxed);
    auto observed = maximum.load(std::memory_order_relaxed);
    while (observed < elapsedUs &&
        !maximum.compare_exchange_weak(
            observed, elapsedUs, std::memory_order_relaxed)) {}
}

static void OscPerfRecordComposite(unsigned long long elapsedUs) {
    g_osc_perf.compositeCalls.fetch_add(1, std::memory_order_relaxed);
    OscPerfAccumulate(g_osc_perf.compositeTotalUs, g_osc_perf.compositeMaxUs, elapsedUs);
}

static void OscPerfRecordPublish(unsigned long long elapsedUs) {
    g_osc_perf.publishCalls.fetch_add(1, std::memory_order_relaxed);
    OscPerfAccumulate(g_osc_perf.publishTotalUs, g_osc_perf.publishMaxUs, elapsedUs);
}

static bool OscNonBlockingPresentEnabled() {
    static const bool enabled = []() {
        char value[8] = {};
        return GetEnvironmentVariableA("OSC_PRESENT_DONOTWAIT",
            value, sizeof(value)) > 0 && value[0] == '1';
    }();
    return enabled;
}

static void OscPerfRecordPresent(unsigned long long presentUs,
    unsigned long long commitUs, bool busyDropped = false,
    bool busyRetry = false, bool presentSucceeded = true) {
    g_osc_perf.presentCalls.fetch_add(1, std::memory_order_relaxed);
    if (presentSucceeded)
        g_osc_perf.presentSuccesses.fetch_add(1, std::memory_order_relaxed);
    if (busyDropped)
        g_osc_perf.presentBusyDrops.fetch_add(1, std::memory_order_relaxed);
    if (busyRetry)
        g_osc_perf.presentBusyRetries.fetch_add(1, std::memory_order_relaxed);
    OscPerfAccumulate(g_osc_perf.presentTotalUs, g_osc_perf.presentMaxUs, presentUs);
    OscPerfAccumulate(g_osc_perf.commitTotalUs, g_osc_perf.commitMaxUs, commitUs);
}

static unsigned long long OscPerfAverage(unsigned long long totalUs,
    unsigned long long count) {
    return count ? totalUs / count : 0;
}

static void OscPerfFinishCallback(unsigned long long startUs) {
    const auto elapsedUs = OscPerfNowUs() - startUs;
    OscPerfAccumulate(g_osc_perf.callbackTotalUs, g_osc_perf.callbackMaxUs, elapsedUs);

    static std::atomic<ULONGLONG> lastReportMs{ 0 };
    const ULONGLONG nowMs = GetTickCount64();
    ULONGLONG lastMs = lastReportMs.load(std::memory_order_relaxed);
    if (!lastMs) {
        lastReportMs.compare_exchange_strong(
            lastMs, nowMs, std::memory_order_relaxed);
        return;
    }
    if (nowMs - lastMs < 1000) return;
    if (!lastReportMs.compare_exchange_strong(
        lastMs, nowMs, std::memory_order_relaxed)) return;

    const ULONGLONG windowMs = (std::max)(1ULL, nowMs - lastMs);
    const auto callbacks = g_osc_perf.viewCallbacks.exchange(0, std::memory_order_relaxed);
    const auto empty = g_osc_perf.emptyDirtyRects.exchange(0, std::memory_order_relaxed);
    const auto skipped = g_osc_perf.skippedEmptyRects.exchange(0, std::memory_order_relaxed);
    const auto rateLimited = g_osc_perf.rateLimitedPaints.exchange(0, std::memory_order_relaxed);
    const auto processed = g_osc_perf.processedPaints.exchange(0, std::memory_order_relaxed);
    const auto callbackTotal = g_osc_perf.callbackTotalUs.exchange(0, std::memory_order_relaxed);
    const auto callbackMax = g_osc_perf.callbackMaxUs.exchange(0, std::memory_order_relaxed);
    const auto composites = g_osc_perf.compositeCalls.exchange(0, std::memory_order_relaxed);
    const auto compositeTotal = g_osc_perf.compositeTotalUs.exchange(0, std::memory_order_relaxed);
    const auto compositeMax = g_osc_perf.compositeMaxUs.exchange(0, std::memory_order_relaxed);
    const auto publishes = g_osc_perf.publishCalls.exchange(0, std::memory_order_relaxed);
    const auto publishTotal = g_osc_perf.publishTotalUs.exchange(0, std::memory_order_relaxed);
    const auto publishMax = g_osc_perf.publishMaxUs.exchange(0, std::memory_order_relaxed);
    const auto presents = g_osc_perf.presentCalls.exchange(0, std::memory_order_relaxed);
    const auto presentSuccesses = g_osc_perf.presentSuccesses.exchange(0, std::memory_order_relaxed);
    const auto presentBusyRetries = g_osc_perf.presentBusyRetries.exchange(0, std::memory_order_relaxed);
    const auto copyCalls = g_osc_perf.copyCalls.exchange(0, std::memory_order_relaxed);
    const auto copyTotal = g_osc_perf.copyCallTotalUs.exchange(0, std::memory_order_relaxed);
    const auto copyMax = g_osc_perf.copyCallMaxUs.exchange(0, std::memory_order_relaxed);
    const auto presentTotal = g_osc_perf.presentTotalUs.exchange(0, std::memory_order_relaxed);
    const auto presentMax = g_osc_perf.presentMaxUs.exchange(0, std::memory_order_relaxed);
    const auto presentBusyDrops = g_osc_perf.presentBusyDrops.exchange(0, std::memory_order_relaxed);
    const auto commitTotal = g_osc_perf.commitTotalUs.exchange(0, std::memory_order_relaxed);
    const auto commitMax = g_osc_perf.commitMaxUs.exchange(0, std::memory_order_relaxed);
    const auto capacityWaits = g_osc_perf.capacityWaits.exchange(0, std::memory_order_relaxed);
    const auto capacityWaitTotal = g_osc_perf.capacityWaitTotalUs.exchange(0, std::memory_order_relaxed);
    const auto capacityWaitMax = g_osc_perf.capacityWaitMaxUs.exchange(0, std::memory_order_relaxed);
    const auto gapTotal = g_osc_perf.presentGapTotalUs.exchange(0, std::memory_order_relaxed);
    const auto gapMax = g_osc_perf.presentGapMaxUs.exchange(0, std::memory_order_relaxed);
    const auto gapOver5 = g_osc_perf.presentGapOver5ms.exchange(0, std::memory_order_relaxed);

    char line[1000];
    sprintf_s(line, sizeof(line),
        "[oscperf] window_ms=%llu view_cb/s=%llu empty_dirty/s=%llu skipped_empty/s=%llu rate_limited/s=%llu processed/s=%llu "
        "callback_us(avg/max)=%llu/%llu composite_n=%llu composite_us(avg/max)=%llu/%llu "
        "publish_n=%llu publish_us(avg/max)=%llu/%llu present_n=%llu present_ok=%llu "
        "present_busy_retries=%llu present_busy_drops=%llu copy_n=%llu copy_call_us(avg/max)=%llu/%llu "
        "present_us(avg/max)=%llu/%llu commit_us(avg/max)=%llu/%llu "
        "capacity_wait_n=%llu capacity_wait_us(avg/max)=%llu/%llu "
        "present_gap_us(avg/max)=%llu/%llu present_gap_over5ms=%llu mode=%s",
        static_cast<unsigned long long>(windowMs),
        callbacks * 1000ULL / windowMs, empty * 1000ULL / windowMs,
        skipped * 1000ULL / windowMs,
        rateLimited * 1000ULL / windowMs, processed * 1000ULL / windowMs,
        OscPerfAverage(callbackTotal, callbacks), callbackMax,
        composites, OscPerfAverage(compositeTotal, composites), compositeMax,
        publishes, OscPerfAverage(publishTotal, publishes), publishMax,
        presents, presentSuccesses, presentBusyRetries, presentBusyDrops,
        copyCalls, OscPerfAverage(copyTotal, copyCalls), copyMax,
        OscPerfAverage(presentTotal, presents), presentMax,
        OscPerfAverage(commitTotal, presents), commitMax,
        capacityWaits,
        OscPerfAverage(capacityWaitTotal, capacityWaits), capacityWaitMax,
        OscPerfAverage(gapTotal, presents), gapMax, gapOver5,
        OscRenderStateName(g_render_state.load(std::memory_order_relaxed)));
    Log(line);
}

// ★ VEH: จับ backtrace ของ int3 (CHECK ใน libcef) ก่อน process ตาย — เขียน module+offset
//   ⚠ ห้ามจับ 0xE06D7363 (C++ exception) — d3d11 โยนเองเป็นปกติทุกเฟรม และการเดิน
//     stack+module ใน VEH ระหว่าง exception dispatch = กระตุกหนัก (บทเรียน 10:2x)
static LONG WINAPI CrashVecHandler(EXCEPTION_POINTERS* ep) {
    const DWORD c = ep->ExceptionRecord->ExceptionCode;
    if (c != 0x80000003 && c != 0xC0000409) return EXCEPTION_CONTINUE_SEARCH;
    void* frames[24];
    USHORT n = CaptureStackBackTrace(0, 24, frames, nullptr);
    std::string bt = "[crash] code=0x" + [](unsigned long h) { char b[12]; snprintf(b, sizeof(b), "%lX", h); return std::string(b); }(c) + " bt:";
    for (USHORT i = 0; i < n; i++) {
        HMODULE hm = nullptr;
        char mod[MAX_PATH] = "?";
        if (GetModuleHandleExA(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS |
            GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT, (LPCSTR)frames[i], &hm)) {
            GetModuleFileNameA(hm, mod, MAX_PATH);
            const char* base = strrchr(mod, '\\'); base = base ? base + 1 : mod;
            char off[24]; snprintf(off, sizeof(off), "+%llX",
                (unsigned long long)((char*)frames[i] - (char*)hm));
            bt += std::string(" ") + base + off;
        }
    }
    Log(bt);
    // รายชื่อ module ทั้งหมด (จับ DLL ที่ถูก inject โดยโปรแกรมอื่น)
    HMODULE mods[512]; DWORD needed = 0;
    if (EnumProcessModules(GetCurrentProcess(), mods, sizeof(mods), &needed)) {
        int n = needed / sizeof(HMODULE); if (n > 512) n = 512;
        std::string list = "[crash] modules(" + std::to_string(n) + "):";
        for (int i = 0; i < n; i++) {
            char m[MAX_PATH]; if (GetModuleFileNameA(mods[i], m, MAX_PATH)) {
                const char* b = strrchr(m, '\\'); b = b ? b + 1 : m;
                list += std::string(" ") + b;
            }
        }
        Log(list);
    }
    return EXCEPTION_CONTINUE_SEARCH;
}

// ================= state =================
static HWND g_hwnd = nullptr;
static HWND g_clickthrough_hwnd = nullptr;
static CefRefPtr<CefBrowser> g_browser;
static std::atomic<bool> g_devtools_open{ false };
static std::atomic<ULONGLONG> g_devtools_close_grace_until{ 0 };
static std::atomic<unsigned> g_page_retry_attempts{ 0 };
static std::string g_page_url;          // URL หน้า OSC — กู้คืนเมื่อ renderer ตายกลางทาง
static std::atomic<bool> g_visible{ false };
static bool g_close_registered = false;
static CefRefPtr<CefMessageRouterBrowserSide::Callback> g_close_callback;
static HANDLE g_close_event = nullptr;   // สัญญาณปิด OSC สำหรับ long-poll /close-event ของ shim
static int g_view_w = 0, g_view_h = 0;     // ขนาด view = CSS px (สูตรแท้: 1920×1200 ที่จอ 1680×1050)
static double g_render_dsf = 1.0;          // device scale factor = fit ของจอ (เส้นทาง rasterize แบบแท้)

// ================= compositor: UpdateLayeredWindow per-pixel alpha =================
static HDC g_hdc_mem = nullptr;
static HBITMAP g_hbm = nullptr, g_hbm_old = nullptr;
static unsigned char* g_bgra_bits = nullptr;
static int g_bmp_w = 0, g_bmp_h = 0;

static void EnsureShownOnce();  // (นิยามอยู่หลัง show/hide เดิม) เปิดหน้าต่างครั้งเดียวหลัง composite แรก

// ══════════ GPU compositor (แบบ offscreen_renderer_d3d11 ของแท้) ══════════
