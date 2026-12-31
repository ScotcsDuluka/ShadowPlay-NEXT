//! `NEXT WBHelper.exe`: keeps the Node service of its own folder (`NvNode.exe
//! index.js`, loopback 59011) running. The contract of the managed host it
//! replaces: log -> config (environment > config.json > defaults) -> index.js
//! check -> node runtime -> duplicate guard (one host per folder) -> port guard
//! (a healthy backend means nothing to do; a foreign holder is refused) ->
//! start the backend owned by a kill-on-close job -> health proof -> supervise
//! until the backend exits or this host is stopped. The backend takes no
//! arguments, so incoming ones are ignored.
//! Exit codes: 0 ran and stopped cleanly, duplicate instance, backend already
//! healthy, backend exit 0; 1 port held by something that is not a healthy
//! backend; 2 node runtime not found; 3 index.js missing; 4 backend could not
//! start or exited before the health proof; N the backend's own exit code
//! (the boot window without a proof is only logged: the child is kept and
//! supervised).
use super::{
    host::{http_ready, wide, Job},
    paths::{log_folder, reject_link},
};
use serde_json::Value;
use std::{
    env,
    ffi::c_void,
    fs::{self, File, OpenOptions},
    io::{self, BufRead, BufReader, Read, Write},
    net::{SocketAddr, TcpStream, ToSocketAddrs},
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    ptr,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    thread,
    time::{Duration, Instant},
};

pub(crate) const EXIT_PORT_FOREIGN: i32 = 1;
pub(crate) const EXIT_NO_NODE: i32 = 2;
pub(crate) const EXIT_NO_ENTRY: i32 = 3;
pub(crate) const EXIT_BACKEND_FAILED: i32 = 4;
const HEALTH_PATH: &str = "/Backend/v.1.0/health";
const LIVENESS_PATHS: [&str; 2] = ["/Backend/v.1.0/health", "/health"];
const PROOF_WINDOW: Duration = Duration::from_secs(60);
const KILL_WINDOW: Duration = Duration::from_secs(5);
const PROBE_BUDGET: Duration = Duration::from_millis(300);
const HEALTH_BUDGET: Duration = Duration::from_secs(2);
const LOG_NAME: &str = "NEXT WBHelper.log";
const LOG_LIMIT: u64 = 16 * 1024 * 1024;
const LOG_KEEP: usize = 3;
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[link(name = "kernel32")]
extern "system" {
    fn CreateMutexW(attr: *const c_void, owner: i32, name: *const u16) -> isize;
    fn GetLastError() -> u32;
    fn CloseHandle(handle: isize) -> i32;
    fn GetLocalTime(time: *mut TimeParts);
    fn AllocConsole() -> i32;
    fn SetConsoleCtrlHandler(
        handler: Option<unsafe extern "system" fn(u32) -> i32>,
        add: i32,
    ) -> i32;
}
#[repr(C)]
struct TimeParts {
    year: u16,
    month: u16,
    day_of_week: u16,
    day: u16,
    hour: u16,
    minute: u16,
    second: u16,
    milliseconds: u16,
}

static STOP: AtomicBool = AtomicBool::new(false);
unsafe extern "system" fn console_control(_control_type: u32) -> i32 {
    STOP.store(true, Ordering::SeqCst);
    1 // handled: the host stops the backend itself
}

// The log of the host and of everything the backend prints, under the user's
// local data. It is rotated when it reaches the limit; older parts are kept.
pub(crate) struct HostLog {
    // None when no log file could be opened: the host still runs, silently.
    file: Mutex<Option<LogFile>>,
    // Only with "showConsole": true in config.json, for debugging.
    console: Mutex<Option<File>>,
}
struct LogFile {
    file: File,
    path: PathBuf,
    stem: String,
    written: u64,
    limit: u64,
}
impl HostLog {
    fn open(path: &Path, limit: u64) -> io::Result<Self> {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        reject_link(path)?;
        let file = OpenOptions::new().create(true).append(true).open(path)?;
        let written = file.metadata().map(|m| m.len()).unwrap_or(0);
        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("NEXT WBHelper")
            .to_owned();
        Ok(Self {
            file: Mutex::new(Some(LogFile {
                file,
                path: path.to_path_buf(),
                stem,
                written,
                limit,
            })),
            console: Mutex::new(None),
        })
    }
    fn nowhere() -> Self {
        Self {
            file: Mutex::new(None),
            console: Mutex::new(None),
        }
    }
    fn raw(&self, text: &str) {
        {
            let mut guard = self.file.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(log) = guard.as_mut() {
                if log.written >= log.limit {
                    log.rotate();
                }
                let _ = log.file.write_all(text.as_bytes());
                log.written += text.len() as u64;
            }
        }
        let mut console = self.console.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(out) = console.as_mut() {
            let _ = out.write_all(text.as_bytes());
        }
    }
    fn line(&self, level: &str, message: &str) {
        self.raw(&format!("[{}] [{}] {}\r\n", local_time(), level, message));
    }
    fn error(&self, message: &str) {
        self.line("ERROR", message);
    }
    fn warn(&self, message: &str) {
        self.line("WARN", message);
    }
    fn open_console(&self) {
        if unsafe { AllocConsole() } != 0 {
            let mut console = self.console.lock().unwrap_or_else(|e| e.into_inner());
            *console = OpenOptions::new().write(true).open("CONOUT$").ok();
        }
    }
}
impl LogFile {
    fn sibling(&self, index: usize) -> PathBuf {
        self.path
            .with_file_name(format!("{}.{index}.log", self.stem))
    }
    fn rotate(&mut self) {
        for index in (1..LOG_KEEP).rev() {
            let _ = fs::remove_file(self.sibling(index + 1));
            let _ = fs::rename(self.sibling(index), self.sibling(index + 1));
        }
        let _ = fs::rename(&self.path, self.sibling(1));
        if let Ok(file) = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)
        {
            self.file = file;
            self.written = 0;
        }
    }
}
fn local_time() -> String {
    let mut time: TimeParts = unsafe { std::mem::zeroed() };
    unsafe { GetLocalTime(&mut time) };
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
        time.year, time.month, time.day, time.hour, time.minute, time.second
    )
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct HostConfig {
    pub port: u16,
    pub host: String,
    pub show_console: bool,
}

pub(crate) struct Options<'a> {
    // The folder that holds index.js, config.json and (normally) NvNode.exe.
    pub base: PathBuf,
    // Test and tool stand-ins for the environment; None reads the process environment.
    pub node: Option<PathBuf>,
    pub env_port: Option<String>,
    pub env_host: Option<String>,
    pub stop: &'a AtomicBool,
}

impl HostConfig {
    // Defaults < config.json (`port`, `host`, `showConsole`) < environment
    // (NVSP_PORT, NVSP_HOST); an unreadable file leaves the defaults.
    fn from_parts(
        config_json: Option<&str>,
        env_port: Option<&str>,
        env_host: Option<&str>,
        warnings: &mut Vec<String>,
    ) -> Self {
        let mut config = Self {
            port: 59011,
            host: "127.0.0.1".to_owned(),
            show_console: false,
        };
        if let Some(text) = config_json {
            match text.parse::<Value>() {
                Ok(Value::Object(map)) => {
                    let port = match map.get("port") {
                        Some(Value::Number(number)) => number.as_u64(),
                        Some(Value::String(text)) => text.parse::<u64>().ok(),
                        _ => None,
                    };
                    if let Some(port) = port.filter(|port| (1..=65535).contains(port)) {
                        config.port = port as u16;
                    }
                    if let Some(host) = map
                        .get("host")
                        .and_then(Value::as_str)
                        .map(str::trim)
                        .filter(|host| !host.is_empty())
                    {
                        config.host = host.to_owned();
                    }
                    let shown = |value: &Value| {
                        matches!(value, Value::Bool(true))
                            || value
                                .as_str()
                                .is_some_and(|text| text.eq_ignore_ascii_case("true"))
                    };
                    config.show_console = map.get("showConsole").is_some_and(shown);
                }
                Ok(_) | Err(_) => {
                    warnings.push("config.json unreadable - defaults only".to_owned())
                }
            }
        }
        if let Some(text) = env_port.map(str::trim).filter(|text| !text.is_empty()) {
            match text.parse::<u16>().ok().filter(|port| *port > 0) {
                Some(port) => config.port = port,
                None => warnings.push(format!(
                    "NVSP_PORT='{text}' is not a valid port - keeping {}",
                    config.port
                )),
            }
        }
        if let Some(host) = env_host.map(str::trim).filter(|host| !host.is_empty()) {
            config.host = host.to_owned();
        }
        config
    }
    fn load(base: &Path, options: &Options) -> (Self, Vec<String>) {
        let config_json = fs::read_to_string(base.join("config.json")).ok();
        let env_port = options
            .env_port
            .clone()
            .or_else(|| env::var("NVSP_PORT").ok());
        let env_host = options
            .env_host
            .clone()
            .or_else(|| env::var("NVSP_HOST").ok());
        let mut warnings = Vec::new();
        let config = Self::from_parts(
            config_json.as_deref(),
            env_port.as_deref(),
            env_host.as_deref(),
            &mut warnings,
        );
        (config, warnings)
    }
}

// NVBACKEND_NODE_EXE > NvNode.exe beside the entry > node.exe beside the entry
// > PATH > the usual Node.js install folders.
fn resolve_node(base: &Path, override_: Option<PathBuf>, log: &HostLog) -> Option<PathBuf> {
    let override_ = override_.or_else(|| {
        env::var_os("NVBACKEND_NODE_EXE")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
    });
    if let Some(path) = override_ {
        if path.is_file() {
            log.line(
                "INFO",
                &format!(
                    "node runtime: NVBACKEND_NODE_EXE override -> {}",
                    path.display()
                ),
            );
            return Some(path);
        }
        log.error(&format!(
            "NVBACKEND_NODE_EXE='{}' does not exist",
            path.display()
        ));
        return None;
    }
    let mut candidates = vec![
        (base.join("NvNode.exe"), "portable slot (NvNode)"),
        (base.join("node.exe"), "portable slot"),
    ];
    if let Some(path) = env::var_os("PATH") {
        for dir in env::split_paths(&path).filter(|dir| !dir.as_os_str().is_empty()) {
            candidates.push((dir.join("node.exe"), "PATH"));
        }
    }
    let known = [
        env::var_os("ProgramFiles").map(PathBuf::from),
        env::var_os("LOCALAPPDATA").map(|dir| PathBuf::from(dir).join("Programs")),
    ];
    for dir in known.into_iter().flatten() {
        candidates.push((
            dir.join("nodejs").join("node.exe"),
            "known install location",
        ));
    }
    for (path, source) in candidates {
        if path.is_file() {
            log.line(
                "INFO",
                &format!("node runtime: {source} -> {}", path.display()),
            );
            return Some(path);
        }
    }
    log.error("node.exe not found (searched: NVBACKEND_NODE_EXE, the folder of this host, PATH, %ProgramFiles%\\nodejs, %LocalAppData%\\Programs\\nodejs)");
    None
}

// Stable FNV-1a of the lowercase folder; a mutex name can only hold word
// characters, so the folder is hashed, not embedded.
fn dir_hash(path: &Path) -> String {
    let mut hash: u32 = 2166136261;
    for byte in path.to_string_lossy().to_lowercase().as_bytes() {
        hash = (hash ^ u32::from(*byte)).wrapping_mul(16777619);
    }
    format!("{hash:08x}")
}

struct NameHandle(isize);
impl Drop for NameHandle {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.0);
        }
    }
}
// (the handle that keeps the name, true when another owner already has it)
fn named_mutex(name: &str) -> io::Result<(NameHandle, bool)> {
    let handle = unsafe { CreateMutexW(ptr::null(), 0, wide(name).as_ptr()) };
    if handle == 0 {
        return Err(io::Error::last_os_error());
    }
    let owner = NameHandle(handle);
    Ok((owner, unsafe { GetLastError() } == 183)) // ERROR_ALREADY_EXISTS
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum BackendState {
    Free,
    Healthy,
    Foreign,
}

fn backend_address(host: &str, port: u16) -> Option<SocketAddr> {
    (host, port).to_socket_addrs().ok()?.next()
}
// Connect first: nobody listening is "free". A listener is the backend when it
// answers a liveness path, anything else is a foreign holder.
fn probe(host: &str, port: u16) -> BackendState {
    let Some(address) = backend_address(host, port) else {
        return BackendState::Free;
    };
    if TcpStream::connect_timeout(&address, PROBE_BUDGET).is_err() {
        return BackendState::Free;
    }
    let alive = LIVENESS_PATHS
        .iter()
        .any(|path| http_ready(address, path, HEALTH_BUDGET) == Some(true));
    if alive {
        BackendState::Healthy
    } else {
        BackendState::Foreign
    }
}

fn start_backend(
    node: &Path,
    entry: &Path,
    base: &Path,
    log: &Arc<HostLog>,
) -> io::Result<(Child, Vec<thread::JoinHandle<()>>)> {
    // Node runs hidden; its output is piped into the log.
    let mut child = Command::new(node)
        .arg(entry)
        .current_dir(base)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()?;
    let mut pumps = Vec::new();
    for (pipe, level) in [
        (
            child
                .stdout
                .take()
                .map(|pipe| Box::new(pipe) as Box<dyn Read + Send>),
            "NODE",
        ),
        (
            child
                .stderr
                .take()
                .map(|pipe| Box::new(pipe) as Box<dyn Read + Send>),
            "NODE!",
        ),
    ] {
        let Some(pipe) = pipe else { continue };
        let log = log.clone();
        let pump = thread::Builder::new()
            .name("spn-wbhelper-pump".into())
            .spawn(move || {
                let mut reader = BufReader::new(pipe);
                let mut line = Vec::new();
                while reader.read_until(b'\n', &mut line).unwrap_or(0) > 0 {
                    log.line(
                        level,
                        String::from_utf8_lossy(&line).trim_end_matches(['\r', '\n']),
                    );
                    line.clear();
                }
            });
        if let Ok(pump) = pump {
            pumps.push(pump);
        }
    }
    Ok((child, pumps))
}

fn exit_code(child: &mut Child) -> Option<i32> {
    child
        .try_wait()
        .ok()
        .flatten()
        .and_then(|status| status.code())
}

// Ends the whole job (the backend and anything it started) and waits for the
// backend to be gone. True when it is.
fn stop_backend(job: &Job, child: &mut Child, log: &HostLog) -> bool {
    log.line(
        "INFO",
        &format!(
            "shutdown signal - stopping backend (node pid {})",
            child.id()
        ),
    );
    job.terminate();
    let deadline = Instant::now() + KILL_WINDOW;
    loop {
        match child.try_wait() {
            Ok(Some(_)) | Err(_) => break true,
            Ok(None) if Instant::now() < deadline => thread::sleep(Duration::from_millis(50)),
            Ok(None) => break false,
        }
    }
}

pub(crate) fn run_in(options: &Options, log: &Arc<HostLog>) -> i32 {
    let base = &options.base;
    let entry = base.join("index.js");
    if !entry.is_file() {
        log.error(&format!(
            "index.js not found at {} - the Node service folder is incomplete",
            entry.display()
        ));
        return EXIT_NO_ENTRY;
    }
    let (config, warnings) = HostConfig::load(base, options);
    for warning in warnings {
        log.warn(&warning);
    }
    if config.show_console {
        log.open_console();
    }
    log.line(
        "INFO",
        &format!(
            "config: port={} bind={} health={HEALTH_PATH}",
            config.port, config.host
        ),
    );
    let Some(node) = resolve_node(base, options.node.clone(), log) else {
        return EXIT_NO_NODE;
    };

    // Duplicate guard: one host per Node service folder.
    let mutex_name = format!(r"Local\Duluka.ShadowPlay.Next.WBHelper.{}", dir_hash(base));
    let _owner = match named_mutex(&mutex_name) {
        Ok((owner, false)) => Some(owner),
        Ok((_, true)) => {
            log.line("INFO", &format!("duplicate guard: another host from this folder is already running ({mutex_name}) - nothing to do"));
            return 0;
        }
        Err(e) => {
            log.warn(&format!(
                "duplicate guard unavailable ({e}) - continuing without it"
            ));
            None
        }
    };
    // Port guard: never spawn into a port that cannot be bound.
    let base_url = format!("http://{}:{}", config.host, config.port);
    match probe(&config.host, config.port) {
        BackendState::Healthy => {
            log.line("INFO", &format!("backend already healthy at {base_url}{HEALTH_PATH} - nothing to do (idempotent)"));
            return 0;
        }
        BackendState::Foreign => {
            log.error(&format!("port {} on {} is held by a process that does not answer the liveness paths - refusing to spawn a backend that cannot bind",
                config.port, config.host));
            return EXIT_PORT_FOREIGN;
        }
        BackendState::Free => {}
    }

    let job = match Job::kill_on_close() {
        Ok(job) => job,
        Err(e) => {
            log.error(&format!("kill-on-close job could not be created: {e}"));
            return EXIT_BACKEND_FAILED;
        }
    };
    log.line(
        "INFO",
        &format!(
            "starting backend: {} index.js (cwd {})",
            node.display(),
            base.display()
        ),
    );
    let (mut child, _pumps) = match start_backend(&node, &entry, base, log) {
        Ok(started) => started,
        Err(e) => {
            log.error(&format!("failed to start node backend: {e}"));
            return EXIT_BACKEND_FAILED;
        }
    };
    let pid = child.id();
    if let Err(e) = job.assign(pid) {
        let _ = child.kill();
        let _ = child.wait();
        log.error(&format!("kill-on-close job could not own the backend: {e}"));
        return EXIT_BACKEND_FAILED;
    }
    log.line("INFO", &format!("backend pid {pid}"));

    // Health proof: the first 200 on the health path inside the boot window.
    let started = Instant::now();
    let address = backend_address(&config.host, config.port);
    loop {
        if let Some(code) = exit_code(&mut child) {
            log.error(&format!("backend exited before the health proof (exit code {code}) - check [NODE!] lines above"));
            return if (1..=255).contains(&code) {
                code
            } else {
                EXIT_BACKEND_FAILED
            };
        }
        if address
            .is_some_and(|address| http_ready(address, HEALTH_PATH, HEALTH_BUDGET) == Some(true))
        {
            log.line("INFO", &format!("PROOF: backend healthy at {base_url}{HEALTH_PATH} (node pid {pid}, boot {:.1}s)",
                started.elapsed().as_secs_f64()));
            break;
        }
        if options.stop.load(Ordering::SeqCst) {
            stop_backend(&job, &mut child, log);
            log.line(
                "INFO",
                "NEXT WBHelper stopped cleanly (shutdown before health proof)",
            );
            return 0;
        }
        if started.elapsed() > PROOF_WINDOW {
            log.warn("boot window elapsed without a health proof - child alive, continuing to supervise (cold hardware probe can be slow)");
            break;
        }
        thread::sleep(Duration::from_millis(500));
    }

    loop {
        if let Some(code) = exit_code(&mut child) {
            if code == 0 {
                log.line("INFO", "backend exited (code 0)");
                return 0;
            }
            log.error(&format!(
                "backend exited unexpectedly (code {code}) - check [NODE!] lines above"
            ));
            return if (1..=255).contains(&code) {
                code
            } else {
                EXIT_PORT_FOREIGN
            };
        }
        if options.stop.load(Ordering::SeqCst) {
            if stop_backend(&job, &mut child, log) {
                log.line("INFO", "backend stopped; NEXT WBHelper stopped cleanly");
            } else {
                log.error("backend did not stop within the kill window");
            }
            return 0;
        }
        thread::sleep(Duration::from_millis(200));
    }
}

/// The program: everything resolves from the folder of the executable, never
/// from the working directory. The log is under the user's local data.
pub fn run() -> i32 {
    let Some(exe) = env::current_exe().ok() else {
        return EXIT_NO_ENTRY;
    };
    let Some(helper_dir) = exe.parent() else {
        return EXIT_NO_ENTRY;
    };
    let Some(osc_root) = helper_dir.parent() else {
        return EXIT_NO_ENTRY;
    };
    let base = osc_root.join("OSC").join("Backend");
    let log = match log_folder(helper_dir)
        .ok()
        .map(|dir| dir.join(LOG_NAME))
        .and_then(|path| HostLog::open(&path, LOG_LIMIT).ok())
    {
        Some(log) => Arc::new(log),
        None => Arc::new(HostLog::nowhere()),
    };
    unsafe {
        SetConsoleCtrlHandler(Some(console_control), 1);
    }
    log.raw(&format!(
        "==== NEXT WBHelper session {} ====\r\n",
        local_time()
    ));
    log.line(
        "INFO",
        &format!(
            "NEXT WBHelper {} host boot - pid {}, dir {}",
            crate::VERSION,
            std::process::id(),
            base.display()
        ),
    );
    run_in(
        &Options {
            base,
            node: None,
            env_port: None,
            env_host: None,
            stop: &STOP,
        },
        &log,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_dir(name: &str) -> PathBuf {
        let dir = env::temp_dir().join(format!(
            "spn-wbhelper-{name}-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }
    fn free_port() -> u16 {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        port
    }
    // The stand-in for the Node service: it answers the health path and nothing else.
    const INDEX_JS: &str = "const http = require('http');\n\
const server = http.createServer(function (request, response) {\n\
  response.writeHead(request.url === '/Backend/v.1.0/health' ? 200 : 404, {'Content-Type': 'text/plain'});\n\
  response.end('ok');\n\
});\n\
server.listen({PORT}, '127.0.0.1');\n";
    fn node_runtime() -> Option<PathBuf> {
        let bundled = Path::new(env!("CARGO_MANIFEST_DIR")).join("../OSC/Backend/NvNode.exe");
        [bundled, PathBuf::from(r"C:\Program Files\nodejs\node.exe")]
            .into_iter()
            .find(|path| path.is_file())
    }
    // Starts a host for `base` on its own thread; returns the thread and the stop flag.
    fn start_host(
        base: &Path,
        node: PathBuf,
        log: Arc<HostLog>,
        port: u16,
    ) -> (thread::JoinHandle<i32>, Arc<AtomicBool>) {
        let (base, stop) = (base.to_path_buf(), Arc::new(AtomicBool::new(false)));
        let flag = stop.clone();
        let handle = thread::spawn(move || {
            run_in(
                &Options {
                    base,
                    node: Some(node),
                    env_port: Some(port.to_string()),
                    env_host: None,
                    stop: &flag,
                },
                &log,
            )
        });
        (handle, stop)
    }
    fn wait_healthy(address: SocketAddr, what: &str) {
        let deadline = Instant::now() + Duration::from_secs(40);
        while http_ready(address, HEALTH_PATH, HEALTH_BUDGET) != Some(true) {
            assert!(
                Instant::now() < deadline,
                "{what}: the backend never answered the health path"
            );
            thread::sleep(Duration::from_millis(200));
        }
    }
    // The host's own verdict, read from its log once it has written it.
    fn wait_for(log: &Path, expected: &str) {
        let deadline = Instant::now() + Duration::from_secs(40);
        loop {
            let text = fs::read_to_string(log).unwrap_or_default();
            if text.contains(expected) {
                return;
            }
            assert!(
                Instant::now() < deadline,
                "{expected} missing from the log:\n{text}"
            );
            thread::sleep(Duration::from_millis(100));
        }
    }

    #[test]
    fn config_defaults_file_and_environment_in_that_order() {
        let mut warnings = Vec::new();
        let defaults = HostConfig::from_parts(None, None, None, &mut warnings);
        assert_eq!(
            (defaults.port, defaults.host.as_str(), defaults.show_console),
            (59011, "127.0.0.1", false)
        );
        assert!(warnings.is_empty());
        let config = HostConfig::from_parts(
            Some(r#"{"port": 60011, "host": "localhost", "showConsole": "true"}"#),
            None,
            None,
            &mut warnings,
        );
        assert_eq!(
            (config.port, config.host.as_str(), config.show_console),
            (60011, "localhost", true)
        );
        let config = HostConfig::from_parts(
            Some(r#"{"port":"60012","host":"  ","showConsole":false}"#),
            Some(" 60013 "),
            Some("127.0.0.2"),
            &mut warnings,
        );
        assert_eq!(
            (config.port, config.host.as_str(), config.show_console),
            (60013, "127.0.0.2", false),
            "the environment wins"
        );
        let config =
            HostConfig::from_parts(Some(r#"{"port":0}"#), Some("nope"), None, &mut warnings);
        assert_eq!(
            config.port, 59011,
            "an invalid port keeps the previous value"
        );
        assert_eq!(
            warnings,
            ["NVSP_PORT='nope' is not a valid port - keeping 59011".to_owned()]
        );
        warnings.clear();
        HostConfig::from_parts(Some("{ not json"), None, None, &mut warnings);
        assert_eq!(
            warnings,
            ["config.json unreadable - defaults only".to_owned()]
        );
    }

    #[test]
    fn the_log_rotates_at_its_limit_and_keeps_three_parts() {
        let dir = temp_dir("log");
        let path = dir.join(LOG_NAME);
        let log = HostLog::open(&path, 200).unwrap();
        for index in 0..40 {
            log.line("NODE", &format!("line {index}"));
        }
        let part = |index: usize| dir.join(format!("NEXT WBHelper.{index}.log"));
        assert!(
            part(1).is_file() && part(2).is_file() && part(3).is_file(),
            "three older parts are kept"
        );
        assert!(!dir.join("NEXT WBHelper.4.log").exists());
        assert!(
            fs::metadata(&path).unwrap().len() <= 200,
            "the current file starts again after a rotation"
        );
        assert!(
            fs::read_to_string(part(3)).unwrap().starts_with('['),
            "the oldest part holds whole lines"
        );
        let current = fs::read_to_string(&path).unwrap();
        assert!(current.contains("line 39") && current.ends_with("\r\n"));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn the_folder_hash_ignores_case_and_holds_no_path() {
        let hash = dir_hash(Path::new(
            r"C:\App\Overlay On-Screen Control\NEXT ShadowPlay",
        ));
        assert_eq!(hash.len(), 8);
        assert!(hash
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase()));
        assert_eq!(
            hash,
            dir_hash(Path::new(
                r"c:\app\overlay on-screen control\next shadowplay"
            ))
        );
        assert_ne!(hash, dir_hash(Path::new(r"C:\App\Other")));
    }

    #[test]
    fn the_port_guard_tells_free_backend_and_foreign_apart() {
        let port = free_port();
        assert_eq!(probe("127.0.0.1", port), BackendState::Free);
        assert_eq!(probe("localhost", port), BackendState::Free);
        // A listener that never answers is a foreign holder.
        let foreign = std::net::TcpListener::bind(("127.0.0.1", port)).unwrap();
        assert_eq!(probe("127.0.0.1", port), BackendState::Foreign);
        drop(foreign);
        let Some(node) = node_runtime() else { return };
        // The backend itself answers the liveness path.
        let base = temp_dir("probe");
        fs::write(
            base.join("index.js"),
            INDEX_JS.replace("{PORT}", &port.to_string()),
        )
        .unwrap();
        let (host, stop) = start_host(&base, node, Arc::new(HostLog::nowhere()), port);
        let address = SocketAddr::from(([127, 0, 0, 1], port));
        wait_healthy(address, "probe");
        assert_eq!(probe("127.0.0.1", port), BackendState::Healthy);
        stop.store(true, Ordering::SeqCst);
        assert_eq!(host.join().unwrap(), 0);
        let _ = fs::remove_dir_all(base);
    }
    #[test]
    fn a_second_host_leaves_the_running_one_alone() {
        let Some(node) = node_runtime() else { return };
        let base = temp_dir("second");
        let data = temp_dir("second-data");
        let port = free_port();
        fs::write(
            base.join("index.js"),
            INDEX_JS.replace("{PORT}", &port.to_string()),
        )
        .unwrap();
        fs::write(base.join("config.json"), format!(r#"{{"port":{port}}}"#)).unwrap();
        let log = Arc::new(HostLog::open(&data.join(LOG_NAME), LOG_LIMIT).unwrap());
        let (first, stop) = start_host(&base, node.clone(), log.clone(), port);
        let address = SocketAddr::from(([127, 0, 0, 1], port));
        wait_healthy(address, "first host");
        wait_for(&data.join(LOG_NAME), "PROOF: backend healthy");
        // Same folder: the duplicate guard ends the second host at once.
        assert_eq!(
            run_in(
                &Options {
                    base: base.clone(),
                    node: Some(node.clone()),
                    env_port: None,
                    env_host: None,
                    stop: &AtomicBool::new(false)
                },
                &log
            ),
            0
        );
        assert!(
            http_ready(address, HEALTH_PATH, HEALTH_BUDGET) == Some(true),
            "the first host keeps its backend"
        );
        // Another folder on the same healthy port: nothing to do either.
        let other = temp_dir("second-other");
        fs::write(other.join("index.js"), "x").unwrap();
        assert_eq!(
            run_in(
                &Options {
                    base: other.clone(),
                    node: Some(node),
                    env_port: Some(port.to_string()),
                    env_host: Some("127.0.0.1".into()),
                    stop: &AtomicBool::new(false)
                },
                &log
            ),
            0
        );
        // A missing entry is reported before anything is started.
        assert_eq!(
            run_in(
                &Options {
                    base: data.clone(),
                    node: None,
                    env_port: None,
                    env_host: None,
                    stop: &AtomicBool::new(false)
                },
                &log
            ),
            EXIT_NO_ENTRY
        );
        stop.store(true, Ordering::SeqCst);
        assert_eq!(first.join().unwrap(), 0);
        let deadline = Instant::now() + Duration::from_secs(10);
        while TcpStream::connect_timeout(&address, Duration::from_millis(200)).is_ok() {
            assert!(Instant::now() < deadline, "the backend outlived its host");
            thread::sleep(Duration::from_millis(100));
        }
        let text = fs::read_to_string(data.join(LOG_NAME)).unwrap();
        for expected in [
            "PROOF: backend healthy",
            "duplicate guard: another host",
            "backend already healthy",
            "index.js not found",
            "backend stopped; NEXT WBHelper stopped cleanly",
        ] {
            assert!(
                text.contains(expected),
                "{expected} missing from the log:\n{text}"
            );
        }
        for dir in [base, other, data] {
            let _ = fs::remove_dir_all(dir);
        }
    }
}
