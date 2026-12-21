use serde_json::Value;
use std::{
    ffi::c_void,
    fs::{self, OpenOptions},
    io::{Read, Write},
    net::{TcpStream, ToSocketAddrs},
    os::windows::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    ptr,
    sync::{
        atomic::{AtomicIsize, Ordering},
        Mutex,
    },
    time::Duration,
};

const WINDOW_CLASS: &str = "ShadowPlayNextGraphicsWindow";
const WINDOW_TITLE: &str = "ShadowPlay NEXT Graphics";
const REFRESH_ID: usize = 1001;
const BROWSE_ID: usize = 1002;
const SAVE_ID: usize = 1003;
const APPLY_ID: usize = 1004;
const RESET_ID: usize = 1005;
const REMOVE_ID: usize = 1006;
const RUNTIME_ID: usize = 1007;
const RUNNING_ID: usize = 1008;
const RESTORE_ID: usize = 1009;
const MAX_API_RESPONSE_BYTES: usize = 4 * 1024 * 1024;
const NAME_EDIT_ID: isize = 1101;
const PATH_EDIT_ID: isize = 1102;
const ADAPTER_BOX_ID: isize = 1103;
const ADAPTER_ADD_STRING: u32 = 0x0143;
const ADAPTER_RESET_CONTENT: u32 = 0x014b;
const ADAPTER_SET_SELECTION: u32 = 0x014e;
const ADAPTER_GET_SELECTION: u32 = 0x0147;
const WM_CREATE: u32 = 0x0001;
const WM_DESTROY: u32 = 0x0002;
const WM_SIZE: u32 = 0x0005;
const WM_COMMAND: u32 = 0x0111;
const WM_CLOSE: u32 = 0x0010;
const WS_OVERLAPPEDWINDOW: u32 = 0x00cf0000;
const WS_VISIBLE: u32 = 0x10000000;
const WS_CHILD: u32 = 0x40000000;
const WS_VSCROLL: u32 = 0x00200000;
const ES_MULTILINE: u32 = 0x0004;
const ES_AUTOVSCROLL: u32 = 0x0040;
const ES_READONLY: u32 = 0x0800;
const SW_SHOW: i32 = 5;

static OUTPUT: AtomicIsize = AtomicIsize::new(0);
static REFRESH: AtomicIsize = AtomicIsize::new(0);
static NAME_EDIT: AtomicIsize = AtomicIsize::new(0);
static PATH_EDIT: AtomicIsize = AtomicIsize::new(0);
static ADAPTER_BOX: AtomicIsize = AtomicIsize::new(0);
static ADAPTERS: Mutex<Vec<Value>> = Mutex::new(Vec::new());

#[repr(C)]
struct Point {
    x: i32,
    y: i32,
}

#[repr(C)]
struct Message {
    hwnd: isize,
    message: u32,
    wparam: usize,
    lparam: isize,
    time: u32,
    point: Point,
}

#[repr(C)]
struct WindowClass {
    style: u32,
    procedure: Option<unsafe extern "system" fn(isize, u32, usize, isize) -> isize>,
    class_extra: i32,
    window_extra: i32,
    instance: isize,
    icon: isize,
    cursor: isize,
    background: isize,
    menu_name: *const u16,
    class_name: *const u16,
}

#[link(name = "user32")]
extern "system" {
    fn RegisterClassW(class: *const WindowClass) -> u16;
    fn CreateWindowExW(
        ex_style: u32,
        class: *const u16,
        title: *const u16,
        style: u32,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        parent: isize,
        menu: isize,
        instance: isize,
        param: *mut c_void,
    ) -> isize;
    fn DefWindowProcW(window: isize, message: u32, wparam: usize, lparam: isize) -> isize;
    fn ShowWindow(window: isize, command: i32) -> i32;
    fn UpdateWindow(window: isize) -> i32;
    fn GetMessageW(message: *mut Message, window: isize, min: u32, max: u32) -> i32;
    fn TranslateMessage(message: *const Message) -> i32;
    fn DispatchMessageW(message: *const Message) -> isize;
    fn PostQuitMessage(code: i32);
    fn SetWindowTextW(window: isize, text: *const u16) -> i32;
    fn GetWindowTextW(window: isize, text: *mut u16, count: i32) -> i32;
    fn SendMessageW(window: isize, message: u32, wparam: usize, lparam: isize) -> isize;
    fn MoveWindow(window: isize, x: i32, y: i32, width: i32, height: i32, repaint: i32) -> i32;
    fn GetClientRect(window: isize, rect: *mut Rect) -> i32;
    fn GetModuleHandleW(name: *const u16) -> isize;
    fn LoadCursorW(instance: isize, name: *const u16) -> isize;
}

#[repr(C)]
struct Rect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

#[link(name = "kernel32")]
extern "system" {
    fn CreateMutexW(attributes: *mut c_void, initial_owner: i32, name: *const u16) -> isize;
    fn CloseHandle(handle: isize) -> i32;
    fn GetLastError() -> u32;
}

pub fn run() -> Result<(), String> {
    let instance_name: Vec<u16> = "Local\\ShadowPlayNext.Graphics"
        .encode_utf16()
        .chain(Some(0))
        .collect();
    let mutex = unsafe { CreateMutexW(ptr::null_mut(), 1, instance_name.as_ptr()) };
    if mutex == 0 {
        return Err(format!(
            "Could not create the single-instance mutex: {}",
            std::io::Error::last_os_error()
        ));
    }
    if unsafe { GetLastError() } == 183 {
        unsafe {
            CloseHandle(mutex);
        }
        return Ok(());
    }
    let result = run_window();
    unsafe {
        CloseHandle(mutex);
    }
    result
}

fn run_window() -> Result<(), String> {
    let instance = unsafe { GetModuleHandleW(ptr::null()) };
    if instance == 0 {
        return Err("Could not resolve the application instance.".to_owned());
    }
    let class_name: Vec<u16> = WINDOW_CLASS.encode_utf16().chain(Some(0)).collect();
    let cursor = unsafe { LoadCursorW(0, 32512usize as *const u16) };
    let class = WindowClass {
        style: 0,
        procedure: Some(window_proc),
        class_extra: 0,
        window_extra: 0,
        instance,
        icon: 0,
        cursor,
        background: 6,
        menu_name: ptr::null(),
        class_name: class_name.as_ptr(),
    };
    if unsafe { RegisterClassW(&class) } == 0 {
        return Err(format!(
            "Could not register the application window: {}",
            std::io::Error::last_os_error()
        ));
    }
    let title: Vec<u16> = WINDOW_TITLE.encode_utf16().chain(Some(0)).collect();
    let window = unsafe {
        CreateWindowExW(
            0,
            class_name.as_ptr(),
            title.as_ptr(),
            WS_OVERLAPPEDWINDOW,
            100,
            100,
            820,
            620,
            0,
            0,
            instance,
            ptr::null_mut(),
        )
    };
    if window == 0 {
        return Err(format!(
            "Could not create the application window: {}",
            std::io::Error::last_os_error()
        ));
    }
    unsafe {
        ShowWindow(window, SW_SHOW);
        UpdateWindow(window);
    }
    refresh();
    let mut message: Message = unsafe { std::mem::zeroed() };
    loop {
        let result = unsafe { GetMessageW(&mut message, 0, 0, 0) };
        if result == -1 {
            return Err(format!(
                "The application message loop failed: {}",
                std::io::Error::last_os_error()
            ));
        }
        if result == 0 {
            break;
        }
        unsafe {
            TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
    Ok(())
}

unsafe extern "system" fn window_proc(
    window: isize,
    message: u32,
    wparam: usize,
    lparam: isize,
) -> isize {
    match message {
        WM_CREATE => {
            let button_class = wide("BUTTON");
            let edit_class = wide("EDIT");
            let static_class = wide("STATIC");
            let combo_class = wide("COMBOBOX");
            let empty = wide("");
            let button = create_button(window, &button_class, "Refresh", REFRESH_ID, 12, 12, 94);
            create_button(window, &button_class, "Browse", BROWSE_ID, 112, 12, 94);
            create_button(window, &button_class, "Save Profile", SAVE_ID, 212, 12, 108);
            create_button(window, &button_class, "Apply GPU", APPLY_ID, 326, 12, 94);
            create_button(
                window,
                &button_class,
                "Reset Preference",
                RESET_ID,
                426,
                12,
                94,
            );
            create_button(
                window,
                &button_class,
                "Remove Profile",
                REMOVE_ID,
                526,
                12,
                112,
            );
            create_button(
                window,
                &button_class,
                "Check Runtime",
                RUNTIME_ID,
                644,
                12,
                130,
            );
            let name_label = wide("Profile name:");
            CreateWindowExW(
                0,
                static_class.as_ptr(),
                name_label.as_ptr(),
                WS_CHILD | WS_VISIBLE,
                12,
                53,
                78,
                24,
                window,
                0,
                0,
                ptr::null_mut(),
            );
            let path_label = wide("Executable:");
            CreateWindowExW(
                0,
                static_class.as_ptr(),
                path_label.as_ptr(),
                WS_CHILD | WS_VISIBLE,
                314,
                53,
                72,
                24,
                window,
                0,
                0,
                ptr::null_mut(),
            );
            let name = CreateWindowExW(
                0,
                edit_class.as_ptr(),
                empty.as_ptr(),
                WS_CHILD | WS_VISIBLE,
                92,
                50,
                210,
                26,
                window,
                NAME_EDIT_ID,
                0,
                ptr::null_mut(),
            );
            let path = CreateWindowExW(
                0,
                edit_class.as_ptr(),
                empty.as_ptr(),
                WS_CHILD | WS_VISIBLE,
                388,
                50,
                386,
                26,
                window,
                PATH_EDIT_ID,
                0,
                ptr::null_mut(),
            );
            let adapters_label = wide("GPU adapter:");
            CreateWindowExW(
                0,
                static_class.as_ptr(),
                adapters_label.as_ptr(),
                WS_CHILD | WS_VISIBLE,
                12,
                88,
                78,
                24,
                window,
                0,
                0,
                ptr::null_mut(),
            );
            let adapter_box = CreateWindowExW(
                0,
                combo_class.as_ptr(),
                empty.as_ptr(),
                WS_CHILD | WS_VISIBLE | 0x0003 | WS_VSCROLL,
                92,
                84,
                400,
                180,
                window,
                ADAPTER_BOX_ID,
                0,
                ptr::null_mut(),
            );
            create_button(
                window,
                &button_class,
                "List Running Games",
                RUNNING_ID,
                502,
                84,
                144,
            );
            create_button(
                window,
                &button_class,
                "Restore Latest Backup",
                RESTORE_ID,
                652,
                84,
                142,
            );
            let output = CreateWindowExW(
                0,
                edit_class.as_ptr(),
                empty.as_ptr(),
                WS_CHILD | WS_VISIBLE | WS_VSCROLL | ES_MULTILINE | ES_AUTOVSCROLL | ES_READONLY,
                12,
                120,
                780,
                432,
                window,
                0,
                0,
                ptr::null_mut(),
            );
            REFRESH.store(button, Ordering::Relaxed);
            NAME_EDIT.store(name, Ordering::Relaxed);
            PATH_EDIT.store(path, Ordering::Relaxed);
            ADAPTER_BOX.store(adapter_box, Ordering::Relaxed);
            OUTPUT.store(output, Ordering::Relaxed);
            0
        }
        WM_SIZE => {
            let mut rect = Rect {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            };
            if GetClientRect(window, &mut rect) != 0 {
                let width = (rect.right - rect.left - 24).max(100);
                let height = (rect.bottom - rect.top - 132).max(100);
                MoveWindow(OUTPUT.load(Ordering::Relaxed), 12, 120, width, height, 1);
            }
            0
        }
        WM_COMMAND => {
            match wparam & 0xffff {
                REFRESH_ID => refresh(),
                BROWSE_ID => browse_executable(),
                SAVE_ID => save_profile(),
                APPLY_ID => apply_preference(),
                RESET_ID => reset_preference(),
                REMOVE_ID => remove_profile(),
                RUNTIME_ID => check_runtime(),
                RUNNING_ID => show_running_games(),
                RESTORE_ID => restore_latest_backup(),
                _ => return DefWindowProcW(window, message, wparam, lparam),
            }
            0
        }
        WM_CLOSE => {
            DestroyWindow(window);
            0
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(window, message, wparam, lparam),
    }
}

#[link(name = "user32")]
extern "system" {
    fn DestroyWindow(window: isize) -> i32;
    fn MessageBoxW(window: isize, text: *const u16, title: *const u16, kind: u32) -> i32;
    fn GetWindowTextLengthW(window: isize) -> i32;
}

unsafe fn create_button(
    window: isize,
    class: &[u16],
    text: &str,
    id: usize,
    x: i32,
    y: i32,
    width: i32,
) -> isize {
    let title = wide(text);
    CreateWindowExW(
        0,
        class.as_ptr(),
        title.as_ptr(),
        WS_CHILD | WS_VISIBLE,
        x,
        y,
        width,
        30,
        window,
        id as isize,
        0,
        ptr::null_mut(),
    )
}

fn refresh() {
    let text = match manager_state() {
        Ok(state) => {
            populate_adapters(&state);
            manager_summary(&state)
        }
        Err(error) => {
            populate_adapters(&serde_json::json!({"adapters":[]}));
            let logging = log_error(&error).err();
            let mut message = format!("GPU Manager is unavailable.\r\n\r\n{error}\r\n\r\nCheck that NEXT Container User.exe is running.");
            if let Some(logging) = logging {
                message.push_str("\r\n\r\nLogging failed: ");
                message.push_str(&logging);
            }
            message
        }
    };
    let output = OUTPUT.load(Ordering::Relaxed);
    if output != 0 {
        let text: Vec<u16> = text.encode_utf16().chain(Some(0)).collect();
        if unsafe { SetWindowTextW(output, text.as_ptr()) } == 0 {
            let error = format!(
                "Could not update the Graphics window: {}",
                std::io::Error::last_os_error()
            );
            if let Err(log_error) = log_error(&error) {
                show_error(&format!("{error}\r\n\r\nLogging also failed: {log_error}"));
            }
        }
    }
}

fn manager_state() -> Result<Value, String> {
    api_request("GET", "/v1/gpu/manager", None)
}

fn api_request(method: &str, path: &str, body: Option<&Value>) -> Result<Value, String> {
    let address = ("127.0.0.1", 59012)
        .to_socket_addrs()
        .map_err(|error| error.to_string())?
        .next()
        .ok_or_else(|| "No loopback address resolved for Container API.".to_owned())?;
    let mut stream = TcpStream::connect_timeout(&address, Duration::from_secs(2))
        .map_err(|error| format!("Container API connection failed: {error}"))?;
    stream
        .set_read_timeout(Some(Duration::from_secs(3)))
        .map_err(|error| error.to_string())?;
    stream
        .set_write_timeout(Some(Duration::from_secs(3)))
        .map_err(|error| error.to_string())?;
    let bytes = body
        .map(serde_json::to_vec)
        .transpose()
        .map_err(|error| error.to_string())?;
    let mut request =
        format!("{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:59012\r\nConnection: close\r\n");
    if let Some(bytes) = &bytes {
        request.push_str(&format!(
            "Content-Type: application/json\r\nContent-Length: {}\r\n",
            bytes.len()
        ));
    }
    request.push_str("\r\n");
    stream
        .write_all(request.as_bytes())
        .map_err(|error| error.to_string())?;
    if let Some(bytes) = bytes {
        stream
            .write_all(&bytes)
            .map_err(|error| error.to_string())?;
    }
    let mut response = Vec::new();
    stream
        .take((MAX_API_RESPONSE_BYTES + 1) as u64)
        .read_to_end(&mut response)
        .map_err(|error| error.to_string())?;
    parse_api_response(&response)
}

fn parse_api_response(response: &[u8]) -> Result<Value, String> {
    if response.len() > MAX_API_RESPONSE_BYTES {
        return Err("Container API response exceeded the 4 MiB limit.".to_owned());
    }
    let split = response
        .windows(4)
        .position(|bytes| bytes == b"\r\n\r\n")
        .ok_or_else(|| "Container API returned an invalid HTTP response.".to_owned())?;
    let headers = std::str::from_utf8(&response[..split]).map_err(|error| error.to_string())?;
    let status = headers
        .lines()
        .next()
        .unwrap_or_default()
        .split_whitespace()
        .nth(1)
        .and_then(|code| code.parse::<u16>().ok())
        .ok_or_else(|| "Container API returned an invalid HTTP status.".to_owned())?;
    let body = &response[split + 4..];
    let value: Value = serde_json::from_slice(body)
        .map_err(|error| format!("Container API JSON was invalid: {error}"))?;
    if status != 200 {
        return Err(value["error"]
            .as_str()
            .unwrap_or("Container API request failed.")
            .to_owned());
    }
    Ok(value)
}

fn populate_adapters(state: &Value) {
    let box_handle = ADAPTER_BOX.load(Ordering::Relaxed);
    if box_handle == 0 {
        return;
    }
    unsafe {
        SendMessageW(box_handle, ADAPTER_RESET_CONTENT, 0, 0);
    }
    let adapters = selectable_adapters(state);
    let mut labels = Vec::new();
    for adapter in &adapters {
        let label = format!(
            "{} [{}] ({})",
            adapter["name"].as_str().unwrap_or("Unknown adapter"),
            adapter["adapterId"]
                .as_str()
                .unwrap_or("identity unavailable"),
            adapter["pciLocation"]
                .as_str()
                .unwrap_or("PCI location unavailable")
        );
        let label = wide(&label);
        unsafe {
            SendMessageW(box_handle, ADAPTER_ADD_STRING, 0, label.as_ptr() as isize);
        }
        labels.push(adapter.clone());
    }
    if !adapters.is_empty() {
        unsafe {
            SendMessageW(box_handle, ADAPTER_SET_SELECTION, 0, 0);
        }
    }
    *ADAPTERS.lock().unwrap_or_else(|error| error.into_inner()) = labels;
}

fn selectable_adapters(state: &Value) -> Vec<Value> {
    let mut adapters = state["adapters"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|adapter| {
            adapter["adapterId"]
                .as_str()
                .is_some_and(|id| !id.trim().is_empty())
                && parse_pci_location(adapter["pciLocation"].as_str().unwrap_or_default())
                    .is_some()
        })
        .cloned()
        .collect::<Vec<_>>();
    adapters.sort_by_key(|adapter| {
        parse_pci_location(adapter["pciLocation"].as_str().unwrap_or_default())
            .unwrap_or((u32::MAX, u32::MAX, u32::MAX))
    });
    adapters
}

fn parse_pci_location(location: &str) -> Option<(u32, u32, u32)> {
    let lower = location.to_ascii_lowercase();
    let number_after = |label: &str| {
        let start = lower.find(label)? + label.len();
        let digits = lower[start..]
            .trim_start()
            .chars()
            .take_while(char::is_ascii_digit)
            .collect::<String>();
        (!digits.is_empty()).then(|| digits.parse::<u32>().ok()).flatten()
    };
    Some((
        number_after("pci bus ")?,
        number_after("device ")?,
        number_after("function ")?,
    ))
}

fn control_text(handle: isize) -> String {
    if handle == 0 {
        return String::new();
    }
    let length = unsafe { GetWindowTextLengthW(handle) }.clamp(0, 32767) as usize;
    let mut buffer = vec![0u16; length + 1];
    let read = unsafe { GetWindowTextW(handle, buffer.as_mut_ptr(), buffer.len() as i32) };
    String::from_utf16_lossy(&buffer[..read.clamp(0, length as i32) as usize])
        .trim()
        .to_owned()
}

fn selected_adapter_id() -> String {
    let handle = ADAPTER_BOX.load(Ordering::Relaxed);
    if handle == 0 {
        return String::new();
    }
    let selected = unsafe { SendMessageW(handle, ADAPTER_GET_SELECTION, 0, 0) };
    if selected < 0 {
        return String::new();
    }
    ADAPTERS
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .get(selected as usize)
        .and_then(|adapter| adapter["adapterId"].as_str())
        .unwrap_or_default()
        .to_owned()
}

fn profile_inputs() -> (String, String, String) {
    (
        control_text(NAME_EDIT.load(Ordering::Relaxed)),
        control_text(PATH_EDIT.load(Ordering::Relaxed)),
        selected_adapter_id(),
    )
}

fn action_result(result: Result<Value, String>) {
    match result {
        Ok(value) => {
            let message = if value["checked"].as_bool() == Some(true) {
                runtime_summary(&value)
            } else {
                value["message"]
                    .as_str()
                    .or_else(|| {
                        if value["saved"].as_bool() == Some(true) {
                            Some("Profile saved.")
                        } else if value["removed"].as_bool() == Some(true) {
                            Some("Profile removed.")
                        } else if value["applied"].as_bool() == Some(true) {
                            Some("GPU preference applied.")
                        } else {
                            None
                        }
                    })
                    .unwrap_or("Request completed.")
                    .to_owned()
            };
            match manager_state() {
                Ok(state) => {
                    populate_adapters(&state);
                    set_output(&format!("{message}\r\n\r\n{}", manager_summary(&state)));
                }
                Err(error) => {
                    let logging = log_error(&error).err();
                    let mut output =
                        format!("{message}\r\n\r\nGPU Manager refresh failed:\r\n{error}");
                    if let Some(logging) = logging {
                        output.push_str("\r\n\r\nLogging failed: ");
                        output.push_str(&logging);
                    }
                    set_output(&output);
                }
            }
        }
        Err(error) => {
            let logging = log_error(&error).err();
            let mut message = format!("GPU Manager action failed:\r\n{error}");
            if let Some(logging) = logging {
                message.push_str("\r\n\r\nLogging failed: ");
                message.push_str(&logging);
            }
            set_output(&message);
        }
    }
}

fn browse_executable() {
    match api_request("GET", "/v1/gpu/file-picker/executable", None) {
        Ok(value) => {
            if let Some(path) = value["path"].as_str() {
                let text = wide(path);
                unsafe {
                    SetWindowTextW(PATH_EDIT.load(Ordering::Relaxed), text.as_ptr());
                }
            } else if value["cancelled"].as_bool() != Some(true) {
                set_output("The executable picker returned no path and was not cancelled.");
            }
        }
        Err(error) => action_result(Err(error)),
    }
}

fn save_profile() {
    let (name, exe_path, selected_adapter_id) = profile_inputs();
    if name.is_empty() || exe_path.is_empty() {
        set_output("Enter a profile name and executable path before saving.");
        return;
    }
    action_result(api_request(
        "POST",
        "/v1/gpu/profiles/save",
        Some(
            &serde_json::json!({"name":name,"exePath":exe_path,"selectedAdapterId":selected_adapter_id}),
        ),
    ));
}

fn apply_preference() {
    let (_, exe_path, selected_adapter_id) = profile_inputs();
    if exe_path.is_empty() || selected_adapter_id.is_empty() {
        set_output("Choose an executable path and a discovered GPU adapter before applying.");
        return;
    }
    action_result(api_request(
        "POST",
        "/v1/gpu/preference/apply",
        Some(&serde_json::json!({"exePath":exe_path,"selectedAdapterId":selected_adapter_id})),
    ));
}

fn reset_preference() {
    let (_, exe_path, _) = profile_inputs();
    if exe_path.is_empty() {
        set_output("Choose an executable path before resetting its Windows GPU preference.");
        return;
    }
    action_result(api_request(
        "POST",
        "/v1/gpu/preference/remove",
        Some(&serde_json::json!({"exePath":exe_path})),
    ));
}

fn remove_profile() {
    let (_, exe_path, _) = profile_inputs();
    if exe_path.is_empty() {
        set_output("Choose an executable path before removing its profile.");
        return;
    }
    action_result(api_request(
        "POST",
        "/v1/gpu/profiles/remove",
        Some(&serde_json::json!({"exePath":exe_path})),
    ));
}

fn check_runtime() {
    let (_, exe_path, _) = profile_inputs();
    if exe_path.is_empty() {
        set_output("Choose an executable path before checking runtime GPU use.");
        return;
    }
    action_result(api_request(
        "POST",
        "/v1/gpu/runtime/check",
        Some(&serde_json::json!({"exePath":exe_path})),
    ));
}

fn restore_latest_backup() {
    let (_, exe_path, _) = profile_inputs();
    if exe_path.is_empty() {
        set_output("Choose an executable path before restoring its latest GPU preference backup.");
        return;
    }
    let state = match manager_state() {
        Ok(state) => state,
        Err(error) => {
            action_result(Err(error));
            return;
        }
    };
    let backup = state["backups"]
        .as_array()
        .and_then(|backups| latest_backup_for_executable(backups, &exe_path));
    let Some(backup) = backup else {
        set_output("No saved Windows GPU preference backup was found for this executable.");
        return;
    };
    let Some(timestamp_utc) = backup["timestampUtc"].as_str() else {
        set_output("The latest GPU preference backup has no timestamp; nothing was restored.");
        return;
    };
    action_result(api_request(
        "POST",
        "/v1/gpu/backups/restore",
        Some(&serde_json::json!({"valueName":exe_path,"timestampUtc":timestamp_utc})),
    ));
}

fn latest_backup_for_executable<'a>(backups: &'a [Value], exe_path: &str) -> Option<&'a Value> {
    backups
        .iter()
        .filter(|backup| {
            backup["valueName"]
                .as_str()
                .map_or(false, |name| name.eq_ignore_ascii_case(exe_path))
        })
        .max_by_key(|backup| backup["timestampUtc"].as_str().unwrap_or_default())
}

fn show_running_games() {
    match api_request("GET", "/v1/gpu/running-games", None) {
        Ok(value) => {
            let mut output =
                String::from("Visible running games (choose a path to save a profile):\r\n\r\n");
            for game in value["games"].as_array().into_iter().flatten() {
                output.push_str(game["name"].as_str().unwrap_or("Unknown"));
                output.push_str("\r\n  ");
                output.push_str(game["exePath"].as_str().unwrap_or(""));
                output.push_str("\r\n");
            }
            if value["games"]
                .as_array()
                .map_or(true, |games| games.is_empty())
            {
                output.push_str("No visible running games were found.");
            }
            set_output(&output);
        }
        Err(error) => action_result(Err(error)),
    }
}

fn set_output(text: &str) {
    let output = OUTPUT.load(Ordering::Relaxed);
    if output != 0 {
        let text = wide(text);
        unsafe {
            SetWindowTextW(output, text.as_ptr());
        }
    }
}

fn manager_summary(state: &Value) -> String {
    let mut output = String::from("ShadowPlay NEXT Graphics\r\n\r\n");
    output.push_str(if state["telemetryAvailable"].as_bool() == Some(true) {
        "GPU telemetry: available\r\n"
    } else {
        "GPU telemetry: not available; runtime GPU use is not verified\r\n"
    });
    if let Some(error) = state["telemetryError"]
        .as_str()
        .filter(|text| !text.is_empty())
    {
        output.push_str("Telemetry status: ");
        output.push_str(error);
        output.push_str("\r\n");
    }
    output.push_str("\r\nDisplay adapters:\r\n");
    for adapter in state["adapters"].as_array().into_iter().flatten() {
        output.push_str("  ");
        output.push_str(adapter["name"].as_str().unwrap_or("Unknown adapter"));
        output.push_str(" [");
        output.push_str(
            adapter["adapterId"]
                .as_str()
                .unwrap_or("identity unavailable"),
        );
        output.push_str("]");
        if adapter["isSystemDefaultDisplayAdapter"].as_bool() == Some(true) {
            output.push_str(" (primary display)");
        }
        if let Some(utilization) = adapter["utilizationPercent"]
            .as_f64()
            .filter(|value| value.is_finite() && (0.0..=100.0).contains(value))
        {
            output.push_str(&format!(" - GPU Engine activity {:.1}%", utilization));
        }
        output.push_str("\r\n");
    }
    if let Some(source) = state["telemetrySource"].as_str() {
        output.push_str("Telemetry source: ");
        output.push_str(source);
        output.push_str("\r\n");
    }
    output.push_str("\r\nGame profiles:\r\n");
    for profile in state["profiles"].as_array().into_iter().flatten() {
        output.push_str("  ");
        output.push_str(profile["name"].as_str().unwrap_or("Unnamed"));
        output.push_str(" - ");
        output.push_str(profile["status"].as_str().unwrap_or("Unknown"));
        if profile["isRunning"].as_bool() == Some(true) {
            output.push_str(" (running)");
        }
        output.push_str("\r\n    ");
        output.push_str(profile["exePath"].as_str().unwrap_or(""));
        output.push_str("\r\n");
    }
    output.push_str("\r\nWindows Graphics app preferences:\r\n");
    for app in state["windowsApps"].as_array().into_iter().flatten() {
        output.push_str("  ");
        output.push_str(app["name"].as_str().unwrap_or("Unknown app"));
        output.push_str(" - ");
        output.push_str(
            app["selectedAdapterId"]
                .as_str()
                .filter(|id| !id.is_empty())
                .unwrap_or("Windows default"),
        );
        output.push_str("\r\n    ");
        output.push_str(app["exePath"].as_str().unwrap_or(""));
        output.push_str("\r\n");
    }
    output
}

fn runtime_summary(result: &Value) -> String {
    let mut output = format!(
        "Runtime GPU check: {}\r\nProcess ID: {}\r\nSampling window: {} ms\r\n{}",
        result["state"].as_str().unwrap_or("Unknown"),
        result["pid"].as_u64().unwrap_or(0),
        result["windowDurationMs"].as_u64().unwrap_or(0),
        result["reason"]
            .as_str()
            .unwrap_or("No diagnostic reason was returned.")
    );
    if let Some(engines) = result["engineTypes"].as_array() {
        let names = engines.iter().filter_map(Value::as_str).collect::<Vec<_>>();
        if !names.is_empty() {
            output.push_str("\r\nObserved engines: ");
            output.push_str(&names.join(", "));
        }
    }
    output.push_str(if result["eventPublished"].as_bool() == Some(true) {
        "\r\nRuntime state delivered to NodeAPI."
    } else {
        "\r\nRuntime state was not delivered to NodeAPI."
    });
    output
}

fn data_log_path() -> Result<PathBuf, String> {
    let local = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .ok_or_else(|| "LOCALAPPDATA is not available.".to_owned())?;
    let exe = std::env::current_exe().map_err(|error| error.to_string())?;
    let root = exe
        .parent()
        .and_then(Path::parent)
        .ok_or_else(|| "Could not resolve the application root.".to_owned())?;
    let root_name = root
        .file_name()
        .ok_or_else(|| "Application root has no name.".to_owned())?
        .to_string_lossy();
    let folder = data_folder(&root_name);
    Ok(local.join(folder).join("Logs").join("NEXT Graphics.log"))
}

pub fn log_error(message: &str) -> Result<(), String> {
    let path = data_log_path()?;
    if let Some(directory) = path.parent() {
        fs::create_dir_all(directory)
            .map_err(|error| format!("Could not create log directory: {error}"))?;
    }
    match fs::metadata(&path) {
        Ok(metadata) if metadata.len() > 8 * 1024 * 1024 => {
            let old = path.with_extension("log.1");
            if old.exists() {
                fs::remove_file(&old)
                    .map_err(|error| format!("Could not rotate old log: {error}"))?;
            }
            fs::rename(&path, old)
                .map_err(|error| format!("Could not rotate active log: {error}"))?;
        }
        Ok(_) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(format!("Could not inspect log file: {error}")),
    }
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .share_mode(0x00000003)
        .open(path)
        .map_err(|error| format!("Could not open log file: {error}"))?;
    writeln!(file, "{} {message}", timestamp())
        .map_err(|error| format!("Could not write log file: {error}"))?;
    file.sync_data()
        .map_err(|error| format!("Could not flush log file: {error}"))
}

pub fn show_error(message: &str) {
    let text: Vec<u16> = message.encode_utf16().chain(Some(0)).collect();
    let title: Vec<u16> = WINDOW_TITLE.encode_utf16().chain(Some(0)).collect();
    unsafe {
        MessageBoxW(0, text.as_ptr(), title.as_ptr(), 0x10);
    }
}

fn data_folder(root_name: &str) -> &'static str {
    if root_name.eq_ignore_ascii_case("Build-DEV") {
        "ShadowPlay NEXT DEV"
    } else if root_name.to_ascii_uppercase().ends_with("-TEST") {
        "ShadowPlay NEXT TEST"
    } else {
        "ShadowPlay NEXT"
    }
}

fn timestamp() -> String {
    let duration = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    let days = (duration.as_secs() / 86_400) as i64;
    let seconds = duration.as_secs() % 86_400;
    let (year, month, day) = civil_from_days(days);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}.{:03}Z",
        seconds / 3600,
        (seconds / 60) % 60,
        seconds % 60,
        duration.subsec_millis()
    )
}

fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let day_of_era = z - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let mut year = year_of_era + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_prime = (5 * day_of_year + 2) / 153;
    let day = day_of_era - (153 * month_prime + 2) / 5 + 1;
    let month = month_prime + if month_prime < 10 { 3 } else { -9 };
    year += i64::from(month <= 2);
    (year, month as u32, day as u32)
}

fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(Some(0)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manager_summary_never_calls_an_unverified_adapter_active() {
        let state = serde_json::json!({
            "telemetryAvailable":false,
            "telemetryError":"GPU runtime telemetry has not been migrated.",
            "adapters":[{"name":"Adapter","adapterId":"VEN_10DE&DEV_1B06",
                "isSystemDefaultDisplayAdapter":true}],
            "profiles":[{"name":"Game","status":"Configured","exePath":"C:\\Games\\Game.exe","isRunning":false}]
        });
        let summary = manager_summary(&state);
        assert!(summary.contains("runtime GPU use is not verified"));
        assert!(summary.contains("Adapter [VEN_10DE&DEV_1B06] (primary display)"));
        assert!(summary.contains("Game - Configured"));
        assert!(!summary.contains("GPU verified"));
    }

    #[test]
    fn manager_summary_includes_windows_preferences_without_inferring_runtime_use() {
        let state = serde_json::json!({
            "telemetryAvailable":false,
            "adapters":[],
            "profiles":[],
            "windowsApps":[{"name":"Sample","exePath":"C:\\Games\\Sample.exe","selectedAdapterId":"10DE&1B06"}]
        });
        let summary = manager_summary(&state);
        assert!(summary.contains("Windows Graphics app preferences"));
        assert!(summary.contains("Sample - 10DE&1B06"));
        assert!(summary.contains("runtime GPU use is not verified"));
    }

    #[test]
    fn manager_summary_labels_measured_gpu_engine_activity_as_counter_data() {
        let state = serde_json::json!({
            "telemetryAvailable":true,
            "telemetrySource":"Windows GPU Engine performance counters (PDH)",
            "adapters":[{"name":"GPU","adapterId":"VEN_10DE&DEV_1B06",
                "utilizationPercent":42.5}],
            "profiles":[]
        });
        let summary = manager_summary(&state);
        assert!(summary.contains("GPU Engine activity 42.5%"));
        assert!(summary.contains("Windows GPU Engine performance counters (PDH)"));
    }

    #[test]
    fn runtime_result_displays_unknown_and_event_delivery_truthfully() {
        let summary = runtime_summary(&serde_json::json!({
            "checked":true,"state":"Unknown","pid":12,"windowDurationMs":740,
            "reason":"No 3D sample","engineTypes":["copy"],"eventPublished":false
        }));
        assert!(summary.contains("Runtime GPU check: Unknown"));
        assert!(summary.contains("No 3D sample"));
        assert!(summary.contains("was not delivered"));
    }

    #[test]
    fn api_response_parser_accepts_live_manager_sized_payloads() {
        let body = format!(r#"{{"payload":"{}"}}"#, "x".repeat(1_500_000));
        let response = format!(
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{}",
            body.len(),
            body
        );
        let value = parse_api_response(response.as_bytes()).unwrap();
        assert_eq!(value["payload"].as_str().unwrap().len(), 1_500_000);
    }

    #[test]
    fn api_response_parser_keeps_a_bounded_response_limit() {
        let response = vec![b'x'; MAX_API_RESPONSE_BYTES + 1];
        assert_eq!(
            parse_api_response(&response).unwrap_err(),
            "Container API response exceeded the 4 MiB limit."
        );
    }

    #[test]
    fn graphics_adapter_picker_excludes_virtual_and_unidentified_adapters() {
        let state = serde_json::json!({
            "adapters": [
                {"name":"GTX 1080 Ti","adapterId":"VEN_10DE&DEV_1B06&SUBSYS_120F10DE",
                    "pciLocation":"PCI bus 4, device 0, function 0"},
                {"name":"Parsec Virtual Display Adapter","adapterId":"","pciLocation":""},
                {"name":"GTX 1080 Ti","adapterId":"VEN_10DE&DEV_1B06&SUBSYS_85F11043",
                    "pciLocation":"PCI bus 1, device 0, function 0"},
                {"name":"spacedesk Graphics Adapter","adapterId":"","pciLocation":""}
            ]
        });
        let adapters = selectable_adapters(&state);
        assert_eq!(adapters.len(), 2);
        assert_eq!(
            adapters[0]["adapterId"],
            "VEN_10DE&DEV_1B06&SUBSYS_85F11043"
        );
        assert_eq!(
            adapters[1]["adapterId"],
            "VEN_10DE&DEV_1B06&SUBSYS_120F10DE"
        );
    }

    #[test]
    fn restore_backup_selection_is_scoped_to_the_requested_executable_and_latest_timestamp() {
        let backups = serde_json::json!([
            {"valueName":"C:\\Games\\Other.exe","timestampUtc":"2026-12-22T00:00:00Z"},
            {"valueName":"C:\\Games\\Game.exe","timestampUtc":"2026-12-20T00:00:00Z"},
            {"valueName":"c:\\games\\game.exe","timestampUtc":"2026-12-21T00:00:00Z"}
        ]);
        let selected =
            latest_backup_for_executable(backups.as_array().unwrap(), "C:\\Games\\Game.exe")
                .unwrap();
        assert_eq!(selected["timestampUtc"], "2026-12-21T00:00:00Z");
        assert!(latest_backup_for_executable(
            backups.as_array().unwrap(),
            "C:\\Games\\Missing.exe",
        )
        .is_none());
    }

    #[test]
    fn data_root_classification_is_separate_for_dev_test_and_product() {
        assert_eq!(data_folder("Build-DEV"), "ShadowPlay NEXT DEV");
        assert_eq!(data_folder("Build-TEST"), "ShadowPlay NEXT TEST");
        assert_eq!(data_folder("4.10.1001.1 [CBT1]"), "ShadowPlay NEXT");
    }
}
