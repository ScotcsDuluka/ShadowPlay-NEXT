use base64::{engine::general_purpose::STANDARD as BASE64, Engine};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, OpenOptions},
    io::{self, Read, Write},
    net::{TcpStream, ToSocketAddrs},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering},
        Arc, Mutex,
    },
    thread,
    time::Duration,
};
use tungstenite::client::{client_with_config, IntoClientRequest};
use tungstenite::protocol::{Message, WebSocketConfig};

use super::{EventPublisher, Log};

const EVENT_NAME: &str = "/Duluka/v1/OBSNotification";
const EVENT_SUBSCRIPTIONS_OUTPUTS: u32 = 1 << 6;
const MAX_WEBSOCKET_MESSAGE: usize = 1024 * 1024;
const MAX_SETTINGS_BYTES: u64 = 65_536;
const MAX_REPLAY_DURATION_JOBS: usize = 4;
const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
const READ_TIMEOUT: Duration = Duration::from_millis(250);
const RECONNECT_DELAY: Duration = Duration::from_secs(2);
static EVENT_ID: AtomicU64 = AtomicU64::new(1);
static SETTINGS_FILE_ID: AtomicU64 = AtomicU64::new(1);
static REPLAY_DURATION_JOBS: AtomicUsize = AtomicUsize::new(0);
static MEDIA_FOUNDATION_SYNC: Mutex<()> = Mutex::new(());

#[derive(Clone, Debug)]
struct Settings {
    enabled: bool,
    host: String,
    port: u16,
    password: String,
    forward_record_state_changed: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            enabled: false,
            host: "127.0.0.1".to_owned(),
            port: 4455,
            password: String::new(),
            forward_record_state_changed: true,
        }
    }
}

#[derive(Default)]
struct Status {
    connected: bool,
    recording: bool,
    recording_known: bool,
    error: String,
    version: String,
}

struct SharedState {
    settings: Settings,
    status: Status,
}

struct Inner {
    state: Mutex<SharedState>,
    generation: AtomicU64,
    stop: AtomicBool,
    config_path: PathBuf,
    permit:super::super::build_gate::Permit,
    log: Log,
    publish: EventPublisher,
}

pub(super) struct ObsRuntime {
    inner: Arc<Inner>,
    worker: Mutex<Option<thread::JoinHandle<()>>>,
}

impl ObsRuntime {
    #[cfg(test)]
    pub(super) fn start(config_path:PathBuf,log:Log,publish:EventPublisher)->io::Result<Arc<Self>>{
       Self::start_gated(config_path,log,publish,super::super::build_gate::Permit::test_open())
    }
    pub(super) fn start_gated(
        config_path: PathBuf,
        log: Log,
        publish: EventPublisher,
        permit:super::super::build_gate::Permit,
    ) -> io::Result<Arc<Self>> {
        let (settings, settings_error) = match read_settings(&config_path) {
            Ok(settings) => (settings, String::new()),
            Err(error) => {
                log(format!("[obs] settings load failed; disabled: {error}"));
                (
                    Settings::default(),
                    "OBS settings could not be loaded".to_owned(),
                )
            }
        };
        let inner = Arc::new(Inner {
            state: Mutex::new(SharedState {
                settings,
                status: Status {
                    error: settings_error,
                    ..Status::default()
                },
            }),
            generation: AtomicU64::new(0),
            stop: AtomicBool::new(false),
            config_path,
            permit,
            log,
            publish,
        });
        let runtime = Arc::new(Self {
            inner: inner.clone(),
            worker: Mutex::new(None),
        });
        let worker = thread::Builder::new()
            .name("spn-obs-websocket".into())
            .spawn(move || run(inner))?;
        *runtime
            .worker
            .lock()
            .unwrap_or_else(|error| error.into_inner()) = Some(worker);
        Ok(runtime)
    }

    pub(super) fn route(&self, method: &str, path: &str, body: &[u8]) -> (u16, Value) {
        match (method, path) {
            ("GET", "/v1/obs/settings") => (200, self.settings_json()),
            ("GET", "/v1/obs/status") => (200, self.status_json()),
            ("POST", "/v1/obs/settings") => match self.update_settings(body) {
                Ok(settings) => (200, settings),
                Err((status, error)) => (status, json!({ "error": error })),
            },
            ("POST", "/v1/obs/test") => {
                let state = self
                    .inner
                    .state
                    .lock()
                    .unwrap_or_else(|error| error.into_inner());
                if !state.settings.enabled {
                    return (
                        503,
                        json!({ "ok": false, "error": "Enable OBS before testing the connection" }),
                    );
                }
                if !state.status.connected {
                    return (
                        503,
                        json!({
                            "ok": false,
                            "error": if state.status.error.is_empty() {
                                "OBS WebSocket is not connected yet"
                            } else {
                                state.status.error.as_str()
                            }
                        }),
                    );
                }
                (
                    200,
                    json!({
                        "ok": true,
                        "connected": true,
                        "version": state.status.version
                    }),
                )
            }
            ("GET", "/v1/obs/test") => (405, json!({ "error": "Method not allowed for OBS test" })),
            ("POST", "/v1/obs/status") => {
                (405, json!({ "error": "Method not allowed for OBS route" }))
            }
            (_, "/v1/obs/settings" | "/v1/obs/status" | "/v1/obs/test") => {
                (405, json!({ "error": "Method not allowed for OBS route" }))
            }
            (_, path) if path.starts_with("/v1/obs/") => (404, json!({ "error": "not found" })),
            _ => (404, json!({ "error": "not found" })),
        }
    }

    pub(super) fn status_json(&self) -> Value {
        let state = self
            .inner
            .state
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        json!({
            "enabled": state.settings.enabled,
            "connected": state.status.connected,
            "recording": state.status.recording,
            "recordingKnown": state.status.recording_known,
            "host": state.settings.host,
            "port": state.settings.port,
            "version": state.status.version,
            "error": state.status.error
        })
    }

    fn settings_json(&self) -> Value {
        let state = self
            .inner
            .state
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        settings_json(&state.settings)
    }

    fn update_settings(&self, body: &[u8]) -> Result<Value, (u16, String)> {
        let value: Value = serde_json::from_slice(body)
            .map_err(|error| (400, format!("Invalid OBS settings JSON: {error}")))?;
        // Serialize saves and publish the new generation together with its
        // settings, so a concurrent Connect/Disconnect cannot race the worker
        // into connecting with old settings under the new generation.
        let mut state = self
            .inner
            .state
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        let updated =
            Settings::from_update(&value, &state.settings).map_err(|error| (400, error))?;
        save_settings(&self.inner.config_path, &updated)
            .map_err(|error| (500, format!("Unable to save OBS settings: {error}")))?;
        state.settings = updated.clone();
        state.status = Status::default();
        self.inner.generation.fetch_add(1, Ordering::Relaxed);
        Ok(settings_json(&updated))
    }
}

impl Drop for ObsRuntime {
    fn drop(&mut self) {
        self.inner.stop.store(true, Ordering::Relaxed);
        if let Some(worker) = self
            .worker
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .take()
        {
            let _ = worker.join();
        }
    }
}

impl Settings {
    fn from_update(value: &Value, current: &Self) -> Result<Self, String> {
        let object = value
            .as_object()
            .ok_or_else(|| "OBS settings must be a JSON object".to_owned())?;
        let enabled = value
            .get("enabled")
            .and_then(Value::as_bool)
            .ok_or_else(|| "OBS settings require a boolean enabled field".to_owned())?;
        let host = value
            .get("host")
            .and_then(Value::as_str)
            .map(str::trim)
            .ok_or_else(|| "OBS settings require a host".to_owned())?;
        if host.is_empty()
            || host.len() > 253
            || host.chars().any(|character| {
                character.is_whitespace() || matches!(character, '/' | '\\' | '@' | '?' | '#')
            })
        {
            return Err("OBS host is invalid".to_owned());
        }
        let host = host
            .strip_prefix('[')
            .and_then(|host| host.strip_suffix(']'))
            .unwrap_or(host)
            .to_owned();
        let port = value
            .get("port")
            .and_then(Value::as_u64)
            .filter(|port| (1..=u16::MAX as u64).contains(port))
            .ok_or_else(|| "OBS port must be an integer from 1 to 65535".to_owned())?
            as u16;

        let mut settings = Self {
            enabled,
            host,
            port,
            password: current.password.clone(),
            forward_record_state_changed: current.forward_record_state_changed,
        };
        if let Some(forward) = value.get("forward") {
            let forward = forward
                .as_object()
                .ok_or_else(|| "OBS forward settings must be a JSON object".to_owned())?;
            if let Some(value) = forward.get("record_state_changed") {
                settings.forward_record_state_changed = value
                    .as_bool()
                    .ok_or_else(|| "forward.record_state_changed must be a boolean".to_owned())?;
            }
        }
        if value.get("clearPassword").and_then(Value::as_bool) == Some(true) {
            settings.password.clear();
        } else if let Some(password) = value.get("password") {
            let password = password
                .as_str()
                .ok_or_else(|| "OBS password must be a string".to_owned())?;
            if password.len() > 1024 {
                return Err("OBS password is too long".to_owned());
            }
            if !password.is_empty() {
                settings.password = password.to_owned();
            }
        }
        if object.contains_key("clearPassword")
            && value
                .get("clearPassword")
                .and_then(Value::as_bool)
                .is_none()
        {
            return Err("clearPassword must be a boolean".to_owned());
        }
        Ok(settings)
    }
}

fn settings_json(settings: &Settings) -> Value {
    json!({
        "enabled": settings.enabled,
        "host": settings.host,
        "port": settings.port,
        "passwordConfigured": !settings.password.is_empty(),
        "forward": { "record_state_changed": settings.forward_record_state_changed }
    })
}

fn read_settings(path: &Path) -> io::Result<Settings> {
    super::super::paths::reject_link(path)?;
    let file = match fs::File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Settings::default()),
        Err(error) => return Err(error),
    };
    if !file.metadata()?.is_file() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "OBS settings must be a file",
        ));
    }
    let mut bytes = Vec::new();
    file.take(MAX_SETTINGS_BYTES + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_SETTINGS_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "OBS settings exceed the allowed size",
        ));
    }
    let value: Value = serde_json::from_slice(&bytes)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
    let mut settings = Settings::default();
    settings.enabled = value["enabled"].as_bool().unwrap_or(false);
    if let Some(host) = value["host"].as_str() {
        settings.host = host.to_owned();
    }
    settings.port = value["port"]
        .as_u64()
        .filter(|port| (1..=u16::MAX as u64).contains(port))
        .unwrap_or(4455) as u16;
    settings.forward_record_state_changed = value["forward"]["record_state_changed"]
        .as_bool()
        .unwrap_or(true);
    if let Some(password) = value["password"].as_str() {
        settings.password = if let Some(encoded) = password.strip_prefix("dpapi:") {
            let protected = decode_hex(encoded)?;
            String::from_utf8(unprotect_password(&protected)?)
                .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?
        } else {
            password.to_owned()
        };
    }
    if settings.password.len() > 1024 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "OBS password is too long",
        ));
    }
    Ok(settings)
}

fn save_settings(path: &Path, settings: &Settings) -> io::Result<()> {
    let parent = path.parent().ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            "OBS settings path has no parent",
        )
    })?;
    super::super::paths::reject_link(parent)?;
    fs::create_dir_all(parent)?;
    super::super::paths::reject_link(parent)?;
    super::super::paths::reject_link(path)?;

    let password = if settings.password.is_empty() {
        String::new()
    } else {
        format!(
            "dpapi:{}",
            encode_hex(&protect_password(settings.password.as_bytes())?)
        )
    };
    let data = serde_json::to_vec_pretty(&json!({
        "enabled": settings.enabled,
        "host": settings.host,
        "port": settings.port,
        "password": password,
        "forward": { "record_state_changed": settings.forward_record_state_changed }
    }))
    .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
    let temp_path = path.with_extension(format!(
        "obs-{}-{}.tmp",
        std::process::id(),
        SETTINGS_FILE_ID.fetch_add(1, Ordering::Relaxed)
    ));
    super::super::paths::reject_link(&temp_path)?;
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temp_path)?;
    file.write_all(&data)?;
    file.sync_all()?;
    drop(file);
    let result = replace_file(&temp_path, path);
    if result.is_err() {
        let _ = fs::remove_file(&temp_path);
    }
    result
}

fn replace_file(source: &Path, destination: &Path) -> io::Result<()> {
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        #[link(name = "kernel32")]
        extern "system" {
            fn MoveFileExW(existing: *const u16, new: *const u16, flags: u32) -> i32;
        }
        let source: Vec<u16> = source.as_os_str().encode_wide().chain(Some(0)).collect();
        let destination: Vec<u16> = destination
            .as_os_str()
            .encode_wide()
            .chain(Some(0))
            .collect();
        if unsafe { MoveFileExW(source.as_ptr(), destination.as_ptr(), 0x1 | 0x8) } == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }
    #[cfg(not(windows))]
    {
        fs::rename(source, destination)
    }
}

#[repr(C)]
struct DataBlob {
    size: u32,
    data: *mut u8,
}

fn protect_password(password: &[u8]) -> io::Result<Vec<u8>> {
    #[link(name = "crypt32")]
    extern "system" {
        fn CryptProtectData(
            input: *const DataBlob,
            description: *const u16,
            entropy: *const DataBlob,
            reserved: *mut std::ffi::c_void,
            prompt: *mut std::ffi::c_void,
            flags: u32,
            output: *mut DataBlob,
        ) -> i32;
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn LocalFree(memory: *mut std::ffi::c_void) -> *mut std::ffi::c_void;
    }
    protect_or_unprotect(
        password,
        |input, output| unsafe {
            CryptProtectData(
                input,
                std::ptr::null(),
                std::ptr::null(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                1,
                output,
            )
        },
        LocalFree,
    )
}

fn unprotect_password(password: &[u8]) -> io::Result<Vec<u8>> {
    #[link(name = "crypt32")]
    extern "system" {
        fn CryptUnprotectData(
            input: *const DataBlob,
            description: *mut *mut u16,
            entropy: *const DataBlob,
            reserved: *mut std::ffi::c_void,
            prompt: *mut std::ffi::c_void,
            flags: u32,
            output: *mut DataBlob,
        ) -> i32;
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn LocalFree(memory: *mut std::ffi::c_void) -> *mut std::ffi::c_void;
    }
    protect_or_unprotect(
        password,
        |input, output| unsafe {
            CryptUnprotectData(
                input,
                std::ptr::null_mut(),
                std::ptr::null(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                1,
                output,
            )
        },
        LocalFree,
    )
}

fn protect_or_unprotect(
    bytes: &[u8],
    operation: impl FnOnce(*const DataBlob, *mut DataBlob) -> i32,
    free: unsafe extern "system" fn(*mut std::ffi::c_void) -> *mut std::ffi::c_void,
) -> io::Result<Vec<u8>> {
    let input = DataBlob {
        size: u32::try_from(bytes.len()).map_err(|_| {
            io::Error::new(io::ErrorKind::InvalidInput, "OBS password is too large")
        })?,
        data: bytes.as_ptr() as *mut u8,
    };
    let mut output = DataBlob {
        size: 0,
        data: std::ptr::null_mut(),
    };
    if operation(&input, &mut output) == 0 {
        return Err(io::Error::last_os_error());
    }
    let result = unsafe { std::slice::from_raw_parts(output.data, output.size as usize).to_vec() };
    unsafe {
        free(output.data.cast());
    }
    Ok(result)
}

fn encode_hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push(HEX[(byte >> 4) as usize] as char);
        out.push(HEX[(byte & 0x0f) as usize] as char);
    }
    out
}

fn decode_hex(value: &str) -> io::Result<Vec<u8>> {
    if value.len() % 2 != 0 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "invalid encrypted OBS password",
        ));
    }
    value
        .as_bytes()
        .chunks_exact(2)
        .map(|pair| {
            let high = (pair[0] as char).to_digit(16);
            let low = (pair[1] as char).to_digit(16);
            match (high, low) {
                (Some(high), Some(low)) => Ok(((high << 4) | low) as u8),
                _ => Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "invalid encrypted OBS password",
                )),
            }
        })
        .collect()
}

fn run(inner: Arc<Inner>) {
    while !inner.stop.load(Ordering::Relaxed) {
        let generation = inner.generation.load(Ordering::Relaxed);
        let settings = {
            let state = inner
                .state
                .lock()
                .unwrap_or_else(|error| error.into_inner());
            state.settings.clone()
        };
        if !settings.enabled || !inner.permit.allowed() {
            sleep_interruptible(&inner, Duration::from_millis(250), generation);
            continue;
        }
        match connect_and_run(&inner, &settings, generation) {
            Ok(()) => {}
            Err(error) => {
                if inner.generation.load(Ordering::Relaxed) == generation {
                    let mut state = inner
                        .state
                        .lock()
                        .unwrap_or_else(|error| error.into_inner());
                    state.status.connected = false;
                    state.status.recording = false;
                    state.status.recording_known = false;
                    state.status.error = error.to_string();
                    (inner.log)(format!("[obs] connection unavailable: {error}"));
                }
                sleep_interruptible(&inner, RECONNECT_DELAY, generation);
            }
        }
    }
}

fn connect_and_run(inner: &Inner, settings: &Settings, generation: u64) -> Result<(), String> {
    let addresses = (settings.host.as_str(), settings.port)
        .to_socket_addrs()
        .map_err(|error| format!("OBS host lookup failed: {error}"))?;
    let mut last_error = None;
    for address in addresses {
        if inner.stop.load(Ordering::Relaxed)
            || inner.generation.load(Ordering::Relaxed) != generation
        {
            return Ok(());
        }
        match TcpStream::connect_timeout(&address, CONNECT_TIMEOUT) {
            Ok(stream) => {
                stream
                    .set_read_timeout(Some(READ_TIMEOUT))
                    .map_err(|error| error.to_string())?;
                stream
                    .set_write_timeout(Some(READ_TIMEOUT))
                    .map_err(|error| error.to_string())?;
                let host = if settings.host.contains(':') {
                    format!("[{}]", settings.host)
                } else {
                    settings.host.clone()
                };
                let request = format!("ws://{host}:{}/", settings.port)
                    .into_client_request()
                    .map_err(|error| error.to_string())?;
                let mut config = WebSocketConfig::default();
                config.max_message_size = Some(MAX_WEBSOCKET_MESSAGE);
                config.max_frame_size = Some(MAX_WEBSOCKET_MESSAGE);
                let (mut socket, _) = client_with_config(request, stream, Some(config))
                    .map_err(|error| error.to_string())?;
                (inner.log)(format!(
                    "[obs] websocket connected to {}:{}",
                    settings.host, settings.port
                ));
                return receive_loop(inner, &mut socket, settings, generation);
            }
            Err(error) => last_error = Some(error),
        }
    }
    Err(last_error
        .map(|error| format!("OBS connection failed: {error}"))
        .unwrap_or_else(|| "OBS host resolved to no addresses".to_owned()))
}

fn receive_loop(
    inner: &Inner,
    socket: &mut tungstenite::WebSocket<TcpStream>,
    settings: &Settings,
    generation: u64,
) -> Result<(), String> {
    let mut identified = false;
    let mut baseline = OutputBaseline::default();
    while !inner.stop.load(Ordering::Relaxed)
        && inner.permit.allowed()
        && inner.generation.load(Ordering::Relaxed) == generation
    {
        match socket.read() {
            Ok(Message::Text(text)) => {
                if inner.stop.load(Ordering::Relaxed)
                    || !inner.permit.allowed()
                    || inner.generation.load(Ordering::Relaxed) != generation
                {
                    return Ok(());
                }
                if text.len() > MAX_WEBSOCKET_MESSAGE {
                    return Err("OBS WebSocket message exceeds 1 MiB".to_owned());
                }
                let payload: Value = serde_json::from_str(text.as_ref())
                    .map_err(|error| format!("Invalid OBS WebSocket JSON: {error}"))?;
                match payload["op"].as_u64() {
                    Some(0) => {
                        let auth = payload["d"]["authentication"]["salt"]
                            .as_str()
                            .zip(payload["d"]["authentication"]["challenge"].as_str())
                            .map(|(salt, challenge)| {
                                build_authentication(&settings.password, salt, challenge)
                            });
                        let mut identify = json!({
                            "rpcVersion": 1,
                            "eventSubscriptions": EVENT_SUBSCRIPTIONS_OUTPUTS
                        });
                        if let Some(auth) = auth {
                            identify["authentication"] = Value::String(auth);
                        }
                        send_json(socket, &json!({ "op": 1, "d": identify }))?;
                    }
                    Some(2) => {
                        if !identified {
                            identified = true;
                            {
                                let mut state = inner
                                    .state
                                    .lock()
                                    .unwrap_or_else(|error| error.into_inner());
                                state.status.connected = true;
                                state.status.error.clear();
                            }
                            (inner.log)("[obs] websocket identified and ready".to_owned());
                            send_request(socket, "GetRecordStatus", "spn-record-status")?;
                            send_request(socket, "GetReplayBufferStatus", "spn-replay-status")?;
                            send_request(socket, "GetStreamStatus", "spn-stream-status")?;
                            send_request(socket, "GetVersion", "spn-version")?;
                        }
                    }
                    Some(5) if identified => handle_event(inner, settings, &payload, &mut baseline),
                    Some(7) if identified => handle_response(inner, &payload, &mut baseline),
                    _ => {}
                }
            }
            Ok(Message::Ping(payload)) => {
                socket
                    .send(Message::Pong(payload))
                    .map_err(|error| error.to_string())?;
            }
            Ok(Message::Close(_)) => return Err("OBS WebSocket closed the connection".to_owned()),
            Ok(_) => {}
            Err(tungstenite::Error::Io(error))
                if matches!(
                    error.kind(),
                    io::ErrorKind::WouldBlock
                        | io::ErrorKind::TimedOut
                        | io::ErrorKind::Interrupted
                ) => {}
            Err(tungstenite::Error::ConnectionClosed | tungstenite::Error::AlreadyClosed) => {
                return Err("OBS WebSocket closed the connection".to_owned())
            }
            Err(error) => return Err(format!("OBS WebSocket failed: {error}")),
        }
    }
    Ok(())
}

fn send_json(
    socket: &mut tungstenite::WebSocket<TcpStream>,
    payload: &Value,
) -> Result<(), String> {
    let text = serde_json::to_string(payload).map_err(|error| error.to_string())?;
    socket
        .send(Message::Text(text.into()))
        .map_err(|error| format!("OBS WebSocket send failed: {error}"))
}

fn send_request(
    socket: &mut tungstenite::WebSocket<TcpStream>,
    request_type: &str,
    request_id: &str,
) -> Result<(), String> {
    send_json(
        socket,
        &json!({
            "op": 6,
            "d": { "requestType": request_type, "requestId": request_id }
        }),
    )
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RecordOutput {
    Stopped,
    Recording,
    Paused,
}

#[derive(Default)]
struct OutputBaseline {
    record: Option<RecordOutput>,
    replay: Option<bool>,
    stream: Option<bool>,
}

// Return true only for a transition. Status queries seed silently and never
// overwrite an event that arrived while the initial requests were in flight.
fn changed<T: Copy + PartialEq>(slot: &mut Option<T>, value: T) -> bool {
    let changed = *slot != Some(value);
    *slot = Some(value);
    changed
}

fn handle_response(inner: &Inner, payload: &Value, baseline: &mut OutputBaseline) {
    let data = &payload["d"];
    if data["requestStatus"]["result"].as_bool() != Some(true) {
        return;
    }
    let response = &data["responseData"];
    let mut state = inner
        .state
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    match data["requestId"].as_str() {
        Some("spn-record-status") => {
            if baseline.record.is_none() {
                if let Some(recording) = response["outputActive"].as_bool() {
                    baseline.record = Some(if !recording {
                        RecordOutput::Stopped
                    } else if response["outputPaused"].as_bool() == Some(true) {
                        RecordOutput::Paused
                    } else {
                        RecordOutput::Recording
                    });
                    state.status.recording = recording;
                    state.status.recording_known = true;
                }
            }
        }
        Some("spn-replay-status") => {
            if baseline.replay.is_none() {
                baseline.replay = response["outputActive"].as_bool();
            }
        }
        Some("spn-stream-status") => {
            if baseline.stream.is_none() {
                baseline.stream = response["outputActive"].as_bool();
            }
        }
        Some("spn-version") => {
            if let Some(version) = response["obsVersion"].as_str() {
                state.status.version = version.to_owned();
            }
        }
        _ => {}
    }
}

fn reserve_replay_duration_job(jobs: &AtomicUsize) -> bool {
    if jobs.fetch_add(1, Ordering::AcqRel) >= MAX_REPLAY_DURATION_JOBS {
        jobs.fetch_sub(1, Ordering::AcqRel);
        false
    } else {
        true
    }
}

fn handle_event(
    inner: &Inner,
    settings: &Settings,
    payload: &Value,
    baseline: &mut OutputBaseline,
) {
    let data = &payload["d"];
    let event_type = data["eventType"].as_str().unwrap_or_default();
    let event_data = &data["eventData"];
    let output_state = event_data["outputState"].as_str().unwrap_or_default();
    let selection = match (event_type, output_state) {
        ("RecordStateChanged", "OBS_WEBSOCKET_OUTPUT_STARTED") => {
            update_recording(inner, true);
            changed(&mut baseline.record, RecordOutput::Recording).then_some("RECORD_STARTED")
        }
        ("RecordStateChanged", "OBS_WEBSOCKET_OUTPUT_STOPPED") => {
            update_recording(inner, false);
            changed(&mut baseline.record, RecordOutput::Stopped).then_some("RECORD_STOPPED")
        }
        ("RecordStateChanged", "OBS_WEBSOCKET_OUTPUT_PAUSED") => {
            update_recording(inner, true);
            changed(&mut baseline.record, RecordOutput::Paused).then_some("RECORD_PAUSED")
        }
        ("RecordStateChanged", "OBS_WEBSOCKET_OUTPUT_RESUMED") => {
            update_recording(inner, true);
            changed(&mut baseline.record, RecordOutput::Recording).then_some("RECORD_RESUMED")
        }
        ("ReplayBufferStateChanged", "OBS_WEBSOCKET_OUTPUT_STARTED") => {
            changed(&mut baseline.replay, true).then_some("INSTANT_REPLAY_STARTED")
        }
        ("ReplayBufferStateChanged", "OBS_WEBSOCKET_OUTPUT_STOPPED") => {
            changed(&mut baseline.replay, false).then_some("INSTANT_REPLAY_STOPPED")
        }
        ("StreamStateChanged", "OBS_WEBSOCKET_OUTPUT_STARTED") => {
            changed(&mut baseline.stream, true).then_some("BROADCAST_STARTED")
        }
        ("StreamStateChanged", "OBS_WEBSOCKET_OUTPUT_STOPPED") => {
            changed(&mut baseline.stream, false).then_some("BROADCAST_STOPPED")
        }
        _ => None,
    };
    if settings.forward_record_state_changed {
        if let Some(selection) = selection {
            publish_notification(inner, json!({ "selection": selection }));
        }
    }
    if event_type == "ReplayBufferSaved" {
        let saved_path = event_data["savedReplayPath"].as_str().map(PathBuf::from);
        let publish = inner.publish.clone();
        let log = inner.log.clone();
        if !reserve_replay_duration_job(&REPLAY_DURATION_JOBS) {
            (inner.log)("[obs] replay duration worker limit reached".to_owned());
            publish_notification(
                inner,
                json!({
                    "selection": "INSTANT_REPLAY_SAVED",
                    "durationUnavailable": true
                }),
            );
            return;
        }
        let fallback_publish = publish.clone();
        let fallback_log = log.clone();
        let worker = thread::Builder::new()
            .name("spn-obs-replay-duration".into())
            .spawn(move || {
                let _guard = ReplayDurationJob;
                let notification = match saved_path {
                    Some(path) => match wait_for_saved_replay_duration(&path) {
                        Ok(seconds) => replay_saved_notification(seconds),
                        Err(error) => {
                            log(format!("[obs] replay duration unavailable: {error}"));
                            json!({
                                "selection": "INSTANT_REPLAY_SAVED",
                                "durationUnavailable": true
                            })
                        }
                    },
                    None => json!({
                        "selection": "INSTANT_REPLAY_SAVED",
                        "durationUnavailable": true
                    }),
                };
                publish_notification_to(&publish, &log, notification);
            });
        if let Err(error) = worker {
            REPLAY_DURATION_JOBS.fetch_sub(1, Ordering::AcqRel);
            (inner.log)(format!("[obs] replay duration worker unavailable: {error}"));
            publish_notification_to(
                &fallback_publish,
                &fallback_log,
                json!({
                    "selection": "INSTANT_REPLAY_SAVED",
                    "durationUnavailable": true
                }),
            );
        }
    }
}

struct ReplayDurationJob;

impl Drop for ReplayDurationJob {
    fn drop(&mut self) {
        REPLAY_DURATION_JOBS.fetch_sub(1, Ordering::AcqRel);
    }
}

fn update_recording(inner: &Inner, recording: bool) {
    let mut state = inner
        .state
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    state.status.recording = recording;
    state.status.recording_known = true;
}

fn publish_notification(inner: &Inner, mut notification: Value) {
    if let Some(object) = notification.as_object_mut() {
        let id = EVENT_ID.fetch_add(1, Ordering::Relaxed);
        object.insert(
            "eventId".to_owned(),
            Value::String(format!("{:x}-{id:x}", std::process::id())),
        );
    }
    publish_notification_to(&inner.publish, &inner.log, notification);
}

fn publish_notification_to(publish: &EventPublisher, log: &Log, mut notification: Value) {
    if let Some(object) = notification.as_object_mut() {
        if !object.contains_key("eventId") {
            let id = EVENT_ID.fetch_add(1, Ordering::Relaxed);
            object.insert(
                "eventId".to_owned(),
                Value::String(format!("{:x}-{id:x}", std::process::id())),
            );
        }
    }
    let event = json!({ "events": [{ "name": EVENT_NAME, "data": notification }] });
    if let Err(error) = publish(event) {
        log(format!("[obs] notification delivery failed: {error}"));
    }
}

fn replay_saved_notification(seconds: u32) -> Value {
    json!({
        "selection": "INSTANT_REPLAY_SAVED",
        "arg1": seconds / 60,
        "arg2": seconds % 60
    })
}

fn build_authentication(password: &str, salt: &str, challenge: &str) -> String {
    let salted = Sha256::digest(format!("{password}{salt}").as_bytes());
    let secret = BASE64.encode(salted);
    BASE64.encode(Sha256::digest(format!("{secret}{challenge}").as_bytes()))
}

fn sleep_interruptible(inner: &Inner, delay: Duration, generation: u64) {
    let deadline = std::time::Instant::now() + delay;
    while !inner.stop.load(Ordering::Relaxed)
        && inner.generation.load(Ordering::Relaxed) == generation
        && std::time::Instant::now() < deadline
    {
        thread::sleep(Duration::from_millis(50));
    }
}

fn wait_for_saved_replay_duration(path: &Path) -> io::Result<u32> {
    if !path.is_absolute() || path.to_string_lossy().starts_with(r"\\") {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "OBS returned a path that is not a local absolute path",
        ));
    }
    super::super::paths::reject_link(path)?;
    let mut previous_length = None;
    for _ in 0..20 {
        let length = fs::metadata(path).ok().map(|metadata| metadata.len());
        if length.is_some_and(|length| length > 0) && length == previous_length {
            return read_media_duration_seconds(path);
        }
        previous_length = length;
        thread::sleep(Duration::from_millis(250));
    }
    Err(io::Error::new(
        io::ErrorKind::TimedOut,
        "saved replay file did not become available and stable",
    ))
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Guid {
    data1: u32,
    data2: u16,
    data3: u16,
    data4: [u8; 8],
}

#[repr(C, align(8))]
struct PropVariant {
    variant_type: u16,
    reserved: [u16; 3],
    value: i64,
    extra: u64,
}

#[repr(C)]
struct SourceReaderVTable {
    query_interface: unsafe extern "system" fn(
        *mut SourceReader,
        *const Guid,
        *mut *mut std::ffi::c_void,
    ) -> i32,
    add_ref: unsafe extern "system" fn(*mut SourceReader) -> u32,
    release: unsafe extern "system" fn(*mut SourceReader) -> u32,
    get_stream_selection: usize,
    set_stream_selection: usize,
    get_native_media_type: usize,
    get_current_media_type: usize,
    set_current_media_type: usize,
    set_current_position: usize,
    read_sample: usize,
    flush: usize,
    get_service_for_stream: usize,
    get_presentation_attribute:
        unsafe extern "system" fn(*mut SourceReader, u32, *const Guid, *mut PropVariant) -> i32,
}

#[repr(C)]
struct SourceReader {
    vtable: *const SourceReaderVTable,
}

fn read_media_duration_seconds(path: &Path) -> io::Result<u32> {
    use std::{ffi::c_void, os::windows::ffi::OsStrExt};
    let _guard = MEDIA_FOUNDATION_SYNC
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    #[link(name = "mfplat")]
    extern "system" {
        fn MFStartup(version: u32, flags: u32) -> i32;
        fn MFShutdown() -> i32;
    }
    #[link(name = "mfreadwrite")]
    extern "system" {
        fn MFCreateSourceReaderFromURL(
            url: *const u16,
            attributes: *mut c_void,
            source_reader: *mut *mut SourceReader,
        ) -> i32;
    }
    #[link(name = "ole32")]
    extern "system" {
        fn PropVariantClear(value: *mut PropVariant) -> i32;
    }
    const DURATION_ATTRIBUTE: Guid = Guid {
        data1: 0x6c990d33,
        data2: 0xbb8e,
        data3: 0x477a,
        data4: [0x85, 0x98, 0x0d, 0x5d, 0x96, 0xfc, 0xd8, 0x8a],
    };
    let mut url: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    let started = unsafe { MFStartup(0x0002_0070, 0) };
    if started < 0 {
        return Err(io::Error::from_raw_os_error(started));
    }
    let mut reader = std::ptr::null_mut();
    let result =
        unsafe { MFCreateSourceReaderFromURL(url.as_mut_ptr(), std::ptr::null_mut(), &mut reader) };
    if result < 0 {
        unsafe {
            MFShutdown();
        }
        return Err(io::Error::from_raw_os_error(result));
    }
    let mut value = PropVariant {
        variant_type: 0,
        reserved: [0; 3],
        value: 0,
        extra: 0,
    };
    let hr = unsafe {
        ((*(*reader).vtable).get_presentation_attribute)(
            reader,
            u32::MAX,
            &DURATION_ATTRIBUTE,
            &mut value,
        )
    };
    let duration = if hr < 0 {
        Err(io::Error::from_raw_os_error(hr))
    } else if !matches!(value.variant_type, 20 | 21) || value.value <= 0 {
        Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Media Foundation returned an unsupported duration",
        ))
    } else {
        let seconds = (value.value as f64 / 10_000_000.0).round();
        if !(1.0..=u32::MAX as f64).contains(&seconds) {
            Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "replay duration is outside the supported range",
            ))
        } else {
            Ok(seconds as u32)
        }
    };
    unsafe {
        PropVariantClear(&mut value);
        ((*(*reader).vtable).release)(reader);
        MFShutdown();
    }
    duration
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{net::TcpListener, sync::mpsc};

    fn test_path() -> PathBuf {
        std::env::temp_dir().join(format!(
            "spn-obs-runtime-test-{}-{}.json",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ))
    }

    fn read_test_json(socket: &mut tungstenite::WebSocket<TcpStream>) -> Value {
        loop {
            match socket.read().unwrap() {
                Message::Text(text) => return serde_json::from_str(text.as_ref()).unwrap(),
                Message::Ping(payload) => socket.send(Message::Pong(payload)).unwrap(),
                _ => {}
            }
        }
    }

    fn write_silent_wav(path: &Path) {
        let data_len = 8_000u32 * 2;
        let mut wav = Vec::with_capacity((44 + data_len) as usize);
        wav.extend_from_slice(b"RIFF");
        wav.extend_from_slice(&(36 + data_len).to_le_bytes());
        wav.extend_from_slice(b"WAVEfmt ");
        wav.extend_from_slice(&16u32.to_le_bytes());
        wav.extend_from_slice(&1u16.to_le_bytes());
        wav.extend_from_slice(&1u16.to_le_bytes());
        wav.extend_from_slice(&8_000u32.to_le_bytes());
        wav.extend_from_slice(&16_000u32.to_le_bytes());
        wav.extend_from_slice(&2u16.to_le_bytes());
        wav.extend_from_slice(&16u16.to_le_bytes());
        wav.extend_from_slice(b"data");
        wav.extend_from_slice(&data_len.to_le_bytes());
        wav.resize((44 + data_len) as usize, 0);
        fs::write(path, wav).unwrap();
    }

    #[test]
    fn obs_authentication_uses_the_v5_challenge_sequence() {
        assert_eq!(
            build_authentication("test-password", "test-salt", "test-challenge"),
            "zBIloly70ANx+T9nUkQVuTCqTUuHtfrqEdn8XDQ3m/s="
        );
    }

    #[test]
    fn settings_require_valid_fields_and_keep_forward_defaults() {
        let defaults = Settings::default();
        let settings = Settings::from_update(
            &json!({ "enabled": true, "host": "localhost", "port": 4455 }),
            &defaults,
        )
        .unwrap();
        assert!(settings.enabled);
        assert!(settings.forward_record_state_changed);
        assert!(Settings::from_update(
            &json!({ "enabled": true, "host": "", "port": 4455 }),
            &defaults
        )
        .is_err());
        assert!(Settings::from_update(
            &json!({ "enabled": true, "host": "localhost", "port": 0 }),
            &defaults
        )
        .is_err());
        assert!(Settings::from_update(
            &json!({ "enabled": true, "host": "localhost", "port": 4455, "password": 42 }),
            &defaults
        )
        .is_err());
    }

    #[test]
    fn replay_duration_is_split_into_osc_minutes_and_seconds() {
        assert_eq!(
            replay_saved_notification(125),
            json!({ "selection": "INSTANT_REPLAY_SAVED", "arg1": 2, "arg2": 5 })
        );
    }

    #[test]
    fn replay_duration_jobs_are_bounded() {
        let jobs = AtomicUsize::new(0);
        for _ in 0..MAX_REPLAY_DURATION_JOBS {
            assert!(reserve_replay_duration_job(&jobs));
        }
        assert_eq!(jobs.load(Ordering::Acquire), MAX_REPLAY_DURATION_JOBS);
        assert!(!reserve_replay_duration_job(&jobs));
        assert_eq!(jobs.load(Ordering::Acquire), MAX_REPLAY_DURATION_JOBS);
    }

    #[test]
    fn media_foundation_reads_duration_from_test_owned_silent_wav() {
        let path = test_path().with_extension("wav");
        write_silent_wav(&path);
        let duration = wait_for_saved_replay_duration(&path).unwrap();
        fs::remove_file(path).unwrap();
        assert_eq!(duration, 1);
    }

    #[test]
    fn saved_replay_path_rejects_non_local_or_relative_paths() {
        assert!(wait_for_saved_replay_duration(Path::new("relative.mp4")).is_err());
        assert!(wait_for_saved_replay_duration(Path::new(r"\\server\share\replay.mp4")).is_err());
    }

    #[test]
    fn invalid_settings_keep_the_control_api_available_and_report_status() {
        let config_path = test_path();
        fs::write(&config_path, b"{").unwrap();
        let runtime =
            ObsRuntime::start(config_path.clone(), Arc::new(|_| {}), Arc::new(|_| Ok(()))).unwrap();
        let status = runtime.status_json();
        assert_eq!(status["enabled"], false);
        assert_eq!(status["error"], "OBS settings could not be loaded");
        assert_eq!(runtime.route("GET", "/v1/obs/settings", b"").0, 200);
        drop(runtime);
        fs::remove_file(config_path).unwrap();
    }

    #[test]
    fn reconnect_after_failure_uses_fixed_two_seconds_and_disable_stops_it() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let port = listener.local_addr().unwrap().port();
        let config_path = test_path();
        let runtime =
            ObsRuntime::start(config_path.clone(), Arc::new(|_| {}), Arc::new(|_| Ok(()))).unwrap();
        let enabled = |enabled| json!({"enabled": enabled, "host": "127.0.0.1", "port": port});
        let started = std::time::Instant::now();
        assert_eq!(
            runtime
                .route(
                    "POST",
                    "/v1/obs/settings",
                    enabled(true).to_string().as_bytes()
                )
                .0,
            200
        );
        let accept = || {
            let deadline = std::time::Instant::now() + Duration::from_secs(4);
            loop {
                match listener.accept() {
                    Ok((stream, _)) => {
                        drop(stream);
                        return std::time::Instant::now();
                    }
                    Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
                        assert!(std::time::Instant::now() < deadline, "no OBS retry");
                        thread::sleep(Duration::from_millis(10));
                    }
                    Err(error) => panic!("test socket accept failed: {error}"),
                }
            }
        };
        let first = accept();
        assert!(first.duration_since(started) < Duration::from_secs(1));
        let second = accept();
        let third = accept();
        for delay in [second.duration_since(first), third.duration_since(second)] {
            assert!(
                delay >= Duration::from_millis(1900) && delay < Duration::from_secs(3),
                "unexpected retry delay {delay:?}"
            );
        }
        assert_eq!(
            runtime
                .route(
                    "POST",
                    "/v1/obs/settings",
                    enabled(false).to_string().as_bytes()
                )
                .0,
            200
        );
        thread::sleep(Duration::from_millis(2150));
        assert_eq!(
            listener.accept().unwrap_err().kind(),
            io::ErrorKind::WouldBlock
        );
        drop(runtime);
        fs::remove_file(config_path).unwrap();
    }

    #[test]
    fn test_owned_websocket_drives_status_and_replay_notifications() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let replay_path = test_path().with_extension("wav");
        write_silent_wav(&replay_path);
        let server_replay_path = replay_path.clone();
        let server = thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(3)))
                .unwrap();
            let mut socket = tungstenite::accept(stream).unwrap();
            socket
                .send(Message::Text(
                    json!({
                        "op": 0,
                        "d": {
                            "obsWebSocketVersion": "5.0.0",
                            "rpcVersion": 1,
                            "authentication": { "salt": "test-salt", "challenge": "test-challenge" }
                        }
                    })
                    .to_string()
                    .into(),
                ))
                .unwrap();
            let identify = read_test_json(&mut socket);
            assert_eq!(identify["op"], 1);
            assert_eq!(
                identify["d"]["authentication"],
                "zBIloly70ANx+T9nUkQVuTCqTUuHtfrqEdn8XDQ3m/s="
            );
            assert_eq!(
                identify["d"]["eventSubscriptions"],
                EVENT_SUBSCRIPTIONS_OUTPUTS
            );
            socket
                .send(Message::Text(
                    json!({ "op": 2, "d": { "negotiatedRpcVersion": 1 } })
                        .to_string()
                        .into(),
                ))
                .unwrap();

            for _ in 0..4 {
                let request = read_test_json(&mut socket);
                let request_type = request["d"]["requestType"].as_str().unwrap();
                let request_id = request["d"]["requestId"].as_str().unwrap();
                let response_data = match request_type {
                    "GetRecordStatus" => json!({ "outputActive": false, "outputPaused": false }),
                    "GetReplayBufferStatus" | "GetStreamStatus" => json!({ "outputActive": false }),
                    "GetVersion" => json!({ "obsVersion": "31.0-test" }),
                    other => panic!("unexpected OBS request: {other}"),
                };
                socket
                    .send(Message::Text(
                        json!({
                            "op": 7,
                            "d": {
                                "requestType": request_type,
                                "requestId": request_id,
                                "requestStatus": { "result": true, "code": 100 },
                                "responseData": response_data
                            }
                        })
                        .to_string()
                        .into(),
                    ))
                    .unwrap();
            }
            // Initial inactive state broadcasts and duplicate state changes
            // must not emit another toast. Only actual transitions publish.
            for output_state in [
                ("RecordStateChanged", "OBS_WEBSOCKET_OUTPUT_STOPPED"),
                ("ReplayBufferStateChanged", "OBS_WEBSOCKET_OUTPUT_STOPPED"),
                ("StreamStateChanged", "OBS_WEBSOCKET_OUTPUT_STOPPED"),
                ("RecordStateChanged", "OBS_WEBSOCKET_OUTPUT_STARTED"),
                ("RecordStateChanged", "OBS_WEBSOCKET_OUTPUT_STARTED"),
                ("RecordStateChanged", "OBS_WEBSOCKET_OUTPUT_PAUSED"),
                ("RecordStateChanged", "OBS_WEBSOCKET_OUTPUT_PAUSED"),
                ("RecordStateChanged", "OBS_WEBSOCKET_OUTPUT_RESUMED"),
                ("ReplayBufferStateChanged", "OBS_WEBSOCKET_OUTPUT_STARTED"),
                ("ReplayBufferStateChanged", "OBS_WEBSOCKET_OUTPUT_STARTED"),
                ("StreamStateChanged", "OBS_WEBSOCKET_OUTPUT_STARTED"),
                ("StreamStateChanged", "OBS_WEBSOCKET_OUTPUT_STOPPED"),
                ("RecordStateChanged", "OBS_WEBSOCKET_OUTPUT_STOPPED"),
                ("ReplayBufferStateChanged", "OBS_WEBSOCKET_OUTPUT_STOPPED"),
            ] {
                socket
                    .send(Message::Text(
                        json!({
                            "op": 5,
                            "d": {
                                "eventType": output_state.0,
                                "eventIntent": EVENT_SUBSCRIPTIONS_OUTPUTS,
                                "eventData": {
                                    "outputState": output_state.1,
                                    "outputActive": true
                                }
                            }
                        })
                        .to_string()
                        .into(),
                    ))
                    .unwrap();
            }
            socket
                .send(Message::Text(
                    json!({
                        "op": 5,
                        "d": {
                            "eventType": "ReplayBufferSaved",
                            "eventIntent": EVENT_SUBSCRIPTIONS_OUTPUTS,
                            "eventData": {
                                "savedReplayPath": server_replay_path.to_string_lossy()
                            }
                        }
                    })
                    .to_string()
                    .into(),
                ))
                .unwrap();
            thread::sleep(Duration::from_secs(1));
        });

        let config_path = test_path();
        let (sender, receiver) = mpsc::channel();
        let publish: EventPublisher = Arc::new(move |events| {
            sender
                .send(events)
                .map_err(|error| io::Error::new(io::ErrorKind::BrokenPipe, error))
        });
        let runtime = ObsRuntime::start(config_path.clone(), Arc::new(|_| {}), publish).unwrap();
        let update = json!({
            "enabled": true,
            "host": "127.0.0.1",
            "port": port,
            "password": "test-password"
        });
        let (status, settings) =
            runtime.route("POST", "/v1/obs/settings", update.to_string().as_bytes());
        assert_eq!(status, 200);
        assert_eq!(settings["passwordConfigured"], true);
        assert_eq!(
            read_settings(&config_path).unwrap().password,
            "test-password"
        );
        let persisted = fs::read_to_string(&config_path).unwrap();
        assert!(persisted.contains("dpapi:"));
        assert!(!persisted.contains("test-password"));

        let notifications: Vec<_> = (0..9)
            .map(|_| receiver.recv_timeout(Duration::from_secs(5)).unwrap())
            .collect();
        let selections: std::collections::HashSet<_> = notifications
            .iter()
            .map(|event| event["events"][0]["data"]["selection"].as_str().unwrap())
            .collect();
        assert_eq!(
            selections,
            std::collections::HashSet::from([
                "RECORD_STARTED",
                "RECORD_STOPPED",
                "RECORD_PAUSED",
                "RECORD_RESUMED",
                "INSTANT_REPLAY_STARTED",
                "INSTANT_REPLAY_STOPPED",
                "INSTANT_REPLAY_SAVED",
                "BROADCAST_STARTED",
                "BROADCAST_STOPPED"
            ])
        );
        assert!(receiver.recv_timeout(Duration::from_millis(100)).is_err());
        assert!(notifications
            .iter()
            .any(|event| { event["events"][0]["data"]["selection"] == "RECORD_STARTED" }));
        assert!(notifications
            .iter()
            .any(|event| { event["events"][0]["data"]["selection"] == "INSTANT_REPLAY_STARTED" }));
        assert!(notifications.iter().any(|event| {
            event["events"][0]["data"]["selection"] == "INSTANT_REPLAY_SAVED"
                && event["events"][0]["data"]["arg1"] == 0
                && event["events"][0]["data"]["arg2"] == 1
        }));
        assert!(notifications.iter().all(|event| {
            event["events"][0]["name"] == EVENT_NAME
                && event["events"][0]["data"]["eventId"].is_string()
        }));

        let deadline = std::time::Instant::now() + Duration::from_secs(2);
        while !runtime.status_json()["connected"]
            .as_bool()
            .unwrap_or(false)
            && std::time::Instant::now() < deadline
        {
            thread::sleep(Duration::from_millis(10));
        }
        let status = runtime.status_json();
        assert_eq!(status["connected"], true);
        assert_eq!(status["recording"], false);
        assert_eq!(status["recordingKnown"], true);
        assert_eq!(
            runtime.route("POST", "/v1/obs/test", b"{}").1["version"],
            "31.0-test"
        );

        drop(runtime);
        server.join().unwrap();
        fs::remove_file(config_path).unwrap();
        fs::remove_file(replay_path).unwrap();
    }
}
