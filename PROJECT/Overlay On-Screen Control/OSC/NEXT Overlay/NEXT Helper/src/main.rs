#![cfg_attr(windows, windows_subsystem = "windows")]

mod eyedropper;
mod native_overlay;
mod obs_bridge;
mod gpu_profile_bridge;
mod sdk_viewer;
mod plugins;

use serde_json::json;
use std::{
    env, fs,
    io::{self, Read, Write},
    net::{SocketAddr, TcpListener, TcpStream, ToSocketAddrs},
    path::{Component, Path, PathBuf},
    process::{Child, Command, Stdio},
    thread,
    time::Duration,
};

const HELPER_ADDR: &str = "127.0.0.1:59014";
const BACKEND_ADDR: &str = "127.0.0.1:59015";
const MAX_REQUEST_BYTES: usize = 1_064_960;
const MAX_HEADER_BYTES: usize = 16_384;
const MAX_BACKEND_RESPONSE_BYTES: usize = 6_000_000;

struct Request {
    method: String,
    path: String,
    body: Vec<u8>,
    wait_for_event: bool,
    host: Option<String>,
    origin: Option<String>,
    referer: Option<String>,
    sec_fetch_site: Option<String>,
    game_profile_header: Option<String>,
    content_type: Option<String>,
    media_range: Option<String>,
}

#[derive(Debug)]
enum RequestError {
    BadRequest,
    TooLarge,
}

struct BackendProcess(Option<Child>);

impl Drop for BackendProcess {
    fn drop(&mut self) {
        if let Some(child) = self.0.as_mut() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

fn dev_playground_enabled(overlay_root: &Path) -> bool {
    let mut dev = false;
    for component in overlay_root.components() {
        if let Component::Normal(name) = component {
            let name = name.to_string_lossy();
            if name.eq_ignore_ascii_case("Build-Product") {
                return false;
            }
            if name.eq_ignore_ascii_case("Build-DEV") {
                dev = true;
            }
        }
    }
    dev
}

fn product_native_ui_enabled(root:&Path)->bool {
    let Some(package)=root.ancestors().nth(3) else{return false};
    let Some(name)=package.file_name().and_then(|n|n.to_str()) else{return false};
    let layout=root.file_name().is_some_and(|n|n=="NEXT Overlay")
        && root.parent().and_then(Path::file_name).is_some_and(|n|n=="OSC")
        && root.parent().and_then(Path::parent).and_then(Path::file_name).is_some_and(|n|n=="Overlay On-Screen Control");
    layout&&(name.eq_ignore_ascii_case("ShadowPlay NEXT")||name.split_once(' ').is_some_and(|(version,tag)|version.split('.').count()==4&&version.split('.').all(|n|!n.is_empty()&&n.bytes().all(|c|c.is_ascii_digit()))&&tag.starts_with('[')&&tag.ends_with(']')))
}
fn sdk_runtime_enabled(root:&Path)->bool{dev_playground_enabled(root)||product_native_ui_enabled(root)}
fn crimson_config(overlay_root: &Path) -> Vec<u8> {
    let dev = dev_playground_enabled(overlay_root);
    let sdk=sdk_runtime_enabled(overlay_root);
    format!("window.__CRIMSON_CONFIG__ = {{endpoint: '/__crimson', push: 'poll', nativeUiPreview: {}, nativeUiPlayground: {}, nativeSdkStatistics: {}, nativeStorageReal: true}};",sdk,sdk,sdk).into_bytes()
}

const DEV_PLAYGROUND: &[u8] = include_bytes!("../../Backend/src/Module/NativeUI/dev-playground.js");
const HOTKEY_MONITOR: &[u8] = include_bytes!(
    "../../Backend/src/Base/Overlay-Base/Settings/Keyboard Shortcuts/hotkey-monitor.js"
);

const OBS_NOTIFICATION_PREFERENCES: &[u8] = include_bytes!(
    "../../Backend/src/Base/Overlay-Base/Settings/Notifications/obs-notification-preferences.js"
);
const NOTIFIER_PREFERENCES: &[u8] = include_bytes!(
    "../../Backend/src/Base/Overlay-Base/Settings/Notifications/Customize Notifier/notifier-preferences.js"
);
const NATIVE_NOTIFIER_RUNTIME: &[u8] =
    include_bytes!("../../Backend/src/Base/Overlay-Base/!Notifier/native-notifier-runtime.js");

fn main() {
    if let Err(error) = run() {
        eprintln!("NEXT Helper failed: {error}");
        std::process::exit(1);
    }
}

fn run() -> io::Result<()> {
    let overlay_root = find_overlay_root()?;
    let _backend = ensure_backend(&overlay_root)?;
    let listener = TcpListener::bind(HELPER_ADDR)?;
    for incoming in listener.incoming() {
        match incoming {
            Ok(stream) => {
                let root = overlay_root.clone();
                thread::spawn(move || {
                    let _ = handle_connection(stream, &root);
                });
            }
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(error),
        }
    }
    Ok(())
}

fn find_overlay_root() -> io::Result<PathBuf> {
    if let Some(root) = env::var_os("NEXT_OVERLAY_ROOT").filter(|value| !value.is_empty()) {
        let root = PathBuf::from(root);
        if !root.is_absolute() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "NEXT_OVERLAY_ROOT must be an absolute path",
            ));
        }
        return Ok(root);
    }
    let executable = env::current_exe()?;
    for ancestor in executable.ancestors() {
        if ancestor
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name.eq_ignore_ascii_case("NEXT Helper"))
        {
            return ancestor.parent().map(Path::to_path_buf).ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "NEXT Helper has no Overlay parent",
                )
            });
        }
    }
    Err(io::Error::new(
        io::ErrorKind::NotFound,
        "could not locate NEXT Overlay root; set NEXT_OVERLAY_ROOT",
    ))
}

fn ensure_backend(overlay_root: &Path) -> io::Result<BackendProcess> {
    if backend_is_healthy() {
        return Ok(BackendProcess(None));
    }
    let executable = find_backend_executable(overlay_root)?;
    let mut command = Command::new(executable);
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    let mut child = command.spawn()?;
    for _ in 0..50 {
        if backend_is_healthy() {
            return Ok(BackendProcess(Some(child)));
        }
        if let Some(status) = child.try_wait()? {
            return Err(io::Error::new(
                io::ErrorKind::Other,
                format!("NEXT Backend exited during startup: {status}"),
            ));
        }
        thread::sleep(Duration::from_millis(100));
    }
    let _ = child.kill();
    let _ = child.wait();
    Err(io::Error::new(
        io::ErrorKind::TimedOut,
        "NEXT Backend did not become healthy within five seconds",
    ))
}

fn find_backend_executable(overlay_root: &Path) -> io::Result<PathBuf> {
    if let Some(path) = env::var_os("NEXT_OVERLAY_BACKEND_EXE").filter(|value| !value.is_empty()) {
        let path = PathBuf::from(path);
        if !path.is_absolute() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "NEXT_OVERLAY_BACKEND_EXE must be an absolute path",
            ));
        }
        if path.is_file() {
            return Ok(path);
        }
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            "NEXT_OVERLAY_BACKEND_EXE does not name a file",
        ));
    }
    let module = overlay_root.join("Backend").join("NEXT Backend");
    let candidates = [
        module.join("NEXT Backend.exe"),
        module.join("NEXT-Backend.exe"),
        module
            .join("target")
            .join("release")
            .join("NEXT-Backend.exe"),
        module.join("target").join("debug").join("NEXT-Backend.exe"),
    ];
    candidates
        .into_iter()
        .find(|candidate| candidate.is_file())
        .ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::NotFound,
                "NEXT Backend executable was not found beside NEXT Helper",
            )
        })
}

fn backend_is_healthy() -> bool {
    let Ok(mut stream) = connect_backend() else {
        return false;
    };
    if write!(
        stream,
        "GET /health HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n"
    )
    .is_err()
    {
        return false;
    }
    let mut response = Vec::new();
    if stream.read_to_end(&mut response).is_err() {
        return false;
    }
    let text = String::from_utf8_lossy(&response);
    text.starts_with("HTTP/1.1 200 ") && text.contains("\"service\":\"NEXT Backend\"")
}

fn connect_backend() -> io::Result<TcpStream> {
    let address = BACKEND_ADDR
        .to_socket_addrs()?
        .next()
        .ok_or_else(|| io::Error::new(io::ErrorKind::AddrNotAvailable, "backend address failed"))?;
    let stream = TcpStream::connect_timeout(&address, Duration::from_secs(2))?;
    stream.set_read_timeout(Some(Duration::from_secs(4)))?;
    stream.set_write_timeout(Some(Duration::from_secs(3)))?;
    Ok(stream)
}

fn handle_connection(stream: TcpStream, overlay_root: &Path) -> io::Result<()> {
    let backend_address = BACKEND_ADDR
        .to_socket_addrs()?
        .next()
        .ok_or_else(|| io::Error::new(io::ErrorKind::AddrNotAvailable, "backend address failed"))?;
    handle_connection_to(stream, overlay_root, backend_address)
}

fn handle_connection_to(
    mut stream: TcpStream,
    overlay_root: &Path,
    backend_address: SocketAddr,
) -> io::Result<()> {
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
    if !request_is_authorized(&request) {
        return send_json(
            &mut stream,
            403,
            json!({"error":"local_origin_denied","message":"NEXT Helper accepts local same-origin requests"}),
        );
    }

    if gpu_profile_bridge::handles(&request.path) {
        return gpu_profile_bridge::proxy(&mut stream, &request);
    }

    match (
        request.method.as_str(),
        request.path.split('?').next().unwrap_or(""),
    ) {
        ("GET", "/__crimson/res/ROGFontsv1.6-Regular.ttf") if sdk_runtime_enabled(overlay_root) => {
            send_response(&mut stream, 200, "font/ttf", include_bytes!("../res/ROGFontsv1.6-Regular.ttf"))
        }
        ("GET", "/__crimson/res/AsusRog-Regular.ttf") if sdk_runtime_enabled(overlay_root) => {
            send_response(&mut stream, 200, "font/ttf", include_bytes!("../res/AsusRog-Regular.ttf"))
        }
        ("POST", "/__crimson/sdk-interval" | "/__crimson/sdk-plugins" | "/__crimson/plugins" | "/__crimson/plugin-download" | "/__crimson/plugin-uninstall") if sdk_runtime_enabled(overlay_root) => {
            if !eyedropper_origin(&request) {
                return send_json(&mut stream, 403, json!({"error":"sdk_denied"}));
            }
            let result = match request.path.as_str() {
                "/__crimson/sdk-plugins" | "/__crimson/plugins" if request.body.is_empty() => Some(plugins::status()),
                "/__crimson/plugin-download" => plugins::download(&request.body),
                "/__crimson/plugin-uninstall" => plugins::uninstall(&request.body),
                "/__crimson/sdk-interval" => sdk_viewer::configure(overlay_root, &request.body),
                _ => None,
            };
            match result {
                Some(value) => send_json(&mut stream, 200, value),
                None => send_json(&mut stream, 400, json!({"error":"invalid_sdk_request"})),
            }
        }
        ("POST", "/__crimson/sdk-stats") if sdk_runtime_enabled(overlay_root) => {
            if !eyedropper_origin(&request) || !request.body.is_empty() {
                return send_json(&mut stream, 403, json!({"error":"sdk_stats_denied"}));
            }
            send_json(&mut stream, 200, sdk_viewer::sample(overlay_root))
        }
        ("GET" | "HEAD", "/__crimson/gallery-media") => gallery_media_proxy(&mut stream,&request,backend_address),
        ("GET", "/health") => send_json(
            &mut stream,
            200,
            json!({"ok":true,"service":"NEXT Helper","backend":"NEXT Backend"}),
        ),
        ("GET", "/__crimson/config.js") => send_response(
            &mut stream,
            200,
            "application/javascript; charset=utf-8",
            &crimson_config(overlay_root),
        ),
        ("GET", "/__crimson/sdk-statistics.js") if product_native_ui_enabled(overlay_root) => { send_response(&mut stream,200,"application/javascript; charset=utf-8",DEV_PLAYGROUND) }
        ("GET", "/__crimson/dev-playground.js") if dev_playground_enabled(overlay_root) => {
            send_response(
                &mut stream,
                200,
                "application/javascript; charset=utf-8",
                DEV_PLAYGROUND,
            )
        }
        ("GET", "/__crimson/dev-playground.js") => {
            send_json(&mut stream, 404, json!({"error":"dev_playground_disabled"}))
        }
        ("GET", "/__crimson/obs-notification-preferences.js") => send_response(
            &mut stream,
            200,
            "application/javascript; charset=utf-8",
            OBS_NOTIFICATION_PREFERENCES,
        ),
        ("GET", "/__crimson/notifier-preferences.js") => send_response(
            &mut stream,
            200,
            "application/javascript; charset=utf-8",
            NOTIFIER_PREFERENCES,
        ),
        ("GET", "/__crimson/native-notifier-runtime.js") => send_response(
            &mut stream,
            200,
            "application/javascript; charset=utf-8",
            NATIVE_NOTIFIER_RUNTIME,
        ),
        ("GET", "/__crimson/hotkey-monitor.js") => send_response(
            &mut stream,
            200,
            "application/javascript; charset=utf-8",
            HOTKEY_MONITOR,
        ),
        ("GET", "/__crimson/crimson-shim.js") => serve_overlay_file(
            &mut stream,
            overlay_root,
            Path::new("Backend")
                .join("src")
                .join("Base")
                .join("Shims")
                .join("crimson-shim.js"),
        ),
        ("GET", "/__crimson/overlay-controls.js") => serve_overlay_file(
            &mut stream,
            overlay_root,
            Path::new("Backend")
                .join("src")
                .join("Base")
                .join("Overlay-Base")
                .join("overlay-controls.js"),
        ),
        ("GET", "/api/ontology/status") => {
            let token = match read_control_token() {
                Ok(Some(token)) => token,
                _ => return send_json(&mut stream, 503, json!({"error":"control_token_unavailable"})),
            };
            proxy_backend_to(&mut stream,"GET","/v1/internal/ontology/status",&[],Some(&token),false,backend_address)
        }
        ("GET", "/__crimson/events") => {
            let path = backend_path(&request.path, "/events");
            proxy_backend_to(
                &mut stream,
                "GET",
                &path,
                &[],
                None,
                request.wait_for_event,
                backend_address,
            )
        }
        ("POST", "/api/notifier/eyedropper") => {
            // Explicit UI-only POST, no cross-site/native anonymous request.
            if !eyedropper_origin(&request) {
                return send_json(
                    &mut stream,
                    403,
                    json!({"error":"local_picker_origin_denied"}),
                );
            }
            let (status, body) = eyedropper::handle(&request.body);
            send_json(&mut stream, status, body)
        }
        ("GET" | "POST", "/api/obs/settings") | ("GET", "/api/obs/status") => obs_bridge::proxy(
            &mut stream,
            &request,
            obs_bridge::CONTAINER_ADDR.parse().unwrap(),
        ),
        ("GET" | "POST", "/api/theme") => proxy_backend_to(
            &mut stream,
            &request.method,
            "/v1/theme",
            &request.body,
            None,
            false,
            backend_address,
        ),
        ("GET" | "POST", "/api/language") => proxy_backend_to(
            &mut stream,
            &request.method,
            "/v1/language",
            &request.body,
            None,
            false,
            backend_address,
        ),
        ("GET", "/api/ontology/icon") => proxy_backend_to(
            &mut stream,
            "GET",
            "/v1/ontology/foreground/icon",
            &[],
            None,
            false,
            "127.0.0.1:59012".parse().expect("fixed Container User address"),
        ),
        ("GET", "/api/overlay-data") => proxy_backend_to(
            &mut stream,
            "GET",
            "/v1/overlay-data",
            &[],
            None,
            false,
            backend_address,
        ),
        ("PUT", "/api/overlay-data") => proxy_backend_to(
            &mut stream,
            "PUT",
            "/v1/overlay-data",
            &request.body,
            None,
            false,
            backend_address,
        ),
        ("PATCH", "/api/overlay-data") => proxy_backend_to(
            &mut stream,
            "PATCH",
            "/v1/overlay-data",
            &request.body,
            None,
            false,
            backend_address,
        ),
        ("GET", "/Backend/v.1.0/HotkeyConfig") => proxy_backend_to(
            &mut stream,
            "GET",
            &request.path,
            &[],
            None,
            false,
            backend_address,
        ),
        ("GET", "/Backend/v.1.0/OpenShare") => proxy_backend_to(
            &mut stream,
            "GET",
            &request.path,
            &[],
            None,
            false,
            backend_address,
        ),
        ("POST", "/Backend/v.1.0/OpenShare") => {
            let token = match read_control_token() {
                Ok(Some(token)) => token,
                Ok(None) | Err(_) => {
                    return send_json(
                        &mut stream,
                        503,
                        json!({"error":"control_token_unavailable"}),
                    )
                }
            };
            proxy_backend_to(
                &mut stream,
                "POST",
                &request.path,
                &request.body,
                Some(&token),
                false,
                backend_address,
            )
        }
        ("POST", "/") if query_value(&request.path, "hk").is_some() => {
            let token = match read_control_token() {
                Ok(Some(token)) => token,
                Ok(None) | Err(_) => {
                    return send_json(
                        &mut stream,
                        503,
                        json!({"error":"control_token_unavailable"}),
                    )
                }
            };
            proxy_backend_to(
                &mut stream,
                "POST",
                &request.path,
                &request.body,
                Some(&token),
                false,
                backend_address,
            )
        }
        ("GET", "/next-overlay/www/assets/config/config.json") => serve_overlay_file(
            &mut stream,
            overlay_root,
            Path::new("Backend")
                .join("src")
                .join("Base")
                .join("!BaseConfig.json"),
        ),
        ("POST", path) if path.starts_with("/__crimson/") => {
            handle_ipc(&mut stream, path, &request, backend_address)
        }
        ("GET", "/mods/list") => send_json(&mut stream, 200, json!([])),
        ("GET", path) if path.starts_with("/next-overlay/osc/") => serve_static(
            &mut stream,
            overlay_root,
            path,
            "/next-overlay/osc/",
            "Frontend/osc",
        ),
        ("GET", path) if path == "/next-overlay/osc" => serve_static(
            &mut stream,
            overlay_root,
            path,
            "/next-overlay/osc",
            "Frontend/osc",
        ),
        ("GET", path) if path.starts_with("/next-overlay/www/assets/") => serve_static(
            &mut stream,
            overlay_root,
            path,
            "/next-overlay/www/assets/",
            "Backend/src/Base/Overlay-Base/Settings/Overlay Settings",
        ),
        _ => send_json(&mut stream, 404, json!({"error":"not_found"})),
    }
}

fn hotkey_ui_path(module: &str, method: &str) -> Option<String> {
    (module == "ShareServer"
        && matches!(
            method,
            "GetHotkeyShortcut"
                | "GetHotkeyShortcuts"
                | "SetHotkeyShortcut"
                | "ResetHotkeysToDefault"
                | "GetHotkeyMonitoring"
                | "SetHotkeyMonitoring"
        ))
    .then(|| format!("/Backend/v.1.0/HotkeyUI/{method}"))
}
fn handle_ipc(
    stream: &mut TcpStream,
    path: &str,
    request: &Request,
    backend_address: SocketAddr,
) -> io::Result<()> {
    let mut parts = path.trim_start_matches("/__crimson/").split('/');
    let module = parts.next().unwrap_or("");
    let method = parts.next().unwrap_or("");
    if method.is_empty() || parts.next().is_some() {
        return send_json(
            stream,
            501,
            json!({"error":"unsupported_ipc","module":module,"method":method}),
        );
    }
    if module == "Gallery" && matches!(method,"GetSettings"|"SetSettings"|"EnumerateDrives"|"GetFolderListing"|"GetDriveInfo"|"IsDirectoryWriteable"|"GetFolderCRC"|"GetRecentUGC"|"GetAppStats"|"GetAppUGC"|"OpenFileLocation"|"GetFileMetadata"|"GetThumbnail"|"GetImageFileDimensions"|"RemoveGalleryItem"|"GalleryNotifications"|"GalleryUpdatedNotification"|"PathChangeNotification"|"TempFolderChangeNotification"|"GalleryCapStateChangeNotification"|"MontageNotification") {
        if !eyedropper_origin(request) { return send_json(stream,403,json!({"error":"local_overlay_origin_required"})); }
        let token=match read_control_token(){Ok(Some(token))=>token,_=>return send_json(stream,503,json!({"error":"control_token_unavailable"}))};
        return proxy_backend_to(stream,"POST",&format!("/v1/internal/gallery/{method}"),&request.body,Some(&token),false,backend_address);
    }
    if module == "SystemInfo" && method == "GetSystemInfo" {
        let payload = match serde_json::from_slice::<serde_json::Value>(&request.body) {
            Ok(payload) => payload,
            Err(_) => {
                return send_json(stream, 400, json!({"error":"invalid_system_info_request"}))
            }
        };
        let Some(keys) = payload.get("keys").and_then(serde_json::Value::as_array) else {
            return send_json(stream, 400, json!({"error":"invalid_system_info_request"}));
        };
        if keys
            .iter()
            .any(|key| key.as_str() == Some("UserDefaultUILanguage"))
        {
            return proxy_backend_to(
                stream,
                "POST",
                "/v1/language/system-info",
                &request.body,
                None,
                false,
                backend_address,
            );
        }
        let mut info = serde_json::Map::new();
        for key in keys.iter().filter_map(serde_json::Value::as_str) {
            if matches!(key, "OSName" | "Platform") {
                info.insert(key.to_owned(), json!("Windows"));
            }
        }
        return send_json(stream, 200, serde_json::Value::Object(info));
    }
    if module == "SystemInfo" && method == "GetDeviceId" {
        return send_json(stream, 200, json!({"DeviceID":"shadowplay-next-local"}));
    }
    if module == "ApplicationControl" && method == "ReadGenericConfig" {
        let payload = match serde_json::from_slice::<serde_json::Value>(&request.body) {
            Ok(payload) => payload,
            Err(_) => {
                return send_json(
                    stream,
                    400,
                    json!({"error":"invalid_generic_config_request"}),
                )
            }
        };
        let is_locale_override_read = payload
            .get("configname")
            .and_then(serde_json::Value::as_str)
            == Some("overrides.json")
            && payload
                .get("path")
                .and_then(serde_json::Value::as_array)
                .is_some_and(|path| path.as_slice() == [json!("overrides")]);
        if is_locale_override_read {
            return send_json(stream, 200, json!({"overrides":{}}));
        }
        return send_json(
            stream,
            501,
            json!({"error":"unsupported_generic_config","configname":payload.get("configname")}),
        );
    }
    if (module=="ShareServer" && matches!(method,"GetCaptureState"|"GetRecordEnableStatus"|"GetRecordRunningStatus"|"EnableRecord"))
        || (module=="Duluka" && matches!(method,"GetCaptureSnapshot"|"GetCaptureResult"|"GetCaptureSettings"|"SetCaptureOutputFolder"|"SetCaptureVideoSettings"|"SetCapturePreferences")) {
        if !eyedropper_origin(request){return send_json(stream,403,json!({"error":"local_overlay_origin_required"}));}
        let token=match read_control_token(){Ok(Some(token))=>token,_=>return send_json(stream,503,json!({"error":"control_token_unavailable"}))};
        return proxy_backend_to(stream,"POST",&format!("/Backend/v.1.0/CaptureUI/{method}"),&request.body,Some(&token),false,backend_address);
    }
    if (module=="Duluka"&&method=="CaptureSnapshot") || (module=="ShareServer"&&matches!(method,"RegisterCaptureStateChangeNotifications"|"CaptureSavedNotification")) {
        return send_response(stream,200,"application/json; charset=utf-8",b"null");
    }
    if let Some(path) = hotkey_ui_path(module, method) {
        let token = match read_control_token() {
            Ok(Some(token)) => token,
            _ => return send_json(stream, 503, json!({"error":"control_token_unavailable"})),
        };
        return proxy_backend_to(
            stream,
            "POST",
            &path,
            &request.body,
            Some(&token),
            false,
            backend_address,
        );
    }
    if module == "ShareServer" {
        match method {
            "GetInitData" => {
                return send_response(stream, 200, "application/json; charset=utf-8", b"null")
            }
            "SetOverlayReady" => {
                let payload = match serde_json::from_slice::<serde_json::Value>(&request.body) {
                    Ok(payload) => payload,
                    Err(_) => {
                        return send_json(stream, 400, json!({"error":"invalid_overlay_ready"}))
                    }
                };
                if payload
                    .get("bReady")
                    .and_then(serde_json::Value::as_bool)
                    .is_none()
                {
                    return send_json(stream, 400, json!({"error":"invalid_overlay_ready"}));
                }
                return send_response(stream, 200, "application/json; charset=utf-8", b"null");
            }
            "GetMicMode" => return send_json(stream, 200, json!({"mode":"off"})),
            "GetMicCount" => return send_json(stream, 200, json!({"present":0})),
            "GetMicSettings" => {
                let payload = match serde_json::from_slice::<serde_json::Value>(&request.body) {
                    Ok(payload) => payload,
                    Err(_) => {
                        return send_json(
                            stream,
                            400,
                            json!({"error":"invalid_mic_settings_request"}),
                        )
                    }
                };
                if payload.get("index").and_then(serde_json::Value::as_i64) == Some(-1) {
                    return send_json(stream, 200, json!({"index":-1}));
                }
                return send_json(
                    stream,
                    503,
                    json!({"error":"microphone_unavailable","message":"NEXT Helper has no microphone provider"}),
                );
            }
            _ => {}
        }
    }
    if module == "Duluka" && matches!(method, "OBSNotification" | "GpuPreferenceApplied" | "GpuRuntimeState" | "OntologyCatalogUpdated" | "OntologyForegroundState") {
        // The native shim registers the callback against Backend's event stream.
        // This is a subscription acknowledgement, never a simulated notification.
        return send_response(stream, 200, "application/json; charset=utf-8", b"null");
    }
    if module == "NvKVStorage" {
        if method == "Notification" {
            return proxy_backend_to(
                stream,
                "GET",
                "/v1/theme/native",
                &[],
                None,
                false,
                backend_address,
            );
        }
        let theme = serde_json::from_slice::<serde_json::Value>(&request.body)
            .ok()
            .is_some_and(|v| v["key"].as_str() == Some("userThemePreference"));
        if theme {
            match method {
                "Read" => {
                    return proxy_backend_to(
                        stream,
                        "GET",
                        "/v1/theme/native",
                        &[],
                        None,
                        false,
                        backend_address,
                    )
                }
                "Write" => {
                    return proxy_backend_to(
                        stream,
                        "POST",
                        "/v1/theme/native",
                        &request.body,
                        None,
                        false,
                        backend_address,
                    )
                }
                "Delete" => {
                    return proxy_backend_to(
                        stream,
                        "POST",
                        "/v1/theme/native",
                        br#"{"key":"userThemePreference","value":"dark"}"#,
                        None,
                        false,
                        backend_address,
                    )
                }
                _ => {}
            }
        }
    }
    if module == "GraphicsSetting" {
        match method {
            "GetUserPreferredLanguage" | "UserPreferredLanguageChangeNotification" => {
                return proxy_backend_to(
                    stream,
                    "GET",
                    "/v1/language/native",
                    &[],
                    None,
                    false,
                    backend_address,
                )
            }
            "RegisterUserPreferredLanguageChangeNotification" => {
                return send_response(stream, 200, "application/json; charset=utf-8", b"null")
            }
            "SetUserPreferredLanguage" => {
                return proxy_backend_to(
                    stream,
                    "POST",
                    "/v1/language/native",
                    &request.body,
                    None,
                    false,
                    backend_address,
                )
            }
            _ => {}
        }
    }
    if module == "OverlayData" {
        return match method {
            "Get" => proxy_backend_to(
                stream,
                "GET",
                "/v1/overlay-data",
                &[],
                None,
                false,
                backend_address,
            ),
            "Set" => proxy_backend_to(
                stream,
                "PUT",
                "/v1/overlay-data",
                &request.body,
                None,
                false,
                backend_address,
            ),
            "Patch" => proxy_backend_to(
                stream,
                "PATCH",
                "/v1/overlay-data",
                &request.body,
                None,
                false,
                backend_address,
            ),
            _ => send_json(
                stream,
                501,
                json!({"error":"unsupported_ipc","module":module,"method":method}),
            ),
        };
    }
    if module == "NvLocalizedConfig" {
        return match method {
            "GetLocalizationData" => send_json(stream, 200, json!({})),
            "LocalizationDataChangeNotification" => {
                send_response(stream, 200, "application/json; charset=utf-8", b"null")
            }
            _ => send_json(
                stream,
                501,
                json!({"error":"unsupported_ipc","module":module,"method":method}),
            ),
        };
    }
    if module == "ShareServer"
        && matches!(
            method,
            "RegisterWindowStateChangeNotifications"
                | "RegisterHotkeyNotifications"
                | "RegisterGeneralNotifications"
        )
    {
        return send_response(stream, 200, "application/json; charset=utf-8", b"null");
    }
    send_json(
        stream,
        501,
        json!({"error":"unsupported_ipc","module":module,"method":method}),
    )
}

fn request_is_authorized(request: &Request) -> bool {
    let Some(host) = request.host.as_deref() else {
        return false;
    };
    if !is_loopback_authority(host) {
        return false;
    }
    if let Some(origin) = request.origin.as_deref() {
        let Some(authority) = origin_authority(origin) else {
            return false;
        };
        if !is_loopback_authority(authority) || !authority.eq_ignore_ascii_case(host) {
            return false;
        }
    }
    if let Some(referer) = request.referer.as_deref() {
        let Some(authority) = referer_authority(referer) else {
            return false;
        };
        if !is_loopback_authority(authority) || !authority.eq_ignore_ascii_case(host) {
            return false;
        }
    }
    match request
        .sec_fetch_site
        .as_deref()
        .map(str::to_ascii_lowercase)
        .as_deref()
    {
        Some("cross-site") | Some("same-site") if request.origin.is_none() => false,
        Some("cross-site") => false,
        _ => true,
    }
}

fn eyedropper_origin(request: &Request) -> bool {
    let (Some(host), Some(origin), Some(referer)) = (
        request.host.as_deref(),
        request.origin.as_deref(),
        request.referer.as_deref(),
    ) else {
        return false;
    };
    request_is_authorized(request)
        && origin_authority(origin) == Some(host)
        && referer
            .strip_prefix(&format!("http://{host}"))
            .is_some_and(|path| path.starts_with("/next-overlay/osc/"))
        && request
            .sec_fetch_site
            .as_deref()
            .is_none_or(|site| site == "same-origin")
}

fn is_loopback_authority(authority: &str) -> bool {
    if authority.is_empty()
        || authority.contains(['@', '/', '\\', '?', '#'])
        || authority.chars().any(char::is_whitespace)
    {
        return false;
    }
    let authority = authority.to_ascii_lowercase();
    let (hostname, port) = match authority.rsplit_once(':') {
        Some((hostname, port)) => (hostname, Some(port)),
        None => (authority.as_str(), None),
    };
    if !matches!(hostname, "localhost" | "127.0.0.1") {
        return false;
    }
    port.map_or(true, |port| {
        !port.is_empty() && port.chars().all(|c| c.is_ascii_digit())
    })
}

fn origin_authority(origin: &str) -> Option<&str> {
    let authority = origin.strip_prefix("http://")?;
    if authority.is_empty() || authority.contains(['/', '?', '#', '@']) {
        return None;
    }
    Some(authority)
}

fn referer_authority(referer: &str) -> Option<&str> {
    let rest = referer.strip_prefix("http://")?;
    let authority = rest.split(['/', '?', '#']).next()?;
    if authority.is_empty() || authority.contains('@') {
        return None;
    }
    Some(authority)
}

fn proxy_backend_to(
    stream: &mut TcpStream,
    method: &str,
    path: &str,
    body: &[u8],
    control_token: Option<&str>,
    wait_for_event: bool,
    address: std::net::SocketAddr,
) -> io::Result<()> {
    if !path.starts_with('/')
        || path.bytes().any(|byte| byte < 0x21 || byte == 0x7f)
        || !matches!(method, "GET" | "POST" | "PUT" | "PATCH")
    {
        return send_json(stream, 400, json!({"error":"bad_request"}));
    }
    if control_token.is_some_and(|token| {
        token.len() != 64
            || !token
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    }) {
        return send_json(stream, 503, json!({"error":"control_token_unavailable"}));
    }
    let mut backend = match TcpStream::connect_timeout(&address, Duration::from_secs(2)) {
        Ok(backend) => backend,
        Err(_) => {
            return send_json(
                stream,
                502,
                json!({"error":"backend_unreachable","service":"NEXT Backend"}),
            )
        }
    };
    backend.set_read_timeout(Some(if wait_for_event {
        Duration::from_secs(30)
    } else {
        Duration::from_secs(4)
    }))?;
    backend.set_write_timeout(Some(Duration::from_secs(3)))?;
    let host = if address.port() == 59012 { "127.0.0.1:59012" } else { "127.0.0.1:59015" };
    write!(
        backend,
        "{method} {path} HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\nContent-Length: {}\r\n",
        body.len()
    )?;
    if !body.is_empty() {
        backend.write_all(b"Content-Type: application/json\r\n")?;
    }
    if wait_for_event {
        backend.write_all(b"X-Crimson-Wait: 1\r\n")?;
    }
    if let Some(token) = control_token {
        write!(backend, "X-SPN-Overlay-Control: {token}\r\n")?;
    }
    backend.write_all(b"\r\n")?;
    backend.write_all(body)?;
    backend.flush()?;

    let mut response = Vec::new();
    if let Err(error) = backend
        .take((MAX_BACKEND_RESPONSE_BYTES + 1) as u64)
        .read_to_end(&mut response)
    {
        return send_json(
            stream,
            if error.kind() == io::ErrorKind::TimedOut {
                504
            } else {
                502
            },
            json!({"error":"backend_response_failed","service":"NEXT Backend"}),
        );
    }
    if response.len() > MAX_BACKEND_RESPONSE_BYTES
        || !response.windows(4).any(|window| window == b"\r\n\r\n")
    {
        return send_json(stream, 502, json!({"error":"invalid_backend_response"}));
    }
    stream.write_all(&response)?;
    stream.flush()
}

fn gallery_decode_query(value:&str)->Option<String>{
 let mut out=Vec::new();let b=value.as_bytes();let mut i=0;
 while i<b.len(){if b[i]==b'%' {let h=std::str::from_utf8(b.get(i+1..i+3)?).ok()?;out.push(u8::from_str_radix(h,16).ok()?);i+=3}else{out.push(if b[i]==b'+'{b' '}else{b[i]});i+=1}}
 let s=String::from_utf8(out).ok()?;(!s.is_empty()&&s.len()<=32760&&!s.chars().any(char::is_control)).then_some(s)
}
fn gallery_media_proxy(stream:&mut TcpStream,request:&Request,address:SocketAddr)->io::Result<()>{
 let (Some(host),Some(referer))=(request.host.as_deref(),request.referer.as_deref()) else{return send_json(stream,403,json!({"error":"local_overlay_origin_required"}))};
 if !request_is_authorized(request)||!referer.strip_prefix(&format!("http://{host}")).is_some_and(|p|p.starts_with("/next-overlay/osc/"))||request.sec_fetch_site.as_deref().is_some_and(|s|s!="same-origin"){return send_json(stream,403,json!({"error":"local_overlay_origin_required"}))}
 let Some(file)=query_value(&request.path,"file").and_then(gallery_decode_query)else{return send_json(stream,400,json!({"error":"invalid_media_path"}))};
 let token=match read_control_token(){Ok(Some(t))=>t,_=>return send_json(stream,503,json!({"error":"control_token_unavailable"}))};
 let mode=query_value(&request.path,"mode").unwrap_or("");let segment=query_value(&request.path,"segment").and_then(|n|n.parse::<u64>().ok());let track=query_value(&request.path,"track").unwrap_or("");let data=serde_json::to_vec(&json!({"file":file,"range":request.media_range,"head":request.method=="HEAD","mode":mode,"segment":segment,"track":track})).map_err(io::Error::other)?;
 let mut upstream=match TcpStream::connect_timeout(&address,Duration::from_secs(2)){Ok(s)=>s,Err(_)=>return send_json(stream,502,json!({"error":"backend_unavailable"}))};
 upstream.set_read_timeout(Some(Duration::from_secs(35)))?;upstream.set_write_timeout(Some(Duration::from_secs(5)))?;stream.set_write_timeout(Some(Duration::from_secs(20)))?;
 write!(upstream,"POST /v1/internal/gallery/ReadMedia HTTP/1.1\r\nHost: 127.0.0.1:59015\r\nContent-Type: application/json\r\nX-SPN-Overlay-Control: {token}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",data.len())?;upstream.write_all(&data)?;upstream.flush()?;
 io::copy(&mut upstream,stream)?;stream.flush()
}
fn backend_path(request_path: &str, route: &str) -> String {
    match request_path.split_once('?') {
        Some((_, query)) => format!("{route}?{query}"),
        None => route.to_owned(),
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

fn read_control_token() -> io::Result<Option<String>> {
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
    if value.len() != 64
        || !value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Overlay control token is invalid",
        ));
    }
    Ok(Some(value.to_owned()))
}

fn serve_overlay_file(stream: &mut TcpStream, root: &Path, relative: PathBuf) -> io::Result<()> {
    let path = root.join(relative);
    match fs::read(&path) {
        Ok(contents) => send_response(stream, 200, content_type(&path), &contents),
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            send_json(stream, 404, json!({"error":"asset_not_found"}))
        }
        Err(error) => Err(error),
    }
}

fn serve_static(
    stream: &mut TcpStream,
    overlay_root: &Path,
    request_path: &str,
    prefix: &str,
    root_relative: &str,
) -> io::Result<()> {
    let mut relative = request_path.strip_prefix(prefix).unwrap_or("");
    if relative.is_empty() || relative.ends_with('/') {
        relative = "index.html";
    }
    let Some(relative_path) = safe_relative_path(relative) else {
        return send_json(stream, 404, json!({"error":"not_found"}));
    };
    let root = overlay_root.join(root_relative);
    let file = match resolve_static_file(&root, relative_path) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return send_json(stream, 404, json!({"error":"not_found"}))
        }
        Err(_) => return send_json(stream, 404, json!({"error":"not_found"})),
    };
    let mut contents = fs::read(&file)?;
    let is_frontend_page = root_relative == "Frontend/osc"
        && file.file_name().is_some_and(|name| name == "index.html");
    if is_frontend_page {
        let html = String::from_utf8(contents).map_err(|_| {
            io::Error::new(io::ErrorKind::InvalidData, "frontend index is not UTF-8")
        })?;
        let html=inject_shim_for_lane(&html,dev_playground_enabled(overlay_root)); contents=if product_native_ui_enabled(overlay_root){html.replace("<script src=\"/__crimson/hotkey-monitor.js\"></script>","<script src=\"/__crimson/hotkey-monitor.js\"></script><script src=\"/__crimson/sdk-statistics.js\"></script>").into_bytes()}else{html.into_bytes()};
    } else if root_relative == "Frontend/osc"
        && (relative_path == Path::new(native_overlay::VENDOR_FILE)
            || relative_path == Path::new(native_overlay::REPLAY_FILE)
            || relative_path == Path::new(native_overlay::NGX_FILE)
            || relative_path == Path::new(native_overlay::PERF_FILE))
    {
        contents = match native_overlay::transform_named(
            relative_path.to_str().unwrap_or_default(),
            &contents,
        ) {
            Ok(contents) => contents,
            Err(error) => {
                return send_json(
                    stream,
                    503,
                    json!({"error":"native_ui_bundle_unsupported","message":error.to_string()}),
                );
            }
        };
    }
    send_response(stream, 200, content_type(&file), &contents)
}

fn safe_relative_path(relative: &str) -> Option<&Path> {
    if relative
        .chars()
        .any(|character| matches!(character, '%' | '\\' | ':' | '\0'))
    {
        return None;
    }
    let path = Path::new(relative);
    if path
        .components()
        .any(|component| !matches!(component, Component::Normal(_)))
    {
        return None;
    }
    Some(path)
}

fn resolve_static_file(root: &Path, relative: &Path) -> io::Result<PathBuf> {
    let root = root.canonicalize()?;
    let file = root.join(relative).canonicalize()?;
    if !file.starts_with(&root) || !file.is_file() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            "static asset not found",
        ));
    }
    Ok(file)
}

#[cfg(test)]
fn inject_shim(html: &str) -> String {
    inject_shim_for_lane(html, false)
}
fn inject_shim_for_lane(html: &str, playground: bool) -> String {
    if html.contains("/__crimson/config.js") {
        return html.to_owned();
    }
    let scripts = concat!(
        "<script src=\"/__crimson/config.js\"></script>",
        "<script src=\"/__crimson/crimson-shim.js\"></script>",
        "<script src=\"/__crimson/overlay-controls.js\"></script>",
        "<script src=\"/__crimson/hotkey-monitor.js\"></script>"
    );
    let scripts = if playground {
        format!(
            "{}<script src=\"/__crimson/dev-playground.js\"></script>",
            scripts
        )
    } else {
        scripts.to_owned()
    };
    let scripts = format!(
        "{}<script src=\"/__crimson/obs-notification-preferences.js\"></script><script src=\"/__crimson/notifier-preferences.js\"></script><script src=\"/__crimson/native-notifier-runtime.js\"></script>",
        scripts
    );
    if let Some(index) = html.find("<head>") {
        let insertion = index + "<head>".len();
        let mut result = String::with_capacity(html.len() + scripts.len());
        result.push_str(&html[..insertion]);
        result.push_str(&scripts);
        result.push_str(&html[insertion..]);
        return result;
    }
    html.to_owned()
}

fn content_type(path: &Path) -> &'static str {
    match path.extension().and_then(|extension| extension.to_str()) {
        Some("html") => "text/html; charset=utf-8",
        Some("js") | Some("mjs") => "application/javascript; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("json") => "application/json; charset=utf-8",
        Some("svg") => "image/svg+xml",
        Some("png") => "image/png",
        Some("webp") => "image/webp",
        Some("ico") => "image/x-icon",
        Some("woff") => "font/woff",
        Some("woff2") => "font/woff2",
        Some("ttf") => "font/ttf",
        Some("eot") => "application/vnd.ms-fontobject",
        _ => "application/octet-stream",
    }
}

fn read_request(stream: &mut TcpStream) -> Result<Request, RequestError> {
    let mut bytes = Vec::new();
    let mut block = [0u8; 4096];
    let header_end = loop {
        if let Some(index) = bytes.windows(4).position(|window| window == b"\r\n\r\n") {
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
    let (method, path, content_length, wait_for_event, host, origin, referer, sec_fetch_site, game_profile_header, content_type, media_range) = {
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
        let mut content_length_seen = false;
        let mut wait_for_event = false;
        let mut host = None;
        let mut origin = None;
        let mut referer = None;
        let mut sec_fetch_site = None;
        let mut game_profile_header = None;
        let mut content_type = None; let mut media_range = None;
        for line in lines {
            let (name, value) = line.split_once(':').ok_or(RequestError::BadRequest)?;
            if name.eq_ignore_ascii_case("transfer-encoding") {
                return Err(RequestError::BadRequest);
            }
            if name.eq_ignore_ascii_case("content-length") {
                if content_length_seen {
                    return Err(RequestError::BadRequest);
                }
                content_length_seen = true;
                content_length = value
                    .trim()
                    .parse::<usize>()
                    .map_err(|_| RequestError::BadRequest)?;
            }
            if name.eq_ignore_ascii_case("x-crimson-wait") && value.trim() == "1" {
                wait_for_event = true;
            }
            if name.eq_ignore_ascii_case("host") {
                if host.is_some() {
                    return Err(RequestError::BadRequest);
                }
                host = Some(value.trim().to_owned());
            }
            if name.eq_ignore_ascii_case("origin") {
                if origin.is_some() {
                    return Err(RequestError::BadRequest);
                }
                origin = Some(value.trim().to_owned());
            }
            if name.eq_ignore_ascii_case("referer") {
                if referer.is_some() {
                    return Err(RequestError::BadRequest);
                }
                referer = Some(value.trim().to_owned());
            }
            if name.eq_ignore_ascii_case("x-next-game-profile") {
                if game_profile_header.is_some() { return Err(RequestError::BadRequest); }
                game_profile_header = Some(value.trim().to_owned());
            }
            if name.eq_ignore_ascii_case("range") { if media_range.is_some() {return Err(RequestError::BadRequest);} media_range=Some(value.trim().to_owned()); }
            if name.eq_ignore_ascii_case("content-type") {
                if content_type.is_some() { return Err(RequestError::BadRequest); }
                content_type = Some(value.trim().to_ascii_lowercase());
            }
            if name.eq_ignore_ascii_case("sec-fetch-site") {
                if sec_fetch_site.is_some() {
                    return Err(RequestError::BadRequest);
                }
                sec_fetch_site = Some(value.trim().to_owned());
            }
        }
        (
            method.to_owned(),
            path.to_owned(),
            content_length,
            wait_for_event,
            host,
            origin,
            referer,
            sec_fetch_site,
            game_profile_header,
            content_type,
            media_range,
        )
    };
    let body_start = header_end + 4;
    if content_length > MAX_REQUEST_BYTES || body_start + content_length > MAX_REQUEST_BYTES {
        return Err(RequestError::TooLarge);
    }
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
        wait_for_event,
        host,
        origin,
        referer,
        sec_fetch_site,
        game_profile_header,
        content_type,
        media_range,
    })
}

fn send_json(stream: &mut TcpStream, status: u16, body: serde_json::Value) -> io::Result<()> {
    let body = serde_json::to_vec(&body)
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "response serialization failed"))?;
    send_response(stream, status, "application/json; charset=utf-8", &body)
}

fn send_response(
    stream: &mut TcpStream,
    status: u16,
    content_type: &str,
    body: &[u8],
) -> io::Result<()> {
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
        501 => "Not Implemented",
        502 => "Bad Gateway",
        503 => "Service Unavailable",
        504 => "Gateway Timeout",
        _ => "Internal Server Error",
    };
    write!(
        stream,
        "HTTP/1.1 {status} {reason}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\nCache-Control: no-store\r\n\r\n",
        body.len()
    )?;
    stream.write_all(body)?;
    stream.flush()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "P15 synthetic bridge child only"]
    fn p15_helper_host() {
        if env::var("NEXT_P15_HOST").as_deref() != Ok("helper") {
            return;
        }
        let port: u16 = env::var("NEXT_P15_BACKEND_PORT").unwrap().parse().unwrap();
        assert_ne!(port, 0);
        assert_ne!(port, 59015);
        let backend = SocketAddr::from(([127, 0, 0, 1], port));
        let root = env::current_dir().unwrap()
            .join("ShadowPlay NEXT/Overlay On-Screen Control/OSC/NEXT Overlay");
        assert!(root.is_dir() && product_native_ui_enabled(&root));
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        println!("P15_HELPER={}", listener.local_addr().unwrap().port());
        io::stdout().flush().unwrap();
        thread::spawn(move || {
            for stream in listener.incoming() {
                let stream = stream.unwrap();
                let root = root.clone();
                thread::spawn(move || {
                    let _ = handle_connection_to(stream, &root, backend);
                });
            }
        });
        io::stdin().read_line(&mut String::new()).unwrap();
    }

    fn serve_request(method: &str, path: &str, body: &str) -> Vec<u8> {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .to_path_buf();
        let server = thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            handle_connection(stream, &root).unwrap();
        });
        let mut client = TcpStream::connect(address).unwrap();
        write!(
            client,
            "{method} {path} HTTP/1.1\r\nHost: localhost:59014\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        )
        .unwrap();
        let mut response = Vec::new();
        client.read_to_end(&mut response).unwrap();
        server.join().unwrap();
        response
    }

    fn serve_request_with_backend(
        method: &str,
        path: &str,
        body: &str,
        wait_for_event: bool,
        backend_address: SocketAddr,
    ) -> Vec<u8> {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .to_path_buf();
        let server = thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            handle_connection_to(stream, &root, backend_address).unwrap();
        });
        let mut client = TcpStream::connect(address).unwrap();
        let wait_header = if wait_for_event {
            "X-Crimson-Wait: 1\r\n"
        } else {
            ""
        };
        write!(
            client,
            "{method} {path} HTTP/1.1\r\nHost: localhost:59014\r\nContent-Type: application/json\r\nContent-Length: {}\r\n{wait_header}Connection: close\r\n\r\n{body}",
            body.len()
        )
        .unwrap();
        let mut response = Vec::new();
        client.read_to_end(&mut response).unwrap();
        server.join().unwrap();
        response
    }

    fn mock_response(status: &str, headers: &str, body: &str) -> Vec<u8> {
        format!(
            "HTTP/1.1 {status}\r\nContent-Type: application/json\r\n{headers}Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        )
        .into_bytes()
    }

    fn start_mock_backend(
        exchanges: Vec<(String, String, Vec<u8>, bool, Vec<u8>)>,
    ) -> (SocketAddr, thread::JoinHandle<()>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let server = thread::spawn(move || {
            for (method, path, body, wait_for_event, response) in exchanges {
                let (mut stream, _) = listener.accept().unwrap();
                let request = read_request(&mut stream).unwrap();
                assert_eq!(request.method, method);
                assert_eq!(request.path, path);
                assert_eq!(request.body, body);
                assert_eq!(request.wait_for_event, wait_for_event);
                stream.write_all(&response).unwrap();
            }
        });
        (address, server)
    }

    #[test]
    fn playground_only_in_exact_dev_lane() {
        let dev = Path::new("A:/Build/Build-DEV/Overlay On-Screen Control/OSC/NEXT Overlay");
        let prod = Path::new("A:/Build/Build-Product/Overlay On-Screen Control/OSC/NEXT Overlay");
        assert!(dev_playground_enabled(dev));
        assert!(!dev_playground_enabled(prod));
        assert!(!dev_playground_enabled(Path::new(
            "A:/Build/Build-DEV-backup/NEXT Overlay"
        )));
        assert!(String::from_utf8(crimson_config(dev))
            .unwrap()
            .contains("nativeUiPlayground: true"));
        assert!(String::from_utf8(crimson_config(prod))
            .unwrap()
            .contains("nativeUiPlayground: false"));
        assert!(inject_shim_for_lane("<head></head>", true).contains("dev-playground.js"));
        assert!(!inject_shim_for_lane("<head></head>", false).contains("dev-playground.js"));
        let installed=Path::new("C:/Program Files/ShadowPlay NEXT/Overlay On-Screen Control/OSC/NEXT Overlay");
        let released=String::from_utf8(crimson_config(installed)).unwrap();
        assert!(released.contains("nativeUiPreview: true"));
        assert!(released.contains("nativeUiPlayground: true"));
        assert!(released.contains("nativeSdkStatistics: true"));
        assert!(!dev_playground_enabled(installed));
        assert!(!DEV_PLAYGROUND.is_empty());
    }

    #[test]
    fn http_frontend_delivers_native_ui_preview_and_exact_transformed_bundle() {
        let config = serve_request("GET", "/__crimson/config.js", "");
        assert!(String::from_utf8_lossy(&config).contains("nativeUiPreview: false"));
        let page = serve_request("GET", "/next-overlay/osc/", "");
        let page = String::from_utf8_lossy(&page);
        assert!(page.starts_with("HTTP/1.1 200"));
        assert!(page.contains("/__crimson/crimson-shim.js"));
        assert!(!page.contains("/next-overlay/www/assets/overlay-settings-ui.js"));
        let path = format!("/next-overlay/osc/{}", native_overlay::VENDOR_FILE);
        let response = serve_request("GET", &path, "");
        assert!(response.starts_with(b"HTTP/1.1 200"));
        let header_end = response.windows(4).position(|w| w == b"\r\n\r\n").unwrap() + 4;
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        let vendor = fs::read(root.join("Frontend/osc").join(native_overlay::VENDOR_FILE)).unwrap();
        assert_eq!(
            &response[header_end..],
            native_overlay::transform(&vendor).unwrap().as_slice()
        );
    }
    #[test]
    fn http_frontend_delivers_exact_native_deep_chunks() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        for filename in [native_overlay::NGX_FILE, native_overlay::PERF_FILE] {
            let path = format!("/next-overlay/osc/{filename}");
            let response = serve_request("GET", &path, "");
            assert!(response.starts_with(b"HTTP/1.1 200"));
            let header_end = response.windows(4).position(|w| w == b"\r\n\r\n").unwrap() + 4;
            let raw = fs::read(root.join("Frontend/osc").join(filename)).unwrap();
            assert_eq!(&response[header_end..], native_overlay::transform_named(filename, &raw).unwrap().as_slice());
        }
    }
    #[test]
    fn injected_frontend_shim_precedes_app_scripts() {
        let html = "<html><head><meta charset=\"utf-8\"></head><body></body></html>";
        let result = inject_shim(html);
        let config = result.find("/__crimson/config.js").unwrap();
        let shim = result.find("/__crimson/crimson-shim.js").unwrap();
        let controls = result.find("/__crimson/overlay-controls.js").unwrap();
        let body = result.find("<body>").unwrap();
        assert!(config < shim && shim < controls && controls < body);
        assert!(!result.contains("/next-overlay/www/assets/overlay-settings-ui.js"));
        assert_eq!(inject_shim(&result), result);
    }

    #[test]
    fn screen_picker_requires_native_ui_same_origin_not_anonymous_or_external() {
        let mut r = Request {
            method: "POST".into(),
            path: "/api/notifier/eyedropper".into(),
            body: vec![],
            wait_for_event: false,
            host: Some("localhost:59014".into()),
            origin: Some("http://localhost:59014".into()),
            referer: Some("http://localhost:59014/next-overlay/osc/index.html".into()),
            sec_fetch_site: Some("same-origin".into()),
            game_profile_header: None,
            content_type: None,
            media_range: None,
        };
        assert!(eyedropper_origin(&r));
        r.referer = Some("http://localhost:59014/".into());
        assert!(!eyedropper_origin(&r));
        r.referer = Some("http://localhost:59014/next-overlay/osc/".into());
        r.origin = None;
        assert!(!eyedropper_origin(&r));
        r.origin = Some("http://other.example".into());
        assert!(!eyedropper_origin(&r));
        r.origin = Some("http://localhost:59014".into());
        r.sec_fetch_site = Some("cross-site".into());
        assert!(!eyedropper_origin(&r));
    }

    #[test]
    fn gallery_query_decodes_url_search_params_spaces_and_literal_plus() {
        assert_eq!(gallery_decode_query("C%3A%5CVideos%5C2026-12-24+23-04-47.mp4").as_deref(),Some("C:\\Videos\\2026-12-24 23-04-47.mp4"));
        assert_eq!(gallery_decode_query("C%3A%5CVideos%5Ca%2Bb%20c.mp4").as_deref(),Some("C:\\Videos\\a+b c.mp4"));
        assert!(gallery_decode_query("a%zz").is_none());
        assert!(gallery_decode_query("a%00").is_none());
    }

    #[test]
    fn helper_accepts_only_loopback_same_origin_requests() {
        let mut request = Request {
            method: "POST".to_owned(),
            path: "/__crimson/OverlayData/Set".to_owned(),
            body: Vec::new(),
            wait_for_event: false,
            host: Some("localhost:59014".to_owned()),
            origin: Some("http://localhost:59014".to_owned()),
            referer: Some("http://localhost:59014/next-overlay/osc/".to_owned()),
            sec_fetch_site: Some("same-origin".to_owned()),
            game_profile_header: None,
            content_type: None,
            media_range: None,
        };
        assert!(request_is_authorized(&request));
        request.origin = Some("https://attacker.example".to_owned());
        assert!(!request_is_authorized(&request));
        request.origin = Some("http://localhost:59014".to_owned());
        request.sec_fetch_site = Some("cross-site".to_owned());
        assert!(!request_is_authorized(&request));
        request.sec_fetch_site = None;
        request.host = Some("attacker.example".to_owned());
        assert!(!request_is_authorized(&request));
    }

    #[test]
    fn backend_proxy_forwards_wait_and_reset_headers() {
        let backend_listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let backend_address = backend_listener.local_addr().unwrap();
        let backend = thread::spawn(move || {
            let (mut stream, _) = backend_listener.accept().unwrap();
            let request = read_request(&mut stream).unwrap();
            assert_eq!(request.method, "GET");
            assert_eq!(request.path, "/events?since=12");
            assert!(request.wait_for_event);
            assert_eq!(request.host.as_deref(), Some("127.0.0.1:59015"));
            assert!(request.body.is_empty());
            stream
                .write_all(
                    b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nX-Crimson-Reset: 1\r\nContent-Length: 2\r\nConnection: close\r\n\r\n[]",
                )
                .unwrap();
        });

        let helper_listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let helper_address = helper_listener.local_addr().unwrap();
        let helper = thread::spawn(move || {
            let (mut stream, _) = helper_listener.accept().unwrap();
            proxy_backend_to(
                &mut stream,
                "GET",
                "/events?since=12",
                &[],
                None,
                true,
                backend_address,
            )
            .unwrap();
        });
        let mut client = TcpStream::connect(helper_address).unwrap();
        let mut response = Vec::new();
        client.read_to_end(&mut response).unwrap();
        helper.join().unwrap();
        backend.join().unwrap();
        assert!(response.starts_with(b"HTTP/1.1 200 OK"));
        assert!(response
            .windows(b"X-Crimson-Reset: 1".len())
            .any(|window| window == b"X-Crimson-Reset: 1"));
        assert!(response.ends_with(b"[]"));
    }

    #[test]
    fn backend_control_proxy_attaches_only_a_valid_local_token() {
        let backend_listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let backend_address = backend_listener.local_addr().unwrap();
        let backend = thread::spawn(move || {
            let (mut stream, _) = backend_listener.accept().unwrap();
            let mut request = Vec::new();
            let mut block = [0; 1024];
            loop {
                let count = stream.read(&mut block).unwrap();
                assert_ne!(count, 0);
                request.extend_from_slice(&block[..count]);
                let Some(header_end) = request.windows(4).position(|window| window == b"\r\n\r\n")
                else {
                    continue;
                };
                if request.len() >= header_end + 4 + br#"{"mode":true}"#.len() {
                    break;
                }
            }
            let request = String::from_utf8(request).unwrap();
            assert!(request.starts_with("POST /Backend/v.1.0/OpenShare HTTP/1.1\r\n"));
            assert!(request.contains(&format!("X-SPN-Overlay-Control: {}\r\n", "a".repeat(64))));
            assert!(request.ends_with(r#"{"mode":true}"#));
            stream
                .write_all(
                    b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 23\r\nConnection: close\r\n\r\n{\"ok\":true,\"open\":true}",
                )
                .unwrap();
        });
        let helper_listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let helper_address = helper_listener.local_addr().unwrap();
        let helper = thread::spawn(move || {
            let (mut stream, _) = helper_listener.accept().unwrap();
            proxy_backend_to(
                &mut stream,
                "POST",
                "/Backend/v.1.0/OpenShare",
                br#"{"mode":true}"#,
                Some(&"a".repeat(64)),
                false,
                backend_address,
            )
            .unwrap();
        });
        let mut client = TcpStream::connect(helper_address).unwrap();
        let mut response = Vec::new();
        client.read_to_end(&mut response).unwrap();
        helper.join().unwrap();
        backend.join().unwrap();
        assert!(response.starts_with(b"HTTP/1.1 200 OK"));
        assert!(response.ends_with(br#"{"ok":true,"open":true}"#));
    }

    #[test]
    fn only_native_keyboard_settings_ipc_routes_to_token_protected_backend() {
        for name in [
            "GetHotkeyShortcut",
            "GetHotkeyShortcuts",
            "SetHotkeyShortcut",
            "ResetHotkeysToDefault",
            "GetHotkeyMonitoring",
            "SetHotkeyMonitoring",
        ] {
            assert_eq!(
                hotkey_ui_path("ShareServer", name),
                Some(format!("/Backend/v.1.0/HotkeyUI/{name}"))
            );
        }
        assert!(hotkey_ui_path("ShareServer", "CaptureScreenshot").is_none());
        assert!(hotkey_ui_path("OverlayData", "SetHotkeyShortcut").is_none());
        assert!(inject_shim_for_lane("<head></head>", true).contains("hotkey-monitor.js"));
        assert!(inject_shim_for_lane("<head></head>", false).contains("hotkey-monitor.js"));
    }

    #[test]
    fn unsupported_module_ipc_fails_without_shadowplay_proxying() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .to_path_buf();
        let server = thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            handle_connection(stream, &root).unwrap();
        });
        let mut client = TcpStream::connect(address).unwrap();
        let body = "{}";
        write!(
            client,
            "POST /__crimson/ShareServer/CaptureCustomScreenshot HTTP/1.1\r\nHost: localhost:59014\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        )
        .unwrap();
        let mut response = Vec::new();
        client.read_to_end(&mut response).unwrap();
        server.join().unwrap();
        assert!(response.starts_with(b"HTTP/1.1 501 Not Implemented"));
        assert!(response
            .windows(b"unsupported_ipc".len())
            .any(|window| window == b"unsupported_ipc"));
    }

    #[test]
    fn overlay_frontend_compatibility_endpoints_are_non_failing() {
        let mods = serve_request("GET", "/mods/list", "");
        assert!(mods.starts_with(b"HTTP/1.1 200 OK"));
        assert!(mods.ends_with(b"[]"));

        let locale = serve_request(
            "POST",
            "/__crimson/NvLocalizedConfig/GetLocalizationData",
            "null",
        );
        assert!(locale.starts_with(b"HTTP/1.1 200 OK"));
        assert!(locale.ends_with(b"{}"));

        let notification = serve_request(
            "POST",
            "/__crimson/NvLocalizedConfig/LocalizationDataChangeNotification",
            "null",
        );
        assert!(notification.starts_with(b"HTTP/1.1 200 OK"));
        assert!(notification.ends_with(b"null"));
    }

    #[test]
    fn theme_bridge_routes_only_real_theme_key_and_native_delete_to_dark() {
        let cases = [
            (
                "GET",
                "/api/theme",
                "",
                "GET /v1/theme ",
                "",
                r#"{"theme":"light","revision":6}"#,
            ),
            (
                "POST",
                "/api/theme",
                r#"{"theme":"system"}"#,
                "POST /v1/theme ",
                r#"{"theme":"system"}"#,
                r#"{"theme":"system","revision":7}"#,
            ),
            (
                "POST",
                "/__crimson/NvKVStorage/Read",
                r#"{"key":"userThemePreference"}"#,
                "GET /v1/theme/native ",
                "",
                r#"{"key":"userThemePreference","value":"system","effectiveTheme":"dark","revision":7,"themeSeq":2}"#,
            ),
            (
                "POST",
                "/__crimson/NvKVStorage/Notification",
                "null",
                "GET /v1/theme/native ",
                "",
                r#"{"key":"userThemePreference","value":"system","effectiveTheme":"dark","revision":7,"themeSeq":2}"#,
            ),
            (
                "POST",
                "/__crimson/NvKVStorage/Write",
                r#"{"key":"userThemePreference","value":"light"}"#,
                "POST /v1/theme/native ",
                r#"{"key":"userThemePreference","value":"light"}"#,
                "true",
            ),
            (
                "POST",
                "/__crimson/NvKVStorage/Delete",
                r#"{"key":"userThemePreference"}"#,
                "POST /v1/theme/native ",
                r#"{"key":"userThemePreference","value":"dark"}"#,
                "true",
            ),
        ];
        for (method, path, body, expected, upstream_body, response_body) in cases {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let addr = listener.local_addr().unwrap();
            let worker = thread::spawn(move || {
                let (mut conn, _) = listener.accept().unwrap();
                let req =
                    read_request(&mut conn).unwrap_or_else(|_| panic!("invalid upstream request"));
                assert_eq!(format!("{} {} ", req.method, req.path), expected);
                assert_eq!(req.body, upstream_body.as_bytes());
                conn.write_all(&mock_response("200 OK", "", response_body))
                    .unwrap();
            });
            let reply = serve_request_with_backend(method, path, body, false, addr);
            assert_eq!(split_response(&reply).1, response_body.as_bytes());
            worker.join().unwrap();
        }
        let other = serve_request(
            "POST",
            "/__crimson/NvKVStorage/Read",
            r#"{"key":"unrelated"}"#,
        );
        assert!(other.starts_with(b"HTTP/1.1 501"));
    }

    #[test]
    fn language_bridge_proxies_actual_native_contract_and_launcher_api() {
        let cases = [
            (
                "GET",
                "/api/language",
                "",
                "GET /v1/language ",
                r#"{"locale":"th_TH","revision":6}"#,
            ),
            (
                "POST",
                "/api/language",
                r#"{"locale":"ru_RU"}"#,
                "POST /v1/language ",
                r#"{"locale":"ru_RU","revision":7}"#,
            ),
            (
                "POST",
                "/__crimson/GraphicsSetting/GetUserPreferredLanguage",
                "null",
                "GET /v1/language/native ",
                r#"{"languageCode":"ru-RU","revision":7}"#,
            ),
            (
                "POST",
                "/__crimson/GraphicsSetting/UserPreferredLanguageChangeNotification",
                "null",
                "GET /v1/language/native ",
                r#"{"languageCode":"ru-RU","revision":7}"#,
            ),
            (
                "POST",
                "/__crimson/GraphicsSetting/SetUserPreferredLanguage",
                r#"{"languageCode":"en-US"}"#,
                "POST /v1/language/native ",
                "true",
            ),
            (
                "POST",
                "/__crimson/SystemInfo/GetSystemInfo",
                r#"{"keys":["UserDefaultUILanguage","OSName"]}"#,
                "POST /v1/language/system-info ",
                r#"{"UserDefaultUILanguage":"en_US","OSName":"Windows"}"#,
            ),
        ];
        for (method, path, body, expected, response_body) in cases {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let addr = listener.local_addr().unwrap();
            let worker = thread::spawn(move || {
                let (mut conn, _) = listener.accept().unwrap();
                let req =
                    read_request(&mut conn).unwrap_or_else(|_| panic!("invalid upstream request"));
                let first = format!("{} {} ", req.method, req.path);
                assert_eq!(first, expected);
                if req.method == "POST" {
                    assert_eq!(req.body, body.as_bytes());
                }
                let resp = mock_response("200 OK", "", response_body);
                conn.write_all(&resp).unwrap();
            });
            let reply = serve_request_with_backend(method, path, body, false, addr);
            assert_eq!(split_response(&reply).1, response_body.as_bytes());
            worker.join().unwrap();
        }
        let ack = serve_request(
            "POST",
            "/__crimson/GraphicsSetting/RegisterUserPreferredLanguageChangeNotification",
            "null",
        );
        assert_eq!(split_response(&ack).1, b"null");
    }

    #[test]
    fn cef_bootstrap_system_info_returns_requested_windows_platform_fields() {
        let response = serve_request(
            "POST",
            "/__crimson/SystemInfo/GetSystemInfo",
            r#"{"keys":["OSName","Platform"]}"#,
        );
        let (headers, body) = split_response(&response);
        assert!(headers.starts_with("HTTP/1.1 200 OK"));
        let info: serde_json::Value = serde_json::from_slice(body).unwrap();
        assert_eq!(info["OSName"], "Windows");
        assert_eq!(info["Platform"], "Windows");
    }

    #[test]
    fn cef_bootstrap_reads_empty_localization_overrides_without_touching_other_configs() {
        let response = serve_request(
            "POST",
            "/__crimson/ApplicationControl/ReadGenericConfig",
            r#"{"configname":"overrides.json","path":["overrides"]}"#,
        );
        let (headers, body) = split_response(&response);
        assert!(headers.starts_with("HTTP/1.1 200 OK"));
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(body).unwrap(),
            json!({"overrides":{}})
        );

        let unsupported = serve_request(
            "POST",
            "/__crimson/ApplicationControl/ReadGenericConfig",
            r#"{"configname":"user-settings.json","path":["settings"]}"#,
        );
        assert!(unsupported.starts_with(b"HTTP/1.1 501 Not Implemented"));
    }

    #[test]
    fn helper_reports_local_device_identity_and_no_microphone_provider() {
        let device = serve_request("POST", "/__crimson/SystemInfo/GetDeviceId", "null");
        assert!(device.ends_with(br#"{"DeviceID":"shadowplay-next-local"}"#));

        let init = serve_request("POST", "/__crimson/ShareServer/GetInitData", "null");
        assert!(init.starts_with(b"HTTP/1.1 200 OK"));
        assert!(init.ends_with(b"null"));

        let ready = serve_request(
            "POST",
            "/__crimson/ShareServer/SetOverlayReady",
            r#"{"bReady":true}"#,
        );
        assert!(ready.starts_with(b"HTTP/1.1 200 OK"));
        assert!(ready.ends_with(b"null"));

        let mode = serve_request("POST", "/__crimson/ShareServer/GetMicMode", "null");
        assert!(mode.ends_with(br#"{"mode":"off"}"#));
        let count = serve_request("POST", "/__crimson/ShareServer/GetMicCount", "null");
        assert!(count.ends_with(br#"{"present":0}"#));
        let current = serve_request(
            "POST",
            "/__crimson/ShareServer/GetMicSettings",
            r#"{"index":-1}"#,
        );
        assert!(current.ends_with(br#"{"index":-1}"#));
        let unavailable = serve_request(
            "POST",
            "/__crimson/ShareServer/GetMicSettings",
            r#"{"index":0}"#,
        );
        assert!(unavailable.starts_with(b"HTTP/1.1 503 Service Unavailable"));
    }

    #[test]
    fn unsupported_gfe_sync_remains_explicitly_unimplemented() {
        let response = serve_request(
            "POST",
            "/__crimson/ShareServer/SyncShadowPlaySettings",
            r#"{"isGFEMigration":false}"#,
        );
        assert!(response.starts_with(b"HTTP/1.1 501 Not Implemented"));
    }

    #[test]
    fn supported_share_server_subscriptions_register_with_the_local_event_stream() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .to_path_buf();
        let server = thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            handle_connection(stream, &root).unwrap();
        });
        let mut client = TcpStream::connect(address).unwrap();
        write!(
            client,
            "POST /__crimson/ShareServer/RegisterWindowStateChangeNotifications HTTP/1.1\r\nHost: localhost:59014\r\nContent-Type: application/json\r\nContent-Length: 4\r\nConnection: close\r\n\r\nnull"
        )
        .unwrap();
        let mut response = Vec::new();
        client.read_to_end(&mut response).unwrap();
        server.join().unwrap();
        assert!(response.starts_with(b"HTTP/1.1 200 OK"));
        assert!(response.ends_with(b"null"));
    }

    #[test]
    fn obs_notification_subscription_registers_with_backend_event_stream() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .to_path_buf();
        let server = thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            handle_connection(stream, &root).unwrap();
        });
        let mut client = TcpStream::connect(address).unwrap();
        write!(
            client,
            "POST /__crimson/Duluka/OBSNotification HTTP/1.1\r\nHost: localhost:59014\r\nContent-Type: application/json\r\nContent-Length: 4\r\nConnection: close\r\n\r\nnull"
        )
        .unwrap();
        let mut response = Vec::new();
        client.read_to_end(&mut response).unwrap();
        server.join().unwrap();
        assert!(response.starts_with(b"HTTP/1.1 200 OK"));
        assert!(response.ends_with(b"null"));
    }

    #[test]
    fn static_paths_allow_assets_but_reject_traversal_and_encoded_segments() {
        assert!(safe_relative_path("main.123.js").is_some());
        for path in ["../secret", "%2e%2e/secret", "..\\secret", "C:\\secret"] {
            assert!(safe_relative_path(path).is_none(), "{path}");
        }
    }

    #[test]
    fn overlay_data_ipc_routes_preserve_payloads_and_backend_error_statuses() {
        let snapshot = r#"{"schemaVersion":1,"revision":0,"values":{}}"#;
        let updated = r#"{"schemaVersion":1,"revision":1,"values":{"overlayFps":120}}"#;
        let conflict = r#"{"error":"revision_conflict","currentRevision":2}"#;
        let invalid = r#"{"error":"invalid_data","message":"values must be a JSON object"}"#;
        let set_body = br#"{"expectedRevision":0,"values":{"overlayFps":120}}"#.to_vec();
        let patch_body = br#"{"expectedRevision":0,"patch":{"hotkeyMonitor":false}}"#.to_vec();
        let invalid_body = b"{".to_vec();

        let (backend_address, backend) = start_mock_backend(vec![
            (
                "GET".to_owned(),
                "/v1/overlay-data".to_owned(),
                Vec::new(),
                false,
                mock_response("200 OK", "", snapshot),
            ),
            (
                "PUT".to_owned(),
                "/v1/overlay-data".to_owned(),
                set_body.clone(),
                false,
                mock_response("200 OK", "", updated),
            ),
            (
                "PATCH".to_owned(),
                "/v1/overlay-data".to_owned(),
                patch_body.clone(),
                false,
                mock_response("409 Conflict", "", conflict),
            ),
            (
                "PATCH".to_owned(),
                "/v1/overlay-data".to_owned(),
                invalid_body.clone(),
                false,
                mock_response("400 Bad Request", "", invalid),
            ),
        ]);

        let get = serve_request_with_backend(
            "POST",
            "/__crimson/OverlayData/Get",
            "null",
            false,
            backend_address,
        );
        let set = serve_request_with_backend(
            "POST",
            "/__crimson/OverlayData/Set",
            std::str::from_utf8(&set_body).unwrap(),
            false,
            backend_address,
        );
        let patch = serve_request_with_backend(
            "POST",
            "/__crimson/OverlayData/Patch",
            std::str::from_utf8(&patch_body).unwrap(),
            false,
            backend_address,
        );
        let bad_patch = serve_request_with_backend(
            "POST",
            "/__crimson/OverlayData/Patch",
            std::str::from_utf8(&invalid_body).unwrap(),
            false,
            backend_address,
        );
        backend.join().unwrap();

        let (get_headers, get_body) = split_response(&get);
        assert!(get_headers.starts_with("HTTP/1.1 200 OK"));
        assert_eq!(get_body, snapshot.as_bytes());

        let (set_headers, set_body) = split_response(&set);
        assert!(set_headers.starts_with("HTTP/1.1 200 OK"));
        assert_eq!(set_body, updated.as_bytes());

        let (patch_headers, patch_body) = split_response(&patch);
        assert!(patch_headers.starts_with("HTTP/1.1 409 Conflict"));
        assert_eq!(patch_body, conflict.as_bytes());

        let (bad_headers, bad_body) = split_response(&bad_patch);
        assert!(bad_headers.starts_with("HTTP/1.1 400 Bad Request"));
        assert_eq!(bad_body, invalid.as_bytes());
    }

    #[test]
    fn crimson_event_route_forwards_wait_cursor_and_reset_header() {
        let event = r#"[{"id":18,"module":"ShareServer","method":"RegisterWindowStateChangeNotifications","text":"{\"windowMsg\":\"open\"}"}]"#;
        let (backend_address, backend) = start_mock_backend(vec![(
            "GET".to_owned(),
            "/events?since=17".to_owned(),
            Vec::new(),
            true,
            mock_response("200 OK", "X-Crimson-Reset: 1\\r\\n", event),
        )]);

        let response = serve_request_with_backend(
            "GET",
            "/__crimson/events?since=17",
            "",
            true,
            backend_address,
        );
        backend.join().unwrap();

        let (headers, body) = split_response(&response);
        assert!(headers.starts_with("HTTP/1.1 200 OK"));
        assert!(headers.contains("X-Crimson-Reset: 1"));
        assert_eq!(body, event.as_bytes());
    }

    fn get_local_response(root: PathBuf, path: &str) -> Vec<u8> {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let server = thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            handle_connection(stream, &root).unwrap();
        });

        let mut client = TcpStream::connect(address).unwrap();
        write!(
            client,
            "GET {path} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n"
        )
        .unwrap();
        let mut response = Vec::new();
        client.read_to_end(&mut response).unwrap();
        server.join().unwrap();
        response
    }

    fn split_response(response: &[u8]) -> (&str, &[u8]) {
        let header_end = response
            .windows(4)
            .position(|window| window == b"\r\n\r\n")
            .unwrap();
        (
            std::str::from_utf8(&response[..header_end]).unwrap(),
            &response[header_end + 4..],
        )
    }

    #[test]
    fn bootstrap_config_url_serves_base_config_file() {
        let overlay_root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .to_path_buf();
        let expected = fs::read(overlay_root.join("Backend/src/Base/!BaseConfig.json")).unwrap();
        let response =
            get_local_response(overlay_root, "/next-overlay/www/assets/config/config.json");
        let (headers, body) = split_response(&response);
        assert!(headers.starts_with("HTTP/1.1 200 OK"));
        assert_eq!(body, expected.as_slice());
    }

    #[test]
    fn settings_ui_asset_is_served_only_when_requested() {
        let overlay_root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .to_path_buf();
        let expected = fs::read(overlay_root.join(
            "Backend/src/Base/Overlay-Base/Settings/Overlay Settings/overlay-settings-ui.js",
        ))
        .unwrap();
        let response = get_local_response(
            overlay_root,
            "/next-overlay/www/assets/overlay-settings-ui.js",
        );
        let (headers, body) = split_response(&response);
        assert!(headers.starts_with("HTTP/1.1 200 OK"));
        assert_eq!(body, expected.as_slice());
    }
}
