//! Per-user owner of the independent NEXT Overlay chain: Backend (:59015),
//! Helper (:59014), the OSC host and the hotkey helper.
//! The LocalService container runs in Session 0 and must never start window-owning
//! processes, so this runtime follows OSC.Enabled from the desktop session.
use super::{
    logging,
    overlay::OverlayPower,
    paths::Paths,
    supervisor::{Health, Supervisor, Tick},
};
use std::{
    ffi::c_void,
    io::{self, Read, Write},
    net::{Ipv4Addr, SocketAddr, SocketAddrV4, TcpListener, TcpStream},
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::{Command, ExitStatus},
    ptr,
    sync::Arc,
    thread,
    time::{Duration, Instant},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Worker {
    NextOverlayBackend,
    NextOverlayHelper,
    OscHost,
    HotkeyHelper,
}
const ORDER: [Worker; 4] = [
    Worker::NextOverlayBackend,
    Worker::NextOverlayHelper,
    Worker::OscHost,
    Worker::HotkeyHelper,
];

impl Worker {
    fn label(self) -> &'static str {
        match self {
            Self::NextOverlayBackend => "NEXT Overlay Backend",
            Self::NextOverlayHelper => "NEXT Overlay Helper",
            Self::OscHost => "NEXT OSC128",
            Self::HotkeyHelper => "NEXT SPHelper",
        }
    }
    // Fixed owner slot under the app root; nothing from config or IPC reaches a child.
    fn path(self, root: &Path) -> PathBuf {
        let (folders, file): ([&str; 5], &str) = match self {
            Self::NextOverlayBackend => (
                [
                    "Overlay On-Screen Control",
                    "OSC",
                    "NEXT Overlay",
                    "Backend",
                    "NEXT Backend",
                ],
                "NEXT Backend.exe",
            ),
            Self::NextOverlayHelper => (
                [
                    "Overlay On-Screen Control",
                    "OSC",
                    "NEXT Overlay",
                    "NEXT Helper",
                    "",
                ],
                "NEXT Helper.exe",
            ),
            Self::OscHost => (
                ["Overlay On-Screen Control", "NEXT OSC128", "", "", ""],
                "NEXT OSC128.exe",
            ),
            Self::HotkeyHelper => (["NEXT Container", "", "", "", ""], "NEXT SPHelper.exe"),
        };
        let mut path = root.to_path_buf();
        for folder in folders.into_iter().filter(|f| !f.is_empty()) {
            path.push(folder);
        }
        path.join(file)
    }
}

#[derive(Debug)]
pub(crate) enum Event {
    Power(OverlayPower),
    Started(Worker, u32),
    Exited(Worker, ExitStatus),
    Restart(Worker),
    Stopped(Worker),
    LaunchFailed(Worker, String),
}

pub(crate) struct Chain {
    workers: [Supervisor; 4],
    running: bool,
    // Keep the UI host behind the independent Backend and Helper.
    backend_seen: bool,
    helper_seen: bool,
    power: Option<OverlayPower>,
    legacy: bool,
}

impl Chain {
    pub(crate) fn new() -> Self {
        Self {
            workers: [
                Supervisor::new(),
                Supervisor::new(),
                Supervisor::new(),
                Supervisor::new(),
            ],
            running: false,
            backend_seen: false,
            helper_seen: false,
            power: None,
            legacy: false,
        }
    }

    // The runtime supplies fixed launch commands and loopback probes only.
    pub(crate) fn tick(
        &mut self,
        now: Instant,
        power: OverlayPower,
        command: impl FnMut(Worker) -> Command,
        health: impl FnMut(Worker) -> Health,
    ) -> io::Result<Vec<Event>> {
        self.tick_guarded(now,power,command,health,||true)
    }
    fn tick_guarded(&mut self,now:Instant,power:OverlayPower,command:impl FnMut(Worker)->Command,health:impl FnMut(Worker)->Health,allowed:impl Fn()->bool)->io::Result<Vec<Event>>{
        let mut events = Vec::new();
        let power_changed = self.power != Some(power);
        if power_changed {
            self.power = Some(power);
            events.push(Event::Power(power));
        }
        if power != OverlayPower::On {
            // Unavailable is treated as off; stop in reverse order so the presenter goes first.
            if self.running || (power_changed && power == OverlayPower::Off) {
                for (index, worker) in ORDER.into_iter().enumerate().rev() {
                    if power == OverlayPower::Off {
                        self.workers[index].stop_for_power_off()?;
                    } else {
                        self.workers[index].stop()?;
                    }
                    if self.running {
                        events.push(Event::Stopped(worker));
                    }
                }
                self.running = false;
                self.backend_seen = false;
                self.helper_seen = false;
            }
            return Ok(events);
        }
        self.running = true;
        let (mut command, mut health) = (command, health);
        let backend = health(Worker::NextOverlayBackend);
        self.backend_seen |= matches!(backend, Health::Ready);
        let helper = if self.legacy && self.backend_seen { Health::Ready } else if self.backend_seen {
            health(Worker::NextOverlayHelper)
        } else {
            Health::Unknown
        };
        self.helper_seen |= matches!(helper, Health::Ready);
        for (index, worker) in ORDER.into_iter().enumerate() {
            if self.legacy && worker == Worker::NextOverlayHelper { continue; }
            if matches!(worker, Worker::NextOverlayHelper | Worker::HotkeyHelper)
                && !self.backend_seen
            {
                continue;
            }
            if matches!(worker, Worker::OscHost | Worker::HotkeyHelper) && !self.helper_seen {
                continue;
            }
            let mut launch = command(worker);
            let verdict = match worker {
                Worker::NextOverlayBackend => backend,
                Worker::NextOverlayHelper => helper,
                _ => health(worker),
            };
            if !allowed(){break}
            match self.workers[index].tick(now, verdict, &mut launch) {
                Ok(Tick::Started(pid)) => events.push(Event::Started(worker, pid)),
                Ok(Tick::Exited(status)) => events.push(Event::Exited(worker, status)),
                Ok(Tick::RestartDeferred) => events.push(Event::Restart(worker)),
                Ok(Tick::HealthyOrWaiting) => {}
                // A missing executable must not stop the other workers; the
                // supervisor throttles the next launch attempt like any exit.
                Err(e) => events.push(Event::LaunchFailed(worker, e.to_string())),
            }
        }
        Ok(events)
    }
}

const NEXT_OVERLAY_BACKEND: SocketAddr =
    SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::LOCALHOST, 59015));
const NEXT_OVERLAY_HELPER: SocketAddr =
    SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::LOCALHOST, 59014));
// OSC.json "toggle" of the staged layout. Liveness only: under CBT1 the port
// answers 409 to toggle requests and still proves the host is alive.
const OSC_TOGGLE_PORT: u16 = 59013;
const NEXT_OVERLAY_HEALTH_PATH: &str = "/health";
// The Overlay health contract is loopback-only and bounded.
const HEALTH_BUDGET: Duration = Duration::from_secs(3);
const STARTUP_HEALTH_BUDGET: Duration = Duration::from_millis(200);
const STARTUP_POLL: Duration = Duration::from_millis(150);
const IDLE_POLL: Duration = Duration::from_secs(1);
fn effective_overlay_power(entitled: bool, requested: OverlayPower, retiring: bool) -> OverlayPower {
    if entitled && !retiring { requested } else { OverlayPower::Off }
}

const STARTUP_FAST_WINDOW: Duration = Duration::from_secs(15);
const CONNECT_BUDGET: Duration = Duration::from_millis(500);

// A matching service identity is required; an unrelated listener returning
// HTTP 200 must never satisfy the Backend/Helper dependency gate.
const MAX_HEALTH_RESPONSE_BYTES: usize = 4096;

pub(super) fn http_ready(
    addr: SocketAddr,
    path: &str,
    expected_service: &str,
    budget: Duration,
) -> Option<bool> {
    let mut socket = match TcpStream::connect_timeout(&addr, CONNECT_BUDGET.min(budget)) {
        Ok(socket) => socket,
        Err(e)
            if matches!(
                e.kind(),
                io::ErrorKind::ConnectionRefused
                    | io::ErrorKind::TimedOut
                    | io::ErrorKind::WouldBlock
            ) =>
        {
            return Some(false)
        }
        Err(_) => return None,
    };
    socket.set_write_timeout(Some(budget)).ok()?;
    write!(
        socket,
        "GET {path} HTTP/1.0\r\nHost: 127.0.0.1:{}\r\nConnection: close\r\n\r\n",
        addr.port()
    )
    .ok()?;

    let deadline = Instant::now() + budget;
    let (mut response, mut block, mut reset) = (Vec::new(), [0u8; 512], false);
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return None;
        }
        socket.set_read_timeout(Some(left)).ok()?;
        let n = match socket.read(&mut block) {
            Ok(n) => n,
            // Preserve a complete response if the peer resets after writing it.
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::ConnectionReset | io::ErrorKind::ConnectionAborted
                ) =>
            {
                reset = true;
                break;
            }
            Err(_) => return None,
        };
        if n == 0 {
            break;
        }
        response.extend_from_slice(&block[..n]);
        if response.len() > MAX_HEALTH_RESPONSE_BYTES {
            return Some(false);
        }
    }

    let response = match std::str::from_utf8(&response) {
        Ok(response) => response,
        Err(_) => return Some(false),
    };
    let Some((headers, body)) = response.split_once("\r\n\r\n") else {
        return if reset { Some(false) } else { None };
    };
    if status_verdict(headers) != Some(true) {
        return Some(false);
    }
    let Ok(payload) = serde_json::from_str::<serde_json::Value>(body) else {
        return Some(false);
    };
    Some(
        payload.get("ok").and_then(serde_json::Value::as_bool) == Some(true)
            && payload.get("service").and_then(serde_json::Value::as_str) == Some(expected_service),
    )
}

fn status_verdict(headers: &str) -> Option<bool> {
    headers
        .lines()
        .next()?
        .split_whitespace()
        .nth(1)
        .map(|code| code == "200")
}

fn port_open(port: u16) -> Health {
    match TcpStream::connect_timeout(&SocketAddr::from(([127, 0, 0, 1], port)), CONNECT_BUDGET) {
        Ok(_) => Health::Ready,
        Err(e)
            if matches!(
                e.kind(),
                io::ErrorKind::ConnectionRefused
                    | io::ErrorKind::TimedOut
                    | io::ErrorKind::WouldBlock
            ) =>
        {
            Health::Failed
        }
        Err(_) => Health::Unknown,
    }
}

// Handle types match control_pipe.rs so the crate declares each native symbol once.
#[link(name = "kernel32")]
extern "system" {
    fn ProcessIdToSessionId(pid: u32, session: *mut u32) -> i32;
    fn CreateMutexW(attr: *const c_void, owner: i32, name: *const u16) -> isize;
    fn CreateJobObjectW(attr: *const c_void, name: *const u16) -> isize;
    fn SetInformationJobObject(job: isize, class: i32, info: *const c_void, len: u32) -> i32;
    fn OpenProcess(access: u32, inherit: i32, pid: u32) -> isize;
    fn AssignProcessToJobObject(job: isize, process: isize) -> i32;
    fn CloseHandle(handle: isize) -> i32;
    fn GetLastError() -> u32;
}
struct Handle(isize);
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.0);
        }
    }
}
pub(super) fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

#[repr(C)]
struct BasicLimit {
    per_process: i64,
    per_job: i64,
    flags: u32,
    min_working: usize,
    max_working: usize,
    active: u32,
    affinity: usize,
    priority: u32,
    scheduling: u32,
}
#[repr(C)]
struct ExtendedLimit {
    basic: BasicLimit,
    io: [u64; 6],
    process_mem: usize,
    job_mem: usize,
    peak_process: usize,
    peak_job: usize,
}

// Children die with their owner, so a crashed or killed Container User never
// leaves an unsupervised presenter holding the single-instance mutexes.
#[repr(C)] struct JobAccounting { time:[i64;4], faults:u32, total:u32, active:u32, terminated:u32 }
#[link(name="kernel32")] extern "system" { fn QueryInformationJobObject(job:isize,class:u32,info:*mut c_void,len:u32,ret:*mut u32)->i32; }
pub(super) struct Job(isize);
impl Job {
    fn empty(&self)->bool{let mut info:JobAccounting=unsafe{std::mem::zeroed()};(unsafe{QueryInformationJobObject(self.0,1,(&mut info as *mut JobAccounting).cast(),std::mem::size_of::<JobAccounting>() as u32,ptr::null_mut())!=0})&&info.active==0}
    pub(super) fn kill_on_close() -> io::Result<Self> {
        let handle = unsafe { CreateJobObjectW(ptr::null(), ptr::null()) };
        if handle == 0 {
            return Err(io::Error::last_os_error());
        }
        let job = Self(handle);
        let mut limits: ExtendedLimit = unsafe { std::mem::zeroed() };
        limits.basic.flags = 0x2000; // JOB_OBJECT_LIMIT_KILL_ON_JOB
        if unsafe {
            SetInformationJobObject(
                job.0,
                9,
                &limits as *const _ as *const c_void,
                std::mem::size_of::<ExtendedLimit>() as u32,
            )
        } == 0
        {
            return Err(io::Error::last_os_error());
        }
        Ok(job)
    }
    // Only for a child this instance just launched; a missed assignment merely
    // loses the kill-on-close guarantee and is reported by the caller.
    pub(super) fn assign(&self, pid: u32) -> io::Result<()> {
        let process = unsafe { OpenProcess(0x0101, 0, pid) }; // SET_QUOTA | TERMINATE
        if process == 0 {
            return Err(io::Error::last_os_error());
        }
        let assigned = unsafe { AssignProcessToJobObject(self.0, process) } != 0;
        let error = io::Error::last_os_error();
        unsafe {
            CloseHandle(process);
        }
        if assigned {
            Ok(())
        } else {
            Err(error)
        }
    }
}
impl Drop for Job {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.0);
        }
    }
}

fn describe(event: Event, job: &Job) -> String {
    match event {
        Event::Power(power) => format!("OSC requested power: {}", power.label()),
        Event::Started(worker, pid) => match job.assign(pid) {
            Ok(()) => format!("started {} pid={pid}", worker.label()),
            Err(e) => format!(
                "started {} pid={pid}; kill-on-close not applied: {e}",
                worker.label()
            ),
        },
        Event::Exited(worker, status) => format!(
            "{} exited {}; relaunch deferred",
            worker.label(),
            match status.code() {
                Some(code) => format!("code={code}"),
                None => "without an exit code".to_owned(),
            }
        ),
        Event::Restart(worker) => format!("{} unhealthy; restart deferred", worker.label()),
        Event::Stopped(worker) => format!("stopped {}", worker.label()),
        Event::LaunchFailed(worker, e) => {
            format!("{} launch failed: {e}; retry deferred", worker.label())
        }
    }
}

pub(crate) fn run() -> io::Result<()> {
    let mut session = 0u32;
    if unsafe { ProcessIdToSessionId(std::process::id(), &mut session) } == 0 || session == 0 {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "Container User requires a desktop session",
        ));
    }
    let name = wide(r"Local\Duluka.ShadowPlay.Next.ContainerUser");
    let mutex = unsafe { CreateMutexW(ptr::null(), 0, name.as_ptr()) };
    if mutex == 0 {
        return Err(io::Error::last_os_error());
    }
    let _instance = Handle(mutex);
    if unsafe { GetLastError() } == 183 {
        return Ok(());
    } // ERROR_ALREADY_EXISTS

    let paths = Paths::for_user(&std::env::current_exe()?)?;
    let config = super::config::Config::load(&paths)?;
    let job = Job::kill_on_close()?;
    let permit=super::build_gate::Permit::new(&paths.root);
    let log =
        |message: String| logging::write(&paths, config.logging, &format!("[user] {message}"));
    log(format!(
        "NEXT Container User {} started; session={session}",
        crate::VERSION
    ))?;
    // Loopback control API (127.0.0.1:59012). A taken port leaves the chain
    // running and is logged; the page then sees "unavailable" as before.
    let (api_paths, api_logging) = (
        super::paths::Paths {
            root: paths.root.clone(),
            shared: paths.shared.clone(),
            local: paths.local.clone(),
        },
        config.logging,
    );
    let api = TcpListener::bind(super::api::ADDRESS).and_then(|listener| {
        super::api::ControlApi::start_gated(
            listener,
            Arc::new(move |message| {
                let _ = logging::write(&api_paths, api_logging, &format!("[api] {message}"));
            }),
            Arc::new(super::api::publish_overlay_events),
            paths
                .local
                .as_ref()
                .unwrap_or(&paths.shared)
                .join("OBS.config.json"),
            permit.clone(),
        )
    });
    match &api {
        Ok(_) => log(format!("control API listening on {}", super::api::ADDRESS))?,
        Err(e) => log(format!("control API not started: {e}"))?,
    }
    if let Ok(api)=&api{if let Err(e)=api.start_build_watch(paths.root.clone(),permit.clone()){let _=log(format!("Build authorization watcher unavailable: {e}"));}}
    let gpu_paths = Arc::new(super::paths::Paths { root: paths.root.clone(), shared: paths.shared.clone(), local: paths.local.clone() });
    let gpu_logging = config.logging;
    let mut gpu_notifier=None;
    let command = |worker: Worker, legacy: bool| {
        let path = match (legacy,worker) {
            (true,Worker::NextOverlayBackend) => paths.root.join("Overlay On-Screen Control").join("NEXT WBHelper").join("NEXT WBHelper.exe"),
            (true,Worker::OscHost) => paths.root.join("Overlay On-Screen Control").join("NEXT OSC73").join("NEXT OSC.exe"),
            _ => worker.path(&paths.root),
        };
        let mut command = Command::new(&path);
        command
            .current_dir(path.parent().unwrap_or(&paths.root))
            .creation_flags(0x08000000);
        if matches!(
            worker,
            Worker::NextOverlayBackend | Worker::NextOverlayHelper
        ) {
            command.env("NEXT_OVERLAY_CONTROL_TOKEN_FILE", paths.control_token());
        }
        command
    };
    // Optional, fixed-path metadata observer; no old Hook arguments, process discovery or injection.
    let mut adapter = Supervisor::new();
    let adapter_path = paths.root.join("NEXT Adapter").join("OSC Adapter").join("OSC Adapter.exe");
    // Capture ownership is independent of this UI chain: never attach it to
    // the kill-on-close job or restart it because of an Overlay transition.
    let capture_enabled=Arc::new(std::sync::atomic::AtomicBool::new(permit.allowed()&&OverlayPower::read(&paths)==OverlayPower::On&&!OverlayPower::legacy_selected(&paths)));
    let install_stop=Arc::new(std::sync::atomic::AtomicBool::new(false));let drain=Arc::new(super::capture_owner::DrainGate::default());
    if api.is_ok() && std::env::var_os("SHADOWPLAY_NEXT_DATA").is_none(){
        let owner_paths=super::paths::Paths{root:paths.root.clone(),shared:paths.shared.clone(),local:paths.local.clone()};
        let owner_logging=config.logging;
        super::capture_owner::watch(paths.root.clone(),capture_enabled.clone(),install_stop.clone(),drain.clone(),permit.clone(),move |m|{let _=logging::write(&owner_paths,owner_logging,&m);});
    }
    let (mut chain, mut reported) = (Chain::new(), None::<String>);
    chain.legacy = OverlayPower::legacy_selected(&paths);
    let mut fast_until = None::<Instant>;
    loop {
        // Read persisted power before any health work; startup has no initial
        // sleep. Only a new enable receives the bounded fast readiness window.
        let now = Instant::now();
        let entitled=permit.allowed();
        let retire_epoch=api.as_ref().ok().and_then(|api|api.retirement_generation());let retiring=retire_epoch.is_some();
        let prepare_epoch=api.as_ref().ok().and_then(|api|api.maintenance_generation());let preparing=prepare_epoch.is_some();let drain_epoch=prepare_epoch.or(retire_epoch).unwrap_or(0);drain.set_generation(drain_epoch);
        install_stop.store(retiring||preparing,std::sync::atomic::Ordering::Release);
        // A maintenance pause is transient; never overwrite the user's OSC setting.
        // Capture owner requests ShutdownIdle only; active recordings are preserved.
        let power = effective_overlay_power(entitled, OverlayPower::read(&paths), retiring||preparing);
        if entitled&&api.is_ok()&&gpu_notifier.is_none(){
            let gpu_paths=gpu_paths.clone();
            match super::api::start_gpu_notifier(Arc::new(move |message| {let _=logging::write(&gpu_paths,gpu_logging,&format!("[gpu-notifier] {message}"));})) {
                Ok(watcher)=>gpu_notifier=Some(watcher),Err(e)=>{let _=log(format!("GPU notifier unavailable: {e}"));}
            }
        }else if !entitled{gpu_notifier=None;}
        let requested_legacy = OverlayPower::legacy_selected(&paths);
        capture_enabled.store(power==OverlayPower::On&&!requested_legacy,std::sync::atomic::Ordering::Release);
        // An engine transition stops all owned children before the other lane starts.
        if requested_legacy != chain.legacy {
            let old_legacy = chain.legacy;
            match chain.tick(now, OverlayPower::Off, |w| command(w,old_legacy), |_| Health::Unknown) {
                Ok(events) => for event in events { let _ = log(describe(event,&job)); },
                Err(e) => { let _ = log(format!("overlay lane stop failed: {e}")); thread::park_timeout(IDLE_POLL); continue; }
            }
            if [59011,59013,59014,59015].into_iter().any(|port| !matches!(port_open(port), Health::Failed)) { thread::park_timeout(IDLE_POLL); continue; }
            chain = Chain::new(); chain.legacy = requested_legacy;
            let _ = log(format!("selected overlay lane: {}", if requested_legacy {"NEXT ShadowPlay"} else {"NEXT Overlay"}));
        }
        let legacy = chain.legacy;
        // A stale or externally-owned opposite engine must not overlap this lane.
        if power == OverlayPower::On && !chain.running && (if legacy {[59014,59015]} else {[59011,59011]}).into_iter().any(|p| !matches!(port_open(p),Health::Failed)) {
            thread::park_timeout(IDLE_POLL); continue;
        }
        if power != OverlayPower::On {
            fast_until = None;
        } else if chain.power != Some(power) {
            fast_until = Some(now + STARTUP_FAST_WINDOW);
        }
        let fast = fast_until.is_some_and(|deadline| now < deadline) && !chain.helper_seen;
        let budget = if fast { STARTUP_HEALTH_BUDGET } else { HEALTH_BUDGET };
        let health = |worker: Worker| match worker {
            Worker::NextOverlayBackend if legacy => {
                match http_ready(SocketAddr::from(([127,0,0,1],59011)), "/Backend/v.1.0/health", "NEXT ShadowPlay", budget) {
                    Some(true) => Health::Ready, Some(false) => Health::Failed, None => Health::Unknown,
                }
            }
            Worker::NextOverlayBackend => {
                match http_ready(
                    NEXT_OVERLAY_BACKEND,
                    NEXT_OVERLAY_HEALTH_PATH,
                    "NEXT Backend",
                    budget,
                ) {
                    Some(true) => Health::Ready,
                    Some(false) => Health::Failed,
                    None => Health::Unknown,
                }
            }
            Worker::NextOverlayHelper => {
                match http_ready(
                    NEXT_OVERLAY_HELPER,
                    NEXT_OVERLAY_HEALTH_PATH,
                    "NEXT Helper",
                    budget,
                ) {
                    Some(true) => Health::Ready,
                    Some(false) => Health::Failed,
                    None => Health::Unknown,
                }
            }
            Worker::OscHost => port_open(OSC_TOGGLE_PORT),
            Worker::HotkeyHelper => Health::Unknown,
        };
        // A failing log sink must never take the chain down with it.
        match chain.tick_guarded(now, power, |w| command(w,legacy), health,||permit.allowed()) {
            Ok(events) => {
                reported = None;
                for event in events {
                    let _ = log(describe(event, &job));
                }
            }
            Err(e) => {
                let text = e.to_string();
                if reported.as_deref() != Some(text.as_str()) {
                    reported = Some(text.clone());
                    let _ = log(format!("chain error: {text}"));
                }
            }
        }
        // Same owner and job; Adapter sleeps on the Ontology generation-change API.
        // A missing optional component must not affect existing Desktop Mode.
        if !legacy && power == OverlayPower::On && permit.allowed() && api.is_ok() && adapter_path.is_file() {
            let mut child = Command::new(&adapter_path);
            child.arg("--container-watch").current_dir(adapter_path.parent().unwrap_or(&paths.root))
                .creation_flags(0x08000000).stdin(std::process::Stdio::null());
            if let Some(local)=paths.local.as_ref() {
                let logfile=local.join("Logs").join("OSC Adapter Watch.log");
                if super::paths::reject_link(&logfile).is_ok(){
                    if let Ok(file)=std::fs::OpenOptions::new().create(true).append(true).open(&logfile){
                        child.stdout(std::process::Stdio::from(file));
                    }
                }
            }
            match adapter.tick(now,Health::Unknown,&mut child){
                Ok(Tick::Started(pid))=>{if let Err(e)=job.assign(pid){let _=adapter.stop();let _=log(format!("OSC Adapter owner assignment failed: {e}"));}else{let _=log(format!("started OSC Adapter metadata observer pid={pid}"));}},
                Ok(Tick::Exited(code))=>{let _=log(format!("OSC Adapter observer exited: {code}"));},
                Err(e)=>{let _=log(format!("OSC Adapter observer launch failed: {e}"));},
                _=>{}
            }
        } else {let _=adapter.stop_for_power_off();}
                if let Ok(api)=&api { if (preparing && api.maintenance_active()) || (retiring && api.retirement_pending()) {
            // Wait for the normal overlay power-off lane and Capture ShutdownIdle.
            // A busy recording, unknown process or occupied port keeps retirement
            // pending until its bounded timeout (never force-kill Capture).
            let transition=super::install::capture_transition_lease(250);
            let idle_now=|| !chain.running && job.empty()
                && [59011,59013,59014,59015].into_iter().all(|port|matches!(port_open(port),Health::Failed))
                && super::capture_owner::ensure_no_other_capture(&paths.root).is_ok();
            let idle=transition.is_ok() && !capture_enabled.load(std::sync::atomic::Ordering::Acquire) && drain.confirmed(drain_epoch) && idle_now();
            if let Some(epoch)=prepare_epoch {api.maintenance_observe_idle(epoch,idle);}
            if let Some(epoch)=retire_epoch.filter(|_|idle) {
                if api.retirement_decide_for(epoch,true) && api.retirement_wait_commit_for(epoch)
                    && !capture_enabled.load(std::sync::atomic::Ordering::Acquire) && drain.confirmed(drain_epoch) && idle_now() {
                    let _=log("Authenticated Dynamic Setup: cooperative idle retirement (user preference preserved)".into());
                    return Ok(());
                }
            }
        }}
        // Keep steady state unchanged: no permanent high-frequency polling.
        let pending = power == OverlayPower::On && !chain.helper_seen
            && fast_until.is_some_and(|deadline| Instant::now() < deadline);
        thread::park_timeout(if pending||preparing||retiring { STARTUP_POLL } else { IDLE_POLL });
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn maintenance_pause_is_transient_and_respects_entitlement() {
        use super::{effective_overlay_power, OverlayPower};
        assert_eq!(effective_overlay_power(false, OverlayPower::On, false), OverlayPower::Off);
        assert_eq!(effective_overlay_power(true, OverlayPower::On, true), OverlayPower::Off);
        assert_eq!(effective_overlay_power(true, OverlayPower::On, false), OverlayPower::On);
        assert_eq!(effective_overlay_power(true, OverlayPower::Off, false), OverlayPower::Off);
        assert_eq!(effective_overlay_power(true, OverlayPower::Unavailable, false), OverlayPower::Unavailable);
    }
    use super::{super::supervisor::RETRY_DELAY, *};
    use std::{net::TcpListener, process::Child};

    #[test]
    fn legacy_chain_does_not_start_new_overlay_helper() {
        let mut chain=Chain::new();chain.legacy=true;
        let mut seen=Vec::new();let now=Instant::now();
        let result=chain.tick(now,OverlayPower::On,|w|{seen.push(w);fixture()},|_|Health::Ready).unwrap();
        assert!(seen.contains(&Worker::NextOverlayBackend));assert!(seen.contains(&Worker::OscHost));assert!(!seen.contains(&Worker::NextOverlayHelper));
        assert!(result.iter().any(|e| matches!(e,Event::Started(Worker::OscHost,_))));
        chain.tick(now,OverlayPower::Off,|_|fixture(),|_|Health::Unknown).unwrap();
        assert!(!chain.running);
    }

    fn fixture() -> Command {
        let mut command = Command::new(
            PathBuf::from(std::env::var_os("SystemRoot").unwrap())
                .join("System32")
                .join("ping.exe"),
        );
        command
            .args(["-n", "60", "127.0.0.1"])
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .creation_flags(0x08000000);
        command
    }
    fn exiting(code: &str) -> Command {
        let mut command = Command::new(
            PathBuf::from(std::env::var_os("SystemRoot").unwrap())
                .join("System32")
                .join("cmd.exe"),
        );
        command
            .args(["/D", "/C", "exit", code])
            .creation_flags(0x08000000);
        command
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn WaitForSingleObject(handle: isize, ms: u32) -> u32;
    }
    struct Signal(isize);
    impl Signal {
        fn open(pid: u32) -> Self {
            let handle = unsafe { OpenProcess(0x00100000, 0, pid) }; // SYNCHRONIZE
            assert!(handle != 0);
            Self(handle)
        }
        fn exited(&self) -> bool {
            unsafe { WaitForSingleObject(self.0, 5000) == 0 }
        }
    }
    impl Drop for Signal {
        fn drop(&mut self) {
            unsafe {
                CloseHandle(self.0);
            }
        }
    }

    // The Backend answered; downstream Overlay workers may launch.
    fn backend_ready(worker: Worker) -> Health {
        if worker == Worker::NextOverlayBackend {
            Health::Ready
        } else {
            Health::Unknown
        }
    }
    fn backend_and_helper_ready(worker: Worker) -> Health {
        if matches!(
            worker,
            Worker::NextOverlayBackend | Worker::NextOverlayHelper
        ) {
            Health::Ready
        } else {
            Health::Unknown
        }
    }
    fn chain_ready(worker: Worker) -> Health {
        if matches!(
            worker,
            Worker::NextOverlayBackend | Worker::NextOverlayHelper
        ) {
            Health::Ready
        } else {
            Health::Unknown
        }
    }
    fn started(events: &[Event]) -> Vec<u32> {
        events
            .iter()
            .filter_map(|e| {
                if let Event::Started(_, pid) = e {
                    Some(*pid)
                } else {
                    None
                }
            })
            .collect()
    }
    fn labels(events: &[Event]) -> Vec<&'static str> {
        events
            .iter()
            .filter_map(|e| match e {
                Event::Started(w, _) | Event::Stopped(w) | Event::Exited(w, _) => Some(w.label()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn chain_follows_power_and_stops_in_reverse_order() {
        let (mut chain, now) = (Chain::new(), Instant::now());
        let off = chain
            .tick(now, OverlayPower::Off, |_| fixture(), backend_ready)
            .unwrap();
        assert!(matches!(off.as_slice(), [Event::Power(OverlayPower::Off)]));
        let on = chain
            .tick(now, OverlayPower::On, |_| fixture(), chain_ready)
            .unwrap();
        assert_eq!(
            labels(&on),
            [
                "NEXT Overlay Backend",
                "NEXT Overlay Helper",
                "NEXT OSC128",
                "NEXT SPHelper"
            ]
        );
        let signals: Vec<_> = started(&on).into_iter().map(Signal::open).collect();
        assert_eq!(signals.len(), 4);
        let off = chain
            .tick(now, OverlayPower::Off, |_| fixture(), chain_ready)
            .unwrap();
        assert_eq!(
            labels(&off),
            [
                "NEXT SPHelper",
                "NEXT OSC128",
                "NEXT Overlay Helper",
                "NEXT Overlay Backend"
            ]
        );
        assert!(
            signals.iter().all(Signal::exited),
            "owned children survived power off"
        );
        let idle = chain
            .tick(now, OverlayPower::Off, |_| fixture(), chain_ready)
            .unwrap();
        assert!(
            idle.is_empty(),
            "stopping twice must not report workers: {idle:?}"
        );
    }

    #[test]
    fn rapid_explicit_off_on_clears_previous_spawn_backoff() {
        let (mut chain, now) = (Chain::new(), Instant::now());
        let first = chain
            .tick(now, OverlayPower::On, |_| fixture(), chain_ready)
            .unwrap();
        assert_eq!(started(&first).len(), 4);
        let signals: Vec<_> = started(&first).into_iter().map(Signal::open).collect();
        chain
            .tick(now + Duration::from_millis(100), OverlayPower::Off, |_| fixture(), chain_ready)
            .unwrap();
        assert!(signals.iter().all(Signal::exited));
        let next = chain
            .tick(now + Duration::from_millis(200), OverlayPower::On, |_| fixture(), chain_ready)
            .unwrap();
        assert_eq!(started(&next).len(), 4, "explicit re-enable must not wait 30 seconds");
        chain
            .tick(now + Duration::from_millis(300), OverlayPower::Off, |_| fixture(), chain_ready)
            .unwrap();
    }

    #[test]
    fn helper_and_presenter_wait_for_backend_health() {
        let (mut chain, now) = (Chain::new(), Instant::now());
        let waiting = chain
            .tick(now, OverlayPower::On, |_| fixture(), |_| Health::Unknown)
            .unwrap();
        assert_eq!(labels(&waiting), ["NEXT Overlay Backend"]);
        let later = chain
            .tick(
                now + Duration::from_secs(1),
                OverlayPower::On,
                |_| fixture(),
                backend_ready,
            )
            .unwrap();
        assert_eq!(labels(&later), ["NEXT Overlay Helper"]);
        let helper = chain
            .tick(
                now + Duration::from_secs(2),
                OverlayPower::On,
                |_| fixture(),
                backend_and_helper_ready,
            )
            .unwrap();
        assert_eq!(labels(&helper), ["NEXT OSC128", "NEXT SPHelper"]);
        // A later Backend outage keeps the running workers supervised.
        let outage = chain
            .tick(
                now + Duration::from_secs(62),
                OverlayPower::On,
                |_| fixture(),
                |_| Health::Failed,
            )
            .unwrap();
        assert!(
            outage.is_empty(),
            "an outage must not stop or restart anyone: {outage:?}"
        );
        chain
            .tick(
                now + Duration::from_secs(62),
                OverlayPower::Off,
                |_| fixture(),
                chain_ready,
            )
            .unwrap();
        // Power off forgets the verdict: the next start begins with Backend.
        let again = chain
            .tick(
                now + Duration::from_secs(63),
                OverlayPower::On,
                |_| fixture(),
                |_| Health::Unknown,
            )
            .unwrap();
        assert_eq!(labels(&again), ["NEXT Overlay Backend"]);
        chain
            .tick(
                now + Duration::from_secs(64),
                OverlayPower::Off,
                |_| fixture(),
                chain_ready,
            )
            .unwrap();
    }

    #[test]
    fn transient_unavailable_does_not_cancel_retry_backoff() {
        let (mut chain, now) = (Chain::new(), Instant::now());
        let first = chain
            .tick(now, OverlayPower::On, |_| fixture(), chain_ready)
            .unwrap();
        assert_eq!(started(&first).len(), 4);
        chain
            .tick(now + Duration::from_millis(100), OverlayPower::Unavailable, |_| fixture(), chain_ready)
            .unwrap();
        let again = chain
            .tick(now + Duration::from_millis(200), OverlayPower::On, |_| fixture(), chain_ready)
            .unwrap();
        assert!(started(&again).is_empty(), "unavailable config must not clear the retry");
        chain
            .tick(now + Duration::from_millis(300), OverlayPower::Off, |_| fixture(), chain_ready)
            .unwrap();
        let explicit = chain
            .tick(now + Duration::from_millis(400), OverlayPower::On, |_| fixture(), chain_ready)
            .unwrap();
        assert_eq!(started(&explicit).len(), 4);
        chain
            .tick(now + Duration::from_millis(500), OverlayPower::Off, |_| fixture(), chain_ready)
            .unwrap();
    }

    #[test]
    fn unavailable_power_stops_a_running_chain() {
        let (mut chain, now) = (Chain::new(), Instant::now());
        let on = chain
            .tick(now, OverlayPower::On, |_| fixture(), chain_ready)
            .unwrap();
        let signals: Vec<_> = started(&on).into_iter().map(Signal::open).collect();
        let gone = chain
            .tick(now, OverlayPower::Unavailable, |_| fixture(), chain_ready)
            .unwrap();
        assert_eq!(
            labels(&gone),
            [
                "NEXT SPHelper",
                "NEXT OSC128",
                "NEXT Overlay Helper",
                "NEXT Overlay Backend"
            ]
        );
        assert!(signals.iter().all(Signal::exited));
    }

    #[test]
    fn exit_is_reported_and_relaunch_waits_for_the_retry_delay() {
        let (mut chain, t0) = (Chain::new(), Instant::now());
        let launch = |worker: Worker| {
            if worker == Worker::OscHost {
                exiting("7")
            } else {
                fixture()
            }
        };
        let on = chain
            .tick(t0, OverlayPower::On, launch, chain_ready)
            .unwrap();
        assert_eq!(started(&on).len(), 4);
        let mut exited_at = None;
        for step in 1..200 {
            // The clock handed to the chain is synthetic; the fixture exits in real time.
            thread::sleep(Duration::from_millis(25));
            let events = chain
                .tick(
                    t0 + Duration::from_millis(step * 20),
                    OverlayPower::On,
                    launch,
                    chain_ready,
                )
                .unwrap();
            if let Some(Event::Exited(worker, status)) =
                events.iter().find(|e| matches!(e, Event::Exited(_, _)))
            {
                assert_eq!((*worker, status.code()), (Worker::OscHost, Some(7)));
                exited_at = Some(step * 20);
                break;
            }
        }
        let exited_at =
            t0 + Duration::from_millis(exited_at.expect("fixture exit was never observed"));
        let waiting = chain
            .tick(
                exited_at + Duration::from_secs(1),
                OverlayPower::On,
                launch,
                chain_ready,
            )
            .unwrap();
        assert!(
            started(&waiting).is_empty(),
            "relaunched before the retry delay"
        );
        let again = chain
            .tick(
                exited_at + RETRY_DELAY,
                OverlayPower::On,
                launch,
                chain_ready,
            )
            .unwrap();
        assert_eq!(labels(&again), ["NEXT OSC128"]);
        chain
            .tick(
                exited_at + RETRY_DELAY + Duration::from_secs(1),
                OverlayPower::Off,
                launch,
                chain_ready,
            )
            .unwrap();
    }

    #[test]
    fn a_missing_executable_does_not_stop_the_other_workers() {
        let (mut chain, now) = (Chain::new(), Instant::now());
        let launch = |worker: Worker| {
            if worker == Worker::HotkeyHelper {
                Command::new(
                    std::env::temp_dir()
                        .join("missing")
                        .join("NEXT SPHelper.exe"),
                )
            } else {
                fixture()
            }
        };
        let on = chain
            .tick(now, OverlayPower::On, launch, chain_ready)
            .unwrap();
        assert_eq!(
            labels(&on),
            ["NEXT Overlay Backend", "NEXT Overlay Helper", "NEXT OSC128"]
        );
        assert!(
            matches!(
                on.as_slice(),
                [
                    Event::Power(OverlayPower::On),
                    Event::Started(Worker::NextOverlayBackend, _),
                    Event::Started(Worker::NextOverlayHelper, _),
                    Event::Started(Worker::OscHost, _),
                    Event::LaunchFailed(Worker::HotkeyHelper, _)
                ]
            ),
            "{on:?}"
        );
        let next = chain
            .tick(
                now + Duration::from_secs(1),
                OverlayPower::On,
                launch,
                chain_ready,
            )
            .unwrap();
        assert!(
            next.is_empty(),
            "a failed launch must be throttled like an exit: {next:?}"
        );
        chain
            .tick(
                now + Duration::from_secs(2),
                OverlayPower::Off,
                launch,
                chain_ready,
            )
            .unwrap();
    }

    #[test]
    fn http_health_verdicts_require_the_expected_service_identity() {
        // The listener stays alive for the probe; only an answering server gets a thread.
        fn listener(
            answer: Option<&'static str>,
        ) -> (SocketAddr, TcpListener, Option<thread::JoinHandle<()>>) {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let addr = listener.local_addr().unwrap();
            let worker = answer.map(|answer| {
                let listener = listener.try_clone().unwrap();
                thread::spawn(move || {
                    let (mut socket, _) = listener.accept().unwrap();
                    // Consume the whole request so the close is a FIN, never a reset.
                    let (mut received, mut block) = (Vec::new(), [0u8; 512]);
                    while !received.windows(4).any(|w| w == b"\r\n\r\n") {
                        let n = socket.read(&mut block).unwrap();
                        if n == 0 {
                            break;
                        }
                        received.extend_from_slice(&block[..n]);
                    }
                    socket.write_all(answer.as_bytes()).unwrap();
                    socket.shutdown(std::net::Shutdown::Write).unwrap();
                    while socket.read(&mut block).map_or(false, |n| n > 0) {}
                })
            });
            (addr, listener, worker)
        }
        let budget = Duration::from_millis(600);
        let backend_response = concat!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\n\r\n",
            "{\"ok\":true,\"service\":\"NEXT Backend\",\"schemaVersion\":1}"
        );
        let (backend, _keep, worker) = listener(Some(backend_response));
        assert_eq!(
            http_ready(backend, "/health", "NEXT Backend", budget),
            Some(true)
        );
        worker.unwrap().join().unwrap();

        let helper_response = concat!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\n\r\n",
            "{\"ok\":true,\"service\":\"NEXT Helper\",\"backend\":\"NEXT Backend\"}"
        );
        let (helper, _keep, worker) = listener(Some(helper_response));
        assert_eq!(
            http_ready(helper, "/health", "NEXT Helper", budget),
            Some(true)
        );
        worker.unwrap().join().unwrap();

        let wrong_identity = concat!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\n\r\n",
            "{\"ok\":true,\"service\":\"NEXT Helper\"}"
        );
        let (wrong, _keep, worker) = listener(Some(wrong_identity));
        assert_eq!(
            http_ready(wrong, "/health", "NEXT Backend", budget),
            Some(false),
            "a different NEXT service must not satisfy this worker's health gate"
        );
        worker.unwrap().join().unwrap();

        let incomplete = concat!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\n\r\n",
            "{\"ok\":true}"
        );
        let (invalid, _keep, worker) = listener(Some(incomplete));
        assert_eq!(
            http_ready(invalid, "/health", "NEXT Backend", budget),
            Some(false)
        );
        worker.unwrap().join().unwrap();

        let (down, _keep, worker) = listener(Some("HTTP/1.1 503 Service Unavailable\r\n\r\n"));
        assert_eq!(
            http_ready(down, "/health", "NEXT Backend", budget),
            Some(false)
        );
        worker.unwrap().join().unwrap();

        // A listener that never answers is not proof of failure.
        let (silent, keep, worker) = listener(None);
        assert_eq!(http_ready(silent, "/health", "NEXT Backend", budget), None);
        worker.map(|w| w.join().unwrap());
        drop(keep);
        let closed = TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap();
        assert_eq!(
            http_ready(closed, "/health", "NEXT Backend", budget),
            Some(false)
        );
        assert!(matches!(port_open(closed.port()), Health::Failed));
        let live = TcpListener::bind("127.0.0.1:0").unwrap();
        assert!(matches!(
            port_open(live.local_addr().unwrap().port()),
            Health::Ready
        ));
    }

    #[test]
    fn children_die_with_their_owner_job() {
        let mut child: Child = fixture().spawn().unwrap();
        let job = Job::kill_on_close().unwrap();
        job.assign(child.id()).unwrap();
        thread::sleep(Duration::from_millis(300));
        assert!(
            child.try_wait().unwrap().is_none(),
            "fixture is not a live child"
        );
        // A job termination carries no fixed exit code; only the timing is the contract.
        let closed = Instant::now();
        drop(job);
        let status = child.wait().unwrap();
        assert!(
            closed.elapsed() < Duration::from_secs(10),
            "child outlived the job: {status:?}"
        );
    }

    #[test]
    fn worker_paths_are_fixed_owner_slots() {
        let root = Path::new(r"C:\App");
        assert_eq!(
            Worker::NextOverlayBackend.path(root),
            PathBuf::from(
                r"C:\App\Overlay On-Screen Control\OSC\NEXT Overlay\Backend\NEXT Backend\NEXT Backend.exe"
            )
        );
        assert_eq!(
            Worker::NextOverlayHelper.path(root),
            PathBuf::from(
                r"C:\App\Overlay On-Screen Control\OSC\NEXT Overlay\NEXT Helper\NEXT Helper.exe"
            )
        );
        assert_eq!(
            Worker::OscHost.path(root),
            PathBuf::from(r"C:\App\Overlay On-Screen Control\NEXT OSC128\NEXT OSC128.exe")
        );
        assert_eq!(
            Worker::HotkeyHelper.path(root),
            PathBuf::from(r"C:\App\NEXT Container\NEXT SPHelper.exe")
        );
    }
}
