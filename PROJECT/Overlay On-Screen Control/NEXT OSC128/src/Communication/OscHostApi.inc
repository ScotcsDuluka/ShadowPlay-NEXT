static std::string ExtractStringTable(const std::string& req) {
    // ดึง object หลัง "stringTable": แบบ balanced-brace (รองรับ \" escape ใน HTML)
    size_t p = req.find("\"stringTable\"");
    if (p == std::string::npos) return "{}";
    size_t ob = req.find('{', p);
    if (ob == std::string::npos) return "{}";
    int depth = 0; bool in_str = false;
    for (size_t i = ob; i < req.size(); i++) {
        char ch = req[i];
        if (in_str) {
            if (ch == '\\') { i++; continue; }
            if (ch == '"') in_str = false;
            continue;
        }
        if (ch == '"') in_str = true;
        else if (ch == '{') depth++;
        else if (ch == '}') { depth--; if (depth == 0) return req.substr(ob, i - ob + 1); }
    }
    return "{}";
}

// ---- shared storage + appdata flags: ย้ายไป src/osc_shared_storage.cpp (defrag step 4a) ----
// ใช้ต่อผ่าน osc_shared_storage.h: g_store / StoreLoad / StoreSaveAsync / StorePath
// และ AppFlagPath / TouchFlag / ClearFlag / HasFlag — พฤติกรรมเดิมทุกอย่าง

// ดึง array ของ string หลัง "path":[ ... ] → join '/'
static std::string ExtractPathKey(const std::string& req) {
    size_t p = req.find("\"path\"");
    if (p == std::string::npos) return "";
    size_t ab = req.find('[', p);
    if (ab == std::string::npos) return "";
    std::string key;
    bool in_str = false; std::string cur;
    for (size_t i = ab; i < req.size(); i++) {
        char ch = req[i];
        if (in_str) {
            if (ch == '\\') { cur += ch; cur += req[++i]; continue; }
            if (ch == '"') { in_str = false; continue; }
            cur += ch;
            continue;
        }
        if (ch == '"') { in_str = true; continue; }
        if (ch == ']') break;
    }
    return cur;   // path ของหน้าเป็นชั้นเดียวในทางปฏิบัติ (ModsEnableStatus / osd-storage)
}

// ดึง object JSON หลัง "data": (balanced brace)
static std::string ExtractDataValue(const std::string& req) {
    size_t p = req.find("\"data\"");
    if (p == std::string::npos) return "{}";
    size_t ob = req.find_first_of("{[", p);
    if (ob == std::string::npos) return "{}";
    int depth = 0; bool in_str = false;
    for (size_t i = ob; i < req.size(); i++) {
        char ch = req[i];
        if (in_str) {
            if (ch == '\\') { i++; continue; }
            if (ch == '"') in_str = false;
            continue;
        }
        if (ch == '"') in_str = true;
        else if (ch == '{' || ch == '[') depth++;
        else if (ch == '}' || ch == ']') { depth--; if (depth == 0) return req.substr(ob, i - ob + 1); }
    }
    return "{}";
}


static void OscLoadDesktopMonitor() {
    StoreLoad();
    auto entry=g_store.find("DesktopMonitor");
    if(entry!=g_store.end()) {
        auto value=CefParseJSON(entry->second,JSON_PARSER_RFC);
        if(value&&value->GetType()==VTYPE_DICTIONARY) {
            std::lock_guard<std::mutex> lock(g_desktop_monitor_mutex);
            g_desktop_monitor_device=value->GetDictionary()->GetString("device").ToWString();
        }
    }
    OscRefreshDesktopMonitor();
}

static std::string OscFpsError(const std::string& message) {
    auto data = CefDictionaryValue::Create();
    data->SetString("error", message);
    auto value = CefValue::Create();
    value->SetDictionary(data);
    return CefWriteJSON(value, JSON_WRITER_DEFAULT).ToString();
}

static std::string OscFpsStateOnUi() {
    CEF_REQUIRE_UI_THREAD();
    if (!g_browser || !g_browser->GetHost())
        return OscFpsError("OSC browser is not ready");
    auto data = CefDictionaryValue::Create();
    data->SetInt("fps", g_desktop_fps_limit.load(std::memory_order_acquire));
    data->SetInt("effectiveFps", OscEffectiveDesktopFps());
    data->SetInt("monitorRefreshHz",g_desktop_monitor_refresh.load(std::memory_order_acquire));
    data->SetInt("cefFps", g_browser->GetHost()->GetWindowlessFrameRate());
    data->SetInt("min", osc::DesktopFpsMin);
    data->SetInt("max", osc::DesktopFpsMax);
    data->SetString("scope", "desktop");
    auto value = CefValue::Create();
    value->SetDictionary(data);
    return CefWriteJSON(value, JSON_WRITER_DEFAULT).ToString();
}

// Hook-mode overlay cadence: 60fps is the measured steady-state default
// ([FIX-A] proved forced higher refresh rates collapse the publish path).
// 240 is strictly opt-in for the patched accelerated CEF via flag file,
// for max-responsiveness testing with [oscperf] publish_n/publish_us visible.
static int OscHookCefFps(bool acceleratedSharedTexture) {
    return osc::CefHookFps(g_hook_fps_limit.load(std::memory_order_acquire), acceleratedSharedTexture);
}
static std::string OscHookFpsStateOnUi() {
    CEF_REQUIRE_UI_THREAD();
    if(!g_browser||!g_browser->GetHost())return OscFpsError("OSC browser is not ready");
    auto data=CefDictionaryValue::Create();
    data->SetInt("fps",g_hook_fps_limit.load(std::memory_order_acquire));
    const bool shared=g_render_state.load(std::memory_order_acquire)==OscRmGpuShared;
    data->SetInt("effectiveFps",OscHookCefFps(shared));
    data->SetInt("min",osc::HookFpsMin);data->SetInt("max",osc::HookFpsMax);
    data->SetBool("active",g_game_focused.load(std::memory_order_acquire)||osc::next_frame_publisher::OwnedLaneActive());
    data->SetString("scope","hook");
    auto value=CefValue::Create();value->SetDictionary(data);return CefWriteJSON(value,JSON_WRITER_DEFAULT).ToString();
}

static void OscApplyCefFpsOnUi() {
    CEF_REQUIRE_UI_THREAD();
    if (g_browser && g_browser->GetHost()) {
        const bool shared =
            g_render_state.load(std::memory_order_acquire) == OscRmGpuShared;
        const bool nativeWindowed = g_cfg.windowed;
        const bool hookActive=g_game_focused.load(std::memory_order_acquire)||osc::next_frame_publisher::OwnedLaneActive();
        const int cefFps = nativeWindowed
            ? (hookActive
                ? OscHookCefFps(shared) : 0)
            : (hookActive
                ? OscHookCefFps(shared)
                : osc::CefDesktopFps(OscEffectiveDesktopFps(), shared));
        g_browser->GetHost()->SetWindowlessFrameRate(cefFps);
    }
}

class OscApplyCefFpsTask : public CefTask {
public:
    void Execute() override { OscApplyCefFpsOnUi(); }
    IMPLEMENT_REFCOUNTING(OscApplyCefFpsTask);
};

class OscFpsSavedTask : public CefTask {
public:
    OscFpsSavedTask(int fps, bool saved, const std::string& error,
        const std::function<void(const std::string&)>& reply, bool hook=false)
        : fps_(fps), saved_(saved), error_(error), reply_(reply), hook_(hook) {}
    void Execute() override {
        CEF_REQUIRE_UI_THREAD();
        g_config_save_pending.store(false, std::memory_order_release);
        if (!saved_) {
            reply_(OscFpsError(error_));
            return;
        }
        if(hook_){
            g_cfg.hook_max_fps=fps_;g_hook_fps_limit.store(fps_,std::memory_order_release);
            osc::next_frame_publisher::SetOwnedLaneFpsLimit(fps_);OscApplyCefFpsOnUi();
            Log("[fps-limit] saved Hook limit="+std::to_string(fps_));reply_(OscHookFpsStateOnUi());return;
        }
        g_cfg.max_fps = fps_;
        g_desktop_fps_limit.store(fps_, std::memory_order_release);
        OscApplyCefFpsOnUi();
        {
            std::lock_guard<std::mutex> lock(g_desktop_present_queue_mutex);
            if (g_desktop_present_frame_event)
                SetEvent(g_desktop_present_frame_event);
        }
        Log("[fps-limit] saved Desktop limit=" + std::to_string(fps_) +
            "; CEF ceiling=" + std::to_string(osc::CefDesktopFps(fps_,
                g_render_state.load(std::memory_order_acquire) == OscRmGpuShared)));
        reply_(OscFpsStateOnUi());
    }
private:
    int fps_;
    bool saved_;
    std::string error_;
    std::function<void(const std::string&)> reply_;
    bool hook_;
    IMPLEMENT_REFCOUNTING(OscFpsSavedTask);
};

class OscSaveFpsTask : public CefTask {
public:
    OscSaveFpsTask(const std::wstring& path, int fps,
        const std::function<void(const std::string&)>& reply, bool hook=false)
        : path_(path), fps_(fps), reply_(reply), hook_(hook) {}
    void Execute() override {
        std::string contents, error;
        bool saved = false;
        if (osc::ReadConfigFile(path_, contents, error)) {
            auto value = CefParseJSON(contents, JSON_PARSER_RFC);
            if (!value || value->GetType() != VTYPE_DICTIONARY) {
                error = "OSC config is not a valid JSON object";
            } else {
                auto config = value->GetDictionary();
                auto window = config->GetDictionary("window");
                const char* key=hook_?"hookMaxFps":"maxFps";
                bool updatedFps = window ? window->SetInt(key, fps_) :
                    config->SetInt(key, fps_);
                // Synchronize a legacy duplicate without relying on JSON key order.
                if (window && config->HasKey(key))
                    updatedFps = config->SetInt(key, fps_) && updatedFps;
                if (!updatedFps) {
                    error = "Cannot update maxFps in OSC config";
                } else {
                    const auto updated = CefWriteJSON(value, JSON_WRITER_PRETTY_PRINT).ToString();
                    if (updated.empty()) error = "Cannot serialize OSC config";
                    else saved = osc::WriteConfigFileAtomically(path_, updated, error);
                }
            }
        }
        if (!CefPostTask(TID_UI, new OscFpsSavedTask(fps_, saved, error, reply_,hook_))) {
            g_config_save_pending.store(false, std::memory_order_release);
            reply_(OscFpsError("Cannot apply FPS setting: CEF UI is unavailable"));
        }
    }
private:
    std::wstring path_;
    int fps_;
    std::function<void(const std::string&)> reply_;
    bool hook_;
    IMPLEMENT_REFCOUNTING(OscSaveFpsTask);
};

static void OscHandleFpsQueryOnUi(const std::string& req,
    const std::function<void(const std::string&)>& reply) {
    CEF_REQUIRE_UI_THREAD();
    auto value = CefParseJSON(req, JSON_PARSER_RFC);
    if (!value || value->GetType() != VTYPE_DICTIONARY) {
        reply(OscFpsError("Invalid FPS request"));
        return;
    }
    auto request = value->GetDictionary();
    const auto command = request->GetString("command").ToString();
    if(command=="QUERY_OSC_GET_HOOK_FPS"){reply(OscHookFpsStateOnUi());return;}
    if(command=="QUERY_OSC_SET_HOOK_FPS"){
        const auto type=request->GetType("fps");
        const double fps=type==VTYPE_INT?request->GetInt("fps"):type==VTYPE_DOUBLE?request->GetDouble("fps"):0;
        if(!osc::IsValidHookFps(fps)){reply(OscFpsError("Hook FPS must be an integer from 60 to 240"));return;}
        if(!g_browser||!g_browser->GetHost()){reply(OscFpsError("OSC browser is not ready"));return;}
        if(g_config_save_pending.exchange(true,std::memory_order_acq_rel)){reply(OscFpsError("Another OSC setting is already being saved"));return;}
        if(!CefPostTask(TID_FILE_USER_BLOCKING,new OscSaveFpsTask(g_osc_config_path,static_cast<int>(fps),reply,true))){
            g_config_save_pending.store(false,std::memory_order_release);reply(OscFpsError("Cannot schedule Hook FPS config save"));
        }
        return;
    }
    if (command == "QUERY_OSC_GET_FPS") {
        reply(OscFpsStateOnUi());
        return;
    }
    const auto type = request->GetType("fps");
    const double fps = type == VTYPE_INT ? request->GetInt("fps") :
        type == VTYPE_DOUBLE ? request->GetDouble("fps") : 0;
    if (command != "QUERY_OSC_SET_FPS" || !osc::IsValidDesktopFps(fps)) {
        reply(OscFpsError("FPS must be an integer from 15 to 240"));
        return;
    }
    if (!g_browser || !g_browser->GetHost()) {
        reply(OscFpsError("OSC browser is not ready"));
        return;
    }
    if (g_config_save_pending.exchange(true, std::memory_order_acq_rel)) {
        reply(OscFpsError("Another OSC setting is already being saved"));
        return;
    }
    if (!CefPostTask(TID_FILE_USER_BLOCKING,
        new OscSaveFpsTask(g_osc_config_path, static_cast<int>(fps), reply))) {
        g_config_save_pending.store(false, std::memory_order_release);
        reply(OscFpsError("Cannot schedule FPS config save"));
    }
}

// A GPU adapter LUID is a runtime identifier, not a permanent hardware ID.
// If an adapter disappears after reboot/driver changes, leave selection pending
// and fall back to Auto rather than bind to an unrelated adapter.
static std::string OscGpuAdapterId(const LUID& luid) {
    char value[24]{};
    sprintf_s(value, "%08lX:%08lX",
        static_cast<unsigned long>(luid.HighPart),
        static_cast<unsigned long>(luid.LowPart));
    return value;
}

static CefRefPtr<CefListValue> OscGpuAdapterChoices() {
    auto list = CefListValue::Create();
    auto automatic = CefDictionaryValue::Create();
    automatic->SetString("id", "auto");
    automatic->SetString("name", "Auto (Windows default)");
    list->SetDictionary(0, automatic);

    IDXGIFactory1* factory = nullptr;
    if (FAILED(CreateDXGIFactory1(__uuidof(IDXGIFactory1),
            reinterpret_cast<void**>(&factory))) || !factory)
        return list;
    for (UINT index = 0; index < 64; ++index) {
        IDXGIAdapter1* adapter = nullptr;
        if (factory->EnumAdapters1(index, &adapter) != S_OK || !adapter)
            break;
        DXGI_ADAPTER_DESC1 desc{};
        if (SUCCEEDED(adapter->GetDesc1(&desc)) &&
            !(desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE)) {
            const std::string adapterId = OscGpuAdapterId(desc.AdapterLuid);
            std::wstring label(desc.Description);
            // Duplicate display names are possible (two identical cards or
            // several DXGI logical adapters from the same display driver).
            label += L" [DXGI " + std::to_wstring(index) + L" | LUID ";
            label.append(adapterId.begin(), adapterId.end());
            label += L"]";
            auto entry = CefDictionaryValue::Create();
            entry->SetString("id", adapterId);
            entry->SetString("name", label);
            list->SetDictionary(list->GetSize(), entry);
        }
        adapter->Release();
    }
    factory->Release();
    return list;
}

static bool OscGpuAdapterIsAvailable(const std::string& id,
    CefRefPtr<CefListValue> choices) {
    for (size_t i = 0; i < choices->GetSize(); ++i) {
        auto entry = choices->GetDictionary(i);
        if (entry && entry->GetString("id").ToString() == id)
            return true;
    }
    return false;
}

// Read back the adapter that owns the compositor D3D11 device. This can
// differ from the user's stored preference and the game's adapter.
static std::string OscActiveCompositorGpuAdapter(std::wstring& name) {
    name.clear();
    if (!g_gpu_dev) return "";
    IDXGIDevice* dxgi = nullptr;
    if (FAILED(g_gpu_dev->QueryInterface(__uuidof(IDXGIDevice),
            reinterpret_cast<void**>(&dxgi))) || !dxgi)
        return "";
    IDXGIAdapter* adapter = nullptr;
    const HRESULT adapterResult = dxgi->GetAdapter(&adapter);
    dxgi->Release();
    if (FAILED(adapterResult) || !adapter) return "";
    DXGI_ADAPTER_DESC desc{};
    const HRESULT descResult = adapter->GetDesc(&desc);
    adapter->Release();
    if (FAILED(descResult)) return "";
    name = desc.Description;
    return OscGpuAdapterId(desc.AdapterLuid);
}

static const char* OscRecentCefFrameTransport() {
    const ULONGLONG now = GetTickCount64();
    const ULONGLONG gpu = g_last_cef_gpu_shared_tick.load(std::memory_order_relaxed);
    const ULONGLONG cpu = g_last_cef_cpu_paint_tick.load(std::memory_order_relaxed);
    if (gpu > cpu && gpu != 0 && now - gpu <= 5000)
        return "gpu-shared-opened";
    if (cpu != 0 && now - cpu <= 5000)
        return "cpu-paint";
    return "idle";
}

// Renderer preferences are persisted together. UI and Desktop selections take
// effect on the next HOST boot; BG selects the particle canvas path at runtime.
// Phase 0 GPU adapter preference is intentionally NOT applied to D3D/CEF yet.
static std::string OscRendererStateOnUi() {
    CEF_REQUIRE_UI_THREAD();
    auto data = CefDictionaryValue::Create();
    data->SetString("ui", osc::RendererName(g_desired_ui_renderer));
    data->SetString("desktop", osc::RendererName(g_desired_desktop_renderer));
    data->SetString("background", osc::RendererName(g_desired_bg_renderer));
    auto gpuAdapters = OscGpuAdapterChoices();
    data->SetString("gpuAdapter", g_desired_gpu_adapter);
    std::wstring activeGpuName;
    const std::string activeGpuId = OscActiveCompositorGpuAdapter(activeGpuName);
    data->SetString("activeGpuAdapter", activeGpuId);
    data->SetString("activeGpuAdapterName", activeGpuName);
    data->SetString("cefFrameTransport", OscRecentCefFrameTransport());
    data->SetList("gpuAdapters", gpuAdapters);
    data->SetBool("gpuAdapterAvailable",
        OscGpuAdapterIsAvailable(g_desired_gpu_adapter, gpuAdapters));
    // Explicitly disclose that adapter routing is not active in Phase 0.
    data->SetBool("gpuAdapterPending", g_desired_gpu_adapter != "auto");
    data->SetString("activeUi", osc::RendererName(g_cfg.ui_renderer));
    data->SetString("activeDesktop", osc::RendererName(g_cfg.desktop_renderer));
    data->SetBool("restartRequired",
        g_desired_ui_renderer != g_cfg.ui_renderer ||
        g_desired_desktop_renderer != g_cfg.desktop_renderer);
    auto value = CefValue::Create();
    value->SetDictionary(data);
    return CefWriteJSON(value, JSON_WRITER_DEFAULT).ToString();
}

class OscRenderersSavedTask : public CefTask {
public:
    OscRenderersSavedTask(osc::RendererChoice ui, osc::RendererChoice desktop,
        osc::RendererChoice background, const std::string& gpuAdapter,
        bool saved, const std::string& error,
        const std::function<void(const std::string&)>& reply)
        : ui_(ui), desktop_(desktop), background_(background),
          gpu_adapter_(gpuAdapter), saved_(saved), error_(error), reply_(reply) {}
    void Execute() override {
        CEF_REQUIRE_UI_THREAD();
        g_config_save_pending.store(false, std::memory_order_release);
        if (!saved_) { reply_(OscFpsError(error_)); return; }
        g_desired_ui_renderer = ui_;
        g_desired_desktop_renderer = desktop_;
        g_desired_bg_renderer = background_;
        g_desired_gpu_adapter = gpu_adapter_;
        Log(std::string("[renderer] saved UI=") + osc::RendererName(ui_) +
            " Desktop=" + osc::RendererName(desktop_) +
            " BG=" + osc::RendererName(background_) +
            " requested GPU=" + gpu_adapter_ + " (adapter preference pending; restart UI/Desktop)");
        reply_(OscRendererStateOnUi());
    }
private:
    osc::RendererChoice ui_, desktop_, background_;
    std::string gpu_adapter_;
    bool saved_;
    std::string error_;
    std::function<void(const std::string&)> reply_;
    IMPLEMENT_REFCOUNTING(OscRenderersSavedTask);
};

class OscSaveRenderersTask : public CefTask {
public:
    OscSaveRenderersTask(const std::wstring& path, osc::RendererChoice ui,
        osc::RendererChoice desktop, osc::RendererChoice background,
        const std::string& gpuAdapter,
        const std::function<void(const std::string&)>& reply)
        : path_(path), ui_(ui), desktop_(desktop),
          background_(background), gpu_adapter_(gpuAdapter), reply_(reply) {}
    void Execute() override {
        std::string contents, error;
        bool saved = false;
        if (osc::ReadConfigFile(path_, contents, error)) {
            auto value = CefParseJSON(contents, JSON_PARSER_RFC);
            if (!value || value->GetType() != VTYPE_DICTIONARY)
                error = "OSC config is not a valid JSON object";
            else {
                auto root = value->GetDictionary();
                auto window = root->GetDictionary("window");
                auto target = window ? window : root;
                if (!target->SetString("uiRenderer", osc::RendererName(ui_)) ||
                    !target->SetString("desktopRenderer", osc::RendererName(desktop_)) ||
                    !target->SetString("bgRenderer", osc::RendererName(background_)) ||
                    !target->SetString("gpuAdapter", gpu_adapter_)) {
                    error = "Cannot update renderer configuration";
                } else {
                    // Old top-level keys must not override the new window values
                    // when LoadConfig searches for a key by name.
                    if (window) {
                        if (root->HasKey("uiRenderer")) root->Remove("uiRenderer");
                        if (root->HasKey("desktopRenderer")) root->Remove("desktopRenderer");
                        if (root->HasKey("bgRenderer")) root->Remove("bgRenderer");
                        if (root->HasKey("gpuAdapter")) root->Remove("gpuAdapter");
                    }
                    const auto updated = CefWriteJSON(value, JSON_WRITER_PRETTY_PRINT).ToString();
                    if (updated.empty()) error = "Cannot serialize OSC config";
                    else saved = osc::WriteConfigFileAtomically(path_, updated, error);
                }
            }
        }
        if (!CefPostTask(TID_UI, new OscRenderersSavedTask(
                ui_, desktop_, background_, gpu_adapter_, saved, error, reply_))) {
            g_config_save_pending.store(false, std::memory_order_release);
            reply_(OscFpsError("Cannot apply renderer setting: CEF UI unavailable"));
        }
    }
private:
    std::wstring path_;
    osc::RendererChoice ui_, desktop_, background_;
    std::string gpu_adapter_;
    std::function<void(const std::string&)> reply_;
    IMPLEMENT_REFCOUNTING(OscSaveRenderersTask);
};

static void OscHandleRendererQueryOnUi(const std::string& req,
    const std::function<void(const std::string&)>& reply) {
    CEF_REQUIRE_UI_THREAD();
    auto value = CefParseJSON(req, JSON_PARSER_RFC);
    if (!value || value->GetType() != VTYPE_DICTIONARY) {
        reply(OscFpsError("Invalid renderer request")); return;
    }
    auto request = value->GetDictionary();
    const auto command = request->GetString("command").ToString();
    if (command == "QUERY_OSC_GET_RENDERERS") {
        reply(OscRendererStateOnUi()); return;
    }
    osc::RendererChoice ui, desktop, background;
    if (command != "QUERY_OSC_SET_RENDERERS" ||
        request->GetType("ui") != VTYPE_STRING ||
        request->GetType("desktop") != VTYPE_STRING ||
        request->GetType("background") != VTYPE_STRING ||
        !osc::ParseRendererChoice(request->GetString("ui").ToString(), ui) ||
        !osc::ParseRendererChoice(request->GetString("desktop").ToString(), desktop) ||
        !osc::ParseRendererChoice(request->GetString("background").ToString(), background)) {
        reply(OscFpsError("Renderer must be auto, gpu or cpu")); return;
    }
    // Older UI clients may omit gpuAdapter; keep their existing preference.
    std::string gpuAdapter = g_desired_gpu_adapter;
    if (request->HasKey("gpuAdapter")) {
        if (request->GetType("gpuAdapter") != VTYPE_STRING) {
            reply(OscFpsError("Invalid GPU adapter identifier")); return;
        }
        gpuAdapter = request->GetString("gpuAdapter").ToString();
    }
    if (!OscGpuAdapterIsAvailable(gpuAdapter, OscGpuAdapterChoices())) {
        reply(OscFpsError("Selected GPU adapter is not available")); return;
    }
    if (g_config_save_pending.exchange(true, std::memory_order_acq_rel)) {
        reply(OscFpsError("Another OSC setting is already being saved")); return;
    }
    if (!CefPostTask(TID_FILE_USER_BLOCKING, new OscSaveRenderersTask(
            g_osc_config_path, ui, desktop, background, gpuAdapter, reply))) {
        g_config_save_pending.store(false, std::memory_order_release);
        reply(OscFpsError("Cannot schedule renderer settings save"));
    }
}

// Hook transport policies: capabilities reflect implemented renderers, not
// detection-only APIs. Keep this in Host appdata, never in shared Hook ABI.
static std::string OscHookSavedMode(const osc::hook_transport::Api& api) {
    StoreLoad();
    const auto it = g_store.find(api.settingKey);
    const std::string mode = it == g_store.end() ? "auto" : it->second;
    return std::string(osc::hook_transport::SafeMode(api, mode));
}
static std::string OscHookTransportStateOnUi() {
    CEF_REQUIRE_UI_THREAD();
    auto root = CefDictionaryValue::Create();
    auto apis = CefListValue::Create();
    for (const auto& api : osc::hook_transport::Apis) {
        auto entry = CefDictionaryValue::Create();
        entry->SetString("id", api.id);
        entry->SetString("mode", OscHookSavedMode(api));
        entry->SetBool("implemented", api.rendererImplemented);
        entry->SetBool("gpuAvailable", api.gpuModeAvailable);
        entry->SetBool("cpuAvailable", api.cpuModeAvailable);
        entry->SetString("normalRoute", api.route);
        // Status is intentionally a route capability, not a false claim
        // that an in-game receiver has already committed a frame.
        entry->SetBool("verifiedActive", false);
        apis->SetDictionary(apis->GetSize(), entry);
    }
    root->SetList("apis", apis);
    auto value = CefValue::Create();
    value->SetDictionary(root);
    return CefWriteJSON(value, JSON_WRITER_DEFAULT).ToString();
}
static void OscHandleHookTransportQueryOnUi(const std::string& req,
    const std::function<void(const std::string&)>& reply) {
    CEF_REQUIRE_UI_THREAD();
    auto value = CefParseJSON(req, JSON_PARSER_RFC);
    if (!value || value->GetType() != VTYPE_DICTIONARY) {
        reply(OscFpsError("Invalid Hook transport request")); return;
    }
    auto request = value->GetDictionary();
    const auto command = request->GetString("command").ToString();
    if (command == "QUERY_OSC_GET_HOOK_TRANSPORT") {
        reply(OscHookTransportStateOnUi()); return;
    }
    if (command != "QUERY_OSC_SET_HOOK_TRANSPORT" ||
        request->GetType("api") != VTYPE_STRING ||
        request->GetType("mode") != VTYPE_STRING) {
        reply(OscFpsError("Invalid Hook transport choice")); return;
    }
    const std::string name = request->GetString("api").ToString();
    const std::string mode = request->GetString("mode").ToString();
    const auto* api = osc::hook_transport::Find(name);
    if (!api || !osc::hook_transport::Allowed(*api, mode) ||
        !api->rendererImplemented) {
        reply(OscFpsError("Hook transport is unavailable for this API")); return;
    }
    const auto original = OscHookSavedMode(*api);
    if (mode != original) {
        // Persistent native Host preference; CPU-only D3D9Ex takes effect
        // immediately by withdrawing GPU preview on the publish worker.
        g_store[api->settingKey] = mode;
        StoreSaveAsync();
        if (name == "d3d9ex") {
            osc::d3d11_frame_publisher::SetD3D9ExCpuOnly(mode == "cpu");
        }
        if (name == "d3d9") {
            g_dx9_windowed_gpu_explicit_cpu.store(
                mode=="cpu",std::memory_order_release);
            g_dx9_windowed_gpu_user_requested.store(
                mode=="gpu",std::memory_order_release);
        }
        Log("[hook-transport] " + name + " requested=" + mode +
            " (only supported modes accepted; CPU fallback retained)");
    }
    reply(OscHookTransportStateOnUi());
}

class OscFpsQueryTask : public CefTask {
public:
    OscFpsQueryTask(const std::string& req,
        const std::function<void(const std::string&)>& reply)
        : request_(req), reply_(reply) {}
    void Execute() override {
        if (request_.find("QUERY_OSC_GET_RENDERERS") != std::string::npos ||
            request_.find("QUERY_OSC_SET_RENDERERS") != std::string::npos)
            OscHandleRendererQueryOnUi(request_, reply_);
        else if (request_.find("QUERY_OSC_GET_HOOK_TRANSPORT") != std::string::npos ||
                 request_.find("QUERY_OSC_SET_HOOK_TRANSPORT") != std::string::npos)
            OscHandleHookTransportQueryOnUi(request_, reply_);
        else OscHandleFpsQueryOnUi(request_, reply_);
    }
private:
    std::string request_;
    std::function<void(const std::string&)> reply_;
    IMPLEMENT_REFCOUNTING(OscFpsQueryTask);
};

static void OscHandleFpsQuery(const std::string& req,
    const std::function<void(const std::string&)>& reply) {
    if (CefCurrentlyOn(TID_UI)) {
        if (req.find("QUERY_OSC_GET_RENDERERS") != std::string::npos ||
            req.find("QUERY_OSC_SET_RENDERERS") != std::string::npos)
            OscHandleRendererQueryOnUi(req, reply);
        else if (req.find("QUERY_OSC_GET_HOOK_TRANSPORT") != std::string::npos ||
                 req.find("QUERY_OSC_SET_HOOK_TRANSPORT") != std::string::npos)
            OscHandleHookTransportQueryOnUi(req, reply);
        else OscHandleFpsQueryOnUi(req, reply);
        return;
    }
    // HTTP /cefquery expects a synchronous reply. The posted task owns this
    // state even after timeout; it never captures the server's stack response.
    struct Result {
        std::mutex mutex;
        std::condition_variable ready;
        bool complete = false;
        std::string response;
    };
    auto result = std::make_shared<Result>();
    if (!CefPostTask(TID_UI, new OscFpsQueryTask(req,
        [result](const std::string& response) {
            std::lock_guard<std::mutex> lock(result->mutex);
            result->response = response;
            result->complete = true;
            result->ready.notify_one();
        }))) {
        reply(OscFpsError("CEF UI is unavailable"));
        return;
    }
    std::unique_lock<std::mutex> lock(result->mutex);
    const bool complete = result->ready.wait_for(lock, std::chrono::seconds(5),
        [&result] { return result->complete; });
    const std::string response = complete ? result->response :
        OscFpsError("FPS request timed out");
    lock.unlock();
    reply(response);
}

static void HandleOscQuery(const std::string& req, bool persistent,
    const std::function<void(const std::string&)>& reply,
    const std::function<void(const std::string&)>& fail = nullptr) {
    std::string cmd;
    size_t p = req.find("\"command\"");
    if (p != std::string::npos) {
        size_t q1 = req.find('"', p + 9), q2 = req.find('"', q1 + 1);
        if (q1 != std::string::npos && q2 != std::string::npos)
            cmd = req.substr(q1 + 1, q2 - q1 - 1);
    }
    static int qcount = 0;
    if (qcount++ < 25 || cmd != "QUERY_OSC_SET_PAINTING")
        Log(std::string("[cefQuery] ") + cmd + (persistent ? " (persistent)" : ""));

    if (cmd == "QUERY_OSC_GET_FPS" || cmd == "QUERY_OSC_SET_FPS" ||
        cmd == "QUERY_OSC_GET_HOOK_FPS" || cmd == "QUERY_OSC_SET_HOOK_FPS" ||
        cmd == "QUERY_OSC_GET_RENDERERS" || cmd == "QUERY_OSC_SET_RENDERERS" ||
        cmd == "QUERY_OSC_GET_HOOK_TRANSPORT" || cmd == "QUERY_OSC_SET_HOOK_TRANSPORT") {
        OscHandleFpsQuery(req, reply);
        return;
    }

    if(cmd=="QUERY_OSC_DESKTOP_MONITORS") {
        auto response=CefDictionaryValue::Create();auto list=CefListValue::Create();
        std::wstring selected;{std::lock_guard<std::mutex> lock(g_desktop_monitor_mutex);selected=g_desktop_monitor_device;}
        auto monitors=OscDesktopMonitors();int index=0;
        for(const auto& monitor:monitors){auto item=CefDictionaryValue::Create();
            item->SetString("device",monitor.device);item->SetString("name",monitor.name);
            item->SetBool("primary",monitor.primary);item->SetInt("width",monitor.rect.right-monitor.rect.left);
            item->SetInt("height",monitor.rect.bottom-monitor.rect.top);item->SetInt("left",monitor.rect.left);item->SetInt("top",monitor.rect.top);
            list->SetDictionary(index++,item);
        }
        response->SetString("selected",selected);response->SetList("displays",list);
        auto value=CefValue::Create();value->SetDictionary(response);reply(CefWriteJSON(value,JSON_WRITER_DEFAULT));return;
    }
    if(cmd=="QUERY_OSC_SET_DESKTOP_MONITOR") {
        auto request=CefParseJSON(req,JSON_PARSER_RFC);
        if(!request||request->GetType()!=VTYPE_DICTIONARY){reply("{\"saved\":false}");return;}
        auto device=request->GetDictionary()->GetString("device").ToWString();
        auto monitors=OscDesktopMonitors();bool found=device.empty();
        for(const auto& monitor:monitors)if(monitor.device==device)found=true;
        if(!found){reply("{\"saved\":false,\"error\":\"Display disconnected\"}");return;}
        auto data=CefDictionaryValue::Create();data->SetString("device",device);auto value=CefValue::Create();value->SetDictionary(data);
        StoreLoad();g_store["DesktopMonitor"]=CefWriteJSON(value,JSON_WRITER_DEFAULT);StoreSaveAsync();
        {std::lock_guard<std::mutex> lock(g_desktop_monitor_mutex);g_desktop_monitor_device=device;}
        OscRefreshDesktopMonitor();
        if(g_hwnd)PostMessageW(g_hwnd,WM_OSC_DESKTOP_MONITOR,0,0);
        reply("{\"saved\":true}");return;
    }

    // The adapter exposes these IPC namespaces. Individual operations can still
    // return unavailable when the underlying engine is offline.
    if (cmd == "QUERY_IPC_MODULES_ACTIVE_NOTIFICATION") {
        reply(R"json({"modules":[{"module":"ApplicationControl","state":"active"},{"module":"SystemInfo","state":"active"},{"module":"NvLocalizedConfig","state":"active"},{"module":"ShareServer","state":"active"},{"module":"Gallery","state":"active"},{"module":"NvCamera","state":"active"},{"module":"NvPerfMon","state":"active"},{"module":"DesktopNotification","state":"active"},{"module":"ClientNotification","state":"active"}]})json");
        return;
    }
    if (cmd == "QUERY_BROWSER_INFO") {
        reply(R"json({"browserName":"Chrome","browserVersion":"128.0.6613.138"})json");
        return;
    }
    if (persistent && (cmd == "QUERY_REGISTER_WINDOW_EVENTS_CALLBACK" ||
        cmd == "QUERY_REGISTER_APPLICATION_LIFETIME_EVENTS_CALLBACK" ||
        cmd == "QUERY_OSC_REGISTER_RESIZE_EVENT")) {
        // Registration itself is not a window event.
        return;
    }
    if (cmd == "QUERY_OSC_REGISTER_CLOSE_EVENT") {
        g_close_registered = true;
        // 2026-12-20 (Build-Manager lane): the page reads any success of this persistent
        // query as "close message" and closes the overlay. This host never calls
        // FireCloseEvent, so the native registration is answered with a failure; the
        // HTTP route keeps its plain ack. Acknowledging it read as a close about four
        // seconds after boot and shut an overlay that was opened by then.
        if (fail) fail("close events are not fired by this host"); else reply("{}");
        return;
    }
    if (cmd == "QUERY_FULLSCREEN_STATE") {
        reply("{\"fullscreen\":false,\"hdractive\":false,\"borderlessMode\":false}");
        return;
    }
    if (cmd == "QUERY_WIN_NODE_INFO") {
        // ★ แบบแท้: Share.exe ส่ง node config ให้หน้าผ่าน NODE_INFO (route resolve "base"
        //   รอ localNodeInfo() ก่อนวาดเมนู — ขาด = หน้าค้าง #/base + socket ไปต่อ default
        //   :59001 ของแท้) — ของเรา: Helper :59014 เป็น same-origin adapter ของ Backend
        //   ★ jarvis.server ต้องเป็น URL จริง (ค่าแท้จาก piplConfig.json) — ใส่ "" แล้ว
        //     getClientTelemetryConsent สร้าง URL undefined → openOSC ตาย indexOf (09:3x)
        //   ★ ต้องมี field "secret" (NODE_INFO แท้ = {port, secret} — index.js:740) —
        //     หน้า localSdk.updateNodeInfo อ่าน t.secret → X_LOCAL_SECURITY_COOKIE header —
        //     ถ้าไม่มี = header undefined = ทุก XHR ตาย indexOf ใน NvEndpoint.i() (09:4x)
        reply("{\"port\":59014,\"disableSecurity\":true,"
              "\"secret\":\"\",\"securityCookie\":\"\","
              "\"gfwsl\":{\"server\":\"https://gfwsl.geforce.com/\"},"
              "\"jarvis\":{\"server\":\"https://accounts.nvgs.nvidia.com\"},"
              "\"gxtarget\":{\"server\":\"gx-target-experiments-frontend-api.gx.nvidia.com\","
              "\"cvEndpoint\":\"cloudvariables\",\"version\":\"v3\",\"clientId\":\"135333107684344109\"}}");
        return;
    }
    if (cmd == "QUERY_OSC_DISPLAY_IS_DESKTOP_MODE") {
        reply("true");   // หน้า JSON.parse("true") → boolean ตรงการใช้ (isInDesktopMode)
        return;
    }
    if (cmd == "QUERY_WIN_NODE_INFO") {
        reply("{\"port\":59001,\"secret\":\"REDACTED_LEGACY_PAIRING_VALUE\"}");
        return;
    }
    if (cmd == "QUERY_LOAD_STRING_TABLE") {
        reply(ExtractStringTable(req));   // แปล identity (ค่า default อังกฤษ)
        return;
    }
    if (cmd == "QUERY_WRITE_SHARED_STORAGE") {
        StoreLoad();
        g_store[ExtractPathKey(req)] = ExtractDataValue(req);
        StoreSaveAsync();
        reply("{}");
        return;
    }
    if (cmd == "QUERY_READ_SHARED_STORAGE") {
        StoreLoad();
        auto it = g_store.find(ExtractPathKey(req));
        reply(it != g_store.end() ? it->second : "null");
        return;
    }

    if (cmd == "QUERY_OSC_GET_OPEN_STATE") {
        reply(g_ui_open_snapshot.load() ? "true" : "false");
        return;
    }

    if (cmd == "QUERY_OSC_GET_HOOK_STATUS") {
        // Read-only Host-side observation; never claim that a remote Hook
        // device was initialized solely because a Consumer mapping exists.
        const auto* consumer =
            osc::d3d11_frame_publisher::GetConsumerAdapterInfo();
        const bool valid = consumer &&
            consumer->magic == osc_frame_bridge::ConsumerAdapterMagic &&
            consumer->version == osc_frame_bridge::ConsumerAdapterVersion;
        const LONG pid = valid
            ? static_cast<LONG>(consumer->ownerProcessId) : 0;
        const LONG api = valid
            ? osc_frame_bridge::LoadConsumerRenderApi(*consumer) : 0;
        const bool observed = pid > 0 && (api == 9 || api == 11);
        bool alive = false;
        if (observed) {
            HANDLE process = OpenProcess(SYNCHRONIZE, FALSE,
                static_cast<DWORD>(pid));
            if (process) {
                alive = WaitForSingleObject(process, 0) == WAIT_TIMEOUT;
                CloseHandle(process);
            }
        }
        const bool focused = g_game_focused.load(std::memory_order_acquire);
        const bool overlayOpen = g_ui_open_snapshot.load(std::memory_order_acquire);
        const std::string json = std::string("{\"hostMode\":\"") +
            OscRenderStateName(g_render_state.load(std::memory_order_relaxed)) +
            "\",\"consumerObserved\":" + (observed && alive ? "true" : "false") +
            ",\"consumerApi\":" + std::to_string(observed && alive ? api : 0) +
            ",\"gameFocused\":" + (focused ? "true" : "false") +
            ",\"overlayOpen\":" + (overlayOpen ? "true" : "false") +
            ",\"gpuSharedRequested\":" + (g_gpu_shared ? "true" : "false") +
            ",\"gpuDeviceReady\":" + ((g_gpu_ok || g_gpu_capture_device_ready) ? "true" : "false") +
            ",\"dx9WindowedGpuPreviewRequested\":" +
                (OscDx9WindowedPreviewRequested() ? "true" : "false") +
            ",\"dx9WindowedGpuActive\":" +
                (g_dx9_windowed_gpu_active.load(std::memory_order_acquire) ?
                    "true" : "false") + "}";
        reply(json);
        return;
    }

    if (cmd == "QUERY_OSC_GET_RENDER_MODE") {
        // สเปก 4.3: หน้า/UI ตรวจสอบโหมดเรนเดอร์จริงได้ทุกเมื่อ
        const char* cfgName = g_cfg.render_mode == 1 ? "gpu" :
            g_cfg.render_mode == 2 ? "cpu" : "auto";
        std::string json = std::string("{\"mode\":\"") +
            OscRenderStateName(g_render_state.load(std::memory_order_relaxed)) +
            "\",\"config\":\"" + cfgName +
            "\",\"gpuOk\":" + std::string((g_gpu_ok || g_gpu_capture_device_ready) ? "true" : "false") +
            ",\"sharedRequested\":" + std::string(g_gpu_shared ? "true" : "false") + "}";
        reply(json);
        return;
    }

    if (cmd == "QUERY_OSC_SET_KEYBOARD_CAPTURE") {
        bool capture;
        if (req.find("\"capture\":true") != std::string::npos) {
            capture = true;
        } else if (req.find("\"capture\":false") != std::string::npos) {
            capture = false;
        } else {
            reply("{\"error\":\"capture must be a boolean\"}");
            return;
        }
        const bool wasCapturing = g_overlay_keyboard_capture.exchange(
            capture, std::memory_order_acq_rel);
        if (wasCapturing != capture)
            Log(std::string("[input] keyboard capture ") +
                (capture ? "enabled (focused text control)" :
                    "released (game hotkeys pass through)"));
        reply("{}");
        return;
    }

    if (cmd == "QUERY_OSC_SET_PICKER_MODE") {
        bool active;
        if (req.find("\"active\":true") != std::string::npos) {
            active = true;
        } else if (req.find("\"active\":false") != std::string::npos) {
            active = false;
        } else {
            reply("{\"error\":\"active must be a boolean\"}");
            return;
        }
        DWORD_PTR applied = FALSE;
        if (!g_hwnd || !SendMessageTimeoutW(g_hwnd, WM_OSC_PICKER_MODE,
                active ? 1 : 0, 0, SMTO_ABORTIFHUNG, 2000, &applied) || !applied) {
            reply("{\"error\":\"Could not change OSC picker z-order\"}");
            return;
        }
        reply("{}");
        return;
    }

    if (cmd == "QUERY_WIN_CLOSE_OSC") {
        OscCloseNativeGallery();
        // แบบของแท้: หน้าเพจเป็นเจ้าของ UI — ปิดเองทาง socket แล้ว
        {
            std::lock_guard<std::mutex> lock(g_ui_rects_mutex);
            g_ui_rects.clear();
        }
        // Panel close is not a passive surface lifetime event.
#ifndef SHADOWPLAY_CBT1
        ClearNotifierRects();
#endif
        // [P1#1 Copilot] ส่งแค่ intent — สถานะให้ UI thread (WM_OSC_VIS) เป็นผู้เขียน
#ifdef SHADOWPLAY_CBT1
        if (g_game_focused.load(std::memory_order_acquire)) {
            if (g_ui_open_snapshot.load(std::memory_order_acquire) || g_specialist_panel_ack.exchange(false)) g_backend_close_requested.store(true);
        } else if (g_hwnd) {
            PostMessageW(g_hwnd,WM_OSC_PANEL_INPUT,0,0);
        }
#else
        if (g_hwnd) PostMessageW(g_hwnd, WM_OSC_VIS, 0, 0);
#endif
        reply("{}");
        return;
    }
    if (cmd == "QUERY_OSC_SET_DISPLAY_RECTS") {
        static bool shape_log = false;
        if (!shape_log) {
            shape_log = true;
            Log("[ui] SET_DISPLAY_RECTS payload: " + req.substr(0, 300));
        }
        ParseDisplayRects(req);
        reply("{}");
        return;
    }
    if (cmd == "QUERY_OSC_SET_OSD_VISIBLE") {
        if (req.find("\"visible\":true") != std::string::npos) SetOsdVisibility(true);
        else if (req.find("\"visible\":false") != std::string::npos) SetOsdVisibility(false);
        else { reply("{\"error\":\"visible must be a boolean\"}"); return; }
        reply("{}");
        return;
    }
    if (cmd == "QUERY_OSC_SET_NOTIFIER_RECTS") {
        ParseNotifierRects(req);
        reply("{}");
        return;
    }
    if (cmd == "QUERY_WIN_OPEN_OSC") {
#ifdef SHADOWPLAY_CBT1
        const int flag=osc::PanelInputFlag(req);
        if (flag>=0 && g_hwnd && (!g_game_focused.load(std::memory_order_acquire) || !g_ui_open_snapshot.load(std::memory_order_acquire)))
            PostMessageW(g_hwnd,WM_OSC_PANEL_INPUT,flag,0);
        reply("{}"); return;
#endif
        // UI เปิดได้ = render ใช้ได้ → ให้บูตหน้าลอง GPU เต็มรูปแบบอีกครั้ง
        ClearFlag(L"sw-render.flag");
        // [FIX-ROUTE-SYNC] The page also fires this from its boot path while
        // sitting on #/base. Honoring it there re-opens the UI right after
        // the page auto-closed itself — the other half of the base <->
        // main-menu ping-pong. Only honor it when the page actually left
        // the base route (a real open), or when we are already open (no-op
        // anyway). A boot ask on #/base while closed is just an ack.
        if (!g_ui_open_snapshot.load(std::memory_order_acquire) &&
            g_route_clickthrough.load(std::memory_order_acquire)) {
            reply("{}");
            return;
        }
        // [P1#1 Copilot] ส่งแค่ intent — สถานะให้ UI thread เป็นผู้เขียน
        if (g_hwnd) PostMessageW(g_hwnd, WM_OSC_VIS, 1, 0);
        reply("{}");
        return;
    }
    reply("{}");   // SET_PAINTING / WIN_OPEN_OSC = ack ล้วน
}

// ★ reply ต้องวิ่งบน CEF UI thread — HTTP thread เรียน callback->Success ตรง ๆ
//   = renderer ตาย (Crashpad TERMINATED ตลอดวัน) — post กลับเสมอ
class QueryReplyTask : public CefTask {
public:
    CefRefPtr<CefMessageRouterBrowserSide::Callback> cb;
    std::string msg;
    void Execute() override { if (cb) cb->Success(msg); }
    IMPLEMENT_REFCOUNTING(QueryReplyTask);
};
class QueryFailTask : public CefTask {   // one failure reply, on the UI thread
public:
    CefRefPtr<CefMessageRouterBrowserSide::Callback> cb;
    std::string msg;
    void Execute() override { if (cb) cb->Failure(1, msg); }
    IMPLEMENT_REFCOUNTING(QueryFailTask);
};

class RetryPageLoadTask : public CefTask {
public:
    RetryPageLoadTask(CefRefPtr<CefBrowser> browser, std::string url, unsigned attempt)
        : browser_(browser), url_(std::move(url)), attempt_(attempt) {}
    void Execute() override {
        if (!browser_ || url_ != g_page_url) return;
        CefRefPtr<CefFrame> frame = browser_->GetMainFrame();
        if (!frame || !frame->IsValid()) return;
        Log("[load] retrying OSC page (attempt " + std::to_string(attempt_) + ")");
        frame->LoadURL(url_);
    }
private:
    CefRefPtr<CefBrowser> browser_;
    std::string url_;
    unsigned attempt_;
    IMPLEMENT_REFCOUNTING(RetryPageLoadTask);
};

// ★ รัน JS ในหน้าจากเธรด HTTP (toggle route) — ต้อง post ไป TID_UI เสมอ
#if defined(OSC_DIAG_CPU_PROFILE)
static CefRefPtr<CefRegistration> g_osc_profile_registration;
static bool g_osc_profile_started = false;
static bool g_osc_profile_stop_queued = false;
static unsigned g_osc_profile_opens = 0;
static unsigned long long g_osc_profile_last_open = 0;
class OscProfileReleaseTask : public CefTask {
public:
    void Execute() override { g_osc_profile_registration = nullptr; }
    IMPLEMENT_REFCOUNTING(OscProfileReleaseTask);
};
class OscRendererProfileObserver : public CefDevToolsMessageObserver {
public:
    void OnDevToolsMethodResult(CefRefPtr<CefBrowser>, int message_id, bool success,
        const void* result, size_t result_size) override {
        if (message_id != 99004) {
            if (!success) Log("[osc-profile] setup failed method id=" + std::to_string(message_id));
            return;
        }
        if (success && result && result_size && result_size <= 16u * 1024u * 1024u) {
            wchar_t dir[MAX_PATH]{};
            const DWORD len = GetTempPathW(MAX_PATH, dir);
            if (len && len < MAX_PATH) {
                const auto file = std::filesystem::path(dir) /
                    (L"next-osc-cpu-profile-" + std::to_wstring(GetCurrentProcessId()) + L".json");
                HANDLE h = CreateFileW(file.c_str(), GENERIC_WRITE, 0, nullptr, CREATE_NEW,
                    FILE_ATTRIBUTE_NORMAL, nullptr);
                if (h != INVALID_HANDLE_VALUE) {
                    DWORD written = 0;
                    const BOOL ok = WriteFile(h, result, static_cast<DWORD>(result_size), &written, nullptr);
                    CloseHandle(h);
                    Log("[osc-profile] renderer CPU profile pid=" + std::to_string(GetCurrentProcessId()) +
                        " bytes=" + std::to_string(written) + " success=" +
                        std::to_string(ok && written == result_size));
                } else {
                    Log("[osc-profile] failed to open output");
                }
            }
        } else {
            Log("[osc-profile] stop failed or invalid profile size");
        }
        CefPostTask(TID_UI, new OscProfileReleaseTask());
    }
    IMPLEMENT_REFCOUNTING(OscRendererProfileObserver);
};
static void OscStartRendererProfileOnce(CefRefPtr<CefBrowser> browser) {
    if (g_osc_profile_started || !browser || !browser->GetHost()) return;
    auto host = browser->GetHost();
    g_osc_profile_registration = host->AddDevToolsMessageObserver(new OscRendererProfileObserver());
    if (!g_osc_profile_registration) return;
    g_osc_profile_started = true;
    host->ExecuteDevToolsMethod(99001, "Profiler.enable", nullptr);
    auto params = CefDictionaryValue::Create();
    params->SetInt("interval", 1000);
    host->ExecuteDevToolsMethod(99002, "Profiler.setSamplingInterval", params);
    host->ExecuteDevToolsMethod(99003, "Profiler.start", nullptr);
    Log("[osc-profile] renderer sampler started (local DevTools API; no listening port)");
}
class OscProfileStopTask : public CefTask {
public:
    explicit OscProfileStopTask(CefRefPtr<CefBrowser> browser) : browser_(browser) {}
    void Execute() override {
        if (browser_ && browser_->GetHost())
            browser_->GetHost()->ExecuteDevToolsMethod(99004, "Profiler.stop", nullptr);
    }
private:
    CefRefPtr<CefBrowser> browser_;
    IMPLEMENT_REFCOUNTING(OscProfileStopTask);
};
static void OscProfileOpening(CefRefPtr<CefBrowser> browser, unsigned long long id) {
    if (!g_osc_profile_started || g_osc_profile_stop_queued || !id || id == g_osc_profile_last_open) return;
    g_osc_profile_last_open = id;
    if (++g_osc_profile_opens >= 3) {
        g_osc_profile_stop_queued = true;
        CefPostDelayedTask(TID_UI, new OscProfileStopTask(browser), 350);
    }
}
#endif

class OscPageActionTask : public CefTask {
public:
    void Execute() override {
        // CEF UI thread is the sole page-action sender. A task queued before
        // the browser exists is harmless: loading completion reconciles again.
        if (!g_browser) return;
        const auto frame = g_browser->GetMainFrame();
        if (!frame) return;
        // Resolve state here, not from the caller: a navigation callback and
        // a queued window intent may execute in either order during startup.
        const bool open = g_ui_open_snapshot.load(std::memory_order_acquire);
#ifdef SHADOWPLAY_CBT1
        const char* pageAction = open ? (g_page_adopted.load(std::memory_order_acquire) ? "adopt" : "open") : "close";
#else
        const char* pageAction = open ? "open" : "close";
#endif
        static uint64_t action_epoch = 0;
        const auto revision = std::to_string(++action_epoch);
        // A new document has fresh JS globals; within the same document the
        // same absolute action must not restart a transition or cancel a retry.
        const auto traceId = OscTransitionTraceEnabled() ?
            g_transition_sample.load(std::memory_order_acquire) : 0;
#if defined(OSC_DIAG_CPU_PROFILE)
        if (open) OscProfileOpening(g_browser, traceId);
#endif
        const std::string js = R"OSC((function(rev,action,traceId){
            if((window.__nextOscActionEpoch||0)>rev)return;
            window.__nextOscActionEpoch=rev;
            var tries=0;
            function deliver(){
                if(window.__nextOscActionEpoch!==rev)return;
                var shim=window.__crimsonShim;
                if(shim&&typeof shim.pageAction==="function"){
                    var last=window.__nextOscDeliveredPageAction;
                    if(last&&last.shim===shim&&last.action===action)return;
                    var traceStart=traceId?performance.now():0;
                    if(traceId){
                        console.warn('[osc-js-probe] id='+traceId+' event=delivery_begin');
                        if(typeof PerformanceObserver==='function'){
                            try {
                                var obs=new PerformanceObserver(function(list){
                                    list.getEntries().forEach(function(entry){
                                        console.warn('[osc-js-probe] id='+traceId+' event=longtask duration_ms='+entry.duration.toFixed(2));
                                    });
                                });
                                obs.observe({entryTypes:['longtask']});
                                setTimeout(function(){obs.disconnect();},350);
                            }catch(e){}
                        }
                    }
                    shim.pageAction(action);
                    if(traceId){
                        console.warn('[osc-js-probe] id='+traceId+' event=delivery_end duration_ms='+(performance.now()-traceStart).toFixed(2));
                        if(typeof requestAnimationFrame==='function')requestAnimationFrame(function(){
                            console.warn('[osc-js-probe] id='+traceId+' event=first_raf duration_ms='+(performance.now()-traceStart).toFixed(2));
                        });
                    }
                    window.__nextOscDeliveredPageAction={shim:shim,action:action};
                    return;
                }
                if(++tries<150)setTimeout(deliver,50);
            }
            deliver();
        }))OSC" + std::string("(") + revision + ",'" + pageAction + "'," + std::to_string(traceId) + ");";
        const auto id = OscTransitionTraceEnabled() ?
            g_transition_sample.load(std::memory_order_acquire) : 0;
        if (id) {
            OscTransitionTrace("cef_js_dispatch", id);
            g_transition_paint.store(id, std::memory_order_release);
        }
        frame->ExecuteJavaScript(js, frame->GetURL(), 0);
        Log(std::string("[toggle] page action dispatched: ") + pageAction);
    }
    IMPLEMENT_REFCOUNTING(OscPageActionTask);
};

class InvalidatePageTask : public CefTask {
public:
    explicit InvalidatePageTask(CefRefPtr<CefBrowser> browser)
        : browser_(browser) {}
    void Execute() override {
        if (!g_cfg.windowed && browser_ && browser_->GetHost())
            browser_->GetHost()->Invalidate(PET_VIEW);
    }
private:
    CefRefPtr<CefBrowser> browser_;
    IMPLEMENT_REFCOUNTING(InvalidatePageTask);
};

static void RequestNotifierFrameRefresh() {
    if (!g_cfg.windowed && g_browser &&
        !CefPostTask(TID_UI, new InvalidatePageTask(g_browser))) {
        Log("[adapter-bridge] failed to schedule notifier frame refresh");
    }
}

static void QueueOscPageAction() {
    const auto id = OscTransitionTraceEnabled() ? g_transition_sample.load(std::memory_order_acquire) : 0;
    OscTransitionTrace("cef_queue", id);
    if (!CefPostTask(TID_UI, new OscPageActionTask()))
        Log("[toggle] failed to schedule page-state reconciliation");
}

class OscQueryHandler : public CefMessageRouterBrowserSide::Handler {
public:
    bool OnQuery(CefRefPtr<CefBrowser> browser, CefRefPtr<CefFrame> frame,
        int64_t query_id, const CefString& request, bool persistent,
        CefRefPtr<Callback> callback) override {
        std::string req = request.ToString();
        if(req.find("QUERY_OSC_NATIVE_GALLERY_PLAYER")!=std::string::npos){
            auto data=CefParseJSON(req,JSON_PARSER_RFC);
            if(data&&data->GetType()==VTYPE_DICTIONARY&&data->GetDictionary()->GetString("command")=="QUERY_OSC_NATIVE_GALLERY_PLAYER"){
                const std::string url=frame?frame->GetURL().ToString():"";
                if(!frame||!frame->IsMain()||!browser||!g_browser||browser->GetIdentifier()!=g_browser->GetIdentifier()||
                   (url.rfind("http://127.0.0.1:59014/next-overlay/osc/",0)!=0&&url.rfind("http://localhost:59014/next-overlay/osc/",0)!=0)){
                    callback->Failure(403,"native media requires the owned OSC main frame");return true;
                }
                callback->Success(OscHandleNativeGalleryQuery(data->GetDictionary()));return true;
            }
        }
        HandleOscQuery(req, persistent, [callback](const std::string& r) {
            auto t = new QueryReplyTask();
            t->cb = callback;
            t->msg = r;
            CefPostTask(TID_UI, t);
        }, [callback](const std::string& r) {
            auto t = new QueryFailTask();
            t->cb = callback;
            t->msg = r;
            CefPostTask(TID_UI, t);
        });
        return true;
    }
};

static void FireCloseEvent() {
    if (g_close_event) { SetEvent(g_close_event); }   // ปลุก long-poll /close-event ของ shim
    if (g_close_registered && g_close_callback) {
        g_close_callback->Success("close message");
        g_close_callback = nullptr;
        g_close_registered = false;
    }
}

// ================= หน้าต่าง: อยู่ตลอด แต่ topmost เฉพาะตอน OSC เปิด =================
// หน้า CEF ไม่ถูกทำลายหรือซ่อน; ตอนปิด HWND ถอยหลังหน้าต่างปกติเพื่อให้ input
// ไปถึงโปรเซสอื่นได้จริง (HTTRANSPARENT อย่างเดียวไม่ forward ข้ามเธรด/โปรเซส)
static void EnsureShownOnce() {
    if (!g_hwnd || g_first_composite_seen.exchange(true, std::memory_order_acq_rel)) return;
    Log("[window] first composite — CEF surface is visible");
}

