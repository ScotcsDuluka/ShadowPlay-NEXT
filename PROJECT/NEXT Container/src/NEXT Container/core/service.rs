use std::{
    ffi::c_void,
    io, ptr,
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex,
    },
    thread,
    time::Duration,
};
type Handle = *mut c_void;
const NAME: &str = "NEXT Container";
const STOP: u32 = 1;
const SHUTDOWN: u32 = 5;
static STOPPING: AtomicBool = AtomicBool::new(false);
static STATUS: Mutex<usize> = Mutex::new(0);
#[repr(C)]
struct ServiceTable {
    name: *mut u16,
    main: Option<extern "system" fn(u32, *mut *mut u16)>,
}
#[repr(C)]
struct ServiceStatus {
    kind: u32,
    state: u32,
    accepted: u32,
    win32_exit: u32,
    service_exit: u32,
    checkpoint: u32,
    hint: u32,
}
#[link(name = "advapi32")]
unsafe extern "system" {
    fn StartServiceCtrlDispatcherW(table: *const ServiceTable) -> i32;
    fn RegisterServiceCtrlHandlerExW(
        name: *const u16,
        handler: extern "system" fn(u32, u32, *mut c_void, *mut c_void) -> u32,
        context: *mut c_void,
    ) -> Handle;
    fn SetServiceStatus(handle: Handle, status: *const ServiceStatus) -> i32;
}
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}
fn report(state: u32, exit: u32) -> io::Result<()> {
    let h = *STATUS.lock().unwrap() as Handle;
    let s = ServiceStatus {
        kind: 0x10,
        state,
        accepted: if state == 4 { 5 } else { 0 },
        win32_exit: exit,
        service_exit: 0,
        checkpoint: if state == 2 || state == 3 { 1 } else { 0 },
        hint: if state == 2 || state == 3 { 10000 } else { 0 },
    };
    if unsafe { SetServiceStatus(h, &s) } == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}
extern "system" fn handler(control: u32, _: u32, _: *mut c_void, _: *mut c_void) -> u32 {
    match control {
        STOP | SHUTDOWN => {
            STOPPING.store(true, Ordering::Release);
            0
        }
        4 => 0,
        _ => 120,
    }
}
fn exit_code(e: &io::Error) -> u32 {
    e.raw_os_error()
        .filter(|n| *n > 0)
        .map(|n| n as u32)
        .unwrap_or(if e.kind() == io::ErrorKind::InvalidData {
            13
        } else {
            1064
        })
}
extern "system" fn service_main(_: u32, _: *mut *mut u16) {
    let name = wide(NAME);
    let h = unsafe { RegisterServiceCtrlHandlerExW(name.as_ptr(), handler, ptr::null_mut()) };
    if h.is_null() {
        return;
    }
    *STATUS.lock().unwrap() = h as usize;
    STOPPING.store(false, Ordering::Release);
    if report(2, 0).is_err() {
        return;
    }
    let mut runtime =
        match std::env::current_exe().and_then(|exe| super::runtime::ServiceRuntime::start(&exe)) {
            Ok(runtime) => runtime,
            Err(e) => {
                let _ = report(1, exit_code(&e));
                return;
            }
        };
    if report(4, 0).is_err() {
        let _ = runtime.shutdown();
        let _ = report(1, 1064);
        return;
    }
    let mut next_poll = std::time::Instant::now() + Duration::from_secs(1);
    while !STOPPING.load(Ordering::Acquire) {
        thread::park_timeout(Duration::from_millis(250));
        let now = std::time::Instant::now();
        if now >= next_poll && !STOPPING.load(Ordering::Acquire) {
            let _ = runtime.refresh_overlay();
            next_poll = now + Duration::from_secs(1);
        }
    }
    let _ = report(3, 0);
    runtime.shutdown();
    let _ = report(1, 0);
}
pub fn run() -> io::Result<()> {
    let mut name = wide(NAME);
    let table = [
        ServiceTable {
            name: name.as_mut_ptr(),
            main: Some(service_main),
        },
        ServiceTable {
            name: ptr::null_mut(),
            main: None,
        },
    ];
    if unsafe { StartServiceCtrlDispatcherW(table.as_ptr()) } == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}
