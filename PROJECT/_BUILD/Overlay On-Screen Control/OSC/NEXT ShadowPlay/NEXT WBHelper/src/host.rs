use std::{
    ffi::c_void,
    io::{self, Read, Write},
    net::{SocketAddr, TcpStream},
    ptr,
    time::{Duration, Instant},
};
const CONNECT_BUDGET: Duration = Duration::from_millis(500);

// Some(true) = HTTP 200, Some(false) = the service answered otherwise or nobody
// listens on loopback, None = no verdict within the budget (never a failure).
pub(super) fn http_ready(addr: SocketAddr, path: &str, budget: Duration) -> Option<bool> {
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
    let (mut head, mut block, mut reset) = (Vec::new(), [0u8; 256], false);
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return None;
        }
        socket.set_read_timeout(Some(left)).ok()?;
        let n = match socket.read(&mut block) {
            Ok(n) => n,
            // A server that closes with request data still unread resets the
            // link; whatever reached us first is still its answer.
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
        head.extend_from_slice(&block[..n]);
        if let Some(verdict) = std::str::from_utf8(&head).ok().and_then(status_verdict) {
            return Some(verdict);
        }
        if head.len() > 1024 {
            return None;
        }
    }
    match std::str::from_utf8(&head).ok().and_then(status_verdict) {
        Some(verdict) => Some(verdict),
        // The listener accepted the connection but sent no status line.
        None if reset => Some(false),
        None => None,
    }
}

fn status_verdict(head: &str) -> Option<bool> {
    head.lines()
        .next()?
        .split_whitespace()
        .nth(1)
        .map(|code| code == "200")
}

#[link(name = "kernel32")]
extern "system" {

    fn CreateJobObjectW(attr: *const c_void, name: *const u16) -> isize;
    fn SetInformationJobObject(job: isize, class: i32, info: *const c_void, len: u32) -> i32;
    fn OpenProcess(access: u32, inherit: i32, pid: u32) -> isize;
    fn AssignProcessToJobObject(job: isize, process: isize) -> i32;
    fn TerminateJobObject(job: isize, code: u32) -> i32;
    fn CloseHandle(handle: isize) -> i32;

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

// Windows closes the job if this helper exits, including on a crash.
pub(super) struct Job(isize);
impl Job {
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
    // Ends every process of the job and anything they started.
    pub(super) fn terminate(&self) {
        unsafe {
            TerminateJobObject(self.0, 1);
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
