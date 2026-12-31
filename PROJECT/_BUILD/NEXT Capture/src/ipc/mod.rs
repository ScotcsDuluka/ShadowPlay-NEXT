//! One request per connection. Subscribe holds its connection for snapshot events.
mod pipe;
mod protocol;
pub use protocol::handle as process_request;

use crate::{platform, Result, Runtime};
use serde_json::{json, Value};
use std::{
    collections::VecDeque,
    fs::File,
    io::{Read, Write},
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

const MAX: usize = 65536;
const TIMEOUT: Duration = Duration::from_secs(2);

fn frame(value: &Value) -> Result<Vec<u8>> {
    let mut bytes = vec![0; 4];
    serde_json::to_writer(&mut bytes, value).map_err(|_| "invalid_request")?;
    let len = bytes.len() - 4;
    if len > MAX {
        return Err("message_too_large");
    }
    bytes[..4].copy_from_slice(&(len as u32).to_le_bytes());
    Ok(bytes)
}

pub struct Server {
    identity: pipe::Identity,
    slots: Vec<Slot>,
    last_revision: Option<u64>,
}
struct Slot {
    file: File,
    connection: Option<Connection>,
}
struct Connection {
    since: Instant,
    input: Vec<u8>,
    expected: usize,
    answered: bool,
    subscribe: bool,
    pending: VecDeque<Vec<u8>>,
    offset: usize,
}

impl Server {
    pub fn open() -> Result<Self> {
        let identity = pipe::Identity::current()?;
        let mut slots = Vec::new();
        for i in 0..8 {
            slots.push(Slot {
                file: identity.create(i == 0)?,
                connection: None,
            });
        }
        Ok(Self {
            identity,
            slots,
            last_revision: None,
        })
    }

    /// Each slot admits one bounded frame, so there is no extra unbounded command queue.
    pub fn tick(&mut self, rt: &mut Runtime) {
        // Adapter callbacks can change state between pipe requests.
        self.publish(rt);
        for i in 0..self.slots.len() {
            let slot = &mut self.slots[i];
            if slot.step(&self.identity, rt).is_err() {
                slot.reset();
            }
            self.publish(rt);
        }
    }
    fn publish(&mut self, rt: &Runtime) {
        let s = rt.status();
        if self
            .last_revision
            .replace(s.revision)
            .is_none_or(|old| old == s.revision)
        {
            return;
        }
        let event = json!({"version":1,"runtimeId":s.runtime_id,"revision":s.revision,
                    "type":"SnapshotChanged","jobId":s.active_job.as_ref().map(|j|&j.job_id),"snapshot":s});
        for slot in &mut self.slots {
            if let Some(c) = slot.connection.as_mut().filter(|c| c.subscribe) {
                match frame(&event) {
                    Ok(buf) if c.pending.len() < 128 => c.pending.push_back(buf),
                    _ => slot.reset(),
                }
            }
        }
    }
}

impl Slot {
    fn reset(&mut self) {
        pipe::disconnect(&self.file);
        self.connection = None;
    }
    fn step(&mut self, id: &pipe::Identity, rt: &mut Runtime) -> Result<()> {
        if self.connection.is_none() {
            if !pipe::accept(&self.file)? {
                return Ok(());
            }
            id.verify(&self.file, false)?;
            self.connection = Some(Connection {
                since: Instant::now(),
                input: vec![],
                expected: 4,
                answered: false,
                subscribe: false,
                pending: VecDeque::new(),
                offset: 0,
            });
        }
        let c = self.connection.as_mut().unwrap();
        let available = pipe::available(&self.file)?;
        if !c.subscribe && c.since.elapsed() >= TIMEOUT {
            return Err("timeout");
        }
        if !c.answered {
            if available == 0 {
                return Ok(());
            }
            let old = c.input.len();
            c.input.resize(c.expected.min(old + available), 0);
            self.file
                .read_exact(&mut c.input[old..])
                .map_err(|_| "disconnected")?;
            if c.input.len() != c.expected {
                return Ok(());
            }
            if c.expected == 4 {
                let len = u32::from_le_bytes(c.input[..4].try_into().unwrap()) as usize;
                if len == 0 || len > MAX {
                    return Err("invalid_size");
                }
                c.expected = 4 + len;
                // Consume a complete frame in one tick, without blocking on partial input.
                if available < 4-old+len {return Ok(())}
                c.input.resize(c.expected,0);
                self.file.read_exact(&mut c.input[4..]).map_err(|_|"disconnected")?;
            }
            if serde_json::from_slice::<Value>(&c.input[4..]).ok().is_some_and(|v|v["command"]=="ShutdownIdle"){
                let exe=std::env::current_exe().map_err(|_|"identity_unavailable")?;
                let root=exe.parent().and_then(std::path::Path::parent).ok_or("identity_mismatch")?;
                let owner=root.join("NEXT Container").join("NEXT Container User.exe");
                id.verify_client_path(&self.file,&owner)?;
            }
            if rt.status().channel=="Product" && serde_json::from_slice::<Value>(&c.input[4..]).ok().is_some_and(|v|
                matches!(v["command"].as_str(),Some("Start"|"Stop"|"UpdateConfig"|"ListGalleryReceipts"|"GetGalleryReceipt"))) {
                let exe=std::env::current_exe().map_err(|_|"identity_unavailable")?;
                let owner=crate::product_lane::worker_path(&exe)?;
                id.verify_client_path(&self.file,&owner)?;
            }
            let (response, subscribe) = protocol::handle(rt, &c.input[4..]);
            c.answered = true;
            c.subscribe = subscribe;
            c.pending.push_back(frame(&response)?);
        } else if available > 0 {
            return Err("invalid_request");
        }
        if let Some(bytes) = c.pending.front() {
            c.offset += self
                .file
                .write(&bytes[c.offset..])
                .map_err(|_| "disconnected")?;
            if c.offset == bytes.len() {
                c.pending.pop_front();
                c.offset = 0;
            }
        }
        Ok(())
    }
}

fn read(file: &mut File) -> Result<Value> {
    let mut header = [0; 4];
    file.read_exact(&mut header).map_err(|_| "disconnected")?;
    let size = u32::from_le_bytes(header) as usize;
    if size == 0 || size > MAX {
        return Err("invalid_size");
    }
    let mut buf = vec![0; size];
    file.read_exact(&mut buf).map_err(|_| "disconnected")?;
    serde_json::from_slice(&buf).map_err(|_| "invalid_response")
}

pub fn call(command: &str, body: Value) -> Result<(File, Value)> {
    let id = platform::runtime_id()?;
    let bytes = frame(&json!({"version":1,"requestId":id,"command":command,"body":body}))?;
    let (tx, rx) = mpsc::sync_channel(1);
    thread::spawn(move || {
        let result = (|| {
            let mut file = pipe::Identity::current()?.connect()?;
            file.write_all(&bytes).map_err(|_| "disconnected")?;
            let reply = read(&mut file)?;
            if reply["version"] != 1 || reply["requestId"] != id {
                return Err("invalid_response");
            }
            Ok((file, reply))
        })();
        let _ = tx.send(result);
    });
    rx.recv_timeout(TIMEOUT).map_err(|_| "timeout")?
}

/// The Container resolves this fixed executable from its own installation root.
/// HTTP callers cannot choose a pipe, executable, channel or Windows user.
#[derive(Clone)]
pub struct GatewayClient {
    expected: std::path::PathBuf,
}
impl GatewayClient {
    pub fn new(expected: std::path::PathBuf) -> Result<Self> {
        if !expected.is_absolute()
            || !expected
                .file_name()
                .is_some_and(|n| n.eq_ignore_ascii_case("NEXT Capture.exe"))
            || !expected
                .parent()
                .and_then(std::path::Path::file_name)
                .is_some_and(|n| n.eq_ignore_ascii_case("NEXT Capture"))
        {
            return Err("identity_mismatch");
        }
        Ok(Self { expected })
    }
    pub fn channel(&self) -> &'static str {
        crate::paths::channel(&self.expected)
    }
    pub fn owner_present(&self)->Result<bool>{
        crate::platform::owner_present(self.channel(),crate::platform::session_id()?)
    }
    pub fn call(&self, request_id: &str, command: &str, body: Value) -> Result<Value> {
        if !duluka_control::valid_id(request_id)
            || !matches!(
                command,
                "Health"
                    | "Status"
                    | "GetConfig"
                    | "GetCapabilities"
                    | "PreviewPlan"
                    | "UpdateConfig"
                    | "Start"
                    | "Stop"
                    | "ShutdownIdle"
                    | "GetResult"
                    | "GetGalleryReceipt"
                    | "ListGalleryReceipts"
            )
        {
            return Err("invalid_request");
        }
        if !crate::paths::check_file(&self.expected)? {
            return Err("capture_unavailable");
        }
        // Bounded workers, including timed-out synchronous pipe reads.
        use std::sync::atomic::{AtomicUsize, Ordering};
        static ACTIVE: AtomicUsize = AtomicUsize::new(0);
        struct Permit;
        impl Drop for Permit {
            fn drop(&mut self) {
                ACTIVE.fetch_sub(1, Ordering::AcqRel);
            }
        }
        let bytes =
            frame(&json!({"version":1,"requestId":request_id,"command":command,"body":body}))?;
        if ACTIVE.fetch_add(1, Ordering::AcqRel) >= 8 {
            ACTIVE.fetch_sub(1, Ordering::AcqRel);
            return Err("gateway_busy");
        }
        let permit = Permit;
        let expected = self.expected.clone();
        let channel = self.channel();
        let id = request_id.to_owned();
        let (tx, rx) = mpsc::sync_channel(1);
        thread::Builder::new()
            .name("next-capture-gateway".into())
            .spawn(move || {
                let _permit = permit;
                let result = (|| {
                    let identity = pipe::Identity::for_channel(channel)?;
                    let mut file = identity.connect()?;
                    identity.verify_server_path(&file, &expected)?;
                    file.write_all(&bytes).map_err(|_| "disconnected")?;
                    let reply = read(&mut file)?;
                    if reply["version"] != 1 || reply["requestId"] != id {
                        return Err("invalid_response");
                    }
                    Ok(reply)
                })();
                let _ = tx.send(result);
            })
            .map_err(|_| "gateway_unavailable")?;
        rx.recv_timeout(TIMEOUT).map_err(|_| "timeout")?
    }
}
pub fn read_event(file: &mut File) -> Result<Value> {
    read(file)
}
