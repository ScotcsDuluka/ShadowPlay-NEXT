class OscClient : public CefClient,
                  public CefLifeSpanHandler,
                  public CefLoadHandler,
                  public CefRenderHandler,
                  public CefDisplayHandler,
                  public CefRequestHandler,
                  public CefKeyboardHandler,
                  public CefContextMenuHandler {
public:
    CefRefPtr<CefLifeSpanHandler> GetLifeSpanHandler() override { return this; }
    CefRefPtr<CefLoadHandler> GetLoadHandler() override { return this; }
    CefRefPtr<CefRenderHandler> GetRenderHandler() override { return this; }
    CefRefPtr<CefDisplayHandler> GetDisplayHandler() override { return this; }
    CefRefPtr<CefRequestHandler> GetRequestHandler() override { return this; }
    CefRefPtr<CefKeyboardHandler> GetKeyboardHandler() override { return this; }
    CefRefPtr<CefContextMenuHandler> GetContextMenuHandler() override { return this; }

    // An overlay is application UI, not a browser. Leave DOM right-click
    // input untouched, but never display Chromium's default context menu.
    void OnBeforeContextMenu(CefRefPtr<CefBrowser>, CefRefPtr<CefFrame>,
        CefRefPtr<CefContextMenuParams>, CefRefPtr<CefMenuModel> model) override {
        if (model) model->Clear();
    }

    bool OnPreKeyEvent(CefRefPtr<CefBrowser> browser, const CefKeyEvent& event,
        CefEventHandle, bool* is_keyboard_shortcut) override {
        if (!browser || !g_browser ||
            browser->GetIdentifier() != g_browser->GetIdentifier() ||
            event.type != KEYEVENT_RAWKEYDOWN) return false;
        if (event.windows_key_code != 'I' ||
            (event.modifiers & EVENTFLAG_CONTROL_DOWN) == 0 ||
            (event.modifiers & EVENTFLAG_SHIFT_DOWN) == 0) return false;
        if (is_keyboard_shortcut) *is_keyboard_shortcut = true;
        CefPostTask(TID_UI, new OpenDevToolsTask(browser));
        return true;
    }

    void OnAddressChange(CefRefPtr<CefBrowser>, CefRefPtr<CefFrame> frame,
        const CefString& url) override {
        if (!frame || !frame->IsMain()) return;
        std::string current_url = url.ToString();
        size_t hash = current_url.find('#');
        if (hash == std::string::npos) {
            Log("[route] " + current_url + " (waiting for hash route; keep current input mode)");
            return;
        }
        const bool clickthrough = current_url.substr(hash) == "#/base";
        if (g_hwnd) PostMessageW(g_hwnd, WM_OSC_ROUTE, clickthrough ? 1 : 0, 0);
        Log("[route] " + current_url + (clickthrough
            ? " (exact #/base = click-through)"
            : " (route != #/base = interactive)"));
    }

    void OnLoadingStateChange(CefRefPtr<CefBrowser> browser, bool isLoading, bool, bool) override {
        if (!isLoading) {
            Log("[cef] frame loaded");
            g_page_loaded_ms = GetTickCount64();
            // ล็อก zoom 100% ทุก load — กัน zoom เก่าที่ Chromium จำใน cache มายุ่ง layout
            ApplyGenuineZoom(true);
            // ★ FPS meter ถาวร (สเปก OWNER 12:5x): นับเฟรมที่แสดงจริง (compositor transform)
            if (g_cfg.show_fps) {
                browser->GetMainFrame()->ExecuteJavaScript(
                    "(function(){if(document.getElementById('nvfps'))return;"
                    "var d=document.createElement('div');d.id='nvfps';"
                    "d.style.cssText='position:fixed;top:0;left:0;width:600px;height:2px;background:#0f0;z-index:999999;will-change:transform;animation:nvfps 1s linear infinite;';"
                    "var st=document.createElement('style');st.textContent='@keyframes nvfps{from{transform:translateX(0)}to{transform:translateX(4000px)}}';"
                    "document.head.appendChild(st);document.body.appendChild(d);"
                    "var lb=document.createElement('div');lb.id='nvfpslb';"
                    "lb.style.cssText='position:fixed;top:0;left:0;z-index:999999;background:#000;color:#0f0;font:bold 30px monospace;padding:4px 12px;';"
                    "document.body.appendChild(lb);"
                    "var last=-1,f=0,t0=performance.now(),tl=t0;"
                    "function smp(){var m=new WebKitCSSMatrix(window.getComputedStyle(d).transform);var x=Math.round(m.m41);"
                    "if(x!==last){f++;last=x;}tl=performance.now();"
                    "if(tl-t0>=1000){lb.textContent='FPS '+Math.round(f*1000/(tl-t0));f=0;t0=tl;}"
                    "requestAnimationFrame(smp);}requestAnimationFrame(smp);})();",
                    browser->GetMainFrame()->GetURL(), 0);
            }
            // Inject CSS mods only when their file version changes.
            {
                browser->GetMainFrame()->ExecuteJavaScript(
                    "(function(){if(window.__nvMods)return;window.__nvMods=1;"
                    "function rt(){var h=(location.hash||'#/base').split('/');"
                    "var r=h[2]||'base';"
                    "if(h[3])r=r==='preferences'?(h[3]==='privacy-control'?'preferences/privacy-control':'preferences-'+h[3]):r+'-'+h[3];"
                    "document.body.setAttribute('data-nv-route', r);}"
                    "rt();addEventListener('hashchange',rt);"
                    "function find(u){var a=document.querySelectorAll('[data-nvmod]');"
                    "for(var i=0;i<a.length;i++)if(a[i].dataset.nvmod===u)return a[i];"
                    "return null;}"
                    "function load(entry){var u='/mods/'+entry.name,old=find(u);"
                    "if(old&&old.dataset.nvversion===entry.version)return;"
                    "if(entry.name.slice(-3)==='.js'){"
                    "var sc=document.createElement('script');sc.src=u+'?v='+encodeURIComponent(entry.version);"
                    "sc.dataset.nvmod=u;sc.dataset.nvversion=entry.version;"
                    "sc.onload=function(){if(old&&old.parentNode)old.parentNode.removeChild(old);};"
                    "sc.onerror=function(){if(sc.parentNode)sc.parentNode.removeChild(sc);};"
                    "document.head.appendChild(sc);return;}"
                    "var link=document.createElement('link');link.rel='stylesheet';"
                    "link.href=u+'?v='+encodeURIComponent(entry.version);"
                    "link.dataset.nvmod=u;link.dataset.nvversion=entry.version;"
                    "link.onload=function(){if(old&&old.parentNode)old.parentNode.removeChild(old);};"
                    "link.onerror=function(){if(link.parentNode)link.parentNode.removeChild(link);};"
                    "document.head.appendChild(link);}"
                    "var busy=false;"
                    "function sync(){if(busy)return;busy=true;"
                    "fetch('/mods/list',{cache:'no-store'})"
                    ".then(function(r){if(!r.ok)throw new Error('mods list '+r.status);return r.json();})"
                    ".then(function(entries){return Promise.all(entries.map(function(item){"
                    "if(typeof item!=='string')return item;"
                    "return fetch('/mods/'+item+'?__nvcheck='+Date.now(),{cache:'no-store'})"
                    ".then(function(r){if(!r.ok)throw new Error('mod '+item+' '+r.status);return r.text();})"
                    ".then(function(text){var h=2166136261;for(var i=0;i<text.length;i++)"
                    "h=Math.imul(h^text.charCodeAt(i),16777619);"
                    "return{name:item,version:'legacy-'+(h>>>0).toString(16)};});"
                    "}));}).then(function(entries){var keep={};"
                    "entries.forEach(function(e){"
                    "if(!e||typeof e.name!=='string'||typeof e.version!=='string')return;"
                    "var u='/mods/'+e.name;keep[u]=1;var old=find(u);"
                    "if(!old||old.dataset.nvversion!==e.version)load(e);});"
                    "document.querySelectorAll('[data-nvmod]').forEach(function(m){"
                    "if(!keep[m.dataset.nvmod]&&m.parentNode)m.parentNode.removeChild(m);});})"
                    ".catch(function(e){console.warn('[osc-mods] sync failed',e);})"
                    ".then(function(){busy=false;});}"
                    "sync();setInterval(sync,2000);"
                    "})();",
                    browser->GetMainFrame()->GetURL(), 0);
            }
            // A completed navigation must reconcile the latest authoritative state.
            // Never replay the pre-browser closed intent after a newer external open.
            QueueOscPageAction();
            // NEXT Helper serves the Overlay page on :59014 and injects the
            // independent Crimson adapter before the app scripts.
        }
    }
    void OnLoadEnd(CefRefPtr<CefBrowser> browser, CefRefPtr<CefFrame> frame, int) override {
        if (frame && frame->IsMain()) {
#if defined(OSC_DIAG_CPU_PROFILE)
            if (frame->GetURL().ToString().find("/next-overlay/osc/index.html") != std::string::npos)
                OscStartRendererProfileOnce(browser);
#endif
            frame->ExecuteJavaScript(
                "setTimeout(function(){console.warn('[NEXT boot] shim='+!!window.__crimsonShim+"
                "' elements='+document.querySelectorAll('*').length+' buttons='+document.querySelectorAll('button').length);},4000);",
                frame->GetURL(), 0);
            unsigned attempts = g_page_retry_attempts.exchange(0);
            if (attempts > 0)
                Log("[load] OSC page recovered after " + std::to_string(attempts) + " retries");
            frame->ExecuteJavaScript(
                "(function(){"
                "if(window.__nvOscKeyboardCaptureInstalled)return;"
                "window.__nvOscKeyboardCaptureInstalled=true;"
                "var last=null;"
                "function sync(target){"
                "var el=arguments.length?target:document.activeElement;"
                "var tag=el&&el.tagName?el.tagName.toUpperCase():'';"
                "var type=el&&el.type?String(el.type).toLowerCase():'text';"
                "var textInput=tag==='TEXTAREA'||tag==='SELECT'||"
                "(tag==='INPUT'&&['button','submit','reset','checkbox','radio','file','color','range','image','hidden'].indexOf(type)<0);"
                "var capture=!!(textInput||(el&&el.isContentEditable));"
                "if(typeof window.cefQuery!=='function'){last=null;return;}"
                "if(capture===last)return;last=capture;"
                "window.cefQuery({"
                "request:JSON.stringify({command:'QUERY_OSC_SET_KEYBOARD_CAPTURE',capture:capture}),"
                "onFailure:function(code,message){last=null;console.warn('[osc] keyboard capture query failed',code,message);}});"
                "}"
                "document.addEventListener('focusin',function(e){sync(e.target);},true);"
                "document.addEventListener('focusout',function(){setTimeout(function(){sync(document.activeElement);},0);},true);"
                "document.addEventListener('click',function(){sync();},true);"
                "window.addEventListener('blur',function(){sync(null);});"
                "window.addEventListener('focus',function(){sync();});"
                "sync();"
                "})();",
                frame->GetURL(), 0);
        }
    }
    void OnLoadError(CefRefPtr<CefBrowser>, CefRefPtr<CefFrame> frame, ErrorCode code,
        const CefString& text, const CefString& url) override {
        std::string failed_url = url.ToString();
        Log("[loaderror] code=" + std::to_string((int)code) + " " + text.ToString() + " " + failed_url);
        if (!frame || !frame->IsMain() || failed_url != g_page_url) return;

        unsigned attempt = ++g_page_retry_attempts;
        int delay_ms = attempt >= 4 ? 5000 : (1000 << (attempt - 1));
        if (!CefPostDelayedTask(TID_UI,
            new RetryPageLoadTask(frame->GetBrowser(), g_page_url, attempt), delay_ms)) {
            Log("[load] failed to schedule OSC page retry");
            return;
        }
        Log("[load] OSC page retry scheduled in " + std::to_string(delay_ms) +
            "ms (attempt " + std::to_string(attempt) + ")");
    }
    // CEF 128: ทุกคำขอของหน้าผ่านตัวกรอง loopback (ดู LoopbackOnlyRequestHandler)
    CefRefPtr<CefResourceRequestHandler> GetResourceRequestHandler(CefRefPtr<CefBrowser>, CefRefPtr<CefFrame>,
        CefRefPtr<CefRequest> request, bool, bool, const CefString&, bool&) override {
        if (OscUrlAllowed(request->GetURL())) return nullptr;
        return new LoopbackOnlyRequestHandler();
    }
    // CEF 128: เพิ่ม error_code / error_string
    void OnRenderProcessTerminated(CefRefPtr<CefBrowser> browser, CefRequestHandler::TerminationStatus status,
        int error_code, const CefString& error_string) override {
        Log("[renderer] TERMINATED status=" + std::to_string((int)status) +
            " error=" + std::to_string(error_code) + " " + error_string.ToString() +
            " → LoadURL page");
        // ★ state machine: renderer ตาย = หน้าไม่มีทางส่ง WIN_CLOSE เอง → บังคับปิด
        //   (กันค้าง "เปิดล่องหน": กินคลิก/โฟกัสทั้งจอทั้งที่จอไม่มีอะไร)
        {
            std::lock_guard<std::mutex> lock(g_ui_rects_mutex);
            g_ui_rects.clear();
        }
        ClearNotifierRects();
        SetOsdVisibility(false);
        // [P1#1 Copilot] ส่ง intent — UI thread เป็นผู้เขียนสถานะ
        if (g_hwnd) PostMessageW(g_hwnd, WM_OSC_VIS, 0, 0);
        // renderer ตัวใหม่เกิดแต่ไม่โหลดซ้ำเอง — ReloadIgnoreCache ตอนยังไม่มี navigation
        // ที่ commit แล้วจะตก about:blank (เหตุการณ์ 05:31:40) → นำทางกลับ URL หน้าจริงเสมอ
        browser->GetMainFrame()->LoadURL(g_page_url);
    }
    void OnAfterCreated(CefRefPtr<CefBrowser> browser) override {
        g_browser = browser;
        Log("[browser] OnAfterCreated (renderer on the way)");
    }
    bool OnConsoleMessage(CefRefPtr<CefBrowser>, cef_log_severity_t level, const CefString& message,
        const CefString& source, int line) override {
        if (OscTransitionTraceEnabled() && message.ToString().find("[osc-js-probe]") == 0)
            Log(message.ToString() + " qpc_us=" + std::to_string(OscPerfNowUs()));
        else if (level >= LOGSEVERITY_WARNING)
            Log("[page] " + message.ToString() + " @" + source.ToString() + ":" + std::to_string(line));
        return false;
    }

    // ---- OSR ----
    void GetViewRect(CefRefPtr<CefBrowser>, CefRect& rect) override {
        static bool once = true;
        if (once) { once = false; Log("[osr] GetViewRect called"); }
        rect = CefRect(0, 0, g_view_w, g_view_h);
    }
    // ★ DSF ของแท้: rasterize ที่ device_scale_factor = fit
    //   view (CSS 1920×1200) × dsf (0.875) = buffer 1680×1050 = ขนาดจอเป๊ะ
    bool GetScreenInfo(CefRefPtr<CefBrowser>, CefScreenInfo& screen_info) override {
        screen_info.device_scale_factor = g_render_dsf;
        screen_info.rect = CefRect(0, 0, g_view_w, g_view_h);
        screen_info.available_rect = screen_info.rect;
        return true;
    }
    void OnPaint(CefRefPtr<CefBrowser>, PaintElementType type, const RectList& dirtyRects,
        const void* buffer, int width, int height) override {
        static int n = 0;
        if (n < 3) Log("[paint] type=" + std::to_string((int)type) + " " + std::to_string(width) + "x" + std::to_string(height));
        n++;
        if (type != PET_VIEW) return;
        g_last_cef_cpu_paint_tick.store(GetTickCount64(), std::memory_order_relaxed);
        static bool first = true;
        if (first) { first = false; Log("[paint] first VIEW frame " + std::to_string(width) + "x" + std::to_string(height)); }
        // fps meter: นับเฟรมเป็นหน้าต่าง 2 วิ (เงียบเมื่อหน้านิ่ง = ปกติของ OSR)
        {
            static int cnt = 0;
            static ULONGLONG t0 = 0;
            ULONGLONG now = GetTickCount64();
            if (!t0) t0 = now;
            cnt++;
            if (now - t0 >= 2000) {
                Log("[fps] " + std::to_string(cnt * 1000 / (int)(now - t0)) + " fps (cpu path)");
                cnt = 0; t0 = now;
            }
        }
        // แบบของแท้: composite ทุกเฟรมเสมอ — หน้าเพจวาดโปร่งใสเองเมื่อปิด OSC
        CompositeFrame(buffer, width, height, dirtyRects);
    }
    // ★ GPU path ของแท้: shared texture บน D3D11 — ไม่มีพิกเซลผ่าน CPU เลย
    //   (CEF 128: รับ CefAcceleratedPaintInfo = handle + plane id; ขนาดเฟรมคิดจาก view × dsf เหมือนเดิม)
    void OnAcceleratedPaint(CefRefPtr<CefBrowser>, PaintElementType type,
        const RectList& dirtyRects,
        const CefAcceleratedPaintInfo& info) override {
        void* shared_handle = info.shared_texture_handle;
        if (type != PET_VIEW) return;
        if (OscTransitionTraceEnabled()) {
            const auto id = g_transition_paint.exchange(0, std::memory_order_acq_rel);
            if (id) {
                OscTransitionTrace("next_gpu_paint", id);
                g_transition_present.store(id, std::memory_order_release);
            }
        }
        const auto perfCallbackStartUs = OscPerfNowUs();
        g_osc_perf.viewCallbacks.fetch_add(1, std::memory_order_relaxed);
        if (dirtyRects.empty())
            g_osc_perf.emptyDirtyRects.fetch_add(1, std::memory_order_relaxed);
        const bool hookMode = g_game_focused.load(std::memory_order_acquire);
        const bool adapterOverlayVisible = OscFramePublisherOverlayVisible();
        const bool renderDemand = adapterOverlayVisible ||
            g_ui_open_snapshot.load(std::memory_order_acquire) ||
            OscPassiveVisualDemand();
        const ULONGLONG now = GetTickCount64();
        bool forceFullReadback = false;
        if (hookMode && adapterOverlayVisible) {
            std::lock_guard<std::mutex> lock(osc::d3d11_frame_publisher::Mutex());
            forceFullReadback = osc::d3d11_frame_publisher::ForceFullReadbackLocked();
        }
        // CEF 73 can deliver compositor-driven frames (impl-side CSS
        // opacity/transform animation) with EMPTY dirty rects. The shared
        // texture may contain a new visual frame even though no rect is dirty.
        // Desktop UI also needs compositor-driven empty-dirty frames; otherwise
        // animations can stall until the next ordinary dirty paint. Only do a
        // full-surface composite while the desktop or hook overlay is visible.
        const bool needFullFrame = renderDemand &&
            (forceFullReadback || dirtyRects.empty());
        // OSR cannot infer invisibility from a native panel state. A compositor
        // frame may contain an indicator even with no reported dirty rect.
        if (g_cfg.windowed && dirtyRects.empty() && !needFullFrame) {
            if (osc::next_frame_publisher::OwnedLaneActive())
                osc::next_frame_publisher::PublishOwnedLaneIfActive(nullptr, false);
            g_osc_perf.skippedEmptyRects.fetch_add(1, std::memory_order_relaxed);
            OscPerfFinishCallback(perfCallbackStartUs);
            return;
        }
        // CEF already owns the OSR frame budget. Never discard a shared-texture
        // callback by wall-clock interval: small scheduling jitter otherwise
        // halves the cadence, and dropping incremental dirty rects loses updates.
        // The desktop Present worker coalesces pending frames without dropping
        // the texture copies that keep our composited surface current.
        g_osc_perf.processedPaints.fetch_add(1, std::memory_order_relaxed);
        // เฟรม GPU วิ่งปกติ → กลับเป็น GPU_SHARED (รายงานเฉพาะตอนเปลี่ยนจริง)
        if (g_render_state.load(std::memory_order_relaxed) != OscRmGpuShared)
            SetRenderState(OscRmGpuShared, "accelerated paint frame processed");
        // [FIX-B] always-on production counters (1 Hz) to prove the overlay
        // frame rate from real logs: empty = impl-anim frames rescued.
        {
            static ULONGLONG fpsDiagT0 = 0;
            static int fpsDiagTotal = 0, fpsDiagEmpty = 0, fpsDiagDirty = 0;
            if (!fpsDiagT0) fpsDiagT0 = now;
            fpsDiagTotal++;
            if (dirtyRects.empty()) fpsDiagEmpty++; else fpsDiagDirty++;
            if (now - fpsDiagT0 >= 1000) {
                char fpsDiag[160];
                sprintf_s(fpsDiag, sizeof(fpsDiag),
                    "[fpsdiag] paints/s total=%d empty-rescued=%d dirty=%d",
                    fpsDiagTotal, fpsDiagEmpty, fpsDiagDirty);
                Log(fpsDiag);
                fpsDiagT0 = now;
                fpsDiagTotal = 0; fpsDiagEmpty = 0; fpsDiagDirty = 0;
            }
        }
        int frameW = (int)lround((double)g_view_w * g_render_dsf);
        int frameH = (int)lround((double)g_view_h * g_render_dsf);
        if (!g_cfg.windowed)
            UpdateDisplayGeometry(frameW, frameH);
        RectList effectiveDirtyRects = dirtyRects;
        if (effectiveDirtyRects.empty())
            effectiveDirtyRects.emplace_back(0, 0, frameW, frameH);
        static int calls = 0;
        if (calls++ < 3) Log("[gpu] OnAcceleratedPaint #" + std::to_string(calls) +
            " handle=0x" + std::to_string((unsigned long long)(uintptr_t)shared_handle));
        static int cnt = 0;
        static ULONGLONG t0 = 0;
        if (!t0) t0 = now;
        cnt++;
        if (now - t0 >= 2000) {
            Log("[cef-frame] callback rate " + std::to_string(cnt * 1000 / (int)(now - t0)) + " fps (GPU path; not display FPS)");
            cnt = 0; t0 = now;
        }
        // ★ buffer ของ accelerated frame = view(css) × dsf — ต้องแมตช์ texture จริงเป๊ะ
        //   (GpuComposite ตรวจขนาดเข้มงวด: ผิด = "shared texture size mismatch" ทิ้งเฟรม)
        //   จอ 1680×1050: view 1920×1200 × dsf 0.875 = 1680×1050 = ขนาดจอ (วิธี Chrome)
        // Import and copy CEF pool textures inside the callback;
        // Desktop and Hook consume only Host-owned textures; raw handles never escape.
        {
            const auto lockStartUs = OscPerfNowUs();
            std::lock_guard<std::mutex> lock(osc::d3d11_frame_publisher::Mutex());
            LogSlowGpuStage("publisher-lock", lockStartUs);
            const auto compositeStartUs = OscPerfNowUs();
            const auto compositeResult = g_cfg.windowed
                ? GpuAcquireNativeSharedTexture(
                    (uint64_t)(uintptr_t)shared_handle, frameW, frameH)
                : GpuComposite((uint64_t)(uintptr_t)shared_handle,
                    frameW, frameH, effectiveDirtyRects);
            OscPerfRecordComposite(OscPerfNowUs() - compositeStartUs);
            if (g_cfg.windowed && compositeResult != OscPresentResult::Failed) {
                UpdateDisplayGeometry(frameW, frameH);
                if (dirtyRects.empty()) {
                    effectiveDirtyRects.clear();
                    effectiveDirtyRects.emplace_back(0, 0, frameW, frameH);
                }
            }
            // New NEXT lane uses only the durable Host-owned texture. It is
            // inactive unless an explicit cooperative session has started;
            // desktop mode and legacy Hook scheduling remain unchanged.
#if defined(OSC_NEXT_HOST_PROOF)
            next_host_proof::Observe(g_gpu_dev,g_shared_tex,compositeResult != OscPresentResult::Failed && renderDemand);
#endif
#if defined(OSC_NEXT_VISUAL_HOST_PROOF)
            next_visual_host_proof::Observe(g_gpu_dev,g_shared_tex,compositeResult != OscPresentResult::Failed && renderDemand);
#endif
#if defined(OSC_NEXT_VISUAL_SL_TEST)
            next_visual_sl_test::Observe(g_gpu_dev,g_shared_tex,compositeResult != OscPresentResult::Failed && renderDemand);
#endif
            if (osc::next_frame_publisher::OwnedLaneActive()) {
                const bool usable = compositeResult != OscPresentResult::Failed &&
                    renderDemand && g_shared_tex != nullptr;
                osc::next_frame_publisher::PublishOwnedLaneIfActive(
                    usable ? g_shared_tex : nullptr, usable);
            }
            if (hookMode && adapterOverlayVisible) {
                // Only actual CEF accelerated-view callbacks advance source
                // serial. Idle timers, focus metadata and retry readbacks do not.
                if (compositeResult != OscPresentResult::Failed)
                    osc::d3d11_frame_publisher::MarkCefContentUpdatedLocked();
                // The source here is now Host-owned; copy GPU pixels into
                // one of two Host-owned textures BEFORE returning to CEF.
                // Never queue a raw CEF pool texture or handle.
                if (compositeResult != OscPresentResult::Failed)
                    osc::d3d11_frame_publisher::QueueD3D9ExGpuFrameLocked(
                        g_shared_tex);
                if (compositeResult != OscPresentResult::Failed) {
                    const auto publishStartUs = OscPerfNowUs();
                    osc::d3d11_frame_publisher::PublishFrameLocked(
                        g_shared_tex, effectiveDirtyRects);
                    OscPerfRecordPublish(OscPerfNowUs() - publishStartUs);
                } else {
                    // Do not publish a previous CEF surface as a new frame
                    // after an unsuccessful accelerated-paint open.
                    osc::d3d11_frame_publisher::SetForceFullReadbackLocked(true);
                }
            } else if (hookMode) {
                osc::d3d11_frame_publisher::SetForceFullReadbackLocked(true);
            }
        }
        if (g_gpu_frame.load()) EnsureShownOnce();
        OscPerfFinishCallback(perfCallbackStartUs);
    }
    bool GetScreenPoint(CefRefPtr<CefBrowser>, int viewX, int viewY, int& screenX, int& screenY) override {
        // view → จอ (ผ่าผ่านตำแหน่ง/ขนาดภาพบนจอ)
        const int displayWidth = g_disp_w.load(std::memory_order_acquire);
        const int displayHeight = g_disp_h.load(std::memory_order_acquire);
        if (displayWidth > 0 && displayHeight > 0) {
            screenX = g_dst_x.load(std::memory_order_relaxed) +
                (int)((LONGLONG)viewX * displayWidth / g_view_w);
            screenY = g_dst_y.load(std::memory_order_relaxed) +
                (int)((LONGLONG)viewY * displayHeight / g_view_h);
        } else {
            screenX = viewX; screenY = viewY;
        }
        RECT dx9Client{};
        if (OscDx9WindowedGpuRect(dx9Client)) {
            screenX+=dx9Client.left;
            screenY+=dx9Client.top;
        }
        return true;
    }
    // cursor เป็นของ DisplayHandler (คืน true = เราจัดการเอง)
    // CEF 128: คืน true = host จัดการเองทั้งหมด, false = ให้ CEF ตั้ง cursor ของ window ต่อ (ปลอดภัยใน OSR)
    bool OnCursorChange(CefRefPtr<CefBrowser>, CefCursorHandle cursor,
        cef_cursor_type_t type, const CefCursorInfo&) override {
        const bool hideCursor = type == CT_NONE;
        HCURSOR next = hideCursor ? nullptr :
            (cursor ? static_cast<HCURSOR>(cursor) : OscFallbackCursor(type));
        g_cef_cursor.store(next, std::memory_order_release);
        g_cef_cursor_hidden.store(hideCursor, std::memory_order_release);
        if (g_hwnd)
            PostMessageW(g_hwnd, WM_OSC_CURSOR_REFRESH, 0, 0);
        // The host applies the cursor from WM_SETCURSOR on the HWND thread.
        return true;
    }

    // CEF 128: CefClient::OnProcessMessageReceived มีพารามิเตอร์ frame
    bool OnProcessMessageReceived(CefRefPtr<CefBrowser> browser, CefRefPtr<CefFrame> frame,
        CefProcessId source_process, CefRefPtr<CefProcessMessage> message) override {
        return router_->OnProcessMessageReceived(browser, frame, source_process, message);
    }

    static void CreateRouter() {
        CefMessageRouterConfig cfg;
        cfg.js_query_function = "__nativecefQuery";
        cfg.js_cancel_function = "__nativecefQueryCancel";
        router_ = CefMessageRouterBrowserSide::Create(cfg);
        router_->AddHandler(new OscQueryHandler(), false);
    }
    static CefRefPtr<CefMessageRouterBrowserSide> router_;
    IMPLEMENT_REFCOUNTING(OscClient);
};

static void CreateBrowserNow();   // นิยามด้านล่าง (หลัง class OscClient)

class CreateBrowserTask : public CefTask {
public:
    void Execute() override { CreateBrowserNow(); }
    IMPLEMENT_REFCOUNTING(CreateBrowserTask);
};

static void CreateBrowserNow() {
    // Keep the CEF shared-texture raster stable when the desktop monitor changes.
    int w = GetSystemMetrics(SM_CXSCREEN), h = GetSystemMetrics(SM_CYSCREEN);
    CefWindowInfo wi;
    char ow[4] = { 0 };
    if (g_cfg.windowed) {
        // ★ สเปก OWNER: CEF จัดการ render เอง (windowed child = GPU native 60fps)
        //   หน้าต่าง host คงขนาดเต็มจอตลอด — OSC เปลี่ยนเฉพาะ input/focus
        wi.SetAsChild(g_hwnd, CefRect(0, 0, w, h));
        Log("[cfg] windowed GPU render (CEF native)");
    } else {
        wi.SetAsWindowless(g_hwnd);
    }
    char nsh[4] = { 0 };
    DWORD nshlen = GetEnvironmentVariableA("OSC_NOSHARED", nsh, 4);
    const bool envNoShared = (nshlen > 0 && nsh[0] == '1');
    // สเปก 2 โหมด (GPU เป็นหลัก): renderMode ใน OSC.json = auto|gpu|cpu
    //  cpu → ปิด shared texture ขึ้น CPU path ทั้งที่ GPU พร้อม (ทดสอบ/เครื่องปัญหา)
    //  gpu → ยึด GPU แม้ gpu-off.flag เก่าจากรอบก่อน (watchdog ไม่รีสตาร์ทวนลูป)
    if (g_cfg.render_mode == 2 || g_cfg.ui_renderer == osc::RendererChoice::Cpu) g_gpu_shared = false;
    else if ((g_cfg.render_mode == 1 || g_cfg.ui_renderer == osc::RendererChoice::Gpu) && !g_gpu_shared) {
        g_gpu_shared = true;
        Log("[mode] renderMode=gpu overrides gpu-off.flag (old fallback)");
    }
    if (!g_cfg.windowed && g_gpu_ok && g_gpu_shared && !g_visibility_probe_ready) {
        g_gpu_shared = false;
        Log("[cfg] shared texture disabled because alpha probe is unavailable");
    }
    const bool nativeTextureCapture = g_cfg.windowed &&
        g_gpu_capture_device_ready && g_gpu_shared && !envNoShared;
    wi.shared_texture_enabled = g_cfg.windowed
        ? (nativeTextureCapture ? 1 : 0)
        : ((g_gpu_ok && g_gpu_shared && !envNoShared) ? 1 : 0);
    Log("[cfg] shared_texture_enabled=" + std::to_string(wi.shared_texture_enabled) +
        " gpu_ok=" + std::to_string(g_gpu_ok) +
        " native_capture_device=" + std::to_string(g_gpu_capture_device_ready) +
        " gpu_shared=" + std::to_string(g_gpu_shared) +
        " OSC_NOSHARED=" + std::string(nshlen > 0 ? nsh : "<unset>"));
    // รายงานโหมดตอนบูต (4.3) — state นี้คือโหมดที่ใช้จริง
    if (g_cfg.windowed) {
        if (nativeTextureCapture)
            SetRenderState(OscRmGpuShared, "Native FrameSink capture ready");
        else
            SetRenderState(g_gpu_capture_device_ready ? OscRmGpuUpload : OscRmCpuGdi,
                !g_gpu_capture_device_ready ? "native capture device unavailable" :
                g_cfg.render_mode == 2 ? "renderMode=cpu" :
                envNoShared ? "OSC_NOSHARED=1" : "gpu-off.flag present");
    } else if (!g_gpu_ok) {
        SetRenderState(OscRmCpuGdi, "gpu device unavailable at boot");
    } else if (!wi.shared_texture_enabled) {
        SetRenderState(OscRmGpuUpload,
            g_cfg.render_mode == 2 ? "renderMode=cpu" :
            envNoShared ? "OSC_NOSHARED=1" : "gpu-off.flag present");
    } else {
        SetRenderState(OscRmGpuShared, "default (GPU primary)");
    }
    LogRenderMode("BOOT",
        std::string("cfg=") +
        (g_cfg.render_mode == 1 ? "gpu" : g_cfg.render_mode == 2 ? "cpu" : "auto") +
        " gpu_ok=" + std::to_string(g_gpu_ok ? 1 : 0) +
        " sharedTexture=" + std::to_string(wi.shared_texture_enabled));
    CefBrowserSettings bs;
    bs.background_color = CefColorSetARGB(0, 0, 0, 0);
    const bool hookActiveAtBoot=g_game_focused.load(std::memory_order_acquire)||osc::next_frame_publisher::OwnedLaneActive();
    bs.windowless_frame_rate = g_cfg.windowed
        ? (hookActiveAtBoot
            ? OscHookCefFps(wi.shared_texture_enabled) : 0)
        : (hookActiveAtBoot
            ? OscHookCefFps(wi.shared_texture_enabled)
            : osc::CefDesktopFps(OscEffectiveDesktopFps(), wi.shared_texture_enabled));
    Log("[cfg] Desktop frame preference=" + std::to_string(g_cfg.max_fps) +
        " fps; CEF requested=" + std::to_string(bs.windowless_frame_rate) +
        "; shared_texture=" + std::to_string(wi.shared_texture_enabled) + "; monitorHz=" + std::to_string(g_desktop_monitor_refresh.load(std::memory_order_acquire)));
    // CEF 73 passes external_begin_frame_enabled as force_software_compositor
    // to ui::Compositor. Keep its internal scheduler so shared-texture OSR stays on GPU.
    wi.external_begin_frame_enabled = false;
    // NEXT Overlay UI uses Helper :59014, which serves local assets and forwards
    // supported routes to the independent Backend :59015.
    g_page_url = "http://localhost:59014/next-overlay/osc/index.html";
    TouchFlag(L"boot-pending.flag");   // ค้าง = พังตรงนี้ → บูตหน้า sw mode
    auto created = CefBrowserHost::CreateBrowserSync(wi, new OscClient(),
        g_page_url, bs, nullptr, nullptr);
    if (created) {
        ClearFlag(L"boot-pending.flag");
        const bool contentVisible =
            g_ui_open_snapshot.load(std::memory_order_acquire) ||
            OscPassiveVisualDemand();
        if (!g_cfg.windowed) {
            // Keep OSR damage callbacks alive even while the desktop HWND is hidden.
            // The alpha detector alone decides whether to show that HWND.
            created->GetHost()->WasHidden(false);
            created->GetHost()->Invalidate(PET_VIEW);
        }
    }
    Log("=== NEXT OSC boot (OSR โปร่งใสค้างบนจอ, CEF 73 = engine เดียวกับ Share.exe) === CreateBrowserSync=" +
        std::string(created ? "OK" : "NULL"));
    Log("[cfg] renderScale=" + std::to_string(g_cfg.render_scale) +
        " view=" + std::to_string(g_view_w) + "x" + std::to_string(g_view_h));
}

CefRefPtr<CefMessageRouterBrowserSide> OscClient::router_ = nullptr;

// ================= input forwarding (หน้าที่ของ offscreen_window แท้) =================
static int last_click_x = 0, last_click_y = 0;
static bool g_ime_result_committed = false;

