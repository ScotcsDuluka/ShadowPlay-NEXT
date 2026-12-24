use serde_json::{json, Value};
use std::{
    collections::VecDeque,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    time::{Duration, Instant},
};

const TIMEOUT: Duration = Duration::from_secs(30);
static PICKER: Mutex<State> = Mutex::new(State {
    active: None,
    cancelled: VecDeque::new(),
});
struct State {
    active: Option<(String, Arc<AtomicBool>)>,
    cancelled: VecDeque<(String, Instant)>,
}
fn valid_id(id: &str) -> bool {
    id.len() == 36
        && id.bytes().enumerate().all(|(i, b)| {
            if [8, 13, 18, 23].contains(&i) {
                b == b'-'
            } else {
                b.is_ascii_hexdigit()
            }
        })
}
fn prune(state: &mut State) {
    let now = Instant::now();
    state
        .cancelled
        .retain(|(_, time)| now.duration_since(*time) < TIMEOUT);
}
fn claim(state: &mut State, id: &str) -> Result<Arc<AtomicBool>, &'static str> {
    prune(state);
    if state.cancelled.iter().any(|(v, _)| v == id) {
        return Err("cancelled");
    }
    if state.active.is_some() {
        return Err("picker_busy");
    }
    let cancelled = Arc::new(AtomicBool::new(false));
    state.active = Some((id.to_owned(), cancelled.clone()));
    Ok(cancelled)
}
fn cancel(state: &mut State, id: &str) {
    prune(state);
    if let Some((active, flag)) = &state.active {
        if active == id {
            flag.store(true, Ordering::Release);
            return;
        }
    }
    // Handles a page leaving before its start request reaches the worker.
    if !state.cancelled.iter().any(|(v, _)| v == id) {
        if state.cancelled.len() >= 32 {
            state.cancelled.pop_front();
        }
        state.cancelled.push_back((id.to_owned(), Instant::now()));
    }
}
struct Lease(String);
impl Drop for Lease {
    fn drop(&mut self) {
        if let Ok(mut state) = PICKER.lock() {
            if state.active.as_ref().is_some_and(|(id, _)| id == &self.0) {
                state.active = None;
            }
        }
    }
}
pub fn handle(body: &[u8]) -> (u16, Value) {
    // Deliberately narrow schema: no screen coordinates, requested file, or arbitrary command.
    if body.len() > 128 {
        return (400, json!({"error":"invalid_picker_request"}));
    }
    let Ok(v) = serde_json::from_slice::<Value>(body) else {
        return (400, json!({"error":"invalid_picker_request"}));
    };
    let Some(obj) = v.as_object() else {
        return (400, json!({"error":"invalid_picker_request"}));
    };
    let Some(id) = obj
        .get("id")
        .and_then(Value::as_str)
        .filter(|s| valid_id(s))
    else {
        return (400, json!({"error":"invalid_picker_request"}));
    };
    if obj.len() != 2 {
        return (400, json!({"error":"invalid_picker_request"}));
    }
    match obj.get("action").and_then(Value::as_str) {
        Some("cancel") => {
            if let Ok(mut state) = PICKER.lock() {
                cancel(&mut state, id);
                (200, json!({"status":"cancelled"}))
            } else {
                (500, json!({"error":"picker_unavailable"}))
            }
        }
        Some("start") => {
            let flag = match PICKER.lock() {
                Ok(mut state) => match claim(&mut state, id) {
                    Ok(flag) => flag,
                    Err("cancelled") => return (200, json!({"status":"cancelled"})),
                    Err(_) => return (409, json!({"error":"picker_busy"})),
                },
                Err(_) => return (500, json!({"error":"picker_unavailable"})),
            };
            let _lease = Lease(id.to_owned());
            match native::pick(&flag) {
                Ok(Some(color)) if !flag.load(Ordering::Acquire) => {
                    (200, json!({"status":"selected","hex":color}))
                }
                Ok(_) => (200, json!({"status":"cancelled"})),
                Err(_) => (503, json!({"error":"picker_unavailable"})),
            }
        }
        _ => (400, json!({"error":"invalid_picker_request"})),
    }
}
fn color_hex(color: u32) -> Option<String> {
    if color == 0xffffffff {
        None
    } else {
        Some(format!(
            "#{:02X}{:02X}{:02X}",
            color & 255,
            (color >> 8) & 255,
            (color >> 16) & 255
        ))
    }
}

#[cfg(not(windows))]
mod native {
    use super::*;
    pub fn pick(_: &AtomicBool) -> Result<Option<String>, ()> {
        Err(())
    }
}

#[cfg(windows)]
mod native {
    use super::*;
    use std::{cell::Cell, ffi::c_void, mem, ptr, thread};
    type Handle = *mut c_void;
    type Hwnd = Handle;
    type Lresult = isize;
    type Wparam = usize;
    type Lparam = isize;
    #[repr(C)]
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    struct Point {
        x: i32,
        y: i32,
    }
    #[repr(C)]
    struct Msg {
        hwnd: Hwnd,
        message: u32,
        wparam: Wparam,
        lparam: Lparam,
        time: u32,
        pt: Point,
        lprivate: u32,
    }
    #[repr(C)]
    struct WndClass {
        size: u32,
        style: u32,
        wnd_proc: Option<unsafe extern "system" fn(Hwnd, u32, Wparam, Lparam) -> Lresult>,
        cls_extra: i32,
        wnd_extra: i32,
        instance: Handle,
        icon: Handle,
        cursor: Handle,
        brush: Handle,
        menu_name: *const u16,
        class_name: *const u16,
        icon_small: Handle,
    }
    #[link(name = "user32")]
    unsafe extern "system" {
        fn RegisterClassExW(class: *const WndClass) -> u16;
        fn CreateWindowExW(
            ex: u32,
            class: *const u16,
            title: *const u16,
            style: u32,
            x: i32,
            y: i32,
            width: i32,
            height: i32,
            parent: Hwnd,
            menu: Handle,
            instance: Handle,
            param: *mut c_void,
        ) -> Hwnd;
        fn DestroyWindow(hwnd: Hwnd) -> i32;
        fn DefWindowProcW(hwnd: Hwnd, msg: u32, wparam: Wparam, lparam: Lparam) -> Lresult;
        fn ShowWindow(hwnd: Hwnd, command: i32) -> i32;
        fn SetLayeredWindowAttributes(hwnd: Hwnd, key: u32, alpha: u8, flags: u32) -> i32;
        fn SetWindowPos(
            hwnd: Hwnd,
            after: Hwnd,
            x: i32,
            y: i32,
            cx: i32,
            cy: i32,
            flags: u32,
        ) -> i32;
        fn LoadCursorW(inst: Handle, name: *const u16) -> Handle;
        fn GetPhysicalCursorPos(point: *mut Point) -> i32;
        fn GetSystemMetrics(index: i32) -> i32;
        fn GetAsyncKeyState(vkey: i32) -> i16;
        fn PeekMessageW(msg: *mut Msg, hwnd: Hwnd, min: u32, max: u32, remove: u32) -> i32;
        fn TranslateMessage(msg: *const Msg) -> i32;
        fn DispatchMessageW(msg: *const Msg) -> Lresult;
        fn GetDC(hwnd: Hwnd) -> Handle;
        fn ReleaseDC(hwnd: Hwnd, dc: Handle) -> i32;
        fn SetThreadDpiAwarenessContext(context: Handle) -> Handle;
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetModuleHandleW(name: *const u16) -> Handle;
        fn GetLastError() -> u32;
    }
    #[link(name = "gdi32")]
    unsafe extern "system" {
        fn GetStockObject(index: i32) -> Handle;
        fn GetPixel(dc: Handle, x: i32, y: i32) -> u32;
    }
    #[link(name = "dwmapi")]
    unsafe extern "system" {
        fn DwmFlush() -> i32;
    }
    const WM_LBUTTONDOWN: u32 = 0x0201;
    const WM_RBUTTONDOWN: u32 = 0x0204;
    const WM_LBUTTONUP: u32 = 0x0202;
    const WM_RBUTTONUP: u32 = 0x0205;
    const WM_CLOSE: u32 = 0x0010;
    const WM_MOUSEACTIVATE: u32 = 0x0021;
    const WS_POPUP: u32 = 0x80000000;
    const WS_EX_LAYERED: u32 = 0x00080000;
    const WS_EX_TOPMOST: u32 = 0x00000008;
    const WS_EX_TOOLWINDOW: u32 = 0x00000080;
    const WS_EX_NOACTIVATE: u32 = 0x08000000;
    const SWP_NOACTIVATE: u32 = 0x0010;
    const SWP_SHOWWINDOW: u32 = 0x0040;
    const SW_HIDE: i32 = 0;
    const VK_ESCAPE: i32 = 0x1B;
    const PM_REMOVE: u32 = 1;
    const BLACK_BRUSH: i32 = 4;
    const IDC_CROSS: usize = 32515;
    const LWA_ALPHA: u32 = 2;
    const MA_NOACTIVATE: isize = 3;
    const ERROR_CLASS_ALREADY_EXISTS: u32 = 1410;
    const SM_XVIRTUALSCREEN: i32 = 76;
    const SM_YVIRTUALSCREEN: i32 = 77;
    const SM_CXVIRTUALSCREEN: i32 = 78;
    const SM_CYVIRTUALSCREEN: i32 = 79;
    #[derive(Clone, Copy)]
    enum Pick {
        Selected(Point),
        Cancelled,
    }
    thread_local! {static OUTCOME:Cell<Option<Pick>>=const {Cell::new(None)};static ARM:Cell<u32>=const{Cell::new(0)};}
    unsafe extern "system" fn wnd_proc(hwnd: Hwnd, msg: u32, w: Wparam, l: Lparam) -> Lresult {
        match msg {
            // Keep the real app focused. Alpha=1 receives mouse messages but is
            // visually transparent, and the click is consumed by THIS window.
            WM_MOUSEACTIVATE => MA_NOACTIVATE,
            WM_LBUTTONDOWN | WM_RBUTTONDOWN => {
                ARM.with(|a| a.set(msg));
                0
            }
            WM_LBUTTONUP => {
                if !ARM.with(|a| a.replace(0) == WM_LBUTTONDOWN) {
                    return 0;
                }
                let mut p = Point { x: 0, y: 0 };
                let result = if unsafe { GetPhysicalCursorPos(&mut p) } != 0 {
                    Pick::Selected(p)
                } else {
                    Pick::Cancelled
                };
                OUTCOME.with(|o| {
                    if o.get().is_none() {
                        o.set(Some(result))
                    }
                });
                0
            }
            WM_RBUTTONUP => {
                if ARM.with(|a| a.replace(0) == WM_RBUTTONDOWN) {
                    OUTCOME.with(|o| o.set(Some(Pick::Cancelled)))
                }
                0
            }
            WM_CLOSE => {
                OUTCOME.with(|o| o.set(Some(Pick::Cancelled)));
                0
            }
            _ => unsafe { DefWindowProcW(hwnd, msg, w, l) },
        }
    }
    struct Window(Hwnd);
    impl Drop for Window {
        fn drop(&mut self) {
            unsafe {
                ShowWindow(self.0, SW_HIDE);
                DestroyWindow(self.0);
            }
        }
    }
    struct Dpi(Handle);
    impl Drop for Dpi {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe {
                    SetThreadDpiAwarenessContext(self.0);
                }
            }
        }
    }
    fn within(p: Point, b: (i32, i32, i32, i32)) -> bool {
        let (x, y, w, h) = b;
        w > 0
            && h > 0
            && (p.x as i64) >= (x as i64)
            && (p.y as i64) >= (y as i64)
            && (p.x as i64) < x as i64 + w as i64
            && (p.y as i64) < y as i64 + h as i64
    }
    pub fn pick(cancelled: &AtomicBool) -> Result<Option<String>, ()> {
        // Set per-monitor v2 for this worker ONLY; restore even on error. No
        // screenshots, file writes, injected input, user keyboard hook, or history.
        let _dpi = Dpi(unsafe { SetThreadDpiAwarenessContext(-4isize as Handle) });
        if _dpi.0.is_null() {
            return Err(());
        }
        let b = unsafe {
            (
                GetSystemMetrics(SM_XVIRTUALSCREEN),
                GetSystemMetrics(SM_YVIRTUALSCREEN),
                GetSystemMetrics(SM_CXVIRTUALSCREEN),
                GetSystemMetrics(SM_CYVIRTUALSCREEN),
            )
        };
        if b.2 <= 0 || b.3 <= 0 || b.2 > 65535 || b.3 > 65535 {
            return Err(());
        }
        if cancelled.load(Ordering::Acquire) {
            return Ok(None);
        }
        OUTCOME.with(|o| o.set(None));
        ARM.with(|a| a.set(0));
        let title: Vec<u16> = "NEXT Screen Color Picker\0".encode_utf16().collect();
        let class: Vec<u16> = "NEXTNotifierEyeDropperV1\0".encode_utf16().collect();
        let inst = unsafe { GetModuleHandleW(ptr::null()) };
        let wc = WndClass {
            size: mem::size_of::<WndClass>() as u32,
            style: 0,
            wnd_proc: Some(wnd_proc),
            cls_extra: 0,
            wnd_extra: 0,
            instance: inst,
            icon: ptr::null_mut(),
            cursor: unsafe { LoadCursorW(ptr::null_mut(), IDC_CROSS as *const u16) },
            brush: unsafe { GetStockObject(BLACK_BRUSH) },
            menu_name: ptr::null(),
            class_name: class.as_ptr(),
            icon_small: ptr::null_mut(),
        };
        if unsafe { RegisterClassExW(&wc) } == 0
            && unsafe { GetLastError() } != ERROR_CLASS_ALREADY_EXISTS
        {
            return Err(());
        }
        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,
                class.as_ptr(),
                title.as_ptr(),
                WS_POPUP,
                b.0,
                b.1,
                b.2,
                b.3,
                ptr::null_mut(),
                ptr::null_mut(),
                inst,
                ptr::null_mut(),
            )
        };
        if hwnd.is_null() {
            return Err(());
        }
        let win = Window(hwnd);
        if unsafe { SetLayeredWindowAttributes(hwnd, 0, 1, LWA_ALPHA) } == 0 {
            return Err(());
        }
        if unsafe {
            SetWindowPos(
                hwnd,
                -1isize as Hwnd,
                b.0,
                b.1,
                b.2,
                b.3,
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            )
        } == 0
        {
            return Err(());
        }
        let start = Instant::now();
        let mut selected = None;
        while start.elapsed() < TIMEOUT && !cancelled.load(Ordering::Acquire) {
            // Escape is the sole key checked, exclusively while explicitly picking;
            // WM_LBUTTONDOWN/WM_RBUTTONDOWN are directed to the transient window.
            if unsafe { GetAsyncKeyState(VK_ESCAPE) } < 0 {
                break;
            }
            let mut msg: Msg = unsafe { mem::zeroed() };
            while unsafe { PeekMessageW(&mut msg, hwnd, 0, 0, PM_REMOVE) } != 0 {
                unsafe {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
                if OUTCOME.with(|o| o.get().is_some()) {
                    break;
                }
            }
            if let Some(outcome) = OUTCOME.with(|o| o.get()) {
                if let Pick::Selected(p) = outcome {
                    selected = Some(p);
                }
                break;
            }
            thread::sleep(Duration::from_millis(15));
        }
        // Never sample through the alpha=1 click catcher. Remove that window
        // first, synchronize with DWM, then read precisely one chosen pixel.
        drop(win);
        let Some(point) = selected.filter(|p| within(*p, b)) else {
            return Ok(None);
        };
        if cancelled.load(Ordering::Acquire) {
            return Ok(None);
        }
        if unsafe { DwmFlush() } < 0 {
            return Err(());
        }
        let dc = unsafe { GetDC(ptr::null_mut()) };
        if dc.is_null() {
            return Err(());
        }
        let color = unsafe { GetPixel(dc, point.x, point.y) };
        unsafe { ReleaseDC(ptr::null_mut(), dc) };
        color_hex(color).map(Some).ok_or(())
    }
    #[cfg(test)]
    mod tests {
        use super::*;
        #[test]
        fn virtual_desktop_handles_negative_origins_and_excludes_edges() {
            let b = (-1920, -1080, 4480, 2520);
            assert!(within(Point { x: -1920, y: -1080 }, b));
            assert!(within(Point { x: 2559, y: 1439 }, b));
            assert!(!within(Point { x: 2560, y: 1439 }, b));
            assert!(!within(Point { x: -1921, y: 0 }, b));
        }
        // Test selected-pixel conversion through a synthetic 1x1 memory DIB, not user screen.
        #[link(name = "gdi32")]
        unsafe extern "system" {
            fn CreateCompatibleDC(dc: Handle) -> Handle;
            fn CreateDIBSection(
                dc: Handle,
                info: *const BitmapInfo,
                usage: u32,
                bits: *mut *mut c_void,
                section: Handle,
                offset: u32,
            ) -> Handle;
            fn SelectObject(dc: Handle, obj: Handle) -> Handle;
            fn DeleteObject(obj: Handle) -> i32;
            fn DeleteDC(dc: Handle) -> i32;
        }
        #[repr(C)]
        struct BitmapInfo {
            size: u32,
            width: i32,
            height: i32,
            planes: u16,
            bit_count: u16,
            compression: u32,
            size_image: u32,
            xppm: i32,
            yppm: i32,
            clr_used: u32,
            clr_important: u32,
            color: u32,
        }
        #[test]
        fn selected_pixel_color_uses_win32_channel_order() {
            unsafe {
                let dc = CreateCompatibleDC(ptr::null_mut());
                assert!(!dc.is_null());
                let info = BitmapInfo {
                    size: 40,
                    width: 1,
                    height: -1,
                    planes: 1,
                    bit_count: 32,
                    compression: 0,
                    size_image: 4,
                    xppm: 0,
                    yppm: 0,
                    clr_used: 0,
                    clr_important: 0,
                    color: 0,
                };
                let mut bits = ptr::null_mut();
                let bmp = CreateDIBSection(dc, &info, 0, &mut bits, ptr::null_mut(), 0);
                assert!(!bmp.is_null() && !bits.is_null());
                let old = SelectObject(dc, bmp);
                ptr::copy_nonoverlapping([0xABu8, 0x34, 0x12, 0].as_ptr(), bits as *mut u8, 4);
                let actual = GetPixel(dc, 0, 0);
                SelectObject(dc, old);
                DeleteObject(bmp);
                DeleteDC(dc);
                assert_eq!(color_hex(actual).as_deref(), Some("#1234AB"));
            }
            assert_eq!(color_hex(0x00ffffff).as_deref(), Some("#FFFFFF"));
            assert_eq!(color_hex(0xffffffff), None);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn start_cancel_race_and_single_active_lease() {
        let mut s = State {
            active: None,
            cancelled: VecDeque::new(),
        };
        let first = "00000000-0000-4000-8000-000000000001";
        let second = "00000000-0000-4000-8000-000000000002";
        assert!(valid_id(first));
        cancel(&mut s, first);
        assert_eq!(claim(&mut s, first).unwrap_err(), "cancelled");
        let flag = claim(&mut s, second).unwrap();
        assert_eq!(claim(&mut s, first).unwrap_err(), "cancelled");
        assert_eq!(
            claim(&mut s, "00000000-0000-4000-8000-000000000003").unwrap_err(),
            "picker_busy"
        );
        cancel(&mut s, first);
        assert!(!flag.load(Ordering::Acquire));
        cancel(&mut s, second);
        assert!(flag.load(Ordering::Acquire));
    }
    #[test]
    fn malformed_or_arbitrary_coordinates_rejected_before_picker() {
        assert_eq!(handle(br#"{"action":"start","id":"invalid"}"#).0, 400);
        assert_eq!(
            handle(br#"{"action":"start","id":"00000000-0000-4000-8000-000000000001","x":0}"#).0,
            400
        );
    }
}
