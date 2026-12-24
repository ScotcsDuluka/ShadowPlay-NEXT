static void CompositeFrame(const void* bgra, int w, int h, const std::vector<CefRect>& dirty) {
    if (!g_hwnd) return;
    OscSetSurfaceHasContent(
        osc::HasVisibleAlphaBGRA(bgra, w, h), "CPU alpha");
    // ★ ลำดับความเร็ว: (1) shared texture เต็ม GPU มาทาง OnAcceleratedPaint (ไม่ผ่านฟังก์ชันนี้)
    //   (2) GPU-assisted upload — memcpy เดียว + shader (ที่นี่) (3) GDI เดิม (รองสุดท้าย)
    if (g_gpu_ok) {
        {
            // CPU-paint upload shares the immediate context with other paint/timer paths.
            std::lock_guard<std::mutex> lock(osc::d3d11_frame_publisher::Mutex());
            GpuUploadComposite(bgra, w, h, dirty);
        }
        if (g_gpu_frame.load()) {
            if (g_render_state.load(std::memory_order_relaxed) != OscRmGpuShared)
                SetRenderState(OscRmGpuUpload, "GPU upload composite healthy");
            EnsureShownOnce(); return;
        }
        SetRenderState(OscRmCpuGdi, "GPU upload failed -> GDI composite this frame");
    }
    if (!g_hdc_mem || g_bmp_w != w || g_bmp_h != h) {
        if (g_hdc_mem) {
            SelectObject(g_hdc_mem, g_hbm_old);
            DeleteObject(g_hbm);
            DeleteDC(g_hdc_mem);
            g_hdc_mem = nullptr;
            g_hbm = nullptr;
            g_hbm_old = nullptr;
            g_bgra_bits = nullptr;
        }
        g_hdc_mem = CreateCompatibleDC(nullptr);
        if (!g_hdc_mem) {
            Log("[composite] CreateCompatibleDC FAILED err=" + std::to_string(GetLastError()));
            return;
        }
        BITMAPINFO bi{};
        bi.bmiHeader.biSize = sizeof(BITMAPINFOHEADER);
        bi.bmiHeader.biWidth = w;
        bi.bmiHeader.biHeight = -h;
        bi.bmiHeader.biPlanes = 1;
        bi.bmiHeader.biBitCount = 32;
        bi.bmiHeader.biCompression = BI_RGB;
        HBITMAP dib = CreateDIBSection(g_hdc_mem, &bi, DIB_RGB_COLORS,
            reinterpret_cast<void**>(&g_bgra_bits), nullptr, 0);
        if (!dib || !g_bgra_bits) {
            DWORD error = GetLastError();
            DeleteDC(g_hdc_mem);
            g_hdc_mem = nullptr;
            g_bgra_bits = nullptr;
            Log("[composite] CreateDIBSection FAILED err=" + std::to_string(error));
            return;
        }
        g_hbm = dib;
        g_hbm_old = (HBITMAP)SelectObject(g_hdc_mem, g_hbm);
        if (!g_hbm_old || g_hbm_old == HGDI_ERROR) {
            DWORD error = GetLastError();
            DeleteObject(g_hbm);
            DeleteDC(g_hdc_mem);
            g_hdc_mem = nullptr;
            g_hbm = nullptr;
            g_hbm_old = nullptr;
            g_bgra_bits = nullptr;
            Log("[composite] SelectObject(DIB) FAILED err=" + std::to_string(error));
            return;
        }
        g_bmp_w = w; g_bmp_h = h;
    }
    // CEF ให้ BGRA (ไม่ premultiply) — layered window ต้องการ premultiplied
    // ★ เต็มเฟรมทุกครั้ง: ในโหมด GPU+Canvas compositing, dirty rects ที่ CEF รายงาน
    //   ไม่ครอบคลุมบริเวณที่ถูกลบ (ผี UI สองสถานะซ้อนกัน — บทเรียน 06:29)
    //   ความถูกต้องมาก่อนความเร็ว: 7MB/premultiply-ต่อเฟรม ยังไหวที่ 60fps
    const unsigned char* src = (const unsigned char*)bgra;
    PremultRect(src, g_bgra_bits, w, 0, w, 0, h);
    (void)dirty;

    // ★ view-scale: หน้าเพจล็อกที่ design (เช่น 1920) zoom 100% เสมอ — layout ไม่ขยับ
    //   host ขยาย/ย่อ "ทั้งหน้า" เป็นภาพเดียว: S = (จอ/view) × uiScale × g_ui_adjust
    //   uiScale > 1 = ใหญ่กว่า fit → ภาพล้นจอ ตัดขอบกลางจอ (ขอบ = ผ้าม่านเปล่า ไม่มีองค์ประกอบ)
    //   g_ui_adjust หมุนได้สด ๆ ด้วย Ctrl+ลูกเมาส์ — เห็นผลทันทีไม่ต้องรีสตาร์ท
    int sw = GetSystemMetrics(SM_CXSCREEN), sh = GetSystemMetrics(SM_CYSCREEN);
    UpdateDisplayGeometry(w, h);
    const int displayWidth = g_disp_w.load(std::memory_order_acquire);
    const int displayHeight = g_disp_h.load(std::memory_order_acquire);
    const int destinationX = g_dst_x.load(std::memory_order_relaxed);
    const int destinationY = g_dst_y.load(std::memory_order_relaxed);
    const RECT desktopOrigin=OscRenderScreenRect();
    POINT dstpt{ desktopOrigin.left+destinationX, desktopOrigin.top+destinationY };
    // Leave a one-pixel gap at the right edge. UpdateLayeredWindow otherwise resets
    // the HWND to exact monitor width, which makes Windows classify it as full-screen
    // and suppress notifications even while the OSC is closed.
    SIZE winsz{ (std::max)(1, displayWidth - 1), displayHeight };
    POINT zerop{ 0, 0 };
    BLENDFUNCTION bf{ AC_SRC_OVER, 0, 255, AC_SRC_ALPHA };
    // Scale the premultiplied DIB as well when GPU compositing is unavailable.
    static HDC scaledDc=nullptr;
    static HBITMAP scaledBitmap=nullptr,scaledOld=nullptr;
    static int scaledWidth=0,scaledHeight=0;
    HDC presentDc=g_hdc_mem;
    if(displayWidth!=w||displayHeight!=h) {
        if(scaledWidth!=displayWidth||scaledHeight!=displayHeight) {
            if(scaledDc){SelectObject(scaledDc,scaledOld);DeleteObject(scaledBitmap);DeleteDC(scaledDc);}
            scaledDc=CreateCompatibleDC(nullptr);scaledBitmap=nullptr;scaledOld=nullptr;
            BITMAPINFO bi{};bi.bmiHeader.biSize=sizeof(BITMAPINFOHEADER);
            bi.bmiHeader.biWidth=displayWidth;bi.bmiHeader.biHeight=-displayHeight;
            bi.bmiHeader.biPlanes=1;bi.bmiHeader.biBitCount=32;bi.bmiHeader.biCompression=BI_RGB;
            void* bits=nullptr;
            if(scaledDc)scaledBitmap=CreateDIBSection(scaledDc,&bi,DIB_RGB_COLORS,&bits,nullptr,0);
            if(!scaledBitmap){if(scaledDc)DeleteDC(scaledDc);scaledDc=nullptr;scaledWidth=scaledHeight=0;return;}
            scaledOld=(HBITMAP)SelectObject(scaledDc,scaledBitmap);
            scaledWidth=displayWidth;scaledHeight=displayHeight;
        }
        SetStretchBltMode(scaledDc,COLORONCOLOR);
        if(!StretchBlt(scaledDc,0,0,displayWidth,displayHeight,g_hdc_mem,0,0,w,h,SRCCOPY))return;
        presentDc=scaledDc;
    }
    HDC scr2 = GetDC(nullptr);
    BOOL ulw = UpdateLayeredWindow(g_hwnd, scr2, &dstpt, &winsz, presentDc, &zerop, 0, &bf, ULW_ALPHA);
    ReleaseDC(nullptr, scr2);
    static bool last_ok = false;
    bool ok = ulw != 0;
    if (ok != last_ok) {
        last_ok = ok;
        Log(std::string("[composite] UpdateLayeredWindow ") + (ok ? "OK" : ("FAIL err=" + std::to_string(GetLastError()))));
    }
    // แบบของแท้: composite ได้เฟรมแรก (แม้โปร่งใสทั้งใบ) = เปิดหน้าต่างค้างตลอด
    if (ok) EnsureShownOnce();
}

// ================= cefQuery: ชุดคำสั่ง OSC ครบ 10 ตาม OSC-DATA-CONTRACT.md =================
// ทางเข้าสองทาง: (1) MessageRouter (สำรอง) (2) HTTP POST /cefquery ผ่าน page server
// (shim JS ฉีดเข้าหน้าเพจ — ไม่แตะ render process = ไม่ฆ่า compositor แบบ router เดิม)
