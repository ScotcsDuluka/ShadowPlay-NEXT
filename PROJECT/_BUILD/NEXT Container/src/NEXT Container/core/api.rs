//! Loopback control API of the per-user container (127.0.0.1:59012). The Node
//! service asks it for the state of the parts it does not own and forwards the
//! page's menu questions (`POST /v1/dispatch`). Transport limits and request
//! checks are those of the legacy control API: loopback Host only, no
//! cross-site browser requests, JSON POSTs only. They protect against web
//! pages, not against another process of the same user.
#[path = "ontology.rs"]
mod ontology;
#[path = "adapter.rs"]
mod adapter;
#[path = "render_mode.rs"]
mod render_mode;
#[path = "gpu_foreground.rs"]
mod gpu_foreground;
#[path = "gpu_bridge.rs"]
mod gpu_bridge;
#[path = "gpu_manager.rs"]
mod gpu_manager;
#[path = "gpu_profiles.rs"]
mod gpu_profiles;
#[path = "gpu_telemetry.rs"]
mod gpu_telemetry;
#[path = "obs.rs"]
mod obs;
#[path = "account_runtime.rs"]
mod account_runtime;
#[path = "capture_gateway.rs"]
mod capture_gateway;
use serde_json::{json, Value};
use std::{
    io::{self, BufRead, BufReader, Read, Write},
    net::{SocketAddr, TcpListener, TcpStream},
    panic::{catch_unwind, AssertUnwindSafe},
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering},
        Arc,
    },
    thread,
    time::Duration,
};

pub(super) const ADDRESS: &str = "127.0.0.1:59012";
const MAX_HEADERS: usize = 16 * 1024;
const MAX_BODY: usize = 262_144;
const IO_TIMEOUT: Duration = Duration::from_secs(3);
// Beyond this a connection is dropped at once instead of waiting for a thread.
const MAX_CLIENTS: usize = 16;
const NOT_READY: &str = "NvGraphics is not ready or its window is unavailable.";
const UNVERIFIED: &str = "NvGraphics process identity could not be verified.";
const GPU_UNAVAILABLE: &str = "GPU routes are not available in this build";

pub(super) type Log = Arc<dyn Fn(String) + Send + Sync>;
pub(super) type EventPublisher = Arc<dyn Fn(Value) -> io::Result<()> + Send + Sync>;

pub(super) fn start_gpu_notifier(log: Log) -> io::Result<impl Drop> {
    gpu_foreground::GpuForegroundWatcher::start(log, Arc::new(publish_overlay_events))
}
// Sleep until a connection arrives, retaining a bounded shutdown check.
#[cfg(windows)]
fn wait_for_request(listener:&TcpListener) {
    use std::os::windows::io::AsRawSocket;
    #[repr(C)]
    struct PollFd { fd:usize, events:i16, revents:i16 }
    #[link(name="ws2_32")]
    extern "system" { fn WSAPoll(fds:*mut PollFd,count:u32,timeout:i32)->i32; }
    const POLLRDNORM:i16=0x0100;
    let mut fd=PollFd{fd:listener.as_raw_socket() as usize,events:POLLRDNORM,revents:0};
    // The listener outlives the call and fd holds exactly one WSAPOLLFD.
    if unsafe { WSAPoll(&mut fd,1,200) } < 0 {
        thread::park_timeout(Duration::from_millis(5));
    }
}
#[cfg(not(windows))]
fn wait_for_request(_: &TcpListener) {thread::park_timeout(Duration::from_millis(5));}

pub(super) struct ControlApi {
    stop: Arc<AtomicBool>,
    worker: Option<thread::JoinHandle<()>>,
    _obs: Arc<obs::ObsRuntime>,
    _capture_watch: Option<capture_gateway::Watch>,
    _account_pipe: Option<account_runtime::account_privileged_pipe::AccountPipe>,
    account:Arc<account_runtime::AccountRuntime>,
}
impl ControlApi {
    pub(super) fn retirement_pending(&self)->bool{self.account.retirement_pending()}
    pub(super) fn retirement_generation(&self)->Option<u64>{self.account.retirement_generation()}
    pub(super) fn maintenance_active(&self)->bool{self.account.maintenance_active()}
    pub(super) fn maintenance_generation(&self)->Option<u64>{self.account.maintenance_generation()}
    pub(super) fn maintenance_observe_idle(&self,epoch:u64,idle:bool){self.account.maintenance_observe_idle(epoch,idle)}
    pub(super) fn retirement_decide_for(&self,epoch:u64,idle:bool)->bool{self.account.retirement_decide_for(epoch,idle)}
    pub(super) fn retirement_wait_commit_for(&self,epoch:u64)->bool{self.account.retirement_wait_commit_for(epoch)}
    // The per-user process serves it: the GPU preference registry, file dialogs
    // and the running games all belong to the desktop user, never to LocalService.
    #[cfg(test)]
    pub(super) fn start(listener:TcpListener,log:Log,publish:EventPublisher,obs_config_path:PathBuf)->io::Result<Self>{
        Self::start_gated(listener,log,publish,obs_config_path,super::build_gate::Permit::test_open())
    }
    pub(super) fn start_gated(
        listener: TcpListener,
        log: Log,
        publish: EventPublisher,
        obs_config_path: PathBuf,
        permit:super::build_gate::Permit,
    ) -> io::Result<Self> {
        listener.set_nonblocking(true)?;
        ontology::initialize(obs_config_path.parent().unwrap_or(std::path::Path::new(".")).join("NEXT-ApplicationOntology.cache.json"));
        let account = Arc::new(account_runtime::AccountRuntime::start(obs_config_path.parent().unwrap_or(std::path::Path::new(".")).to_path_buf()).bind_permit(permit.clone()));
        let account_pipe=match account_runtime::account_privileged_pipe::AccountPipe::start(account.clone()) {
            Ok(pipe) => { log("[account] local service started".to_owned()); Some(pipe) },
            Err(error) => {
                log(format!("[account] local service startup failed: kind={:?} os_code={:?}", error.kind(), error.raw_os_error()));
                None
            }
        };
        let gated=permit.clone();
        let publish:EventPublisher=Arc::new(move|event|if gated.allowed(){publish(event)}else{Ok(())});
        let obs = obs::ObsRuntime::start_gated(obs_config_path, log.clone(), publish.clone(),permit.clone())?;
        let owner_account=account.clone();
        let stop = Arc::new(AtomicBool::new(false));
        let clients = Arc::new(AtomicUsize::new(0));
        let mods = Arc::new(AtomicBool::new(true));
        let halt = stop.clone();
        let worker_obs = obs.clone();
        let capture_watch=capture_gateway::Watch::start(publish.clone(),permit.clone());
        let worker = thread::Builder::new()
            .name("spn-control-api".into())
            .spawn(move || {
                while !halt.load(Ordering::Relaxed) {
                    match listener.accept() {
                        Ok((stream, _)) => {
                            if clients.fetch_add(1, Ordering::Relaxed) >= MAX_CLIENTS {
                                clients.fetch_sub(1, Ordering::Relaxed);
                                continue;
                            }
                            let (log, mods, clients, publish, obs, account) = (
                                log.clone(),
                                mods.clone(),
                                clients.clone(),
                                publish.clone(),
                                worker_obs.clone(),
                                account.clone(),
                            );
                            let permit=permit.clone();
                            // The release profile aborts on a panic, so nothing below
                            // may panic on request data; the guard serves test builds.
                            let _ = thread::Builder::new()
                                .name("spn-control-api-request".into())
                                .spawn(move || {
                                    match catch_unwind(AssertUnwindSafe(|| {
                                        serve(stream, &mods, &publish, &log, &obs, &account,&permit)
                                    })) {
                                        Ok(Ok(())) => {}
                                        Ok(Err(message)) => log(message),
                                        Err(_) => log("request handler panicked".to_owned()),
                                    }
                                    clients.fetch_sub(1, Ordering::Relaxed);
                                });
                        }
                        Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                            wait_for_request(&listener);
                        }
                        Err(_) => break,
                    }
                }
            })?;
        Ok(Self {
            stop,
            worker: Some(worker),
            _obs: obs,
            _capture_watch: capture_watch,
            _account_pipe: account_pipe,
            account:owner_account,
        })
    }
    pub(super) fn start_build_watch(&self,root:PathBuf,permit:super::build_gate::Permit)->io::Result<()>{
        if permit.dev(){return Ok(())}
        let account=self.account.clone();let stop=self.stop.clone();let root_poll=root.clone();let poll_permit=permit.clone();
        let poll_account=account.clone();let poll_stop=stop.clone();
        // Lease acquisition can block on HTTPS; independent SCM polling
        // never extends the permit while the network worker is blocked.
        thread::Builder::new().name("next-build-status".into()).spawn(move||{
            while !poll_stop.load(Ordering::Acquire){
                if !poll_account.build_signed_in(){
                    if poll_account.build_should_clear(){poll_permit.set_reconnect(false);}
                    poll_permit.observe(None);
                    if poll_account.build_should_clear(){let _=super::control_pipe::build_request(&root_poll,&json!({"v":1,"command":"build.deny"}));}
                }else{
                    let status=super::control_pipe::build_request(&root_poll,&json!({"v":1,"command":"build.status"})).ok();
                    if status.as_ref().and_then(|s|s["accountId"].as_str()).is_some_and(|id|poll_account.build_account_id().as_deref()==Some(id)){poll_permit.observe(status.as_ref());}else{poll_permit.observe(None);if status.as_ref().is_some_and(|s|s["allowed"]==true){if poll_account.build_should_clear(){let _=super::control_pipe::build_request(&root_poll,&json!({"v":1,"command":"build.deny"}));}}}
                }
                thread::sleep(Duration::from_millis(750));
            }
            poll_permit.observe(None);
        })?;
        thread::Builder::new().name("next-build-lease".into()).spawn(move||{
            use std::time::Instant;
            let mut renew=Instant::now();let mut had_lease=false;
            let request=|v:Value|super::control_pipe::build_request(&root,&v).ok();
            while !stop.load(Ordering::Acquire){
                if !account.build_signed_in(){
                    permit.observe(None);
                    if had_lease&&account.build_should_clear(){let _=request(json!({"v":1,"command":"build.deny"}));had_lease=false;}
                    renew=Instant::now();
                }else{
                    if Instant::now()>=renew{
                        let challenge=request(json!({"v":1,"command":"build.challenge"}))
                           .filter(|v|v["v"]==1&&v["ok"]==true)
                           .and_then(|v|v.get("challenge").cloned());
                        use super::api::account_runtime::BuildLeaseOutcome;
                        let proof=challenge.as_ref().map(|v|account.build_lease(v)).unwrap_or(BuildLeaseOutcome::Denied);
                        let offline=matches!(&proof,BuildLeaseOutcome::Unavailable);
                        let granted=match proof{
                          BuildLeaseOutcome::Proof(p) if account.build_signed_in()=>request(json!({"v":1,"command":"build.prove","proof":p})),
                          BuildLeaseOutcome::Unavailable=>account.build_account_id().and_then(|id|request(json!({"v":1,"command":"build.offline","accountId":id}))),
                          _=>None
                        }.is_some_and(|v|v["v"]==1&&v["ok"]==true&&v["allowed"]==true);
                        permit.set_reconnect(offline&&!granted);
                        if !granted{
                            permit.observe(None);
                            if !offline{let _=request(json!({"v":1,"command":"build.deny"}));}
                        }
                        had_lease=granted;
                        renew=Instant::now()+Duration::from_secs(if granted&&!offline{15}else{5});
                    }

                }
                thread::sleep(Duration::from_millis(750));
            }
            permit.observe(None);let _=request(json!({"v":1,"command":"build.release"}));
        })?;
        Ok(())
    }
}
impl Drop for ControlApi {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

#[derive(Debug)]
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
            .find(|(n, _)| n == name)
            .map(|(_, v)| v.as_str())
    }
}

// Err = the message of a 400 answer; Ok(None) = closed before sending anything.
fn read_request(stream: &mut TcpStream) -> Result<Option<Request>, &'static str> {
    const CLOSED: &str = "Client closed before sending HTTP headers";
    let mut buffer: Vec<u8> = Vec::with_capacity(1024);
    let mut block = [0u8; 4096];
    let head_end = loop {
        if let Some(at) = buffer.windows(4).position(|w| w.starts_with(b"\r\n\r\n")) {
            break at + 4;
        }
        if buffer.len() > MAX_HEADERS {
            return Err("HTTP headers exceed the allowed size");
        }
        let n = stream.read(&mut block).map_err(|_| CLOSED)?;
        if n == 0 {
            return if buffer.is_empty() {
                Ok(None)
            } else {
                Err(CLOSED)
            };
        }
        buffer.extend_from_slice(&block[..n]);
    };
    let head = std::str::from_utf8(&buffer[..head_end]).map_err(|_| "Invalid HTTP request line")?;
    let mut lines = head.split("\r\n");
    let mut first = lines.next().unwrap_or_default().split(' ');
    // Two parts are enough, as in the legacy reader; the query never reaches a route.
    let (Some(method), Some(target), _) = (first.next(), first.next(), first.next()) else {
        return Err("Invalid HTTP request line");
    };
    let path = target.split(['?', '#']).next().unwrap_or_default();
    if !path.starts_with('/') {
        return Err("Invalid HTTP request line");
    }
    let mut headers: Vec<(String, String)> = Vec::new();
    for line in lines {
        // A line without "name:" is skipped, as the legacy reader does.
        let Some((name, value)) = line.split_once(':').filter(|(name, _)| !name.is_empty()) else {
            continue;
        };
        let name = name.trim().to_ascii_lowercase();
        if headers.iter().any(|(n, _)| *n == name) {
            return Err("Duplicate HTTP request header");
        }
        headers.push((name, value.trim().to_owned()));
    }
    let content_length = match headers.iter().find(|(n, _)| n == "content-length") {
        Some((_, value)) => value
            .parse::<usize>()
            .ok()
            .filter(|n| *n <= MAX_BODY)
            .ok_or("Invalid or oversized Content-Length")?,
        None => 0,
    };
    if headers.iter().any(|(n, _)| n == "transfer-encoding") {
        return Err("Chunked requests are not supported by the control API");
    }
    let mut body = buffer[head_end..].to_vec();
    body.truncate(content_length);
    while body.len() < content_length {
        let n = stream
            .read(&mut block)
            .map_err(|_| "Client closed before sending the request body")?;
        if n == 0 {
            return Err("Client closed before sending the request body");
        }
        body.extend_from_slice(&block[..n.min(content_length - body.len())]);
    }
    Ok(Some(Request {
        method: method.to_owned(),
        path: path.to_owned(),
        body,
        headers,
    }))
}

// Legacy ControlRequestSecurity: loopback Host, loopback Origin, no cross-site
// fetch, JSON POSTs only.
fn validate(method: &str, request: &Request) -> Result<(), (u16, &'static str)> {
    if !request.header("host").is_some_and(loopback_authority) {
        return Err((403, "Control API only accepts loopback Host headers."));
    }
    if request.path.starts_with("/v1/adapter/")
        && (request.header("origin").is_some() || request.header("sec-fetch-site").is_some())
    {
        return Err((403, "Adapter requests require the native client."));
    }
    if let Some(origin) = request.header("origin") {
        if !loopback_origin(origin) {
            return Err((403, "Cross-origin browser requests are not permitted."));
        }
    }
    if let Some(site) = request.header("sec-fetch-site") {
        let cross_site = site.eq_ignore_ascii_case("cross-site")
            || (site.eq_ignore_ascii_case("same-site") && request.header("origin").is_none());
        if cross_site {
            return Err((403, "Cross-site browser requests are not permitted."));
        }
    }
    if method.eq_ignore_ascii_case("POST") {
        let json = request
            .header("content-type")
            .is_some_and(|c| c == "application/json" || c.starts_with("application/json;"));
        if !json {
            return Err((415, "Control API POST requests must use application/json."));
        }
    }
    Ok(())
}

// "host", "host:port" or "[ipv6]:port".
fn split_authority(authority: &str) -> Option<(String, Option<&str>)> {
    fn digits(port: &str) -> bool {
        !port.is_empty() && port.len() <= 5 && port.bytes().all(|b| b.is_ascii_digit())
    }
    if let Some(rest) = authority.strip_prefix('[') {
        let end = rest.find(']')?;
        let tail = &rest[end + 1..];
        let port = if tail.is_empty() {
            None
        } else {
            Some(tail.strip_prefix(':').filter(|p| digits(p))?)
        };
        return Some((rest[..end].to_owned(), port));
    }
    match authority.split_once(':') {
        None if !authority.is_empty() => Some((authority.to_owned(), None)),
        Some((host, port)) if !host.is_empty() && !host.contains(':') && digits(port) => {
            Some((host.to_owned(), Some(port)))
        }
        _ => None,
    }
}
fn loopback_host(host: &str) -> bool {
    host.eq_ignore_ascii_case("localhost") || host == "127.0.0.1" || host == "::1"
}
fn loopback_authority(authority: &str) -> bool {
    !authority.trim().is_empty()
        && !authority.contains(['/', '\\', '@', '?', '#'])
        && split_authority(authority).is_some_and(|(host, _)| loopback_host(&host))
}
fn loopback_origin(origin: &str) -> bool {
    let lower = origin.to_ascii_lowercase();
    let Some(rest) = lower.strip_prefix("http://") else {
        return false;
    };
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let (authority, tail) = (&rest[..end], &rest[end..]);
    !authority.contains('@')
        && (tail.is_empty() || tail == "/")
        && split_authority(authority).is_some_and(|(host, _)| loopback_host(&host))
}

// Err = the message of the 400 "invalid JSON" answer.
fn route(method: &str, path: &str, body: &[u8], mods: &AtomicBool) -> Result<(u16, Value), String> {
    if let Some(response) = ontology::route(method, path, body) { return Ok(response); }
    if let Some(response) = adapter::route(method, path, body) { return Ok(response); }
    if let Some(response) = render_mode::route(method, path, body) { return Ok(response); }
    if let Some((status, response, _)) = gpu_bridge::handle(method, path, body) {
        return Ok((status, response));
    }
    Ok(match (method, path) {
        ("GET", "/v1/status") => (
            200,
            json!({ "ok": true, "testMode": false, "obsEnabled": false, "obs": obs_status() }),
        ),
        ("GET", "/v1/game-watcher/status") => (
            200,
            json!({
            "enabled": false, "running": false, "catalogReady": false, "catalogSource": "", "catalogReachable": false,
            "catalogEmpty": false, "catalogVersion": "", "catalogGameCount": 0, "knownExecutableNames": 0,
            "cachedExecutableResolutions": 0, "candidateProcessCount": 0, "matchedGameCount": 0, "matchedGames": [],
            "lastCatalogRefreshUtc": null, "lastScanUtc": null, "lastRefreshStatusCode": 0,
            "catalogError": null, "lastError": null }),
        ),
        ("GET", "/v1/gpu/graphics/status") => {
            (200, json!({ "ready": false, "running": false, "pid": 0 }))
        }
        ("POST", "/v1/gpu/graphics/open") => (503, json!({ "error": NOT_READY })),
        ("POST", "/v1/gpu/graphics/ready") => (409, json!({ "error": UNVERIFIED })),
        ("GET", "/v1/gpu/file-picker/executable") => gpu_profiles::picker(),
        ("GET", "/v1/gpu/manager") => gpu_manager::state(),
        ("GET", "/v1/gpu/profiles" | "/v1/gpu/running-games" | "/v1/gpu/running-profile-paths")
        | ("POST", "/v1/gpu/profiles/save" | "/v1/gpu/profiles/add") => {
            gpu_profiles::request(&path["/v1/gpu/".len()..], body)
        }
        (_, path) if path.starts_with("/v1/gpu/") => (503, json!({ "error": GPU_UNAVAILABLE })),
        (_, path) if path.starts_with("/v1/obs/") => (
            200,
            match (method, path) {
                ("GET", "/v1/obs/settings") => reply(
                    json!({ "enabled": false, "host": "127.0.0.1", "port": 4455,
                "passwordConfigured": false, "forward": { "record_state_changed": true } }),
                    Vec::new(),
                ),
                ("GET", "/v1/obs/status") => reply(obs_status(), Vec::new()),
                ("POST", "/v1/obs/test") => error_reply("OBS WebSocket is not connected", 503),
                _ => error_reply("not found", 404),
            },
        ),
        ("POST", "/v1/dispatch") => {
            let root: Value = serde_json::from_slice(if body.is_empty() { b"{}" } else { body })
                .map_err(|e| e.to_string())?;
            (
                200,
                dispatch(
                    &text(&root, "method"),
                    &text(&root, "path"),
                    root.get("body").unwrap_or(&Value::Null),
                    mods,
                ),
            )
        }
        _ => (404, json!({ "error": "not found" })),
    })
}

fn obs_status() -> Value {
    json!({
        "enabled": false,
        "connected": false,
        "recording": false,
        "recordingKnown": false,
        "host": "127.0.0.1",
        "port": 4455,
        "version": "",
        "error": ""
    })
}

// The stable main-menu answers of the legacy dispatcher; everything else is
// left to the Node service (handled: false).
fn dispatch(method: &str, path: &str, body: &Value, mods: &AtomicBool) -> Value {
    match (method, path) {
        ("GET", "/NvCamera/v.1.0/Compatible") => reply(json!({ "compatible": true }), Vec::new()),
        ("GET", "/ShadowPlay/v.1.0/Screenshot/Support") => {
            reply(json!({ "support": true }), Vec::new())
        }
        // NvCameraService waits for this notification; the REST reply alone times out.
        ("POST", "/NvCamera/v.1.0/GetAvailable") => reply(
            json!({ "available": true, "supported": true }),
            vec![json!({ "name": "/NvCamera/v.1.0/Notifications",
                "data": { "type": "available", "features": ["sdk", "mods", "allowOffline"] } })],
        ),
        ("POST", "/NvCamera/v.1.0/GetFreestyleSupport") => {
            reply(json!({ "supported": true }), Vec::new())
        }
        ("GET", "/NvCamera/v.1.0/GetNvCameraConfig") => reply(
            json!({ "enabled": mods.load(Ordering::Relaxed) }),
            Vec::new(),
        ),
        ("POST", "/NvCamera/v.1.0/EnableMods") => match ["enabled", "enable"]
            .iter()
            .find_map(|name| body.get(*name).and_then(Value::as_bool))
        {
            Some(enabled) => {
                mods.store(enabled, Ordering::Relaxed);
                reply(json!({ "success": true, "enabled": enabled }), Vec::new())
            }
            None => error_reply("EnableMods requires an enabled boolean", 400),
        },
        _ => json!({ "handled": false }),
    }
}
fn text(value: &Value, name: &str) -> String {
    value
        .get(name)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}
fn reply(body: Value, events: Vec<Value>) -> Value {
    json!({ "handled": true, "statusCode": 200, "body": body, "events": events })
}
fn error_reply(message: &str, status: u16) -> Value {
    json!({ "handled": true, "statusCode": status,
        "body": { "type": "Error", "code": 4, "codeText": "ET_INVALID_DATA", "message": message }, "events": [] })
}

fn route_live(
    method: &str,
    path: &str,
    body: &[u8],
    mods: &AtomicBool,
    publish: &EventPublisher,
    log: &Log,
    obs: &obs::ObsRuntime,
) -> Result<(u16, Value), String> {
    if method == "POST" && path == "/v1/ontology/cache/update" {
        let (status,value)=ontology::route(method,path,body).unwrap_or((404,json!({"error":"not-found"})));
        if status==200 && value["applied"]==true {
            let mut events=vec![json!({"name":"/Duluka/v1/OntologyCatalogUpdated","data":{"applied":true,"catalogVersion":value["catalogVersion"]}})];
            if value["foregroundUpdate"].is_object() {
                events.push(json!({"name":"/Duluka/v1/OntologyForegroundState","data":value["foregroundUpdate"]}));
            }
            let _=publish(json!({"events":events}));
        }
        return Ok((status,value));
    }
    if method == "GET" && path == "/v1/status" {
        let (status, mut body) = route(method, path, body, mods)?;
        let obs_status = obs.status_json();
        body["obsEnabled"] = obs_status["enabled"].clone();
        body["obs"] = obs_status;
        return Ok((status, body));
    }
    if path.starts_with("/v1/obs/") {
        let (status, body) = obs.route(method, path, body);
        return Ok((
            200,
            json!({ "handled": true, "statusCode": status, "body": body, "events": [] }),
        ));
    }
    if let Some((status, response, event)) = gpu_bridge::handle(method, path, body) {
        if let Some(event) = event {
            if let Err(error) = publish(event) {
                log(format!("[gpu-bridge] OSC delivery failed: {error}"));
            }
        }
        return Ok((status, response));
    }
    if let Some(response) = gpu_manager::handle(method, path, body, publish, log) {
        return Ok(response);
    }
    route(method, path, body, mods)
}

// On Windows an accepted socket inherits the listener's nonblocking mode.
// Each connection has its own bounded worker. Wait for a complete HTTP request
// here even if the peer has only just completed the TCP handshake.
fn configure_request_stream(stream: &TcpStream) -> io::Result<()> {
    stream.set_nonblocking(false)?;
    stream.set_read_timeout(Some(IO_TIMEOUT))?;
    stream.set_write_timeout(Some(IO_TIMEOUT))?;
    stream.set_nodelay(true)
}

fn serve(
    mut stream: TcpStream,
    mods: &AtomicBool,
    publish: &EventPublisher,
    log: &Log,
    obs: &obs::ObsRuntime,
    account: &account_runtime::AccountRuntime,
    permit:&super::build_gate::Permit,
) -> Result<(), String> {
    configure_request_stream(&stream).map_err(|error| error.to_string())?;
    let request = match read_request(&mut stream) {
        Ok(Some(request)) => request,
        Ok(None) => return Ok(()),
        Err(message) => {
            answer(&mut stream, 400, &json!({ "error": message }));
            return Ok(());
        }
    };
    let (status, mut body) = match validate(&request.method, &request) {
        Err((status, message)) => (status, json!({ "error": message })),
        Ok(()) if !permit.allowed()&&!request.path.starts_with("/v1/account/")&&request.path!="/v1/status"&&!super::build_gate::drain_request(&request.method,&request.path,&request.body)=>(403,json!({"ok":false,"error":"build_access_denied"})),
        Ok(()) if !permit.allowed()&&request.path=="/v1/status"=>(200,json!({"ok":true,"testMode":false,"obsEnabled":false,"obs":obs_status(),"buildAuthorized":false,"state":"locked","reason":"build_access_denied"})),
        Ok(()) if matches!(request.path.as_str(),"/v1/capture/status"|"/v1/capture/capabilities"|"/v1/capture/request")=>{
            capture_gateway::route_fixed(&request.method,&request.path,&request.body,request.header("origin").is_none()&&request.header("sec-fetch-site").is_none(),permit)
                .unwrap_or((404,json!({"error":"not found"})))
        }
        Ok(()) if request.path.starts_with("/v1/account/") => {
            let (status, body) = account.route(&request.method, &request.path, &request.body);
            (200, json!({"handled":true,"statusCode":status,"body":body,"events":[]}))
        },
        Ok(()) => match route_live(
            &request.method,
            &request.path,
            &request.body,
            mods,
            publish,
            log,
            obs,
        ) {
            Ok(answer) => answer,
            Err(message) => (400, json!({ "error": "invalid JSON", "message": message })),
        },
    };
    if status==200&&request.method=="GET"&&request.path=="/v1/status"{body["buildAuthorized"]=json!(permit.allowed());body["verifiedBuildMetadata"]=permit.verified_build_metadata();}
    answer(&mut stream, status, &body);
    Ok(())
}

pub(super) fn publish_overlay_events(events: Value) -> io::Result<()> {
    post_overlay_events(
        "127.0.0.1:59015".parse().expect("static loopback address"),
        events,
    )
}

fn post_overlay_events(address: SocketAddr, events: Value) -> io::Result<()> {
    let body = serde_json::to_vec(&events)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
    let mut stream = TcpStream::connect_timeout(&address, IO_TIMEOUT)?;
    stream.set_read_timeout(Some(IO_TIMEOUT))?;
    stream.set_write_timeout(Some(IO_TIMEOUT))?;
    write!(
        stream,
        "POST /Backend/v.1.0/ContainerEvents HTTP/1.1\r\n\
        Host: 127.0.0.1:59015\r\nContent-Type: application/json\r\n\
        Content-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    )?;
    stream.write_all(&body)?;
    let mut line = String::new();
    BufReader::new(&mut stream).read_line(&mut line)?;
    let status = line
        .split_whitespace()
        .nth(1)
        .and_then(|status| status.parse::<u16>().ok())
        .ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                "NEXT Backend returned an invalid HTTP status",
            )
        })?;
    if (200..300).contains(&status) {
        Ok(())
    } else {
        Err(io::Error::new(
            io::ErrorKind::Other,
            format!("NEXT Backend returned HTTP {status}"),
        ))
    }
}
fn answer(stream: &mut TcpStream, status: u16, body: &Value) {
    let body = body.to_string();
    let _ = write!(
        stream,
        "HTTP/1.1 {status} {}\r\nContent-Type: application/json; charset=utf-8\r\n\
        Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
        reason(status),
        body.len()
    );
}
fn reason(status: u16) -> &'static str {
    match status {
        200 => "OK",
        204 => "No Content",
        400 => "Bad Request",
        403 => "Forbidden",
        404 => "Not Found",
        409 => "Conflict",
        413 => "Payload Too Large",
        415 => "Unsupported Media Type",
        501 => "Not Implemented",
        502 => "Bad Gateway",
        503 => "Service Unavailable",
        504 => "Gateway Timeout",
        _ => "Internal Server Error",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::SocketAddr;

    fn test_obs_runtime() -> Arc<obs::ObsRuntime> {
        let path = std::env::temp_dir().join(format!(
            "spn-obs-api-test-{}-{}.json",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        obs::ObsRuntime::start(path, Arc::new(|_| {}), Arc::new(|_| Ok(()))).unwrap()
    }

    fn request(method: &str, headers: &[(&str, &str)]) -> Request {
        Request {
            method: method.to_owned(),
            path: "/v1/status".to_owned(),
            body: Vec::new(),
            headers: headers
                .iter()
                .map(|(n, v)| (n.to_ascii_lowercase(), String::from(*v)))
                .collect(),
        }
    }

    #[test]
    fn legacy_request_security_table() {
        let table: [(&str, u16, &str, &[(&str, &str)]); 13] = [
            (
                "Native loopback GET allowed",
                200,
                "GET",
                &[("Host", "127.0.0.1:59012")],
            ),
            (
                "Native JSON POST allowed",
                200,
                "POST",
                &[
                    ("Host", "127.0.0.1:59012"),
                    ("Content-Type", "application/json; charset=utf-8"),
                ],
            ),
            (
                "Loopback NodeJS proxy allowed",
                200,
                "POST",
                &[
                    ("Host", "localhost:59012"),
                    ("Content-Type", "application/json"),
                ],
            ),
            (
                "Origin on local Node API allowed",
                200,
                "POST",
                &[
                    ("Host", "127.0.0.1:59012"),
                    ("Origin", "http://127.0.0.1:59011"),
                    ("Content-Type", "application/json"),
                ],
            ),
            (
                "Remote Host blocked",
                403,
                "GET",
                &[("Host", "evil.example")],
            ),
            ("Missing Host blocked", 403, "GET", &[]),
            (
                "DNS rebinding Host blocked",
                403,
                "POST",
                &[
                    ("Host", "evil.example:59012"),
                    ("Content-Type", "application/json"),
                ],
            ),
            (
                "External Origin blocked",
                403,
                "POST",
                &[
                    ("Host", "127.0.0.1:59012"),
                    ("Origin", "https://evil.example"),
                    ("Content-Type", "application/json"),
                ],
            ),
            (
                "Null Origin blocked",
                403,
                "POST",
                &[
                    ("Host", "127.0.0.1:59012"),
                    ("Origin", "null"),
                    ("Content-Type", "application/json"),
                ],
            ),
            (
                "Cross-site fetch blocked",
                403,
                "GET",
                &[
                    ("Host", "127.0.0.1:59012"),
                    ("Sec-Fetch-Site", "cross-site"),
                ],
            ),
            (
                "Form POST blocked",
                415,
                "POST",
                &[
                    ("Host", "127.0.0.1:59012"),
                    ("Content-Type", "application/x-www-form-urlencoded"),
                ],
            ),
            (
                "Text POST blocked",
                415,
                "POST",
                &[("Host", "127.0.0.1:59012"), ("Content-Type", "text/plain")],
            ),
            (
                "No content-type POST blocked",
                415,
                "POST",
                &[("Host", "127.0.0.1:59012")],
            ),
        ];
        for (name, expected, method, headers) in table {
            let got = validate(method, &request(method, headers))
                .err()
                .map(|(status, _)| status);
            assert_eq!(got, (expected != 200).then_some(expected), "{name}");
        }
        // Beyond the legacy table.
        for (host, ok) in [
            ("LOCALHOST:59012", true),
            ("[::1]:59012", true),
            ("[::1]", true),
            ("127.0.0.1", true),
            ("localhost:", false),
            ("127.0.0.1:59012/", false),
            ("127.0.0.1:59012@evil.example", false),
            ("user@127.0.0.1:59012", false),
            ("::1", false),
            ("localhost:99999x", false),
            ("127.0.0.1:59012?", false),
        ] {
            assert_eq!(loopback_authority(host), ok, "Host {host}");
        }
        for (origin, ok) in [
            ("HTTP://LOCALHOST:59011", true),
            ("http://[::1]:59011/", true),
            ("https://127.0.0.1:59011", false),
            ("http://127.0.0.1:59011/path", false),
            ("http://127.0.0.1:59011?x=1", false),
            ("http://user@127.0.0.1:59011", false),
            ("http://evil.example", false),
            ("", false),
        ] {
            assert_eq!(loopback_origin(origin), ok, "Origin {origin}");
        }
        let same_site = request(
            "GET",
            &[("host", "127.0.0.1:59012"), ("sec-fetch-site", "SAME-SITE")],
        );
        assert_eq!(validate("GET", &same_site).err().map(|(s, _)| s), Some(403));
        let same_site_local = request(
            "GET",
            &[
                ("host", "127.0.0.1:59012"),
                ("sec-fetch-site", "same-site"),
                ("origin", "http://127.0.0.1:59011"),
            ],
        );
        assert!(validate("GET", &same_site_local).is_ok());
        let none = request(
            "GET",
            &[("host", "127.0.0.1:59012"), ("sec-fetch-site", "none")],
        );
        assert!(validate("GET", &none).is_ok());
    }

    #[test]
    fn status_menu_replies_and_refusals() {
        let mods = AtomicBool::new(true);
        let get = |method: &str, path: &str| {
            route(method, path, b"", &mods)
                .ok()
                .map(|(s, v)| (s, v.to_string()))
        };
        assert_eq!(
            get("GET", "/v1/status"),
            Some((
                200,
                json!({ "ok": true, "testMode": false, "obsEnabled": false,
            "obs": obs_status() })
                .to_string()
            ))
        );
        let (status, watcher) = route("GET", "/v1/game-watcher/status", b"", &mods).unwrap();
        assert_eq!(status, 200);
        assert_eq!(watcher["matchedGames"], json!([]));
        assert_eq!(watcher["knownExecutableNames"], 0);
        assert_eq!(
            get("GET", "/v1/gpu/graphics/status"),
            Some((200, r#"{"pid":0,"ready":false,"running":false}"#.to_owned()))
        );
        assert_eq!(
            get("POST", "/v1/gpu/graphics/open").map(|(s, _)| s),
            Some(503)
        );
        assert_eq!(
            get("POST", "/v1/gpu/graphics/ready").map(|(s, _)| s),
            Some(409)
        );
        assert_eq!(get("GET", "/v1/unknown").map(|(s, _)| s), Some(404));
        assert_eq!(
            get("POST", "/v1/capture/screenshot").map(|(s, _)| s),
            Some(404),
            "capture stays out of scope"
        );
        assert_eq!(
            route("GET", "/v1/obs/status", b"", &mods).unwrap().1["body"],
            obs_status()
        );
        assert_eq!(
            route("POST", "/v1/obs/test", b"{}", &mods).unwrap().1["statusCode"],
            503
        );

        let dispatch = |method: &str, path: &str, body: &str| {
            let body = format!(r#"{{"method":"{method}","path":"{path}","body":{body}}}"#);
            route("POST", "/v1/dispatch", body.as_bytes(), &mods).unwrap()
        };
        let (status, reply) = dispatch("GET", "/NvCamera/v.1.0/Compatible", "null");
        assert_eq!(
            (
                status,
                reply["handled"].clone(),
                reply["statusCode"].clone(),
                reply["body"].clone()
            ),
            (200, json!(true), json!(200), json!({ "compatible": true }))
        );
        let (_, reply) = dispatch("POST", "/NvCamera/v.1.0/GetAvailable", "{}");
        assert_eq!(
            reply["body"],
            json!({ "available": true, "supported": true })
        );
        assert_eq!(reply["events"][0]["name"], "/NvCamera/v.1.0/Notifications");
        assert_eq!(
            reply["events"][0]["data"]["features"],
            json!(["sdk", "mods", "allowOffline"])
        );
        let (_, reply) = dispatch("GET", "/NvCamera/v.1.0/GetNvCameraConfig", "null");
        assert_eq!(
            reply["body"],
            json!({ "enabled": true }),
            "mods default to on"
        );
        let (status, reply) = dispatch("POST", "/NvCamera/v.1.0/EnableMods", r#"{"enable":false}"#);
        assert_eq!(
            (status, reply["body"].clone()),
            (200, json!({ "success": true, "enabled": false }))
        );
        assert!(!mods.load(Ordering::Relaxed));
        let (_, reply) = dispatch("POST", "/NvCamera/v.1.0/EnableMods", r#"{"enabled":"yes"}"#);
        assert_eq!(
            (
                reply["statusCode"].clone(),
                reply["body"]["codeText"].clone()
            ),
            (json!(400), json!("ET_INVALID_DATA"))
        );
        assert_eq!(
            dispatch("GET", "/ShadowPlay/v.1.0/Screenshot/Support", "null").1["body"],
            json!({ "support": true })
        );
        assert_eq!(
            dispatch("GET", "/NvCamera/v.1.0/GetNvCameraConfig", "null").1["body"],
            json!({ "enabled": false })
        );
        for (method, path) in [
            ("POST", "/ShadowPlay/v.1.0/Record/Enable"),
            ("GET", "/Duluka/v.1.0/State"),
            ("GET", "/NvCamera/v.1.0/Other"),
            ("PUT", "/NvCamera/v.1.0/Compatible"),
        ] {
            assert_eq!(
                dispatch(method, path, "null").1,
                json!({ "handled": false }),
                "{method} {path}"
            );
        }
        // A dispatch without body parts is a question about "" and is left alone.
        assert_eq!(
            route("POST", "/v1/dispatch", b"", &mods).unwrap().1,
            json!({ "handled": false })
        );
        assert!(route("POST", "/v1/dispatch", b"{", &mods).is_err());
    }

    #[test]
    fn obs_routes_and_top_level_status_expose_runtime_state() {
        let mods = AtomicBool::new(true);
        let publish: EventPublisher = Arc::new(|_| Ok(()));
        let log: Log = Arc::new(|_| {});
        let obs = test_obs_runtime();
        let status = route_live("GET", "/v1/obs/status", b"", &mods, &publish, &log, &obs).unwrap();
        assert_eq!(status.0, 200);
        assert_eq!(status.1["handled"], true);
        assert_eq!(status.1["statusCode"], 200);
        assert_eq!(status.1["body"]["enabled"], false);
        assert_eq!(status.1["body"]["recordingKnown"], false);

        let app_status = route_live("GET", "/v1/status", b"", &mods, &publish, &log, &obs).unwrap();
        assert_eq!(app_status.1["obsEnabled"], false);
        assert_eq!(app_status.1["obs"]["connected"], false);
        assert_eq!(app_status.1["obs"]["recordingKnown"], false);

        let test = route_live("POST", "/v1/obs/test", b"{}", &mods, &publish, &log, &obs).unwrap();
        assert_eq!(test.0, 200);
        assert_eq!(test.1["handled"], true);
        assert_eq!(test.1["statusCode"], 503);
        assert_eq!(test.1["body"]["ok"], false);
    }

    #[test]
    fn gpu_manager_mutation_routes_use_the_manager_handlers() {
        let mods = AtomicBool::new(true);
        let publish: EventPublisher = Arc::new(|_| Ok(()));
        let log: Log = Arc::new(|_| {});
        let obs = test_obs_runtime();
        let apply = route_live(
            "POST",
            "/v1/gpu/preference/apply",
            b"{}",
            &mods,
            &publish,
            &log,
            &obs,
        )
        .unwrap();
        assert_eq!(apply.0, 400);
        assert!(apply.1["error"].as_str().unwrap().contains("required"));
        let restore = route_live(
            "POST",
            "/v1/gpu/backups/restore",
            br#"{"valueName":"x"}"#,
            &mods,
            &publish,
            &log,
            &obs,
        )
        .unwrap();
        assert_eq!(restore.0, 400);
        let runtime = route_live(
            "POST",
            "/v1/gpu/runtime/check",
            br#"{"exePath":"relative.exe"}"#,
            &mods,
            &publish,
            &log,
            &obs,
        )
        .unwrap();
        assert_eq!(runtime.0, 400);
        assert!(runtime.1["error"].as_str().unwrap().contains("absolute"));
    }

    // A connected pair: the request is already on the wire when the reader starts.
    // `close` drops the client first, as a caller that gives up would.
    fn receive(raw: &[u8], close: bool) -> Result<Option<Request>, &'static str> {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let mut client = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let (mut server, _) = listener.accept().unwrap();
        client.write_all(raw).unwrap();
        if close {
            drop(client);
        }
        read_request(&mut server)
    }

    #[test]
    fn request_reader_keeps_the_legacy_limits() {
        let read = |raw| receive(raw, false);
        let request = read(
            b"GET /v1/status?x=1#f HTTP/1.1\r\nHost: 127.0.0.1:59012\r\nwithout-colon\r\n\r\n",
        )
        .unwrap()
        .unwrap();
        assert_eq!(
            (request.method.as_str(), request.path.as_str()),
            ("GET", "/v1/status"),
            "the query never reaches a route"
        );
        assert_eq!(
            request.header("host"),
            Some("127.0.0.1:59012"),
            "names are matched without case"
        );
        let request = read(
            b"POST /v1/dispatch\r\nHost: 127.0.0.1\r\nContent-Length: 10\r\n\r\n0123456789EXTRA",
        )
        .unwrap()
        .unwrap();
        assert_eq!(
            request.body, b"0123456789",
            "bytes beyond Content-Length are ignored"
        );
        assert_eq!(
            read(b"GET / HTTP/1.1\r\nHost: a\r\nhOsT: b\r\n\r\n").unwrap_err(),
            "Duplicate HTTP request header"
        );
        assert_eq!(
            read(b"POST / HTTP/1.1\r\nHost: a\r\nContent-Length: 262145\r\n\r\n").unwrap_err(),
            "Invalid or oversized Content-Length"
        );
        assert_eq!(
            read(b"POST / HTTP/1.1\r\nHost: a\r\nContent-Length: -1\r\n\r\n").unwrap_err(),
            "Invalid or oversized Content-Length"
        );
        assert_eq!(
            read(b"POST / HTTP/1.1\r\nHost: a\r\nTransfer-Encoding: chunked\r\n\r\n").unwrap_err(),
            "Chunked requests are not supported by the control API"
        );
        assert_eq!(
            receive(
                b"POST / HTTP/1.1\r\nHost: a\r\nContent-Length: 5\r\n\r\nabc",
                true
            )
            .unwrap_err(),
            "Client closed before sending the request body"
        );
        let mut big = b"GET / HTTP/1.1\r\n".to_vec();
        big.extend(std::iter::repeat(b'x').take(MAX_HEADERS + 8));
        assert_eq!(
            read(&big).unwrap_err(),
            "HTTP headers exceed the allowed size"
        );
        assert!(
            matches!(receive(b"", true), Ok(None)),
            "closed before sending anything"
        );
        assert_eq!(
            receive(b"GET", true).unwrap_err(),
            "Client closed before sending HTTP headers"
        );
        assert_eq!(
            read(b"no-slash HTTP/1.1\r\nHost: a\r\n\r\n").unwrap_err(),
            "Invalid HTTP request line"
        );
        assert_eq!(
            read(b"GET /\xff HTTP/1.1\r\nHost: a\r\n\r\n").unwrap_err(),
            "Invalid HTTP request line"
        );
    }

    fn round_trip(addr: SocketAddr, raw: &[u8]) -> String {
        let mut stream = TcpStream::connect(addr).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        stream.write_all(raw).unwrap();
        stream.shutdown(std::net::Shutdown::Write).unwrap();
        let mut text = String::new();
        stream.read_to_string(&mut text).unwrap();
        text
    }
    // The status line and headers, then the body, both owned.
    fn head(text: String) -> (String, String) {
        let (head, body) = text.split_once("\r\n\r\n").unwrap();
        (head.to_owned(), body.to_owned())
    }

    #[test]
    fn adapter_http_accepts_delayed_headers_on_nonblocking_listener() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let mut client = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        wait_for_request(&listener);
        let (mut server, _) = listener.accept().unwrap();
        configure_request_stream(&server).unwrap();
        let writer = thread::spawn(move || {
            thread::sleep(Duration::from_millis(50));
            client.write_all(b"GET /v1/adapter/eligibility HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n").unwrap();
        });
        let request = read_request(&mut server).unwrap().unwrap();
        writer.join().unwrap();
        assert_eq!(request.path, "/v1/adapter/eligibility");
        assert!(validate(&request.method, &request).is_ok());
    }

    #[test]
    fn ontology_listener_answers_real_requests() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let dir=std::env::temp_dir().join(format!("next-ontology-http-{}",std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let api = ControlApi::start(listener, Arc::new(|_|{}),
            Arc::new(|_| Ok(())),dir.join("obs-test.json")).unwrap();
        let (headers,body)=head(round_trip(addr,b"GET /v1/ontology/status HTTP/1.1\r\nHost: 127.0.0.1:59012\r\n\r\n"));
        assert!(headers.starts_with("HTTP/1.1 200"));assert_eq!(body.parse::<Value>().unwrap()["gameCount"],23);
        let payload=r#"{"executableName":"dwrg.exe"}"#;
        let request=format!("POST /v1/ontology/resolve HTTP/1.1\r\nHost: 127.0.0.1:59012\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}",payload.len(),payload);
        let (headers,body)=head(round_trip(addr,request.as_bytes()));
        assert!(headers.starts_with("HTTP/1.1 200"));let matched=body.parse::<Value>().unwrap();assert_eq!(matched["gameId"],"netease.identity-v");assert_eq!(matched["attachmentAuthorized"],false);
        let (headers,_)=head(round_trip(addr,b"GET /v1/ontology/status HTTP/1.1\r\nHost: example.com\r\n\r\n"));
        assert!(headers.starts_with("HTTP/1.1 403"));
        drop(api);
    }

    #[test]
    #[ignore = "run separately with fresh test-only cache and no concurrent catalog tests"]
    fn ontology_http_update_commit_and_dedup() {
        use sha2::{Digest,Sha256};
        let listener=TcpListener::bind("127.0.0.1:0").unwrap();
        let addr=listener.local_addr().unwrap();
        let root=std::env::temp_dir().join(format!("next-ontology-update-http-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir(&root).unwrap();
        let events=Arc::new(std::sync::Mutex::new(Vec::<Value>::new()));let published=events.clone();
        let api=ControlApi::start(listener,Arc::new(|_|{}),Arc::new(move |e|{published.lock().unwrap().push(e);Ok(())}),root.join("obs-test.json")).unwrap();
        let mut doc:Value=serde_json::from_slice(include_bytes!("../../Resources/ApplicationOntology/application-ontology-catalog.json")).unwrap();
        // The adapter must use the same live catalog as discovery. Exercise
        // the real HTTP dispatcher and invalidate an outstanding grant on refresh.
        let review = || {
            let (h, b) = head(round_trip(addr, b"GET /v1/adapter/eligibility HTTP/1.1\r\nHost: 127.0.0.1:59012\r\n\r\n"));
            assert!(h.starts_with("HTTP/1.1 200"));
            b.parse::<Value>().unwrap()
        };
        let before = review();
        assert_eq!(before["catalogVersion"], "1.2.10");
        let mut claim = json!({"executableName":before["executableName"],"sha256":before["pinnedHashes"][0],
            "catalogVersion":before["catalogVersion"],"sizeBytes":before["pinnedSizeBytes"]});
        let grant = adapter::route("POST","/v1/adapter/session/begin",claim.to_string().as_bytes()).unwrap().1;
        assert_eq!(grant["authorized"], true);
        claim["capability"] = grant["capability"].clone();
        doc["catalogVersion"]=json!("1.2.11");let catalog=doc.to_string();
        let manifest=json!({"component":"ApplicationOntology","artifactType":"catalog-json","catalogVersion":"1.2.11",
            "sizeBytes":catalog.len(),"gameCount":doc["entries"].as_array().unwrap().len(),
            "sha256":format!("{:x}",Sha256::digest(catalog.as_bytes())),
            "downloadUrl":"https://nv-ontology.pages.dev/api/v1/catalog/download/1.2.11","signatureAvailable":false});
        let body=json!({"catalog":catalog,"manifest":manifest}).to_string();
        let post=|body:&str| {let request=format!("POST /v1/ontology/cache/update HTTP/1.1\r\nHost: 127.0.0.1:59012\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}",body.len(),body);head(round_trip(addr,request.as_bytes()))};
        let (h,b)=post(&body);assert!(h.starts_with("HTTP/1.1 200"),"{h} {b}");assert_eq!(b.parse::<Value>().unwrap()["applied"],true);
        let (_,b)=post(&body);assert_eq!(b.parse::<Value>().unwrap()["applied"],false);
        let (h,_)=post("{}");assert!(h.starts_with("HTTP/1.1 400"));
        let (_,b)=head(round_trip(addr,b"GET /v1/ontology/status HTTP/1.1\r\nHost: 127.0.0.1:59012\r\n\r\n"));
        assert_eq!(b.parse::<Value>().unwrap()["catalogVersion"],"1.2.11");
        assert_eq!(events.lock().unwrap().iter().flat_map(|x|x["events"].as_array().into_iter().flatten()).filter(|e|e["name"]=="/Duluka/v1/OntologyCatalogUpdated").count(),1);
        assert!(root.join("NEXT-ApplicationOntology.cache.json").is_file());
        assert_eq!(review()["catalogVersion"], "1.2.11");
        let consumed = adapter::route("POST","/v1/adapter/session/consume",claim.to_string().as_bytes()).unwrap().1;
        assert_eq!(consumed["consumed"], false);
        drop(api);
    }
    #[test]
    fn listener_answers_real_requests() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let api = ControlApi::start(
            listener,
            Arc::new(|message| panic!("logged: {message}")),
            Arc::new(|_| Ok(())),
            std::env::temp_dir().join("spn-obs-api-test.json"),
        )
        .unwrap();
        let (head_, body) = head(round_trip(
            addr,
            b"GET /v1/status HTTP/1.1\r\nHost: 127.0.0.1:59012\r\n\r\n",
        ));
        assert!(head_.starts_with("HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nContent-Length: "), "{head_}");
        assert!(head_.ends_with("\r\nConnection: close"), "{head_}");
        assert_eq!(body.parse::<Value>().unwrap()["testMode"], false);
        let (head_, body) = head(round_trip(addr, b"GET /v1/status HTTP/1.1\r\n\r\n"));
        assert!(head_.starts_with("HTTP/1.1 403 Forbidden\r\n"));
        assert!(body.contains("loopback Host"));
        let (head_, _) = head(round_trip(addr, b"POST /v1/dispatch HTTP/1.1\r\nHost: 127.0.0.1:59012\r\nContent-Type: text/plain\r\n\r\n"));
        assert!(head_.starts_with("HTTP/1.1 415 Unsupported Media Type\r\n"));
        // A JSON POST as the Node service sends it: headers, then the body.
        let post = |host: &str, body: &str| {
            format!(
                "POST /v1/dispatch HTTP/1.1\r\nHost: {host}\r\nContent-Type: application/json\r\n\
            Content-Length: {}\r\n\r\n{body}",
                body.len()
            )
            .into_bytes()
        };
        let (head_, body) = head(round_trip(
            addr,
            &post(
                "localhost:59012",
                r#"{"method":"GET","path":"/NvCamera/v.1.0/Compatible"}"#,
            ),
        ));
        assert!(head_.starts_with("HTTP/1.1 200 OK\r\n"));
        assert_eq!(body.parse::<Value>().unwrap()["body"]["compatible"], true);
        let (head_, body) = head(round_trip(addr, &post("127.0.0.1:59012", "{")));
        assert!(head_.starts_with("HTTP/1.1 400 Bad Request\r\n"));
        assert_eq!(body.parse::<Value>().unwrap()["error"], "invalid JSON");
        let (head_, _) = head(round_trip(addr, b"garbage\r\n\r\n"));
        assert!(head_.starts_with("HTTP/1.1 400 Bad Request\r\n"));
        let (head_, _) = head(round_trip(
            addr,
            b"GET /nope HTTP/1.1\r\nHost: 127.0.0.1:59012\r\n\r\n",
        ));
        assert!(head_.starts_with("HTTP/1.1 404 Not Found\r\n"));
        // A connection that sends nothing only occupies its own thread; the others keep answering.
        let hold = TcpStream::connect(addr).unwrap();
        let (head_, _) = head(round_trip(
            addr,
            b"GET /v1/status HTTP/1.1\r\nHost: 127.0.0.1:59012\r\n\r\n",
        ));
        assert!(head_.starts_with("HTTP/1.1 200 OK\r\n"));
        drop(hold);
        drop(api);
        let result = TcpStream::connect_timeout(&addr, Duration::from_secs(2));
        assert!(result.is_err(), "the port is released with the API");
    }

    #[test]
    fn overlay_event_publisher_posts_only_to_the_backend_event_lane() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let expected =
            json!({"events":[{"name":"/Duluka/v1/GpuRuntimeState","data":{"eventId":"test"}}]});
        let expected_for_server = expected.clone();
        let server = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let request = read_request(&mut stream).unwrap().unwrap();
            assert_eq!(request.method, "POST");
            assert_eq!(request.path, "/Backend/v.1.0/ContainerEvents");
            assert_eq!(request.header("host"), Some("127.0.0.1:59015"));
            assert_eq!(
                serde_json::from_slice::<Value>(&request.body).unwrap(),
                expected_for_server
            );
            stream
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
                .unwrap();
        });
        post_overlay_events(address, expected).unwrap();
        server.join().unwrap();
    }

    #[test]
    fn overlay_event_publisher_reports_non_success_responses() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let server = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let _ = read_request(&mut stream).unwrap().unwrap();
            stream.write_all(b"HTTP/1.1 503 Service Unavailable\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").unwrap();
        });
        let result = post_overlay_events(address, json!({"events":[]}));
        server.join().unwrap();
        assert_eq!(
            result.unwrap_err().to_string(),
            "NEXT Backend returned HTTP 503"
        );
    }
}

