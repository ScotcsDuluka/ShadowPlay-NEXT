#![cfg_attr(windows, windows_subsystem = "windows")]

mod hotkeys;
mod capture_ui;
mod language;
mod theme;
mod remote_overlay;
mod gallery_storage;
#[path = "../../NEXT Worker/src/game_profiles.rs"]
mod next_worker;
#[path = "../../NEXT Worker/src/ontology.rs"]
mod ontology_worker;
use next_overlay_backend::{default_data_path, OverlayDataStore, StoreError};
use serde_json::{json, Value};
use std::{
    collections::VecDeque,
    env, fs,
    io::{self, Read, Write},
    net::{TcpListener, TcpStream},
    path::PathBuf,
    sync::{Arc, Condvar, Mutex},
    thread,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

const BACKEND_ADDR: &str = "127.0.0.1:59015";
const MAX_REQUEST_BYTES: usize = 1_064_960;
const MAX_HEADER_BYTES: usize = 16_384;
const MAX_EVENTS: usize = 256;
const MAX_EVENT_TEXT_BYTES: usize = 16_384;
const EVENT_WAIT: Duration = Duration::from_millis(2_500);
const OPEN_SHARE_WAIT: Duration = Duration::from_millis(225);
const HOTKEY_NAMES: &[&str] = &[
    "OpenShare",
    "PTT",
    "FPS",
    "Screenshot",
    "RecordSave",
    "RecordToggle",
    "BroadcastToggle",
    "BroadcastPauseToggle",
    "CameraToggle",
    "MicToggle",
    "DVRToggle",
    "InstantReplayToggle",
    "CommentsToggle",
    "OverlayASwitch",
    "OverlayBSwitch",
    "OverlayCSwitch",
    "ModsUI",
    "ModsToggle",
    "ModsPreset1",
    "ModsPreset2",
    "ModsPreset3",
    "NvCameraUI",
    "OcToolUIToggle",
    "OverlayFocus",
    "PMOCOverlayCycle",
    "PMOCOverlayVisibility",
    "PMOCLoggingToggle",
    "PMOCResetAverageMetrics",
];
const HOTKEY_DEFAULTS: &[(&str, &[u64])] = &[
    ("OpenShare", &[18, 90]),
    ("Screenshot", &[18, 112]),
    ("RecordToggle", &[18, 120]),
    ("RecordSave", &[18, 121]),
    ("DVRToggle", &[18, 16, 121]),
    ("InstantReplayToggle", &[18, 117]),
    ("BroadcastToggle", &[18, 119]),
    ("BroadcastPauseToggle", &[16, 18, 119]),
    ("CameraToggle", &[18, 67]),
    ("MicToggle", &[18, 77]),
    ("FPS", &[18, 82]),
    ("CommentsToggle", &[18, 88]),
    ("ModsUI", &[18, 114]),
    ("ModsToggle", &[16, 18, 114]),
    ("NvCameraUI", &[18, 113]),
    ("OverlayFocus", &[18, 16, 84]),
];

struct Request {
    method: String,
    path: String,
    body: Vec<u8>,
    headers: Vec<(String, String)>,
}

impl Request {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(header, _)| header == name)
            .map(|(_, value)| value.as_str())
    }
}

struct RuntimeState {
    store: OverlayDataStore,
    remote_overlay: remote_overlay::State,
    open_share: bool,
    panel_owned: bool,
    pending_panel: Option<(String, std::time::Instant)>,
    game_profiles: next_worker::Worker,
    ontology: ontology_worker::Worker,
    theme: theme::Session,
    hotkey_epoch: u64,
    hotkey_capture: Option<hotkeys::CaptureLease>,
    picker_modal: bool,
    hotkey_monitor_sequences: std::collections::HashMap<String, (u64, std::time::Instant)>,
    events: VecDeque<Value>,
    next_event_id: u64,
    control_token: Option<String>,
}

struct SharedState {
    runtime: Mutex<RuntimeState>,
    changed: Condvar,
}

// Native file picker owns an independent transient lock. It is not the
// shortcut-editor lease and does not change persisted hotkey preferences.
struct PickerModalGuard(Arc<SharedState>);
impl PickerModalGuard {
    fn begin(state: &Arc<SharedState>)->Option<Self> {
        let mut rt=state.runtime.lock().ok()?;
        if rt.picker_modal {return None}
        rt.picker_modal=true;
        rt.hotkey_epoch=rt.hotkey_epoch.wrapping_add(1);
        state.changed.notify_all();
        Some(Self(state.clone()))
    }
}
impl Drop for PickerModalGuard {
    fn drop(&mut self){
        let mut rt=self.0.runtime.lock().unwrap_or_else(|e|e.into_inner());
        rt.picker_modal=false;
        rt.hotkey_epoch=rt.hotkey_epoch.wrapping_add(1);
        self.0.changed.notify_all();
    }
}

enum RequestError {
    BadRequest,
    TooLarge,
}

fn main() {
    if let Err(error) = run() {
        eprintln!("NEXT Backend failed: {error}");
        std::process::exit(1);
    }
}

fn run() -> io::Result<()> {
    let data_path = default_data_path()?;
    let store = OverlayDataStore::open(data_path)
        .map_err(|error| io::Error::new(io::ErrorKind::Other, format!("{error:?}")))?;
    let runtime = RuntimeState {
        store,
        remote_overlay: remote_overlay::State::default(),
        open_share: false,
        panel_owned: false,
        pending_panel: None,
        game_profiles: next_worker::Worker::new(),
        ontology: ontology_worker::Worker::new(),
        theme: theme::Session::default(),
        hotkey_capture: None,
        picker_modal: false,
        hotkey_monitor_sequences: std::collections::HashMap::new(),
        hotkey_epoch: SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos() as u64,
        events: VecDeque::new(),
        next_event_id: 0,
        control_token: load_control_token()?,
    };
    let state = Arc::new(SharedState {
        runtime: Mutex::new(runtime),
        changed: Condvar::new(),
    });
    theme::watch(Arc::clone(&state));
    gallery_storage::watch_capture(Arc::clone(&state));
    watch_remote_overlay(Arc::clone(&state));
    let listener = TcpListener::bind(BACKEND_ADDR)?;
    for stream in listener.incoming() {
        match stream {
            Ok(stream) => {
                let state = Arc::clone(&state);
                thread::spawn(move || {
                    let _ = handle_connection(stream, state);
                });
            }
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(error),
        }
    }
    Ok(())
}

fn update_remote_overlay(state:&SharedState, observed:remote_overlay::State){
    let Ok(mut rt)=state.runtime.lock() else {return};
    let changed=rt.remote_overlay.enabled!=observed.enabled;
    rt.remote_overlay=observed;
    if changed {
        rt.hotkey_epoch=rt.hotkey_epoch.wrapping_add(1);
        if !rt.remote_overlay.enabled {
            let was_open=rt.open_share; let had_panel=rt.pending_panel.take().is_some();
            rt.open_share=false;rt.panel_owned=false;
            let _=hotkeys::clear(&mut rt);
            if was_open || had_panel { let _=publish_open_share_event(&mut rt,if was_open {"close"}else{"cancelPanel"}); }
        }
        state.changed.notify_all();
    }
}
fn watch_remote_overlay(state:Arc<SharedState>){
    thread::spawn(move||loop{
        // HTTPS request is never performed under the Overlay state mutex.
        update_remote_overlay(&state,remote_overlay::State::from_result(remote_overlay::fetch()));
        thread::sleep(remote_overlay::POLL_INTERVAL);
    });
}

fn handle_connection(mut stream: TcpStream, state: Arc<SharedState>) -> io::Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(3)))?;
    stream.set_write_timeout(Some(Duration::from_secs(3)))?;
    let request = match read_request(&mut stream) {
        Ok(request) => request,
        Err(RequestError::BadRequest) => {
            return send_json(&mut stream, 400, json!({"error":"bad_request"}))
        }
        Err(RequestError::TooLarge) => {
            return send_json(&mut stream, 413, json!({"error":"request_too_large"}))
        }
    };

    let path = request.path.split('?').next().unwrap_or("");
    if path.starts_with(ontology_worker::INTERNAL_PREFIX) {
        let worker={
            let runtime=state.runtime.lock().map_err(|_|io::Error::other("Overlay state lock"))?;
            if !control_token_matches(&runtime,&request){return send_json(&mut stream,403,json!({"error":"control_denied"}))}
            runtime.ontology.clone()
        };
        let (status,value)=worker.handle(&request.method,path,&request.body);
        return send_json(&mut stream,status,value);
    }
    if path.starts_with(next_worker::INTERNAL_PREFIX) {
        let worker = {
            let runtime = state.runtime.lock().map_err(|_| io::Error::other("Overlay Backend state lock is poisoned"))?;
            if !control_token_matches(&runtime,&request) {return send_json(&mut stream,403,json!({"error":"control_denied"}));}
            runtime.game_profiles.clone()
        };
        if request.path=="/v1/internal/game-profiles/file-picker/executable" && request.method=="GET" && request.body.is_empty(){
            let Some(_picker_guard)=PickerModalGuard::begin(&state) else {return send_json(&mut stream,409,json!({"error":"file_picker_already_open"}));};
            let (status,value)=worker.handle(&request.method,&request.path,&request.body);
            drop(_picker_guard);
            return send_json(&mut stream,status,value);
        }
        let (status,value)=worker.handle(&request.method,&request.path,&request.body);
        return send_json(&mut stream,status,value);
    }
    match (request.method.as_str(), path) {
        ("GET", "/health") => send_json(
            &mut stream,
            200,
            json!({"ok":true,"service":"NEXT Backend","schemaVersion":1}),
        ),
        ("GET" | "POST", "/v1/language" | "/v1/language/native")
        | ("POST", "/v1/language/system-info") => {
            language::handle(&mut stream, &request, &state, path)
        }
        ("POST", path) if path.starts_with("/v1/internal/gallery/") => gallery_storage::handle(&mut stream, &request, &state, path.trim_start_matches("/v1/internal/gallery/")),
        ("GET" | "POST", "/v1/theme" | "/v1/theme/native") => {
            theme::handle(&mut stream, &request, &state, path)
        }
        ("GET", "/v1/overlay-data") => {
            let runtime = state.runtime.lock().map_err(|_| {
                io::Error::new(
                    io::ErrorKind::Other,
                    "Overlay Backend state lock is poisoned",
                )
            })?;
            send_json(&mut stream, 200, runtime.store.snapshot())
        }
        ("PUT", "/v1/overlay-data") => {
            let body = match parse_json(&request.body) {
                Ok(body) => body,
                Err(()) => return send_json(&mut stream, 400, json!({"error":"invalid_json"})),
            };
            let expected = match expected_revision(&body) {
                Some(revision) => revision,
                None => {
                    return send_json(
                        &mut stream,
                        400,
                        json!({"error":"expectedRevision_required"}),
                    )
                }
            };
            let values = match body.get("values") {
                Some(values) => values.clone(),
                None => return send_json(&mut stream, 400, json!({"error":"values_required"})),
            };
            let mut runtime = state.runtime.lock().map_err(|_| {
                io::Error::new(
                    io::ErrorKind::Other,
                    "Overlay Backend state lock is poisoned",
                )
            })?;
            if !theme::generic_replace_allowed(&runtime.store.snapshot(), &values) {
                return send_json(
                    &mut stream,
                    400,
                    json!({"error":"theme_requires_dedicated_endpoint"}),
                );
            }
            if !language::generic_replace_allowed(&runtime.store.snapshot(), &values) {
                return send_json(
                    &mut stream,
                    400,
                    json!({"error":"language_requires_dedicated_endpoint"}),
                );
            }
            match runtime.store.replace(expected, values) {
                Ok(snapshot) => {
                    state.changed.notify_all();
                    send_json(&mut stream, 200, snapshot)
                }
                Err(error) => send_store_error(&mut stream, error),
            }
        }
        ("PATCH", "/v1/overlay-data") => {
            let body = match parse_json(&request.body) {
                Ok(body) => body,
                Err(()) => return send_json(&mut stream, 400, json!({"error":"invalid_json"})),
            };
            let expected = match expected_revision(&body) {
                Some(revision) => revision,
                None => {
                    return send_json(
                        &mut stream,
                        400,
                        json!({"error":"expectedRevision_required"}),
                    )
                }
            };
            let patch = match body.get("patch") {
                Some(patch) => patch.clone(),
                None => return send_json(&mut stream, 400, json!({"error":"patch_required"})),
            };
            let mut runtime = state.runtime.lock().map_err(|_| {
                io::Error::new(
                    io::ErrorKind::Other,
                    "Overlay Backend state lock is poisoned",
                )
            })?;
            if patch.get("theme").is_some() {
                return send_json(
                    &mut stream,
                    400,
                    json!({"error":"theme_requires_dedicated_endpoint"}),
                );
            }
            if patch.get("locale").is_some() {
                return send_json(
                    &mut stream,
                    400,
                    json!({"error":"language_requires_dedicated_endpoint"}),
                );
            }
            match runtime.store.patch(expected, patch) {
                Ok(snapshot) => {
                    state.changed.notify_all();
                    send_json(&mut stream, 200, snapshot)
                }
                Err(error) => send_store_error(&mut stream, error),
            }
        }
        ("GET", "/events") => handle_events(&mut stream, &request, &state),
        ("POST", "/Backend/v.1.0/ContainerEvents") => {
            handle_container_events(&mut stream, &request, &state)
        }
        ("POST", path) if path.starts_with("/Backend/v.1.0/CaptureUI/") =>
            capture_ui::handle(&mut stream,&request,&state,path.trim_start_matches("/Backend/v.1.0/CaptureUI/")),
        ("POST", path) if path.starts_with("/Backend/v.1.0/HotkeyUI/") => hotkeys::handle(
            &mut stream,
            &request,
            &state,
            path.trim_start_matches("/Backend/v.1.0/HotkeyUI/"),
        ),
        ("GET", "/Backend/v.1.0/HotkeyConfig") => {
            handle_hotkey_config(&mut stream, &request, &state)
        }
        ("GET", "/Backend/v.1.0/ServiceStatus") => {
            let status=state.runtime.lock().map_err(|_|io::Error::other("Overlay state lock"))?.remote_overlay.json();
            send_json(&mut stream,200,status)
        }
        ("GET", "/Backend/v.1.0/OpenShare") => handle_open_share_get(&mut stream, &request, &state),
        ("POST", "/Backend/v.1.0/OpenShare") => {
            handle_open_share_post(&mut stream, &request, &state)
        }
        ("POST", "/") if request.path.contains("?hk=") => {
            handle_hotkey_fire(&mut stream, &request, &state)
        }
        ("GET" | "PUT" | "PATCH", _) => send_json(&mut stream, 404, json!({"error":"not_found"})),
        _ => send_json(&mut stream, 405, json!({"error":"method_not_allowed"})),
    }
}

fn read_request(stream: &mut TcpStream) -> Result<Request, RequestError> {
    let mut bytes = Vec::new();
    let mut block = [0u8; 4096];
    let header_end = loop {
        if let Some(index) = find_header_end(&bytes) {
            break index;
        }
        if bytes.len() >= MAX_HEADER_BYTES {
            return Err(RequestError::BadRequest);
        }
        let read = stream
            .read(&mut block)
            .map_err(|_| RequestError::BadRequest)?;
        if read == 0 {
            return Err(RequestError::BadRequest);
        }
        bytes.extend_from_slice(&block[..read]);
        if bytes.len() > MAX_REQUEST_BYTES {
            return Err(RequestError::TooLarge);
        }
    };
    if header_end > MAX_HEADER_BYTES {
        return Err(RequestError::BadRequest);
    }

    let (method, path, content_length, headers) = {
        let header =
            std::str::from_utf8(&bytes[..header_end]).map_err(|_| RequestError::BadRequest)?;
        let mut lines = header.split("\r\n");
        let mut request_line = lines
            .next()
            .ok_or(RequestError::BadRequest)?
            .split_whitespace();
        let method = request_line.next().ok_or(RequestError::BadRequest)?;
        let path = request_line.next().ok_or(RequestError::BadRequest)?;
        if request_line
            .next()
            .is_none_or(|version| !version.starts_with("HTTP/1."))
        {
            return Err(RequestError::BadRequest);
        }
        let mut content_length = 0usize;
        let mut headers = Vec::new();
        for line in lines {
            let (name, value) = line.split_once(':').ok_or(RequestError::BadRequest)?;
            let name = name.trim().to_ascii_lowercase();
            if name.is_empty() || headers.iter().any(|(header, _)| header == &name) {
                return Err(RequestError::BadRequest);
            }
            if name == "transfer-encoding" {
                return Err(RequestError::BadRequest);
            }
            if name == "content-length" {
                content_length = value
                    .trim()
                    .parse::<usize>()
                    .map_err(|_| RequestError::BadRequest)?;
            }
            headers.push((name, value.trim().to_owned()));
        }
        (method.to_owned(), path.to_owned(), content_length, headers)
    };
    if content_length > MAX_REQUEST_BYTES || header_end + 4 + content_length > MAX_REQUEST_BYTES {
        return Err(RequestError::TooLarge);
    }

    let body_start = header_end + 4;
    while bytes.len() < body_start + content_length {
        let read = stream
            .read(&mut block)
            .map_err(|_| RequestError::BadRequest)?;
        if read == 0 {
            return Err(RequestError::BadRequest);
        }
        bytes.extend_from_slice(&block[..read]);
        if bytes.len() > MAX_REQUEST_BYTES {
            return Err(RequestError::TooLarge);
        }
    }
    Ok(Request {
        method,
        path,
        body: bytes[body_start..body_start + content_length].to_vec(),
        headers,
    })
}

fn load_control_token() -> io::Result<Option<String>> {
    let Some(path) = env::var_os("NEXT_OVERLAY_CONTROL_TOKEN_FILE") else {
        return Ok(None);
    };
    let path = PathBuf::from(path);
    if !path.is_absolute() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "NEXT_OVERLAY_CONTROL_TOKEN_FILE must be absolute",
        ));
    }
    let metadata = fs::symlink_metadata(&path)?;
    if metadata.file_type().is_symlink() {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "Overlay control token cannot be a symbolic link",
        ));
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if metadata.file_attributes() & 0x400 != 0 {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "Overlay control token cannot be a reparse point",
            ));
        }
    }
    let mut bytes = Vec::new();
    fs::File::open(path)?.take(81).read_to_end(&mut bytes)?;
    if bytes.len() > 80 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Overlay control token is too large",
        ));
    }
    let value = std::str::from_utf8(&bytes)
        .map_err(|_| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                "Overlay control token is not UTF-8",
            )
        })?
        .trim();
    if !valid_control_token(value) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Overlay control token is invalid",
        ));
    }
    Ok(Some(value.to_owned()))
}

fn valid_control_token(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

fn control_token_matches(runtime: &RuntimeState, request: &Request) -> bool {
    let Some(expected) = runtime.control_token.as_deref() else {
        return false;
    };
    let Some(supplied) = request.header("x-spn-overlay-control") else {
        return false;
    };
    if !valid_control_token(supplied) || supplied.len() != expected.len() {
        return false;
    }
    expected
        .bytes()
        .zip(supplied.bytes())
        .fold(0u8, |difference, (left, right)| difference | (left ^ right))
        == 0
}

fn hotkeys_enabled(runtime: &RuntimeState) -> Option<bool> {
    if !runtime.remote_overlay.enabled || runtime.picker_modal || hotkeys::suspended(runtime) {
        return Some(false);
    }
    let snapshot = runtime.store.snapshot();
    let values = snapshot.get("values")?.as_object()?;
    match values.get("hotkeyMonitor") {
        None => Some(true),
        Some(value) => value.as_bool(),
    }
}

fn push_event(
    runtime: &mut RuntimeState,
    module: &str,
    method: &str,
    text: String,
) -> io::Result<()> {
    runtime.next_event_id = runtime
        .next_event_id
        .checked_add(1)
        .ok_or_else(|| io::Error::other("Crimson event id exhausted"))?;
    if runtime.events.len() == MAX_EVENTS {
        runtime.events.pop_front();
    }
    runtime.events.push_back(json!({
        "id":runtime.next_event_id,
        "module":module,
        "method":method,
        "text":text
    }));
    Ok(())
}

fn publish_open_share_event(runtime: &mut RuntimeState, message: &str) -> io::Result<()> {
    // Only a genuine closed -> open or adopted specialist page warms the cache.
    // Persistent Statistics/Notifier visibility is independent of this main-menu state.
    if runtime.open_share && matches!(message, "open" | "adopt") {runtime.game_profiles.opened();runtime.ontology.refresh();}
    push_event(
        runtime,
        "ShareServer",
        "RegisterWindowStateChangeNotifications",
        json!({"windowMsg":message,"open":runtime.open_share}).to_string(),
    )
}

fn handle_open_share_get(
    stream: &mut TcpStream,
    request: &Request,
    state: &SharedState,
) -> io::Result<()> {
    let known = request.header("x-spn-openshare-wait");
    let mut runtime = state.runtime.lock().map_err(|_| {
        io::Error::new(
            io::ErrorKind::Other,
            "Overlay Backend state lock is poisoned",
        )
    })?;
    let current = if runtime.open_share { "open" } else { "closed" };
    if known == Some(current) {
        let (next, _) = state
            .changed
            .wait_timeout(runtime, OPEN_SHARE_WAIT)
            .map_err(|_| {
                io::Error::new(
                    io::ErrorKind::Other,
                    "Overlay Backend state lock is poisoned",
                )
            })?;
        runtime = next;
    }
    let current = if runtime.open_share { "open" } else { "closed" };
    let owner = if runtime.open_share && runtime.panel_owned { "panel" } else { "share" };
    send_text(stream, 200, current, &[("X-SPN-OpenShare-Watch", "1"), ("X-SPN-OpenShare-Owner", owner), ("X-SPN-Overlay-Enabled", if runtime.remote_overlay.enabled {"true"} else {"false"})])
}

fn handle_open_share_post(
    stream: &mut TcpStream,
    request: &Request,
    state: &SharedState,
) -> io::Result<()> {
    {
        let runtime = state.runtime.lock().map_err(|_| {
            io::Error::new(
                io::ErrorKind::Other,
                "Overlay Backend state lock is poisoned",
            )
        })?;
        if !control_token_matches(&runtime, request) {
            return send_json(stream, 403, json!({"error":"control_denied"}));
        }
    }
    if !request
        .header("content-type")
        .is_some_and(|value| value.eq_ignore_ascii_case("application/json"))
    {
        return send_json(stream, 415, json!({"error":"json_required"}));
    }
    let body = match parse_json(&request.body) {
        Ok(body) => body,
        Err(()) => return send_json(stream, 400, json!({"error":"invalid_json"})),
    };
    let Some(object) = body.as_object() else {
        return send_json(stream, 400, json!({"error":"invalid_mode"}));
    };
    if !(object.len() == 1 || (object.len() == 2 && object.contains_key("cursor"))) {
        return send_json(stream, 400, json!({"error":"invalid_mode"}));
    }
    let adopt = object.get("mode").and_then(Value::as_str) == Some("panel");
    let mode = match object.get("mode") {
        Some(Value::String(value)) if value == "panel" => Some(true),
        Some(Value::Bool(value)) => Some(*value),
        Some(Value::String(value)) if value == "toggle" => None,
        _ => return send_json(stream, 400, json!({"error":"invalid_mode"})),
    };
    let mut runtime = state.runtime.lock().map_err(|_| {
        io::Error::new(
            io::ErrorKind::Other,
            "Overlay Backend state lock is poisoned",
        )
    })?;
    if hotkeys::expire(&mut runtime) {
        state.changed.notify_all();
    }
    if !runtime.remote_overlay.enabled && mode != Some(false) {
        return send_json(stream,409,json!({"error":"overlay_service_disabled"}));
    }
    if mode == Some(false) && hotkeys::clear(&mut runtime) {
        state.changed.notify_all();
    }
    if let Some(cursor) = object.get("cursor") {
        let Some(cursor) = cursor.as_str() else {
            return send_json(stream, 400, json!({"error":"invalid_cursor"}));
        };
        if mode.is_some() || !valid_cursor(cursor) {
            return send_json(stream, 400, json!({"error":"invalid_cursor"}));
        }
        if hotkey_config_snapshot(&runtime)
            .and_then(|v| v["cursor"].as_str().map(str::to_owned))
            .as_deref()
            != Some(cursor)
        {
            return send_json(stream, 409, json!({"error":"stale_hotkey_cursor"}));
        }
    }
    let before = runtime.open_share;
    let pending_visible = runtime.pending_panel.as_ref().is_some_and(|(_,t)| t.elapsed() <= Duration::from_secs(5));
    if adopt {
        if before { return send_json(stream, 200, json!({"ok":true,"open":true})); }
        if !runtime.pending_panel.as_ref().is_some_and(|(_, t)| t.elapsed() <= Duration::from_secs(5)) {
            runtime.pending_panel = None;
            return send_json(stream, 409, json!({"error":"no_pending_specialist_panel"}));
        }
    }
    runtime.pending_panel = None;
    let next = match mode {
        Some(value) => value,
        None => {
            if hotkeys_enabled(&runtime) != Some(true) {
                return send_json(stream, 409, json!({"error":"hotkeys_disabled"}));
            }
            !before && !pending_visible
        }
    };
    let cancel_pending = !before && !next && pending_visible;
    if before != next || cancel_pending {
        if runtime.next_event_id == u64::MAX {
            return send_json(stream, 503, json!({"error":"event_id_exhausted"}));
        }
        runtime.open_share = next;
        runtime.panel_owned = next && adopt;
        // Panel adoption changes native visibility without toggling a route.
        let event = if cancel_pending { "cancelPanel" } else if adopt { "adopt" } else if next { "open" } else { "close" };
        if let Err(error) = publish_open_share_event(&mut runtime, event) {
            return send_json(
                stream,
                503,
                json!({"error":"event_publish_failed","message":error.to_string()}),
            );
        }
        state.changed.notify_all();
    }
    send_json(stream, 200, json!({"ok":true,"open":runtime.open_share}))
}

fn handle_hotkey_config(
    stream: &mut TcpStream,
    request: &Request,
    state: &SharedState,
) -> io::Result<()> {
    let after = query_value(&request.path, "after");
    if after.is_some_and(|cursor| !valid_cursor(cursor)) {
        return send_json(stream, 400, json!({"error":"invalid_cursor"}));
    }
    let deadline = std::time::Instant::now() + EVENT_WAIT;
    let mut runtime = state.runtime.lock().map_err(|_| {
        io::Error::new(
            io::ErrorKind::Other,
            "Overlay Backend state lock is poisoned",
        )
    })?;
    loop {
        if hotkeys::expire(&mut runtime) {
            state.changed.notify_all();
        }
        let snapshot = hotkey_config_snapshot(&runtime);
        let Some(snapshot) = snapshot else {
            return send_json(stream, 503, json!({"error":"hotkey_config_unavailable"}));
        };
        let cursor = snapshot["cursor"].as_str().unwrap_or("");
        if after != Some(cursor) {
            return send_json(stream, 200, snapshot);
        }
        let remaining = deadline.saturating_duration_since(std::time::Instant::now());
        if remaining.is_zero() {
            return send_empty(stream, 204);
        }
        let (next, result) = state
            .changed
            .wait_timeout(runtime, remaining)
            .map_err(|_| {
                io::Error::new(
                    io::ErrorKind::Other,
                    "Overlay Backend state lock is poisoned",
                )
            })?;
        runtime = next;
        if result.timed_out() {
            return send_empty(stream, 204);
        }
    }
}

fn hotkey_config_snapshot(runtime: &RuntimeState) -> Option<Value> {
    let snapshot = runtime.store.snapshot();
    let revision = snapshot.get("revision")?.as_u64()?;
    let values = snapshot.get("values")?.as_object()?;
    let custom = match values.get("hotkeys") {
        None => None,
        Some(Value::Object(hotkeys)) => Some(hotkeys),
        Some(_) => return None,
    };
    let mut hotkeys = serde_json::Map::new();
    for name in HOTKEY_NAMES {
        // Keep an explicit unbound entry for dormant actions. This protects
        // even an older SPHelper whose fallback defaults would revive omissions.
        // The stored override and GetHotkeyShortcut compatibility value remain.
        if !hotkeys::is_active(name) {
            hotkeys.insert(name.to_ascii_lowercase(), json!([]));
            continue;
        }
        let override_value = custom.and_then(|values| {
            values
                .iter()
                .find(|(key, _)| hotkeys::canonical(key) == Some(*name))
                .map(|(_, value)| value)
        });
        let keys = match override_value {
            Some(value) => json!(hotkeys::normalize(value).unwrap_or_default()),
            None => match HOTKEY_DEFAULTS.iter().find(|(key, _)| key == name) {
                Some((_, keys)) => json!(keys),
                None => continue,
            },
        };
        hotkeys.insert(name.to_ascii_lowercase(), keys);
    }
    let enabled = hotkeys_enabled(runtime)?;
    Some(json!({
        "cursor":format!("{:016x}-{revision}",runtime.hotkey_epoch),
        "enabled":enabled,
        "generation":revision,
        "hotkeys":hotkeys
    }))
}

fn valid_cursor(cursor: &str) -> bool {
    let Some((epoch, revision)) = cursor.split_once('-') else {
        return false;
    };
    epoch.len() == 16
        && epoch
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
        && !revision.is_empty()
        && revision.len() <= 15
        && revision.bytes().all(|byte| byte.is_ascii_digit())
}

fn handle_hotkey_fire(
    stream: &mut TcpStream,
    request: &Request,
    state: &SharedState,
) -> io::Result<()> {
    let action = query_value(&request.path, "hk").unwrap_or("");
    if !HOTKEY_NAMES.contains(&action) {
        return send_json(stream, 400, json!({"error":"invalid_hotkey"}));
    }
    let mut runtime = state.runtime.lock().map_err(|_| {
        io::Error::new(
            io::ErrorKind::Other,
            "Overlay Backend state lock is poisoned",
        )
    })?;
    if !control_token_matches(&runtime, request) {
        return send_json(stream, 403, json!({"error":"control_denied"}));
    }
    if hotkeys::expire(&mut runtime) {
        state.changed.notify_all();
    }
    if hotkeys_enabled(&runtime) != Some(true) {
        return send_json(stream, 409, json!({"error":"hotkeys_disabled"}));
    }
    if let Some(cursor) = query_value(&request.path, "cursor") {
        if !valid_cursor(cursor) {
            return send_json(stream, 400, json!({"error":"invalid_cursor"}));
        }
        if hotkey_config_snapshot(&runtime)
            .and_then(|v| v["cursor"].as_str().map(str::to_owned))
            .as_deref()
            != Some(cursor)
        {
            return send_json(stream, 409, json!({"error":"stale_hotkey_cursor"}));
        }
    }
    // One command owner. Never publish RecordToggle to OSC after invoking the gateway.
    if action=="RecordToggle" {
        drop(runtime);
        return capture_ui::toggle(stream);
    }
    if action.eq_ignore_ascii_case("OpenShare") {
        let pending_visible = runtime.pending_panel.as_ref().is_some_and(|(_,t)| t.elapsed() <= Duration::from_secs(5));
        let cancel_pending = !runtime.open_share && pending_visible;
        let next = !runtime.open_share && !pending_visible;
        if runtime.next_event_id == u64::MAX {
            return send_json(stream, 503, json!({"error":"event_id_exhausted"}));
        }
        runtime.pending_panel = None;
        runtime.panel_owned = false;
        runtime.open_share = next;
        publish_open_share_event(&mut runtime, if cancel_pending { "cancelPanel" } else if next { "open" } else { "close" })?;
    } else {
        let Some(native_action) = hotkeys::event_name(action) else {
            return send_json(
                stream,
                501,
                json!({"error":"hotkey_action_provider_unavailable","action":action}),
            );
        };
        // Only visibility-bearing specialist page hotkeys can request adoption.
        // Actual page acknowledgement must still arrive before open_share changes.
        if matches!(action, "ModsUI" | "NvCameraUI") && !runtime.open_share {
            if runtime.pending_panel.as_ref().is_some_and(|(old,t)| old==action && t.elapsed()<=Duration::from_secs(5)) {
                runtime.pending_panel=None;
                publish_open_share_event(&mut runtime,"cancelPanel")?;
                state.changed.notify_all();
                return send_json(stream,202,json!({"ok":true,"queued":true,"action":action}));
            }
            runtime.pending_panel = Some((action.to_owned(), std::time::Instant::now()));
        }
        let data =
            json!({"hotkey":native_action,"hotKeyName":action,"hotkeyId":action}).to_string();
        push_event(
            &mut runtime,
            "ShareServer",
            "RegisterHotkeyNotifications",
            data,
        )?;
    }
    state.changed.notify_all();
    send_json(
        stream,
        202,
        json!({"ok":true,"queued":true,"action":action}),
    )
}

fn handle_container_events(
    stream: &mut TcpStream,
    request: &Request,
    state: &SharedState,
) -> io::Result<()> {
    let body = match parse_json(&request.body) {
        Ok(body) => body,
        Err(()) => return send_json(stream, 400, json!({"error":"invalid_json"})),
    };
    let Some(events) = body.get("events").and_then(Value::as_array) else {
        return send_json(stream, 400, json!({"error":"events_required"}));
    };
    if events.len() > 32 {
        return send_json(stream, 400, json!({"error":"too_many_events"}));
    }
    let converted = match events
        .iter()
        .map(container_event)
        .collect::<Option<Vec<_>>>()
    {
        Some(events) => events,
        None => return send_json(stream, 400, json!({"error":"invalid_event"})),
    };
    let mut runtime = state.runtime.lock().map_err(|_| {
        io::Error::new(
            io::ErrorKind::Other,
            "Overlay Backend state lock is poisoned",
        )
    })?;
    if runtime
        .next_event_id
        .checked_add(converted.len() as u64)
        .is_none()
    {
        return send_json(stream, 503, json!({"error":"event_id_exhausted"}));
    }
    for (module, method, text) in &converted {
        push_event(&mut runtime, module, method, text.clone())?;
    }
    if !converted.is_empty() {
        state.changed.notify_all();
    }
    send_json(
        stream,
        200,
        json!({"delivered":converted.len(),"nativeToggleAttempts":0,"nativeToggleFailures":0}),
    )
}

fn container_event(event: &Value) -> Option<(String, String, String)> {
    let name = event.get("name")?.as_str()?;
    let data = event.get("data")?;
    if !data.is_object() || name.len() > 200 || name.contains(['\r', '\n']) {
        return None;
    }
    let parts: Vec<_> = name.trim_start_matches('/').split('/').collect();
    if parts.len() < 3 || !matches!(parts[1], "v1" | "v.1.0") {
        return None;
    }
    let (module, method) = match (parts[0], parts[2]) {
        ("ShadowPlay", "WindowState") => (
            "ShareServer".to_owned(),
            "RegisterWindowStateChangeNotifications".to_owned(),
        ),
        ("ShadowPlay", "Hotkey") => (
            "ShareServer".to_owned(),
            "RegisterHotkeyNotifications".to_owned(),
        ),
        ("ShadowPlay", "Notification" | "DisplayOscNotification") => (
            "ShareServer".to_owned(),
            "RegisterGeneralNotifications".to_owned(),
        ),
        _ => (parts[0].to_owned(), parts[2..].join("/")),
    };
    if module.is_empty() || method.is_empty() {
        return None;
    }
    let text = serde_json::to_string(data).ok()?;
    if text.len() > MAX_EVENT_TEXT_BYTES {
        return None;
    }
    Some((module, method, text))
}

fn handle_events(stream: &mut TcpStream, request: &Request, state: &SharedState) -> io::Result<()> {
    gallery_storage::poll_changes(state);
    let Some(since) =
        query_value(&request.path, "since").and_then(|value| value.parse::<u64>().ok())
    else {
        return send_json(stream, 400, json!({"error":"invalid_event_cursor"}));
    };
    let should_wait = request.header("x-crimson-wait") == Some("1");
    let deadline = std::time::Instant::now() + EVENT_WAIT;
    let mut runtime = state.runtime.lock().map_err(|_| {
        io::Error::new(
            io::ErrorKind::Other,
            "Overlay Backend state lock is poisoned",
        )
    })?;
    loop {
        let reset = runtime
            .events
            .front()
            .and_then(|event| event["id"].as_u64())
            .is_some_and(|oldest| since.saturating_add(1) < oldest)
            || since > runtime.next_event_id;
        let cursor = if reset { 0 } else { since };
        let events: Vec<_> = runtime
            .events
            .iter()
            .filter(|event| event["id"].as_u64().is_some_and(|id| id > cursor))
            .cloned()
            .collect();
        if reset || !events.is_empty() || !should_wait {
            let reset_header = if reset {
                Some(("X-Crimson-Reset", "1"))
            } else {
                None
            };
            return send_json_with_header(stream, 200, json!(events), reset_header);
        }
        let remaining = deadline.saturating_duration_since(std::time::Instant::now());
        if remaining.is_zero() {
            return send_json(stream, 200, json!([]));
        }
        let (next, _result) = state
            .changed
            .wait_timeout(runtime, remaining)
            .map_err(|_| {
                io::Error::new(
                    io::ErrorKind::Other,
                    "Overlay Backend state lock is poisoned",
                )
            })?;
        runtime = next; // Re-evaluate cursor and events before the deadline reply.
    }
}

fn query_value<'a>(path: &'a str, key: &str) -> Option<&'a str> {
    path.split_once('?')?.1.split('&').find_map(|field| {
        field
            .split_once('=')
            .filter(|(name, _)| *name == key)
            .map(|(_, value)| value)
    })
}

fn find_header_end(bytes: &[u8]) -> Option<usize> {
    bytes.windows(4).position(|window| window == b"\r\n\r\n")
}

fn parse_json(bytes: &[u8]) -> Result<Value, ()> {
    serde_json::from_slice(bytes).map_err(|_| ())
}

fn expected_revision(body: &Value) -> Option<u64> {
    body.get("expectedRevision").and_then(Value::as_u64)
}

fn send_store_error(stream: &mut TcpStream, error: StoreError) -> io::Result<()> {
    match error {
        StoreError::Conflict { current_revision } => send_json(
            stream,
            409,
            json!({"error":"revision_conflict","currentRevision":current_revision}),
        ),
        StoreError::InvalidData(message) => send_json(
            stream,
            400,
            json!({"error":"invalid_data","message":message}),
        ),
        StoreError::Io(kind) => send_json(
            stream,
            500,
            json!({"error":"storage_failure","kind":format!("{kind:?}")}),
        ),
    }
}

fn send_json(stream: &mut TcpStream, status: u16, body: Value) -> io::Result<()> {
    send_json_with_header(stream, status, body, None)
}

fn send_json_with_header(
    stream: &mut TcpStream,
    status: u16,
    body: Value,
    extra: Option<(&str, &str)>,
) -> io::Result<()> {
    let bytes = serde_json::to_vec(&body)
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "response serialization failed"))?;
    let reason = match status {
        200 => "OK",
        202 => "Accepted",
        204 => "No Content",
        400 => "Bad Request",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        409 => "Conflict",
        413 => "Payload Too Large",
        415 => "Unsupported Media Type",
        503 => "Service Unavailable",
        _ => "Internal Server Error",
    };
    write!(
        stream,
        "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\nCache-Control: no-store\r\n",
        bytes.len()
    )?;
    if let Some((name, value)) = extra {
        write!(stream, "{name}: {value}\r\n")?;
    }
    stream.write_all(b"\r\n")?;
    stream.write_all(&bytes)?;
    stream.flush()
}

fn send_text(
    stream: &mut TcpStream,
    status: u16,
    body: &str,
    headers: &[(&str, &str)],
) -> io::Result<()> {
    let reason = match status {
        200 => "OK",
        204 => "No Content",
        _ => "Internal Server Error",
    };
    write!(
        stream,
        "HTTP/1.1 {status} {reason}\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\nCache-Control: no-store\r\n",
        body.len()
    )?;
    for (name, value) in headers {
        write!(stream, "{name}: {value}\r\n")?;
    }
    stream.write_all(b"\r\n")?;
    stream.write_all(body.as_bytes())?;
    stream.flush()
}

fn send_empty(stream: &mut TcpStream, status: u16) -> io::Result<()> {
    let reason = match status {
        204 => "No Content",
        _ => "Internal Server Error",
    };
    write!(
        stream,
        "HTTP/1.1 {status} {reason}\r\nContent-Length: 0\r\nConnection: close\r\nCache-Control: no-store\r\n\r\n"
    )?;
    stream.flush()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn central_service_disable_closes_panel_blocks_open_and_fail_open_recovers() {
        let (state,_dir)=test_state();
        { let mut rt=state.runtime.lock().unwrap();rt.open_share=true;rt.panel_owned=true;rt.pending_panel=Some(("ModsUI".to_owned(),std::time::Instant::now())); }
        let off=remote_overlay::State{enabled:false,service_enabled:true,cbt_enabled:Some(false),online:true,version:Some("4.10.1001.1".into()),channel:Some("CBT1".into())};
        update_remote_overlay(&state,off);
        {let rt=state.runtime.lock().unwrap();assert!(!rt.open_share);assert!(!rt.panel_owned);assert!(rt.pending_panel.is_none());assert_eq!(hotkeys_enabled(&rt),Some(false));assert_eq!(rt.events.back().unwrap()["method"],"RegisterWindowStateChangeNotifications");}
        let out=send_request(state.clone(),"GET /Backend/v.1.0/OpenShare HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n");
        assert!(String::from_utf8_lossy(&out).contains("X-SPN-Overlay-Enabled: false"));
        let body="{\"mode\":true}";let req=format!("POST /Backend/v.1.0/OpenShare HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\nX-SPN-Overlay-Control: {}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", "a".repeat(64),body.len(),body);
        assert!(String::from_utf8_lossy(&send_request(state.clone(),&req)).contains("overlay_service_disabled"));
        update_remote_overlay(&state,remote_overlay::State::default());
        let out=send_request(state.clone(),"GET /Backend/v.1.0/OpenShare HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n");assert!(String::from_utf8_lossy(&out).contains("X-SPN-Overlay-Enabled: true"));
        let rt=state.runtime.lock().unwrap();assert!(!rt.open_share);assert_eq!(hotkeys_enabled(&rt),Some(true));
    }

    #[test]
    #[ignore = "P15 synthetic bridge child only"]
    fn p15_backend_host() {
        if env::var("NEXT_P15_HOST").as_deref() != Ok("backend") {
            return;
        }
        let (state, directory) = test_state();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        println!("P15_BACKEND={}", listener.local_addr().unwrap().port());
        io::stdout().flush().unwrap();

        // Resolve the reverse link only after the Container has this port.
        let mut line = String::new();
        io::stdin().read_line(&mut line).unwrap();
        let port: u16 = line.trim().parse().unwrap();
        assert_ne!(port, 0);
        assert_ne!(port, 59012);
        capture_ui::TEST_GATEWAY.set(([127, 0, 0, 1], port).into()).unwrap();
        gallery_storage::watch_capture(state.clone());
        let shared = state.clone();
        thread::spawn(move || {
            for stream in listener.incoming() {
                let state = shared.clone();
                let stream = stream.unwrap();
                thread::spawn(move || {
                    let _ = handle_connection(stream, state);
                });
            }
        });
        println!("P15_LINKED=1");
        io::stdout().flush().unwrap();
        io::stdin().read_line(&mut String::new()).unwrap();
        fs::remove_dir_all(directory).unwrap();
    }

    fn test_state() -> (Arc<SharedState>, PathBuf) {
        let directory = env::temp_dir().join(format!(
            "next-overlay-backend-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&directory).unwrap();
        let store = OverlayDataStore::open(directory.join("data.json")).unwrap();
        (
            Arc::new(SharedState {
                runtime: Mutex::new(RuntimeState {
                    store,
                    remote_overlay: remote_overlay::State::default(),
                    open_share: false,
                    panel_owned: false,
                    pending_panel: None,
        game_profiles: next_worker::Worker::new(),
        ontology: ontology_worker::Worker::new(),
                    theme: theme::Session::default(),
                    hotkey_capture: None,
        picker_modal: false,
                    hotkey_monitor_sequences: std::collections::HashMap::new(),
                    hotkey_epoch: 0x1234,
                    events: VecDeque::new(),
                    next_event_id: 0,
                    control_token: Some("a".repeat(64)),
                }),
                changed: Condvar::new(),
            }),
            directory,
        )
    }

    fn send_request(state: Arc<SharedState>, request: &str) -> Vec<u8> {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let server = thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            handle_connection(stream, state).unwrap();
        });
        let mut client = TcpStream::connect(address).unwrap();
        client.write_all(request.as_bytes()).unwrap();
        client.shutdown(std::net::Shutdown::Write).unwrap();
        let mut response = Vec::new();
        client.read_to_end(&mut response).unwrap();
        server.join().unwrap();
        response
    }

    fn response_status(response: &[u8]) -> &str {
        std::str::from_utf8(response)
            .unwrap()
            .lines()
            .next()
            .unwrap()
            .split_whitespace()
            .nth(1)
            .unwrap()
    }

    fn response_json(response: &[u8]) -> Value {
        let text = std::str::from_utf8(response).unwrap();
        serde_json::from_str(text.split_once("\r\n\r\n").unwrap().1).unwrap()
    }

    fn send_json_request(state: Arc<SharedState>, method: &str, path: &str, body: &str) -> Vec<u8> {
        let request = format!(
            "{method} {path} HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        send_request(state, &request)
    }

    #[test]
    fn shared_theme_uses_native_kv_payload_and_preserves_language_and_notifier() {
        let (state, directory) = test_state();
        let get =
            |path: &str| response_json(&send_json_request(Arc::clone(&state), "GET", path, ""));
        let post =
            |path: &str, body: &str| send_json_request(Arc::clone(&state), "POST", path, body);
        assert_eq!(get("/v1/theme"), json!({"theme":null,"revision":0}));
        let lang = post("/v1/language", r#"{"locale":"th_TH"}"#);
        assert_eq!(response_status(&lang), "200");
        let patch = send_json_request(
            Arc::clone(&state),
            "PATCH",
            "/v1/overlay-data",
            r##"{"expectedRevision":1,"patch":{"notifierAppearance":{"slots":3,"colors":{"primary":"#123456"}},"hotkeys":{"OpenShare":[18,90]}}}"##,
        );
        assert_eq!(response_status(&patch), "200");
        assert_eq!(
            response_json(&post("/v1/theme", r#"{"theme":"light","ifAbsent":true}"#)),
            json!({"theme":"light","revision":3})
        );
        let native = get("/v1/theme/native");
        assert_eq!(native["key"], "userThemePreference");
        assert_eq!(native["value"], "light");
        assert_eq!(native["effectiveTheme"], "light");
        assert_eq!(native["revision"], 3);
        assert_eq!(
            response_json(&post("/v1/theme", r#"{"theme":"dark","ifAbsent":true}"#)),
            json!({"theme":"light","revision":3})
        );
        assert_eq!(
            response_json(&post("/v1/theme", r#"{"theme":"light"}"#)),
            json!({"theme":"light","revision":3})
        );
        assert_eq!(
            response_status(&post("/v1/theme", r#"{"theme":"Light"}"#)),
            "400"
        );
        assert_eq!(
            response_status(&post(
                "/v1/theme/native",
                r#"{"key":"other","value":"dark"}"#
            )),
            "400"
        );
        assert_eq!(
            response_json(&post(
                "/v1/theme/native",
                r#"{"key":"userThemePreference","value":"dark"}"#
            )),
            json!(true)
        );
        assert_eq!(get("/v1/theme")["theme"], "dark");
        assert_eq!(
            response_json(&post("/v1/theme", r#"{"theme":"system"}"#)),
            json!({"theme":"system","revision":5})
        );
        let system = get("/v1/theme/native");
        assert_eq!(system["value"], "system");
        assert!(
            system["effectiveTheme"].is_null()
                || matches!(system["effectiveTheme"].as_str(), Some("light" | "dark"))
        );
        let snapshot = get("/v1/overlay-data");
        assert_eq!(snapshot["values"]["locale"], "th_TH");
        assert_eq!(snapshot["values"]["hotkeys"]["OpenShare"], json!([18, 90]));
        assert_eq!(
            snapshot["values"]["notifierAppearance"]["colors"]["primary"],
            "#123456"
        );
        let events = get("/events?since=0");
        let themed = events
            .as_array()
            .unwrap()
            .iter()
            .filter(|v| v["module"] == "NvKVStorage")
            .collect::<Vec<_>>();
        assert_eq!(themed.len(), 3);
        for (n, value) in ["light", "dark", "system"].into_iter().enumerate() {
            assert_eq!(themed[n]["method"], "Notification");
            let payload: Value = serde_json::from_str(themed[n]["text"].as_str().unwrap()).unwrap();
            assert_eq!(payload["key"], "userThemePreference");
            assert_eq!(payload["value"], value);
            assert_eq!(payload["revision"], n + 3);
        }
        let bypass = send_json_request(
            Arc::clone(&state),
            "PATCH",
            "/v1/overlay-data",
            r#"{"expectedRevision":5,"patch":{"theme":"dark"}}"#,
        );
        assert_eq!(response_status(&bypass), "400");
        let bypass = send_json_request(
            Arc::clone(&state),
            "PUT",
            "/v1/overlay-data",
            r#"{"expectedRevision":5,"values":{"locale":"th_TH"}}"#,
        );
        assert_eq!(response_status(&bypass), "400");
        let denied=send_request(Arc::clone(&state),"GET /v1/theme HTTP/1.1\r\nHost: localhost\r\nOrigin: https://example.invalid\r\nConnection: close\r\n\r\n");
        assert_eq!(response_status(&denied), "403");
        drop(state);
        let loaded = OverlayDataStore::open(directory.join("data.json"))
            .unwrap()
            .snapshot();
        assert_eq!(loaded["values"]["theme"], "system");
        assert_eq!(loaded["revision"], 5);
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn shared_language_uses_native_events_and_atomic_revision_without_touching_settings() {
        let (state, directory) = test_state();
        let get =
            |path: &str| response_json(&send_json_request(Arc::clone(&state), "GET", path, ""));
        let post =
            |path: &str, body: &str| send_json_request(Arc::clone(&state), "POST", path, body);
        assert_eq!(get("/v1/language"), json!({"locale":null,"revision":0}));
        let patch = send_json_request(
            Arc::clone(&state),
            "PATCH",
            "/v1/overlay-data",
            r#"{"expectedRevision":0,"patch":{"hotkeys":{"OpenShare":[18,90]},"notifierAppearance":{"slots":3}}}"#,
        );
        assert_eq!(response_status(&patch), "200");
        assert_eq!(
            response_json(&post(
                "/v1/language",
                r#"{"locale":"th-TH","ifAbsent":true}"#
            )),
            json!({"locale":"th_TH","revision":2})
        );
        assert_eq!(
            get("/v1/language/native"),
            json!({"languageCode":"th-TH","revision":2})
        );
        assert_eq!(
            response_json(&post(
                "/v1/language/system-info",
                r#"{"keys":["UserDefaultUILanguage","OSName"]}"#
            )),
            json!({"UserDefaultUILanguage":"th_TH","OSName":"Windows"})
        );
        assert_eq!(
            response_json(&post(
                "/v1/language",
                r#"{"locale":"en_US","ifAbsent":true}"#
            )),
            json!({"locale":"th_TH","revision":2})
        );
        assert_eq!(
            response_json(&post("/v1/language", r#"{"locale":"th_TH"}"#)),
            json!({"locale":"th_TH","revision":2})
        );
        assert_eq!(
            response_status(&post("/v1/language", r#"{"locale":"ar_SA"}"#)),
            "400"
        );
        assert_eq!(
            response_status(&post("/v1/language", r#"{"locale":"ru_RU","extra":true}"#)),
            "400"
        );
        assert_eq!(
            response_json(&post("/v1/language", r#"{"locale":"ru_RU"}"#)),
            json!({"locale":"ru_RU","revision":3})
        );
        assert_eq!(
            response_json(&post("/v1/language/native", r#"{"languageCode":"en-US"}"#)),
            json!(true)
        );
        let snapshot = get("/v1/overlay-data");
        assert_eq!(snapshot["values"]["locale"], "en_US");
        assert_eq!(snapshot["values"]["hotkeys"]["OpenShare"], json!([18, 90]));
        assert_eq!(snapshot["values"]["notifierAppearance"]["slots"], 3);
        let events = get("/events?since=0");
        let events = events.as_array().unwrap();
        assert_eq!(events.len(), 3);
        for (n, expected) in [(0, "th-TH"), (1, "ru-RU"), (2, "en-US")] {
            assert_eq!(events[n]["module"], "GraphicsSetting");
            assert_eq!(
                events[n]["method"],
                "UserPreferredLanguageChangeNotification"
            );
            let text: Value = serde_json::from_str(events[n]["text"].as_str().unwrap()).unwrap();
            assert_eq!(text["languageCode"], expected);
            assert_eq!(text["revision"], n + 2);
        }
        let bypass = send_json_request(
            Arc::clone(&state),
            "PATCH",
            "/v1/overlay-data",
            r#"{"expectedRevision":4,"patch":{"locale":"invalid"}}"#,
        );
        assert_eq!(response_status(&bypass), "400");
        let bypass = send_json_request(
            Arc::clone(&state),
            "PUT",
            "/v1/overlay-data",
            r#"{"expectedRevision":4,"values":{}}"#,
        );
        assert_eq!(response_status(&bypass), "400");
        let denied=send_request(Arc::clone(&state),"GET /v1/language HTTP/1.1\r\nHost: localhost\r\nOrigin: https://example.invalid\r\nConnection: close\r\n\r\n");
        assert_eq!(response_status(&denied), "403");
        drop(state);
        let reloaded = OverlayDataStore::open(directory.join("data.json"))
            .unwrap()
            .snapshot();
        assert_eq!(reloaded["values"]["locale"], "en_US");
        assert_eq!(reloaded["revision"], 4);
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn overlay_data_http_routes_enforce_revision_and_preserve_values() {
        let (state, directory) = test_state();

        let initial = send_request(
            Arc::clone(&state),
            "GET /v1/overlay-data HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n",
        );
        assert_eq!(response_status(&initial), "200");
        assert_eq!(response_json(&initial)["revision"], 0);
        assert_eq!(response_json(&initial)["values"], json!({}));

        let put = send_json_request(
            Arc::clone(&state),
            "PUT",
            "/v1/overlay-data",
            r#"{"expectedRevision":0,"values":{"overlayFps":120}}"#,
        );
        assert_eq!(response_status(&put), "200");
        assert_eq!(response_json(&put)["revision"], 1);
        assert_eq!(response_json(&put)["values"]["overlayFps"], 120);

        let stale_patch = send_json_request(
            Arc::clone(&state),
            "PATCH",
            "/v1/overlay-data",
            r#"{"expectedRevision":0,"patch":{"hotkeyMonitor":false}}"#,
        );
        assert_eq!(response_status(&stale_patch), "409");
        assert_eq!(response_json(&stale_patch)["error"], "revision_conflict");
        assert_eq!(response_json(&stale_patch)["currentRevision"], 1);

        let patch = send_json_request(
            Arc::clone(&state),
            "PATCH",
            "/v1/overlay-data",
            r#"{"expectedRevision":1,"patch":{"hotkeyMonitor":false}}"#,
        );
        assert_eq!(response_status(&patch), "200");
        assert_eq!(response_json(&patch)["revision"], 2);
        assert_eq!(response_json(&patch)["values"]["overlayFps"], 120);
        assert_eq!(response_json(&patch)["values"]["hotkeyMonitor"], false);

        let invalid = send_json_request(Arc::clone(&state), "PATCH", "/v1/overlay-data", "{");
        assert_eq!(response_status(&invalid), "400");
        assert_eq!(response_json(&invalid)["error"], "invalid_json");

        drop(state);
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn open_share_requires_token_and_publishes_native_state_changes() {
        let (state, directory) = test_state();
        let body = r#"{"mode":true}"#;
        let request = format!(
            "POST /Backend/v.1.0/OpenShare HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\nX-SPN-Overlay-Control: {}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            "a".repeat(64),
            body.len()
        );
        let response = send_request(Arc::clone(&state), &request);
        assert_eq!(response_status(&response), "200");
        assert_eq!(response_json(&response)["open"], true);

        let denied = send_request(
            Arc::clone(&state),
            "POST /Backend/v.1.0/OpenShare HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\nContent-Length: 14\r\nConnection: close\r\n\r\n{\"mode\":false}",
        );
        assert_eq!(response_status(&denied), "403");

        let events = send_request(
            Arc::clone(&state),
            "GET /events?since=0 HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n",
        );
        let event = &response_json(&events)[0];
        assert_eq!(event["module"], "ShareServer");
        assert_eq!(event["method"], "RegisterWindowStateChangeNotifications");
        assert_eq!(
            serde_json::from_str::<Value>(event["text"].as_str().unwrap()).unwrap()["windowMsg"],
            "open"
        );

        drop(state);
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn stale_long_poll_cursor_resets_and_returns_absolute_toggle_states() {
        let (state, directory) = test_state();
        let start = std::time::Instant::now();
        let empty = send_request(
            Arc::clone(&state),
            "GET /events?since=500 HTTP/1.1\r\nHost: localhost\r\nX-Crimson-Wait: 1\r\nConnection: close\r\n\r\n",
        );
        assert!(std::str::from_utf8(&empty)
            .unwrap()
            .contains("X-Crimson-Reset: 1"));
        assert_eq!(response_json(&empty), json!([]));
        assert!(start.elapsed() < EVENT_WAIT);
        let token = "a".repeat(64);
        for expected in [true, false] {
            let body = r#"{"mode":"toggle"}"#;
            let req = format!("POST /Backend/v.1.0/OpenShare HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\nX-SPN-Overlay-Control: {token}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
            assert_eq!(
                response_json(&send_request(Arc::clone(&state), &req))["open"],
                expected
            );
        }
        let stale = send_request(Arc::clone(&state), "GET /events?since=500 HTTP/1.1\r\nHost: localhost\r\nX-Crimson-Wait: 1\r\nConnection: close\r\n\r\n");
        assert!(std::str::from_utf8(&stale)
            .unwrap()
            .contains("X-Crimson-Reset: 1"));
        let events = response_json(&stale);
        assert_eq!(events.as_array().unwrap().len(), 2);
        let first: Value = serde_json::from_str(events[0]["text"].as_str().unwrap()).unwrap();
        let last: Value = serde_json::from_str(events[1]["text"].as_str().unwrap()).unwrap();
        assert_eq!(first, json!({"windowMsg":"open","open":true}));
        assert_eq!(last, json!({"windowMsg":"close","open":false}));
        drop(state);
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn hotkey_config_uses_overlay_data_defaults_and_hotkey_fire_queues_ipc() {
        let (state, directory) = test_state();
        let config = send_request(
            Arc::clone(&state),
            "GET /Backend/v.1.0/HotkeyConfig HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n",
        );
        let config = response_json(&config);
        assert_eq!(config["enabled"], true);
        assert_eq!(config["hotkeys"]["openshare"], json!([18, 90]));
        assert_eq!(config["hotkeys"]["fps"], json!([18, 82]));
        assert_eq!(config["hotkeys"]["dvrtoggle"], json!([18, 16, 121]));
        assert_eq!(config["cursor"], "0000000000001234-0");

        let fire = format!(
            "POST /?hk=FPS HTTP/1.1\r\nHost: localhost\r\nX-SPN-Overlay-Control: {}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
            "a".repeat(64)
        );
        let response = send_request(Arc::clone(&state), &fire);
        assert_eq!(response_status(&response), "202");
        assert_eq!(response_json(&response)["queued"], true);

        let events = send_request(
            Arc::clone(&state),
            "GET /events?since=0 HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n",
        );
        let events = response_json(&events);
        assert_eq!(events[0]["module"], "ShareServer");
        assert_eq!(events[0]["method"], "RegisterHotkeyNotifications");
        assert_eq!(
            serde_json::from_str::<Value>(events[0]["text"].as_str().unwrap()).unwrap()
                ["hotKeyName"],
            "FPS"
        );

        drop(state);
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn specialist_hotkeys_wait_for_panel_ack_without_generic_toggle() {
        let (state, directory)=test_state();
        let fire=|action| send_request(Arc::clone(&state),&format!("POST /?hk={action} HTTP/1.1\r\nHost: localhost\r\nX-SPN-Overlay-Control: {}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n","a".repeat(64)));
        let get=|| send_request(Arc::clone(&state),"GET /Backend/v.1.0/OpenShare HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n");
        let panel=|| hotkey_toggle(&state,json!("panel"),None);
        assert_eq!(response_status(&panel()),"409");
        assert_eq!(response_status(&fire("FPS")),"202");
        assert_eq!(response_status(&panel()),"409");
        for action in ["ModsUI","NvCameraUI"] {
            assert_eq!(response_status(&fire(action)),"202");
            assert!(!state.runtime.lock().unwrap().open_share);
            assert_eq!(response_json(&panel())["open"],true);
            assert!(String::from_utf8_lossy(&get()).contains("X-SPN-OpenShare-Owner: panel"));
            let events=state.runtime.lock().unwrap();
            let msg:Value=serde_json::from_str(events.events.back().unwrap()["text"].as_str().unwrap()).unwrap();
            assert_eq!(msg["windowMsg"],"adopt");
            let count=events.events.len();drop(events);
            assert_eq!(response_json(&panel())["open"],true);
            assert_eq!(state.runtime.lock().unwrap().events.len(),count);
            assert_eq!(response_json(&hotkey_toggle(&state,json!("toggle"),None))["open"],false);
            assert_eq!(response_status(&panel()),"409");
        }
        assert_eq!(response_status(&fire("ModsUI")),"202");
        let _=hotkey_toggle(&state,json!(false),None);
        assert_eq!(response_status(&panel()),"409");
        assert_eq!(response_status(&fire("NvCameraUI")),"202");
        state.runtime.lock().unwrap().pending_panel=Some(("NvCameraUI".into(),std::time::Instant::now()-Duration::from_secs(6)));
        assert_eq!(response_status(&panel()),"409");
        assert_eq!(response_json(&hotkey_toggle(&state,json!("toggle"),None))["open"],true);
        assert!(String::from_utf8_lossy(&get()).contains("X-SPN-OpenShare-Owner: share"));
        drop(state);fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn alt_z_cancels_pending_panel_before_adoption_and_next_press_can_open_main() {
        let (state,directory)=test_state();
        let fire=|action|send_request(Arc::clone(&state),&format!("POST /?hk={action} HTTP/1.1\r\nHost: localhost\r\nX-SPN-Overlay-Control: {}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n","a".repeat(64)));
        assert_eq!(response_status(&fire("NvCameraUI")),"202");
        assert_eq!(response_status(&fire("ModsUI")),"202");
        assert_eq!(response_json(&hotkey_toggle(&state,json!("toggle"),None))["open"],false);
        let last:Value=serde_json::from_str(state.runtime.lock().unwrap().events.back().unwrap()["text"].as_str().unwrap()).unwrap();
        assert_eq!(last["windowMsg"],"cancelPanel");
        assert_eq!(response_status(&hotkey_toggle(&state,json!("panel"),None)),"409");
        assert_eq!(response_json(&hotkey_toggle(&state,json!("toggle"),None))["open"],true);
        drop(state);fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn repeated_same_pending_panel_cancels_without_stealing_window_ownership() {
        let (state,directory)=test_state();
        let fire=||send_request(Arc::clone(&state),&format!("POST /?hk=ModsUI HTTP/1.1\r\nHost: localhost\r\nX-SPN-Overlay-Control: {}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n","a".repeat(64)));
        assert_eq!(response_status(&fire()),"202");assert_eq!(response_status(&fire()),"202");
        assert!(state.runtime.lock().unwrap().pending_panel.is_none());
        assert_eq!(response_status(&hotkey_toggle(&state,json!("panel"),None)),"409");
        assert_eq!(response_json(&hotkey_toggle(&state,json!("toggle"),None))["open"],true);
        drop(state);fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn container_event_names_map_to_share_server_subscriptions_atomically() {
        let (state, directory) = test_state();
        let body = json!({
            "events":[{
                "name":"/ShadowPlay/v.1.0/Hotkey",
                "data":{"hotKeyName":"FPS","hotkeyId":"FPS"}
            }]
        })
        .to_string();
        let request = format!(
            "POST /Backend/v.1.0/ContainerEvents HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        let response = send_request(Arc::clone(&state), &request);
        assert_eq!(response_status(&response), "200");
        assert_eq!(response_json(&response)["delivered"], 1);

        let events = send_request(
            Arc::clone(&state),
            "GET /events?since=0 HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n",
        );
        let event = &response_json(&events)[0];
        assert_eq!(event["module"], "ShareServer");
        assert_eq!(event["method"], "RegisterHotkeyNotifications");
        assert_eq!(
            serde_json::from_str::<Value>(event["text"].as_str().unwrap()).unwrap()["hotKeyName"],
            "FPS"
        );

        let invalid =
            r#"{"events":[{"name":"/Duluka/v1/Valid","data":{}},{"name":"bad","data":{}}]}"#;
        let request = format!(
            "POST /Backend/v.1.0/ContainerEvents HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{invalid}",
            invalid.len()
        );
        let response = send_request(Arc::clone(&state), &request);
        assert_eq!(response_status(&response), "400");
        let remaining = send_request(
            Arc::clone(&state),
            "GET /events?since=1 HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n",
        );
        assert_eq!(response_json(&remaining), json!([]));

        drop(state);
        fs::remove_dir_all(directory).unwrap();
    }

    fn hotkey_ui_request(state: &Arc<SharedState>, method: &str, payload: Value) -> Vec<u8> {
        let body = payload.to_string();
        let token = "a".repeat(64);
        let request=format!("POST /Backend/v.1.0/HotkeyUI/{method} HTTP/1.1\r\nHost: localhost\r\nX-SPN-Overlay-Control: {token}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",body.len());
        send_request(Arc::clone(state), &request)
    }
    #[test]
    fn keyboard_batch_matches_single_reads_and_rejects_invalid_names() {
        let (state, dir) = test_state();
        let names = ["OpenIGO", "DVRSave", "PMOCOverlay", "OpenAnsel", "FreeStyleToggleStyle1", "MicToggle", "UnknownAction"];
        let response = hotkey_ui_request(&state, "GetHotkeyShortcuts", json!({"hotkeys":names}));
        assert_eq!(response_status(&response), "200");
        let values = response_json(&response);
        for name in names {
            let single = response_json(&hotkey_ui_request(&state, "GetHotkeyShortcut", json!({"hotkey":name})));
            assert_eq!(values["shortcuts"][name], single["keys"]);
        }
        assert_eq!(response_status(&hotkey_ui_request(&state, "GetHotkeyShortcuts", json!({"hotkeys":["bad name"]}))), "400");
        assert_eq!(response_status(&hotkey_ui_request(&state, "GetHotkeyShortcuts", json!({"hotkeys":[]}))), "400");
        drop(state);
        fs::remove_dir_all(dir).unwrap();
    }
    fn hotkey_snapshot(state: &Arc<SharedState>) -> Value {
        response_json(&send_request(
        Arc::clone(state),
        "GET /Backend/v.1.0/HotkeyConfig HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n",
    ))
    }
    fn hotkey_toggle(state: &Arc<SharedState>, mode: Value, cursor: Option<&str>) -> Vec<u8> {
        let mut body = json!({"mode":mode});
        if let Some(cursor) = cursor {
            body["cursor"] = json!(cursor);
        }
        let body = body.to_string();
        let token = "a".repeat(64);
        send_request(Arc::clone(state),&format!("POST /Backend/v.1.0/OpenShare HTTP/1.1\r\nHost: localhost\r\nX-SPN-Overlay-Control: {token}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",body.len()))
    }
    #[test]
    fn real_native_shortcuts_persist_and_pause_dispatch_without_stale_toggles() {
        let (state, dir) = test_state();
        let initial = hotkey_snapshot(&state);
        let old = initial["cursor"].as_str().unwrap();
        assert_eq!(
            response_json(&hotkey_ui_request(
                &state,
                "GetHotkeyShortcut",
                json!({"hotkey":"OpenIGO"})
            ))["keys"],
            json!([18, 90])
        );
        assert_eq!(
            response_json(&hotkey_ui_request(
                &state,
                "SetHotkeyShortcut",
                json!({"hotkey":"OpenIGO","keys":[18,88]})
            ))["_return_internal"],
            -2147024809
        );
        assert_eq!(
            response_json(&hotkey_toggle(&state, json!(true), None))["open"],
            true
        );
        let lease = json!({"enable":false,"leaseId":"test-page","leaseSeq":1});
        assert_eq!(
            response_json(&hotkey_ui_request(
                &state,
                "SetHotkeyMonitoring",
                lease.clone()
            ))["_return_internal"],
            0
        );
        let paused = hotkey_snapshot(&state);
        assert_eq!(paused["enabled"], false);
        assert_ne!(paused["cursor"], initial["cursor"]);
        assert_eq!(
            response_status(&hotkey_toggle(&state, json!("toggle"), Some(old))),
            "409"
        );
        assert_eq!(
            response_json(&hotkey_ui_request(
                &state,
                "SetHotkeyShortcut",
                json!({"hotkey":"OpenIGO","keys":[164,77],"leaseId":"test-page"})
            ))["_return_internal"],
            -2146897916
        );
        assert_eq!(
            response_json(&hotkey_ui_request(
                &state,
                "SetHotkeyShortcut",
                json!({"hotkey":"OpenIGO","keys":[164,162,88],"leaseId":"test-page"})
            ))["_return_internal"],
            0
        );
        assert_eq!(
            response_json(&hotkey_ui_request(
                &state,
                "GetHotkeyShortcut",
                json!({"hotkey":"OpenIGO"})
            ))["keys"],
            json!([18, 17, 88])
        );
        let persisted: Value =
            serde_json::from_slice(&fs::read(dir.join("data.json")).unwrap()).unwrap();
        assert_eq!(
            persisted["values"]["hotkeys"]["OpenShare"],
            json!([18, 17, 88])
        );
        assert!(persisted["values"].get("hotkeyMonitor").is_none());
        assert_eq!(
            response_json(&hotkey_ui_request(
                &state,
                "SetHotkeyMonitoring",
                json!({"enable":true,"leaseId":"test-page","leaseSeq":2})
            ))["_return_internal"],
            0
        );
        // Reordered old heartbeat must not suspend again.
        assert_eq!(
            response_json(&hotkey_ui_request(&state, "SetHotkeyMonitoring", lease))
                ["_return_internal"],
            0
        );
        let resumed = hotkey_snapshot(&state);
        assert_eq!(resumed["enabled"], true);
        assert_eq!(
            response_status(&hotkey_toggle(&state, json!("toggle"), Some(old))),
            "409"
        );
        assert_eq!(
            response_json(&hotkey_toggle(
                &state,
                json!("toggle"),
                resumed["cursor"].as_str()
            ))["open"],
            false
        );
        assert_eq!(
            response_status(&hotkey_ui_request(
                &state,
                "SetHotkeyMonitoring",
                json!({"enable":false,"leaseId":"test-page","leaseSeq":3})
            )),
            "409"
        );
        drop(state);
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn modal_picker_disarms_and_restores_hotkeys_independent_of_editor_lease(){
        let (state,dir)=test_state();
        let before=hotkey_snapshot(&state);assert_eq!(before["enabled"],true);
        let guard=PickerModalGuard::begin(&state).unwrap();
        assert!(PickerModalGuard::begin(&state).is_none());
        let paused=hotkey_snapshot(&state);assert_eq!(paused["enabled"],false);assert_ne!(paused["cursor"],before["cursor"]);
        let response=send_request(state.clone(),&format!("POST /?hk=FPS HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\nX-SPN-Overlay-Control: {}\r\nContent-Length: 0\r\n\r\n","a".repeat(64)));
        assert_eq!(response_status(&response),"409");
        drop(guard);let resumed=hotkey_snapshot(&state);assert_eq!(resumed["enabled"],true);assert_ne!(paused["cursor"],resumed["cursor"]);
        drop(state);fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn keyboard_capture_lease_expires_and_explicit_close_releases() {
        let (state, dir) = test_state();
        let _ = hotkey_toggle(&state, json!(true), None);
        let _ = hotkey_ui_request(
            &state,
            "SetHotkeyMonitoring",
            json!({"enable":false,"leaseId":"page","leaseSeq":1}),
        );
        let suspended = hotkey_snapshot(&state);
        assert_eq!(suspended["enabled"], false);
        state
            .runtime
            .lock()
            .unwrap()
            .hotkey_capture
            .as_mut()
            .unwrap()
            .until = std::time::Instant::now() - Duration::from_secs(1);
        let expired = hotkey_snapshot(&state);
        assert_eq!(expired["enabled"], true);
        assert_ne!(expired["cursor"], suspended["cursor"]);
        let _ = hotkey_ui_request(
            &state,
            "SetHotkeyMonitoring",
            json!({"enable":false,"leaseId":"page","leaseSeq":2}),
        );
        assert_eq!(hotkey_snapshot(&state)["enabled"], false);
        let _ = hotkey_toggle(&state, json!(false), None);
        assert_eq!(hotkey_snapshot(&state)["enabled"], true);
        drop(state);
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn dormant_default_and_saved_chords_do_not_reserve_or_dispatch() {
        let (state, dir) = test_state();
        state.runtime.lock().unwrap().store.patch(0,
            json!({"hotkeys":{"FreestyleToggle":[16,18,114],"CameraToggle":[18,75],"PTT":[18,90]}})).unwrap();
        let config = hotkey_snapshot(&state);
        // Hide all dormant defaults AND overrides from the effective OS plan.
        // Explicit empty values also guard old SPHelper fallback behavior.
        for action in ["modstoggle", "instantreplaytoggle", "cameratoggle", "ptt",
            "broadcasttoggle", "broadcastpausetoggle", "commentstoggle", "overlayfocus",
            "overlayaswitch", "overlaybswitch", "overlaycswitch", "octooluitoggle"] {
            assert_eq!(config["hotkeys"][action], json!([]), "{action}");
        }
        assert_eq!(config["hotkeys"]["modsui"], json!([18,114]));
        assert_eq!(config["hotkeys"]["openshare"], json!([18,90]));
        // A dormant alias remains readable through the saved-settings API.
        assert_eq!(response_json(&hotkey_ui_request(&state, "GetHotkeyShortcut",
            json!({"hotkey":"FreestyleToggle"})))["keys"], json!([16,18,114]));
        let _ = hotkey_toggle(&state, json!(true), None);
        let _ = hotkey_ui_request(&state, "SetHotkeyMonitoring",
            json!({"enable":false,"leaseId":"page","leaseSeq":1}));
        let set = |name: &str, keys: Value|
            response_json(&hotkey_ui_request(&state, "SetHotkeyShortcut",
            json!({"hotkey":name,"keys":keys,"leaseId":"page"})))["_return_internal"]
            .as_i64().unwrap();
        // Hidden default Alt+F6, hidden alias Shift+Alt+F3 and saved hidden
        // CameraToggle Alt+K are all available for currently visible actions.
        assert_eq!(set("OpenIGO", json!([18,117])), 0);
        assert_eq!(set("MicToggle", json!([18,16,114])), 0);
        assert_eq!(set("PMOCOverlay", json!([18,75])), 0);
        // Visible ModsUI still owns Alt+F3, independent of modifier side.
        assert_eq!(set("DVRSave", json!([164,114])), -2146897916);
        // Reserved OS chords remain forbidden.
        assert_eq!(set("DVRSave", json!([18,115])), -2147024809);
        let saved = state.runtime.lock().unwrap().store.snapshot();
        assert_eq!(saved["values"]["hotkeys"]["FreestyleToggle"], json!([16,18,114]));
        assert_eq!(saved["values"]["hotkeys"]["CameraToggle"], json!([18,75]));
        assert_eq!(saved["values"]["hotkeys"]["PTT"], json!([18,90]));
        let _ = hotkey_ui_request(&state, "SetHotkeyMonitoring",
            json!({"enable":true,"leaseId":"page","leaseSeq":2}));
        let active = hotkey_snapshot(&state);
        assert_eq!(active["hotkeys"]["openshare"], json!([18,117]));
        assert_eq!(active["hotkeys"]["mictoggle"], json!([18,16,114]));
        assert_eq!(active["hotkeys"]["fps"], json!([18,75]));
        assert_eq!(active["hotkeys"]["modstoggle"], json!([]));
        assert_eq!(active["hotkeys"]["instantreplaytoggle"], json!([]));
        let fire = |action: &str| {
            let request = format!("POST /?hk={action} HTTP/1.1\r\nHost: localhost\r\nX-SPN-Overlay-Control: {}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                "a".repeat(64));
            response_status(&send_request(Arc::clone(&state), &request)).to_owned()
        };
        assert_eq!(fire("ModsToggle"), "501");
        assert_eq!(fire("InstantReplayToggle"), "501");
        assert_eq!(fire("CameraToggle"), "501");
        assert_eq!(fire("PTT"), "501");
        assert_eq!(fire("ModsUI"), "202");
        drop(state);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn reset_only_overrides_restores_backend_defaults_and_preserves_other_data() {
        let (state, dir) = test_state();
        let _ = hotkey_toggle(&state, json!(true), None);
        state
            .runtime
            .lock()
            .unwrap()
            .store
            .patch(0, json!({"unrelated":"kept"}))
            .unwrap();
        let _ = hotkey_ui_request(
            &state,
            "SetHotkeyMonitoring",
            json!({"enable":false,"leaseId":"page","leaseSeq":1}),
        );
        assert_eq!(
            response_json(&hotkey_ui_request(
                &state,
                "SetHotkeyShortcut",
                json!({"hotkey":"OpenIGO","keys":[17,18,89],"leaseId":"page"})
            ))["_return_internal"],
            0
        );
        assert_eq!(
            response_json(&hotkey_ui_request(
                &state,
                "ResetHotkeysToDefault",
                json!({"leaseId":"page"})
            ))["_return_internal"],
            0
        );
        let saved: Value =
            serde_json::from_slice(&fs::read(dir.join("data.json")).unwrap()).unwrap();
        assert_eq!(saved["values"]["unrelated"], "kept");
        assert_eq!(
            response_json(&hotkey_ui_request(
                &state,
                "GetHotkeyShortcut",
                json!({"hotkey":"OpenIGO"})
            ))["keys"],
            json!([18, 90])
        );
        drop(state);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn ordered_shortcut_write_persists_order_and_rejects_stale_or_physical_duplicate() {
        let (state, dir) = test_state();
        let _ = hotkey_toggle(&state, json!(true), None);
        let _ = hotkey_ui_request(
            &state,
            "SetHotkeyMonitoring",
            json!({"enable":false,"leaseId":"page","leaseSeq":1}),
        );
        let code = |name: &str, keys: Value, seq: u64| {
            response_json(&hotkey_ui_request(
                &state,
                "SetHotkeyShortcut",
                json!({"hotkey":name,"keys":keys,"leaseId":"page","editSeq":seq}),
            ))["_return_internal"]
                .as_i64()
                .unwrap()
        };
        assert_eq!(code("OpenIGO", json!([164, 160, 90]), 2), 0);
        assert_eq!(
            response_json(&hotkey_ui_request(
                &state,
                "GetHotkeyShortcut",
                json!({"hotkey":"OpenIGO"})
            ))["keys"],
            json!([18, 16, 90])
        );
        assert_eq!(code("OpenIGO", json!([160, 164, 90]), 3), 0);
        assert_eq!(
            response_json(&hotkey_ui_request(
                &state,
                "GetHotkeyShortcut",
                json!({"hotkey":"OpenIGO"})
            ))["keys"],
            json!([16, 18, 90])
        );
        assert_eq!(code("MicToggle", json!([18, 16, 90]), 4), -2146897916);
        assert_eq!(code("OpenIGO", json!([17, 18, 16, 90]), 5), -2147024809);
        let _ = hotkey_ui_request(
            &state,
            "SetHotkeyMonitoring",
            json!({"enable":false,"leaseId":"page","leaseSeq":6}),
        );
        assert_eq!(code("OpenIGO", json!([18, 16, 90]), 2), -2147024809);
        let saved: Value =
            serde_json::from_slice(&fs::read(dir.join("data.json")).unwrap()).unwrap();
        assert_eq!(saved["values"]["hotkeys"]["OpenShare"], json!([16, 18, 90]));
        drop(state);
        fs::remove_dir_all(dir).unwrap();
    }
}

