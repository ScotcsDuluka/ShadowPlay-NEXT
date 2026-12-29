static void BindDcompTarget() {
    // ★ [P1#2 Copilot] target ต้องมีเจ้าของตลอดอายุที่แสดงผล — เก็บใน g_dcomp_target
    //   (เดิม Release หลัง Commit = อ้างอิงค้าง และเรียกซ้ำจะ CreateTargetForHwnd FAILED)
    if (g_dcomp_bound || !g_dcomp_dev || !g_dxgi_dev2 || !g_hwnd) return;
    IDCompositionTarget* target = nullptr;
    IDCompositionVisual* vis = nullptr;
    if (FAILED(g_dcomp_dev->CreateTargetForHwnd(g_hwnd, TRUE, &target))) { Log("[gpu] BindDcompTarget: target FAILED"); return; }
    if (FAILED(g_dcomp_dev->CreateVisual(&vis))) { target->Release(); Log("[gpu] BindDcompTarget: visual FAILED"); return; }
    if (FAILED(vis->SetContent(g_gpu_swap))) { vis->Release(); target->Release(); Log("[gpu] BindDcompTarget: SetContent FAILED"); return; }
    if (FAILED(target->SetRoot(vis))) { vis->Release(); target->Release(); Log("[gpu] BindDcompTarget: SetRoot FAILED"); return; }
    if (FAILED(g_dcomp_dev->Commit())) { vis->Release(); target->Release(); Log("[gpu] BindDcompTarget: Commit FAILED"); return; }
    g_dcomp_visual = vis;
    g_dcomp_target = target;          // เจ้าของตลอดอายุ — teardown จริงค่อยปล่อย
    g_dcomp_bound = true;
    Log("[gpu] dcomp target BOUND after show");
}

static LRESULT CALLBACK WndProc(HWND h, UINT msg, WPARAM w, LPARAM l) {
    if (msg == WM_OSC_GPU_FRAME_READY) {
        if (g_gpu_frame.load(std::memory_order_acquire)) EnsureShownOnce();
        g_first_composite_message_queued.store(false, std::memory_order_release);
        return 0;
    }
    if (msg == WM_OSC_VISIBILITY_WORK) {
        if (g_visibility_work_needed.load(std::memory_order_acquire))
            SetTimer(h,kSurfaceVisibilityTimerId,osc::kOpeningVisibilityIntervalMs,nullptr);
        return 0;
    }
    if (msg == WM_OSC_PRESENTATION_SYNC) {
        OscSyncOpeningVisibilityTimer(h);
        ApplyPresentationVisibility();
        return 0;
    }
    if (msg == WM_OSC_SERVICE_GATE) {
        const bool enabled=g_remote_overlay_enabled.load(std::memory_order_acquire);
        if(!enabled){
            g_pending_interactive_activation.store(false,std::memory_order_release);
            g_overlay_keyboard_capture.store(false,std::memory_order_release);
            g_panel_input.store(false,std::memory_order_release);
#ifdef SHADOWPLAY_CBT1
            g_specialist_panel_ack.store(false);g_backend_panel_requested.store(false);
#endif
            KillTimer(h,2);g_osc_activation_attempts=0;
            if(g_browser)g_browser->GetHost()->SetFocus(false);
            if(g_ui_open)PostMessageW(h,WM_OSC_VIS,0,2);
            if(kHookModeEnabled){std::lock_guard<std::mutex> lock(osc::d3d11_frame_publisher::Mutex());osc::d3d11_frame_publisher::PublishMetadataLocked(true);}
        }
        ApplyOpenShareInputMode();
        ApplyPresentationVisibility();
        Log(enabled?"[service] Overlay enabled":"[service] Overlay disabled; Host retained");
        return 0;
    }
    if (msg == WM_OSC_FOCUS_MODE) {
        const bool hookMode = kHookModeEnabled && w != FALSE;
        g_game_focused.store(hookMode, std::memory_order_release);
        // The user's Desktop cap must not throttle the Hook's CEF source.
        CefPostTask(TID_UI, new OscApplyCefFpsTask());
        {
            std::lock_guard<std::mutex> lock(osc::d3d11_frame_publisher::Mutex());
            // Mode changes must wait for a fresh desktop paint, not an old ownRT.
            OscResetDesktopQueueLocked();
        }
        g_overlay_keyboard_capture.store(false, std::memory_order_release);
        ApplyOpenShareInputMode();
        ApplyGenuineZoom();   // โหมดเปลี่ยน (desktop↔hook) → สูตร zoom เปลี่ยนตาม
        if (hookMode) {
            const bool overlayVisible =
                g_ui_open_snapshot.load(std::memory_order_acquire) ||
                OscPassiveVisualDemand();
            bool retainedFrameQueued = false;
            {
                std::lock_guard<std::mutex> lock(osc::d3d11_frame_publisher::Mutex());
                osc::d3d11_frame_publisher::SetForceFullReadbackLocked(true);
                if (overlayVisible && g_shared_tex) {
                    const std::vector<CefRect> fullFrame{
                        CefRect(0, 0, static_cast<int>(g_shared_desc.Width),
                        static_cast<int>(g_shared_desc.Height)) };
                    osc::d3d11_frame_publisher::PublishFrameLocked(g_shared_tex, fullFrame);
                    retainedFrameQueued = true;
                }
            }
            if (retainedFrameQueued) {
                Log("[adapter-bridge] queued retained CEF frame on game focus");
            } else {
                Log(std::string("[adapter-bridge] no visible page overlay on game focus; menu=") +
                    (g_ui_open_snapshot.load(std::memory_order_acquire) ? "1" : "0") +
                    " passive=" +
                    (OscPassiveVisualDemand()
                        ? "1" : "0"));
            }
        } else {
            // Desktop OSC must never leave an old in-game frame visible.
            // Publish an explicit hidden frame so every consumer drops its cache.
            std::lock_guard<std::mutex> lock(osc::d3d11_frame_publisher::Mutex());
            osc::d3d11_frame_publisher::PublishMetadataLocked(true);
        }
        StartAdapterFrameBurst("OSC focus mode changed", true);
        OscWakeWindowlessBrowser();
        if (hookMode) {
            ShowWindow(h, SW_HIDE);
            if (g_browser) g_browser->GetHost()->SetFocus(false);
        } else {
            PostMessageW(h,WM_OSC_DESKTOP_MONITOR,0,0);
            PostMessageW(h, WM_OSC_PRESENTATION_SYNC, 0, 0);
        }
        Log(std::string("[focus-mode] ") +
            (hookMode ? "hook active; desktop OSC hidden" :
                "desktop OSC active; hook frame publishing paused"));
        return 0;
    }
    if ((msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN) &&
        w == VK_F12 && (l & (1LL << 30)) == 0 && g_browser &&
        IsOverlayInputEnabled()) {
        if (!CefPostTask(TID_UI, new OpenDevToolsTask(g_browser)))
            Log("[devtools] failed to post F12 toggle to CEF UI thread");
        return 0;
    }

    // Desktop input ownership is independent from presentation visibility.
    // Always unwind native/CEF pointer state when the HWND loses capture or focus.
    switch (msg) {
    case WM_CAPTURECHANGED:
        ReleaseDesktopPointerCapture(false);
        break;
    case WM_CANCELMODE:
        ReleaseDesktopPointerCapture(true);
        break;
    case WM_KILLFOCUS: {
        const HWND nextFocus = reinterpret_cast<HWND>(w);
        if (!nextFocus || !IsChild(h, nextFocus)) {
            ReleaseDesktopPointerCapture(true);
            g_overlay_keyboard_capture.store(false, std::memory_order_release);
            if (g_browser)
                g_browser->GetHost()->SetFocus(false);
        }
        break;
    }
    case WM_SETFOCUS:
        if (g_browser && IsOverlayInputEnabled())
            g_browser->GetHost()->SetFocus(true);
        break;
    case WM_ACTIVATEAPP:
        if (!w) {
            ReleaseDesktopPointerCapture(true);
            g_overlay_keyboard_capture.store(false, std::memory_order_release);
            if (g_browser)
                g_browser->GetHost()->SetFocus(false);
        } else if (g_browser && IsOverlayInputEnabled()) {
            g_browser->GetHost()->SetFocus(true);
        }
        break;
    }

    if (msg == WM_IME_STARTCOMPOSITION && g_browser &&
        IsOverlayInputEnabled()) {
        g_ime_result_committed = false;
        return 0;
    }
    if (msg == WM_IME_COMPOSITION && g_browser &&
        IsOverlayInputEnabled()) {
        ForwardImeComposition(h, g_browser->GetHost(), l);
        return 0;
    }
    if (msg == WM_IME_ENDCOMPOSITION && g_browser &&
        IsOverlayInputEnabled()) {
        if (!g_ime_result_committed)
            g_browser->GetHost()->ImeCancelComposition();
        g_ime_result_committed = false;
        return 0;
    }
    if (msg == WM_IME_CHAR && g_browser &&
        IsOverlayInputEnabled()) {
        // GCS_RESULTSTR has already been committed through ImeCommitText.
        return 0;
    }

    if (msg == WM_MOUSELEAVE) {
        g_tracking_mouse_leave = false;
        if (g_browser && IsOverlayInputEnabled()) {
            CefMouseEvent event{};
            event.x = -1;
            event.y = -1;
            g_browser->GetHost()->SendMouseMoveEvent(event, true);
        }
        return 0;
    }

    if (g_browser && IsOverlayInputEnabled()) {
        auto host = g_browser->GetHost();
        switch (msg) {
        case WM_MOUSEMOVE: {
            static bool logged_mouse = false;
            if (!logged_mouse) { logged_mouse = true; Log("[input] first WM_MOUSEMOVE forwarded to CEF"); }
            if (!g_tracking_mouse_leave) {
                TRACKMOUSEEVENT tracking{ sizeof(tracking), TME_LEAVE, h, 0 };
                g_tracking_mouse_leave = TrackMouseEvent(&tracking) != FALSE;
            }
            auto e = MkMouse(l, false, w);
            host->SendMouseMoveEvent(e, false); return 0;
        }
        case WM_LBUTTONDOWN:
        case WM_LBUTTONDBLCLK: {
            static bool logged_click = false;
            if (!logged_click) { logged_click = true; Log("[input] first WM_LBUTTONDOWN forwarded to CEF"); }
            auto e = MkMouse(l, false, w);
            host->SetFocus(true);
            SendDesktopMouseDown(h, host, e, osc::MouseButton::Left,
                msg == WM_LBUTTONDBLCLK ? 2 : 1);
            return 0;
        }
        case WM_LBUTTONUP: {
            auto e = MkMouse(l, false, w);
            SendDesktopMouseUp(h, host, e, osc::MouseButton::Left);
            return 0;
        }
        case WM_RBUTTONDOWN:
        case WM_RBUTTONDBLCLK: {
            auto e = MkMouse(l, false, w);
            SendDesktopMouseDown(h, host, e, osc::MouseButton::Right,
                msg == WM_RBUTTONDBLCLK ? 2 : 1);
            return 0;
        }
        case WM_RBUTTONUP: {
            auto e = MkMouse(l, false, w);
            SendDesktopMouseUp(h, host, e, osc::MouseButton::Right);
            return 0;
        }
        case WM_MBUTTONDOWN:
        case WM_MBUTTONDBLCLK: {
            auto e = MkMouse(l, false, w);
            SendDesktopMouseDown(h, host, e, osc::MouseButton::Middle,
                msg == WM_MBUTTONDBLCLK ? 2 : 1);
            return 0;
        }
        case WM_MBUTTONUP: {
            auto e = MkMouse(l, false, w);
            SendDesktopMouseUp(h, host, e, osc::MouseButton::Middle);
            return 0;
        }
        case WM_MOUSEWHEEL: {
            // Overlay แท้: ปิด Ctrl+ลูกเมาส์ (zoom = ของ host จัดการเองด้วยสูตรแท้ ห้ามใครขยับ)
            if (LOWORD(w) & MK_CONTROL) return 0;
            auto e = MkMouse(l, true, LOWORD(w));
            int d = GET_WHEEL_DELTA_WPARAM(w);
            host->SendMouseWheelEvent(e, 0, d);
            return 0;
        }
        case WM_MOUSEHWHEEL: {
            auto e = MkMouse(l, true, LOWORD(w));
            const int delta = GET_WHEEL_DELTA_WPARAM(w);
            host->SendMouseWheelEvent(e, delta, 0);
            return 0;
        }
        case WM_KEYDOWN: case WM_SYSKEYDOWN: {
            static bool logged_key = false;
            if (!logged_key) { logged_key = true; Log("[input] first WM_KEYDOWN forwarded to CEF"); }
            ForwardKey(msg, w, l); return 0;
        }
        case WM_KEYUP: case WM_SYSKEYUP:
            ForwardKey(msg, w, l); return 0;
        case WM_CHAR:
        case WM_SYSCHAR:
            ForwardKey(msg, w, l); return 0;
        }
    }
    if(msg==WM_OSC_DESKTOP_MONITOR||msg==WM_DISPLAYCHANGE) {
        if(!g_game_focused.load(std::memory_order_acquire)) {
            const int oldHz=g_desktop_monitor_refresh.load(std::memory_order_acquire);OscRefreshDesktopMonitor();const RECT screen=OscRenderScreenRect();if(oldHz!=g_desktop_monitor_refresh.load(std::memory_order_acquire))CefPostTask(TID_UI,new OscApplyCefFpsTask());
            SetWindowPos(h,HWND_TOPMOST,screen.left,screen.top,screen.right-screen.left,screen.bottom-screen.top,SWP_NOACTIVATE);
            if(g_ui_open)SetFullOverlayRegion();
            ApplyGenuineZoom(true);

        }
        return 0;
    }
    switch (msg) {
    case WM_OSC_ROUTE: {
        const bool clickthrough = w != 0;
#ifdef SHADOWPLAY_CBT1
        g_route_clickthrough = clickthrough;
        ApplyOpenShareInputMode();
        return 0;
#endif
        if (!clickthrough) ClearNotifierRects();
        if (g_route_clickthrough != clickthrough) {
            g_route_clickthrough = clickthrough;
            Log(std::string("[route] input mode -> ") +
                (clickthrough ? "click-through (#/base)" : "interactive"));
        }
        // [FIX-ROUTE-SYNC] The page owns its visibility: the genuine UI
        // auto-closes on inactivity (Hook Mode) by navigating back to
        // #/base, and boots by resolving to a real route when it opens.
        // If g_ui_open disagrees with the route, every page boot sees the
        // stale "open" state and re-opens — base <-> main-menu ping-pong
        // with input styles flapping (clicks fall through mid-interaction).
        // Follow the page: #/base closes, a real route opens.
        if (clickthrough && g_ui_open) {
            Log("[route] page navigated to #/base while open -> following close");
            PostMessageW(g_hwnd, WM_OSC_VIS, 0, 0);
            return 0;
        }
        if (!clickthrough && !g_ui_open) {
            Log("[route] page navigated off #/base while closed -> following open");
            PostMessageW(g_hwnd, WM_OSC_VIS, 1, 0);
            return 0;
        }
        ApplyOpenShareInputMode();
        const bool inputClickthrough = IsOverlayInputClickThrough();
        if (g_ui_open && !inputClickthrough &&
            !g_game_focused.load(std::memory_order_acquire)) {
            g_pending_interactive_activation.store(true, std::memory_order_release);
            PostMessageW(g_hwnd, WM_OSC_PRESENTATION_SYNC, 0, 0);
        } else if (inputClickthrough) {
            KillTimer(g_hwnd, 2);
            g_osc_activation_attempts = 0;
        }
        return 0;
    }
    case WM_OSC_PICKER_MODE: {
        if (g_ui_open) return TRUE;
        HWND insert_after = w ? HWND_NOTOPMOST : HWND_TOPMOST;
        return SetWindowPos(g_hwnd, insert_after, 0, 0, 0, 0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE) ? TRUE : FALSE;
    }
#ifdef SHADOWPLAY_CBT1
    case WM_OSC_PANEL_INPUT: {
        if (w && !g_remote_overlay_enabled.load(std::memory_order_acquire)) return 0;
        if (!w && g_specialist_panel_ack.exchange(false,std::memory_order_acq_rel)) {
            g_backend_panel_requested.store(false);
            g_backend_close_requested.store(true);
        }
        if (w && !g_ui_open_snapshot.load(std::memory_order_acquire)) {
            g_specialist_panel_ack.store(true,std::memory_order_release);
            g_backend_panel_requested.store(true);
            return 0;
        }
        if (g_game_focused.load(std::memory_order_acquire)) return 0;
        const bool panel = w != 0 && g_ui_open_snapshot.load(std::memory_order_acquire);
        const bool before = g_panel_input.exchange(panel,std::memory_order_acq_rel);
        if (before == panel) return 0;
        ApplyOpenShareInputMode();
        Log(panel ? "[panel-input] panel acknowledged; interactive" :
                    "[panel-input] panel closed; click-through (toasts independent)");
        if (panel && !IsHookGameForeground()) {
            g_osc_activation_attempts = 10;
            SetTimer(g_hwnd,2,500,nullptr);
            if (SetForegroundWithInput(g_hwnd)) g_osc_activation_attempts = 0;
            if (g_browser) g_browser->GetHost()->SetFocus(true);
        } else if (!panel) {
            g_overlay_keyboard_capture.store(false,std::memory_order_release);
            if (g_browser) g_browser->GetHost()->SetFocus(false);
            // Only an actual panel's transition to non-interactive can
            // reconcile the logical state. Toast-only close must not cancel
            // an incoming menu open that has not yet been acknowledged.
            if (g_ui_open_snapshot.load(std::memory_order_acquire)) g_backend_close_requested.store(true);
        }
        return 0;
    }
#endif
    case WM_OSC_VIS: {
#ifdef SHADOWPLAY_CBT1
        if (l != 2 && l != 3) return 0;
        // A panel may have closed while its asynchronous adoption was in flight.
        if (l==3 && !g_specialist_panel_ack.load(std::memory_order_acquire)) {
            g_backend_close_requested.store(true);
            return 0;
        }
#endif
        // ★ [P1#1 Copilot] UI thread เป็นเจ้าของ g_ui_open ผู้เดียว — HTTP/หน้า/ผู้ตาย
        //   ส่ง "intent" มาเท่านั้น: w=0 close · w=1 open · w=2 toggle
        int intent = (int)w;
        bool was = g_ui_open;
        bool ns = g_remote_overlay_enabled.load(std::memory_order_acquire) && ((intent == 1) ? true : (intent == 0) ? false : !was);
        bool external_request = (l != 0);
        if (ns == was) {
            if (external_request) QueueOscPageAction();
            if (!ns && g_browser &&
                !CefPostTask(TID_UI, new InvalidatePageTask(g_browser)))
                Log("[gpu] failed to schedule CEF repaint after OSC close");
            Log("[state] no-op (already " + std::string(ns ? "OPEN" : "CLOSED") + ") — ข้าม stale intent");
            return 0;
        }
        const auto sampleId = OscTransitionTraceEnabled()
            ? g_transition_sample.fetch_add(1, std::memory_order_acq_rel) + 1 : 0;
        OscTransitionTrace(ns ? "wm_open" : "wm_close", sampleId);
        g_ui_open = ns;
#ifdef SHADOWPLAY_CBT1
        g_page_adopted.store(ns&&l==3,std::memory_order_release);
        if(ns&&l==3) g_panel_input.store(true,std::memory_order_release);
        if(!ns || l!=3) { g_specialist_panel_ack.store(false); g_backend_panel_requested.store(false); }
#endif
        g_ui_open_snapshot.store(ns);
        OscBeginOpeningVisibility(h, OscAnyVisualIntent());
        if (!ns) g_panel_input.store(false,std::memory_order_release);
        // Desktop OSR already receives an explicit repaint on open/close.
        // Reserve the sustained adapter recovery burst for in-game Hook Mode.
        if (g_game_focused.load(std::memory_order_acquire))
            StartAdapterFrameBurst("OSC visibility changed");
        if (!ns)
            g_overlay_keyboard_capture.store(false, std::memory_order_release);
        if (!ns && g_game_focused.load(std::memory_order_acquire))
            osc::d3d11_frame_publisher::PublishMetadata();

        // When the game is already fullscreen and foreground, do not let an
        // opening OSC request steal focus during the stable-gate transition.
        // The normal timer will enter Hook Mode after its 200 ms confirmation.
        const bool fullscreenHookCandidate = ns &&
            !g_game_focused.load(std::memory_order_acquire) &&
            IsHookGameForeground();
        if (fullscreenHookCandidate)
            Log("[focus] preserving fullscreen game foreground while Hook Mode stabilizes");

        if (ns) {
            if (g_browser && !g_cfg.windowed) {
                OscTransitionTrace("wake_begin", sampleId);
                OscWakeWindowlessBrowser();
                OscTransitionTrace("wake_end", sampleId);
                Log("[gpu] OSR CEF view awakened and invalidated on OSC open");
            }
            if (!was) {
                KillTimer(g_hwnd, 3);
                g_prev_fore = GetForegroundWindow();
                if (g_prev_fore == g_hwnd) g_prev_fore = nullptr;
                g_foreground_restore_attempts = 0;
                g_osc_activation_attempts = 0;
            }
            if (IsOverlayInputEnabled() && !SetFullOverlayRegion())
                Log("[window] OSC opened but full hit-test region could not be restored");
            OscTransitionTrace("monitor_refresh_begin", sampleId);
            OscRefreshDesktopMonitor();
            OscTransitionTrace("monitor_refresh_end", sampleId);
            const RECT selectedScreen=OscRenderScreenRect();
            MONITORINFO mi{ sizeof(mi) };mi.rcMonitor=selectedScreen;
            {
                SetWindowPos(g_hwnd, HWND_TOPMOST,
                    mi.rcMonitor.left, mi.rcMonitor.top,
                    mi.rcMonitor.right - mi.rcMonitor.left,
                    mi.rcMonitor.bottom - mi.rcMonitor.top,
                    SWP_NOACTIVATE);
            }

            ApplyOpenShareInputMode();
            if (IsOverlayInputEnabled() &&
                !g_game_focused.load(std::memory_order_acquire) &&
                !fullscreenHookCandidate) {
                g_pending_interactive_activation.store(true, std::memory_order_release);
            } else {
                g_pending_interactive_activation.store(false, std::memory_order_release);
                KillTimer(g_hwnd, 2);
                g_osc_activation_attempts = 0;
            }
            // ★ [P1#2 Copilot] OSR เท่านั้น — windowed ห้ามแตะ DComp · bind ครั้งเดียว
            //   (target เก็บใน g_dcomp_target ตลอดอายุ) — เปิดซ้ำแค่ Commit ให้ DWM รับซ้ำ
            if (g_clickthrough_hwnd && !g_cfg.windowed)
                OscInvalidateWindowlessBrowser();
        } else {
            ApplyOpenShareInputMode();
            g_osc_activation_attempts = 0;
            // Close CEF focus first, then return activation to the window captured at open.
            if (g_browser) g_browser->GetHost()->SetFocus(false);
            if (!RestorePreviousForeground()) {
                g_foreground_restore_attempts = 0;
                SetTimer(g_hwnd, 3, 50, nullptr);
                Log("[focus] previous foreground restore pending");
            }
            KillTimer(g_hwnd, 2);
        }
        if (external_request) QueueOscPageAction();
        if (!ns && g_browser &&
            !CefPostTask(TID_UI, new InvalidatePageTask(g_browser)))
            Log("[gpu] failed to schedule CEF repaint after OSC close");
        OscTransitionTrace("wm_end", sampleId);
        Log("[state] " + std::string(ns ? "OPEN" : "CLOSED") + " (was " + std::string(was ? "OPEN" : "CLOSED") + ", intent " + std::to_string(intent) + ")");
        return 0;
    }
    case WM_SETCURSOR:
        if (LOWORD(l) == HTCLIENT && IsOverlayInputEnabled()) {
            SetCursor(OscCurrentCursor());
            return TRUE;
        }
        break;
    case WM_OSC_CURSOR_REFRESH: {
        if (IsOverlayInputEnabled()) {
            POINT pointer{};
            if (GetCursorPos(&pointer)) {
                HWND underPointer = WindowFromPoint(pointer);
                if (underPointer == h || GetAncestor(underPointer, GA_ROOT) == h)
                    SetCursor(OscCurrentCursor());
            }
        }
        return 0;
    }
    case WM_NCHITTEST: {
        if (g_gpu_ok)
            return IsOverlayInputClickThrough() ? HTTRANSPARENT : HTCLIENT;
        break;   // CPU/layered path: alpha hit-test ของระบบทำให้อยู่แล้ว
    }
    case WM_TIMER: {
        if (w == kSurfaceVisibilityTimerId || w == kOpeningVisibilityTimerId) {
            // A queued transient timer message after cancel/timeout must not
            // perform a GPU readback. Steady polling is always preserved.
            if (w == kOpeningVisibilityTimerId &&
                !OscOpeningVisibilityActive(GetTickCount64())) {
                OscSyncOpeningVisibilityTimer(h);
                return 0;
            }
            {
                std::lock_guard<std::mutex> lock(osc::d3d11_frame_publisher::Mutex());
                if (!OscDrainVisibilityWorkLocked())
                    KillTimer(h,kSurfaceVisibilityTimerId);
            }
            OscSyncOpeningVisibilityTimer(h);
            return 0;
        }
        // WM_TIMER runs on the HWND thread; CEF MTML callbacks use a separate thread.
        if (w == 5) {
            // Experimental classic-D3D9 GPU compositor stays outside Hook
            // mode and follows only the verified windowed foreground game.
            OscUpdateClassicD3D9GpuPreview();
            const bool hookMode = IsHookGameForegroundStable();
            const bool wasHookMode = g_game_focused.exchange(
                hookMode, std::memory_order_acq_rel);
            if (wasHookMode != hookMode)
                SendMessageW(g_hwnd, WM_OSC_FOCUS_MODE,
                    hookMode ? TRUE : FALSE, 0);
            return 0;
        }
        if (w == 6) {
            // [FIX-B] the publish worker owns readback completion + requeue;
            // this timer is kept only as a no-op placeholder.
            KillTimer(g_hwnd, 6);
            return 0;
        }
        if (w == AdapterFrameBurstTimerId) {
            const ULONGLONG now = GetTickCount64();
            if (now >= g_adapter_frame_burst_deadline) {
                // [FIX-C] While the game is focused and the hook overlay is
                //   visible, keep the refresh loop alive instead of letting the
                //   10s deadline put CEF to sleep (the desktop window is hidden
                //   in hook mode, so nothing else wakes OnAcceleratedPaint and
                //   the in-game overlay froze at 0-9 fps after every burst).
                static bool s_continuousLogged = false;
                const bool hookStillActive =
                    g_game_focused.load(std::memory_order_acquire);
                const bool overlayStillVisible =
                    g_ui_open_snapshot.load(std::memory_order_acquire) ||
                    OscPassiveVisualDemand();
                if (hookStillActive && overlayStillVisible) {
                    g_adapter_frame_burst_deadline =
                        now + AdapterFrameBurstDurationMs;
                    if (!s_continuousLogged) {
                        s_continuousLogged = true;
                        Log("[adapter-bridge] continuous frame refresh while hook overlay visible");
                    }
                } else {
                    KillTimer(g_hwnd, AdapterFrameBurstTimerId);
                    g_adapter_frame_burst_deadline = 0;
                    g_adapter_frame_burst_force_until_deadline = false;
                    s_continuousLogged = false;
                    Log("[adapter-bridge] 10s frame refresh burst stopped: deadline reached");
                }
                return 0;
            }

            const bool hookMode =
                g_game_focused.load(std::memory_order_acquire);
            const bool overlayVisible =
                g_ui_open_snapshot.load(std::memory_order_acquire) ||
                OscPassiveVisualDemand();

            // A metadata-only frame counter can make a frozen texture look alive.
            // During a mode transition, force fresh CEF paints and full-frame uploads
            // for the entire 10-second recovery window instead.
            if (g_browser) {
                if (hookMode && overlayVisible) {
                    bool queuedFullReadback = false;
                    {
                        // [FIX-A] burst tick no longer forces full-frame uploads:
                        //   it queued up to 60 full 8MB readbacks/s and the
                        //   completed ones measured 22-38/s (pixel proof) while
                        //   [fps] collapsed to 0-28 - the stutter. One full
                        //   refresh per second is enough for transition
                        //   recovery; steady-state uses the dirty-rect path.
                        std::lock_guard<std::mutex> lock(osc::d3d11_frame_publisher::Mutex());
                        static ULONGLONG lastBurstFull = 0;
                        const bool readbackPending = osc::d3d11_frame_publisher::HasPendingReadbackLocked();
                        if (!readbackPending &&
                            now - lastBurstFull >= 1000 &&
                            osc::d3d11_frame_publisher::HasCrossAdapterDeviceLocked() && g_gpu_dev && g_gpu_ctx &&
                            g_shared_tex && g_view_w > 0 && g_view_h > 0) {
                            lastBurstFull = now;
                            const std::vector<CefRect> fullFrame{
                                CefRect(0, 0, static_cast<int>(g_shared_desc.Width),
                        static_cast<int>(g_shared_desc.Height)) };
                            queuedFullReadback = osc::d3d11_frame_publisher::QueueFrameReadbackLocked(
                                g_shared_tex, fullFrame);
                        }
                    }

                    static ULONGLONG lastDirectReadbackLog = 0;
                    if (queuedFullReadback &&
                        now - lastDirectReadbackLog >= 1000) {
                        lastDirectReadbackLog = now;
                        Log("[adapter-bridge] burst queued a direct full-frame readback");
                    }
                }

                if (!g_cfg.windowed) {
                    auto host = g_browser->GetHost();
                    if (host) {
                        host->WasHidden(false);
                        // [FIX-A] Invalidate at 10Hz max - the old 16ms tick forced
                        //   a full-page CEF repaint 60x/s even with a static UI.
                        static ULONGLONG lastBurstInvalidate = 0;
                        if (now - lastBurstInvalidate >= 100) {
                            lastBurstInvalidate = now;
                            host->Invalidate(PET_VIEW);
                        }
                    }
                }
            }

            // Do not advance the shared frame number from the refresh timer.
            // The consumer must observe a new frame only after readback pixels are
            // successfully copied into the shared texture and its mutex is released.
            return 0;
        }
        if (w == 4) {
            if (g_browser && !g_browser->GetHost()->HasDevTools()) {
                g_devtools_open = false;
                g_devtools_close_grace_until = GetTickCount64() + 10000;
                KillTimer(g_hwnd, 4);
                Log("[devtools] closed");
            }
            return 0;
        }
        if (w == 3) {
            if (g_ui_open) {
                KillTimer(g_hwnd, 3);
                g_foreground_restore_attempts = 0;
            } else if (RestorePreviousForeground()) {
                KillTimer(g_hwnd, 3);
                g_foreground_restore_attempts = 0;
            } else if (++g_foreground_restore_attempts >= 10) {
                KillTimer(g_hwnd, 3);
                g_prev_fore = nullptr;
                Log("[focus] previous foreground restore failed after retries");
            }
            return 0;
        }
        // timer 2 = เฝ้า topmost + watchdog
        if (w == 2 && g_browser) {
            // CEF's internal scheduler handles OSR frames. This timer only keeps the
            // open overlay above games without polling at the monitor refresh rate.
            if (g_ui_open && IsOverlayInputEnabled()) {
                SetWindowPos(g_hwnd, HWND_TOPMOST, 0, 0, 0, 0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
                if (g_osc_activation_attempts > 0) {
                    HWND foreground = GetForegroundWindow();
                    if (foreground == g_hwnd) {
                        g_osc_activation_attempts = 0;
                    } else if (!foreground || foreground == g_prev_fore) {
                        if (SetForegroundWithInput(g_hwnd)) {
                            g_osc_activation_attempts = 0;
                        } else if (--g_osc_activation_attempts == 0) {
                            Log("[focus] OSC activation failed after retries");
                        }
                    } else {
                        g_osc_activation_attempts = 0;
                    }
                }
            }
            return 0;
        }
        // 1) กันหน้าตายกลางทาง: renderer ตายก่อน commit → หลุดไป about:blank แล้วนิ่งเฉย
        if (g_browser) {
            std::string u = g_browser->GetMainFrame()->GetURL().ToString();
            if (u.empty() || u == "about:blank") {
                static time_t last_fix = 0;
                time_t now = time(nullptr);
                if (now - last_fix > 60) {
                    last_fix = now;
                    Log("[watchdog] page stuck at '" + u + "' → LoadURL page");
                    g_browser->GetMainFrame()->LoadURL(g_page_url);
                }
            }
            // 2) ซ้ำ zoom สูตรแท้ — บาง boot "frame loaded" ไม่ยิง (renderer ตายซ้ำ) ค่าเลยไม่ถูกตั้ง
            ApplyGenuineZoom();
            // 3) shared-texture first-frame watchdog:
            //    CEF is intentionally hidden until the panel/notifier requests a frame.
            //    Do not downgrade GPU_SHARED while the page is hidden and no paint is expected.
            static ULONGLONG sharedFrameWatchdogSinceMs = 0;
            static ULONGLONG sharedFrameWatchdogPageLoadedMs = 0;
            const ULONGLONG pageLoadedMs = g_page_loaded_ms;
            if (pageLoadedMs != sharedFrameWatchdogPageLoadedMs) {
                sharedFrameWatchdogPageLoadedMs = pageLoadedMs;
                sharedFrameWatchdogSinceMs = 0;
            }
            const bool sharedRenderDemand =
                g_surface_has_content.load(std::memory_order_acquire) ||
                g_ui_open_snapshot.load(std::memory_order_acquire) ||
                OscPassiveVisualDemand();
            const bool waitingForSharedFrame = g_gpu_ok && g_gpu_shared &&
                !g_gpu_frame.load(std::memory_order_acquire) &&
                pageLoadedMs && sharedRenderDemand;
            const ULONGLONG watchdogNowMs = GetTickCount64();

            if (!waitingForSharedFrame) {
                sharedFrameWatchdogSinceMs = 0;
            } else {
                if (!sharedFrameWatchdogSinceMs) {
                    sharedFrameWatchdogSinceMs = watchdogNowMs;
                    Log("[gpu] shared-frame watchdog armed: visible render demand");
                } else if (watchdogNowMs - sharedFrameWatchdogSinceMs > 10000) {
                    if (g_cfg.render_mode == 1) {
                        // renderMode=gpu: never restart-loop; keep reporting the failed first-frame state.
                        static ULONGLONG last_stay_ms = 0;
                        if (watchdogNowMs - last_stay_ms > 60000) {
                            last_stay_ms = watchdogNowMs;
                            Log("[mode] STAY GPU_SHARED reason=no-shared-frame-10s (renderMode=gpu, no auto downgrade)");
                        }
                    } else {
                        Log("[gpu] shared texture produced no frame for 10s of visible render demand; switching to upload");
                        LogRenderMode("SWITCH-RESTART", "reason=no-shared-frame-10s-visible; next boot = GPU_UPLOAD");
                        HANDLE f = CreateFileW((StorePath().substr(0, StorePath().find_last_of(L'\\')) +
                            L"\\gpu-off.flag").c_str(), GENERIC_WRITE, 0, nullptr,
                            CREATE_ALWAYS, 0, nullptr);
                        if (f != INVALID_HANDLE_VALUE) CloseHandle(f);
                        ExitProcess(0);   // supervisor restarts; next boot reads the fallback flag
                    }
                }
            }
        }
        return 0;
    }
    case WM_USER + 1:   // (เดิม: show) แบบของแท้หน้าต่างเปิดค้าง — ไม่มี show/hide แล้ว
    case WM_USER + 2:
        Log("[window] WM_USER show/hide request ignored (genuine model)");
        return 0;
    case WM_CLOSE:
        // ★ สเปก: แอปไม่มีการปิดหรือซ่อน — ไม่แตะ browser ด้วย (ปิดได้ทางเดียว = kill process
        //   จาก supervisor/build — เดิม CloseBrowser(true) ทิ้ง window เป็นซองจดหมายไม่มีเนื้อหา)
        Log("[window] WM_CLOSE ignored (never close — spec 2026-10-07)");
        return 0;
    case WM_DESTROY:
        KillTimer(h, kSurfaceVisibilityTimerId);
        osc::next_frame_publisher::StopOwnedLaneForHostShutdown();
        osc::d3d11_frame_publisher::Stop();
        PostQuitMessage(0);
        return 0;
    }
    return DefWindowProcW(h, msg, w, l);
}

