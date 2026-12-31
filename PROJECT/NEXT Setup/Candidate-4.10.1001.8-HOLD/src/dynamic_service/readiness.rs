//! Read-only RC107 health checks. Authenticate the endpoint owners before
//! sending any request. Neither operation selects a Build or grants access.
use super::{
    dynamic_handoff, dynamic_service, err, startup_elevation, windows_preflight, R, SERVICE, WORKER,
};
use next_rust_setup::legacy_migration::orphan_owned_processes;
use std::{
    ffi::c_void,
    io::{self, Read, Write},
    net::{SocketAddr, TcpStream},
    os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
    path::Path,
    ptr,
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::{HANDLE, WAIT_TIMEOUT, FILETIME, INVALID_HANDLE_VALUE},
    Security::{GetTokenInformation, TokenElevation, TOKEN_QUERY},
    Storage::FileSystem::SYNCHRONIZE,
    System::{
        Pipes::GetNamedPipeServerProcessId,
        Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS},
        Threading::{
            OpenProcess, OpenProcessToken, QueryFullProcessImageNameW, WaitForSingleObject, GetProcessTimes,
            PROCESS_QUERY_LIMITED_INFORMATION,
        },
    },
};

const CONTROL: &str = r"\\.\pipe\Duluka.ShadowPlay.Next.Control.v1";
const PORT: u16 = 59012;
const TIMEOUT: Duration = Duration::from_secs(2);

pub(super) struct Peer {
    handle: OwnedHandle,
    pid: u32,
}

impl Peer {
    fn open(pid: u32, image: &Path) -> R<Self> {
        let raw = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | SYNCHRONIZE, 0, pid) };
        if raw.is_null() {
            return Err(io::Error::last_os_error().into());
        }
        let handle = unsafe { OwnedHandle::from_raw_handle(raw) };
        let mut path = vec![0u16; 32768];
        let mut n = path.len() as u32;
        if unsafe { QueryFullProcessImageNameW(raw, 0, path.as_mut_ptr(), &mut n) } == 0 {
            return Err(io::Error::last_os_error().into());
        }
        if !String::from_utf16(&path[..n as usize])?
            .eq_ignore_ascii_case(image.to_str().ok_or("Invalid image path")?)
        {
            return Err(err("Unexpected readiness endpoint executable"));
        }
        let peer = Self { handle, pid };
        peer.live()?;
        Ok(peer)
    }

    fn live(&self) -> R<()> {
        if unsafe { WaitForSingleObject(self.handle.as_raw_handle(), 0) } != WAIT_TIMEOUT {
            return Err(err("Readiness endpoint process exited"));
        }
        Ok(())
    }

    fn desktop(&self, root:&Path) -> R<()> {
        let process = self.handle.as_raw_handle();
        let identity=startup_elevation::desktop_identity()?;
        let (observed,full_admin)=startup_elevation::desktop_owner_mode()?;
        if observed!=identity{return Err(err("Desktop owner changed during readiness"))}
        startup_elevation::verify_peer(
            process,
            self.pid,
            &identity,
            false,
        )?;
        let mut raw = ptr::null_mut();
        if unsafe { OpenProcessToken(process, TOKEN_QUERY, &mut raw) } == 0 {
            return Err(io::Error::last_os_error().into());
        }
        let token = unsafe { OwnedHandle::from_raw_handle(raw) };
        let (mut elevated, mut bytes) = (0u32, 0u32);
        if unsafe {
            GetTokenInformation(
                token.as_raw_handle(),
                TokenElevation,
                (&mut elevated as *mut u32).cast(),
                4,
                &mut bytes,
            )
        } == 0
            || bytes != 4

        {
            return Err(err("Container User requires the limited desktop token"));
        }
        if full_admin {
            if !startup_elevation::admin_only_compatibility_compiled() || !super::worker_token::observe(token.as_raw_handle())?.constrained() {
                return Err(err("Restricted Container User token is not proven"));
            }
            supervisor(root,self,&identity)?;
        } else if elevated!=0 {
            return Err(err("Container User requires the limited desktop token"));
        }
        Ok(())
    }
}
fn created(peer:&Peer)->R<u64>{
    let(mut creation,mut exit,mut kernel,mut user)=(FILETIME::default(),FILETIME::default(),FILETIME::default(),FILETIME::default());
    if unsafe{GetProcessTimes(peer.handle.as_raw_handle(),&mut creation,&mut exit,&mut kernel,&mut user)}==0{return Err(io::Error::last_os_error().into())}
    Ok((creation.dwHighDateTime as u64)<<32|creation.dwLowDateTime as u64)
}
fn parent_pid(peer:&Peer)->R<u32>{
    peer.live()?;
    let raw=unsafe{CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS,0)};
    if raw==INVALID_HANDLE_VALUE||raw.is_null(){return Err(io::Error::last_os_error().into())}
    let snap=unsafe{OwnedHandle::from_raw_handle(raw)};
    let mut row=PROCESSENTRY32W::default();row.dwSize=std::mem::size_of::<PROCESSENTRY32W>() as u32;
    if unsafe{Process32FirstW(snap.as_raw_handle(),&mut row)}==0{return Err(io::Error::last_os_error().into())}
    loop{
        if row.th32ProcessID==peer.pid {peer.live()?;return Ok(row.th32ParentProcessID)}
        if unsafe{Process32NextW(snap.as_raw_handle(),&mut row)}==0{break}
    }
    Err(err("Verified worker parent process not found"))
}
fn supervisor(root:&Path,worker:&Peer,id:&startup_elevation::Identity)->R<()>{
    // The installed image pin and actual process owner are checked separately
    // from the task. Do not adopt an arbitrary elevated or orphan process.
    let _image=super::pinned_bootstrap(root)?.ok_or("Missing signed worker bootstrap")?;
    let expected=root.join(super::BOOTSTRAP);
    let mut found=None;
    for p in orphan_owned_processes(root)?{
        if !p.image.file_name().and_then(|n|n.to_str()).is_some_and(|n|n.eq_ignore_ascii_case("NEXT Container User Bootstrap.exe")){continue}
        if found.is_some(){return Err(err("Ambiguous restricted worker bootstrap"))}
        found=Some(Peer::open(p.pid,&expected)?);
    }
    let host=found.ok_or("Restricted worker bootstrap is not running")?;
    startup_elevation::verify_peer(host.handle.as_raw_handle(),host.pid,id,true)?;
    if host.pid==worker.pid || parent_pid(worker)?!=host.pid || created(&host)?>created(worker)? {
        return Err(err("Restricted worker does not belong to the verified bootstrap"));
    }
    host.live()?;
    worker.live()
}

pub(super) fn worker_process(root: &Path) -> R<Option<Peer>> {
    let expected = root.join(WORKER);
    let mut found = None;
    for p in orphan_owned_processes(root)? {
        if !p
            .image
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.eq_ignore_ascii_case("NEXT Container User.exe"))
        {
            continue;
        }
        if found.is_some() {
            return Err(err("Ambiguous Container User process"));
        }
        let peer = Peer::open(p.pid, &expected)?;
        peer.desktop(root)?;
        found = Some(peer);
    }
    Ok(found)
}

fn service_pipe(pipe: HANDLE, pid: u32) -> R<()> {
    let mut server = 0u32;
    if unsafe { GetNamedPipeServerProcessId(pipe, &mut server) } == 0 || server != pid || pid == 0 {
        return Err(err("Control endpoint PID differs from SCM"));
    }
    Ok(())
}

pub(super) fn ping(pid: u32) -> R<()> {
    let handle = step("Open control pipe", dynamic_handoff::connect(CONTROL))?;
    let pipe = handle.as_raw_handle();
    service_pipe(pipe, pid)?;
    let mut request = *br#"{"v":1,"command":"core.ping"}"#;
    let pong = b"{\"v\":1,\"ok\":true,\"result\":\"pong\"}\n";
    let mut response = [0u8; 64];
    let deadline = Instant::now() + TIMEOUT;
    step("Write harmless health request", dynamic_handoff::transfer(pipe, &mut request, true, deadline))?;
    step("Read health response", dynamic_handoff::transfer(pipe, &mut response[..pong.len()], false, deadline))?;
    service_pipe(pipe, pid)?;
    if &response[..pong.len()] != pong {
        return Err(err("NEXT Container ping failed"));
    }
    Ok(())
}

#[link(name = "iphlpapi")]
unsafe extern "system" {
    fn GetExtendedTcpTable(
        table: *mut c_void,
        size: *mut u32,
        sort: i32,
        family: u32,
        class: i32,
        reserved: u32,
    ) -> u32;
}

// MIB_TCPTABLE_OWNER_PID, AF_INET. Match the server side of this exact
// established connection, not merely a listener on the expected port.
fn server_owner(words: &[u32], port: u16, client: u16, pid: u32) -> bool {
    let Some((&count, rows)) = words.split_first() else {
        return false;
    };
    let Some(rows) = rows.get(..(count as usize).saturating_mul(6)) else {
        return false;
    };
    let addr = u32::from_ne_bytes([127, 0, 0, 1]);
    let prefix = [5, addr, port.to_be() as u32, addr, client.to_be() as u32];
    let mut matches = rows.chunks_exact(6).filter(|row| row[..5] == prefix);
    pid != 0 && matches.next().is_some_and(|row| row[5] == pid) && matches.next().is_none()
}

fn bind_connection(stream: &TcpStream, pid: u32) -> R<()> {
    let client = stream.local_addr()?.port();
    let mut n = 65536u32;
    for _ in 0..3 {
        if !(4..=16_777_216).contains(&n) {
            break;
        }
        let mut rows = vec![0u32; (n as usize).div_ceil(4)];
        // TCP_TABLE_OWNER_PID_CONNECTIONS = 4.
        match unsafe { GetExtendedTcpTable(rows.as_mut_ptr().cast(), &mut n, 0, 2, 4, 0) } {
            122 => continue, // ERROR_INSUFFICIENT_BUFFER
            0 if server_owner(&rows, PORT, client, pid) => return Ok(()),
            _ => break,
        }
    }
    Err(err(
        "The Container User status socket does not belong to the verified worker",
    ))
}

fn status(raw: &[u8]) -> R<()> {
    let (headers, body) = std::str::from_utf8(raw)?
        .split_once("\r\n\r\n")
        .ok_or("Incomplete status response")?;
    let mut lines = headers.split("\r\n");
    if lines.next() != Some("HTTP/1.1 200 OK") {
        return Err(err("Container User unavailable"));
    }
    let mut size = None;
    for header in lines {
        let (key, value) = header.split_once(':').ok_or("Invalid status header")?;
        if key.eq_ignore_ascii_case("transfer-encoding") {
            return Err(err("Unexpected status encoding"));
        }
        if key.eq_ignore_ascii_case("content-length")
            && size.replace(value.trim().parse::<usize>()?).is_some()
        {
            return Err(err("Duplicate status length"));
        }
    }
    if size != Some(body.len()) {
        return Err(err("Incomplete Container User status"));
    }
    let data: serde_json::Value = serde_json::from_str(body)?;
    // Global-only is a healthy locked worker. Authorization is independent of
    // readiness and must never be fabricated for an absent Build.
    if data["ok"] != true || data["testMode"] != false || !data["buildAuthorized"].is_boolean() {
        return Err(err("Invalid Container User health response"));
    }
    Ok(())
}

fn http(worker: &Peer) -> R<()> {
    let endpoint = SocketAddr::from(([127, 0, 0, 1], PORT));
    let mut stream = TcpStream::connect_timeout(&endpoint, TIMEOUT)?;
    let deadline = Instant::now() + TIMEOUT;
    bind_connection(&stream, worker.pid)?;
    worker.live()?;
    stream.set_write_timeout(Some(TIMEOUT))?;
    stream.write_all(
        b"GET /v1/status HTTP/1.1\r\nHost: 127.0.0.1:59012\r\nConnection: close\r\n\r\n",
    )?;
    let mut reply = Vec::new();
    let mut buf = [0; 4096];
    loop {
        stream.set_read_timeout(Some(deadline.saturating_duration_since(Instant::now())))?;
        let n = stream.read(&mut buf)?;
        if n == 0 {
            break;
        }
        if reply.len() + n > 65536 {
            return Err(err("Oversized Container User status"));
        }
        reply.extend_from_slice(&buf[..n]);
    }
    status(&reply)?;
    worker.live()
}

// Preserve the original checks, but identify which Windows operation failed.
fn step<T>(name: &str, result: R<T>) -> R<T> {
    result.map_err(|e| err(&format!("{name}: {e}")))
}

pub(super) fn probe(root: &Path, require_worker: bool) -> R<()> {
    let _image = step("Service image", dynamic_handoff::lock_image(&root.join(SERVICE)))?;
    step("SCM / service SID", dynamic_service::verify_active(root))?;
    let pid = step("SCM query", windows_preflight::query_service())?
        .ok_or("Missing SCM registration")?.pid;
    let service = step("Service process identity", Peer::open(pid, &root.join(SERVICE)))?;
    step("Service control ping", ping(pid))?;
    if require_worker {
        let _worker = step("Worker image", dynamic_handoff::lock_image(&root.join(WORKER)))?;
        let peer = step("Worker process / desktop identity", worker_process(root))?
            .ok_or("Container User is not running")?;
        step("Worker status endpoint", http(&peer))?;
        step("Worker desktop recheck", peer.desktop(root))?;
        step("Worker liveness", peer.live())?;
    }
    step("SCM / service SID recheck", dynamic_service::verify_active(root))?;
    if step("SCM final query", windows_preflight::query_service())?.is_none_or(|s| s.pid != pid) {
        return Err(err("SCM service changed during readiness check"));
    }
    step("Service liveness", service.live())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_requires_live_product_response_and_accepts_global_without_build() {
        let check = |body: &str| {
            status(
                format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{}",
                    body.len(),
                    body
                )
                .as_bytes(),
            )
        };
        check(r#"{"ok":true,"testMode":false,"buildAuthorized":false,"state":"locked"}"#).unwrap();
        check(r#"{"ok":true,"testMode":false,"buildAuthorized":true}"#).unwrap();
        for body in [
            r#"{"ok":true}"#,
            r#"{"ok":false,"testMode":false,"buildAuthorized":true}"#,
            r#"{"ok":true,"testMode":true,"buildAuthorized":false}"#,
            "Running",
            "",
        ] {
            assert!(check(body).is_err());
        }
        assert!(status(b"HTTP/1.1 200 OK\r\nContent-Length: 128\r\n\r\n{}").is_err());
        assert!(
            status(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nContent-Length: 2\r\n\r\n{}").is_err()
        );
    }

    #[test]
    fn status_requires_unique_exact_established_socket_owner() {
        let addr = u32::from_ne_bytes([127, 0, 0, 1]);
        let mut row = vec![
            1,
            5,
            addr,
            PORT.to_be() as u32,
            addr,
            45000u16.to_be() as u32,
            52,
        ];
        assert!(server_owner(&row, PORT, 45000, 52));
        assert!(!server_owner(&row, PORT, 45000, 55));
        assert!(!server_owner(&row, PORT, 45001, 52));
        assert!(!server_owner(&row[..5], PORT, 45000, 52));
        row.extend_from_within(1..);
        row[0] = 2;
        assert!(!server_owner(&row, PORT, 45000, 52));
        row[0] = 1;
        row[1] = 2;
        assert!(!server_owner(&row, PORT, 45000, 52));
    }
}
