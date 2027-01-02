//! Dynamic Setup IPC v1. No shell-controlled channel, disk grant, bearer or
//! user data directory override. Account consumes the ticket once. The inner UI
//! receives only a validated result over an inherited pipe and independently
//! binds its observed bootstrap digest to the signed catalog.
#![allow(dead_code)] // Shared source, each executable uses one end of the protocol.

use crate::{
    protected_stage,
    startup_elevation::{self, Identity},
};
use next_rust_setup::dynamic_plan::{Channel, Version, TICKET_TTL};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    env,
    ffi::OsString,
    fs::{self, File},
    io::{self, Write},
    os::windows::{
        ffi::OsStringExt,
        fs::{MetadataExt, OpenOptionsExt},
        io::{AsRawHandle, FromRawHandle, OwnedHandle},
    },
    path::{Path, PathBuf},
    process::Child,
    ptr,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use windows_sys::Win32::{
    Foundation::{
        ERROR_IO_PENDING, ERROR_PIPE_BUSY, HANDLE, INVALID_HANDLE_VALUE, WAIT_OBJECT_0,
        WAIT_TIMEOUT,
    },
    Storage::FileSystem::{
        CreateFileW, ReadFile, WriteFile, FILE_FLAG_OVERLAPPED, OPEN_EXISTING,
        SECURITY_IDENTIFICATION, SECURITY_SQOS_PRESENT, SYNCHRONIZE,
    },
    System::{
        Console::{GetStdHandle, STD_ERROR_HANDLE, STD_INPUT_HANDLE},
        Diagnostics::ToolHelp::{
            CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
            TH32CS_SNAPPROCESS,
        },
        Pipes::{GetNamedPipeServerProcessId, PeekNamedPipe, WaitNamedPipeW},
        Threading::{
            CreateEventW, OpenProcess, QueryFullProcessImageNameW,
            WaitForSingleObject, PROCESS_QUERY_LIMITED_INFORMATION,
        },
        IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED},
    },
};
type R<T> = Result<T, Box<dyn std::error::Error>>;
fn fail(s: &str) -> Box<dyn std::error::Error> {
    io::Error::other(s).into()
}
fn now() -> R<u64> {
    Ok(SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs())
}
const MAX_FRAME: usize = 32768;
const MAX_INNER: usize = 2048;
const MAX_IMAGE: u64 = 64 * 1024 * 1024;
const DENIED: &str =
    "Setup authorization is invalid, expired or already used. Select the build again in Launcher.";

#[derive(Serialize, Deserialize, Clone)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Redeemed {
    #[serde(default,skip_serializing_if="Option::is_none")]
    pub marker: Option<Marker>,
    #[serde(default,skip_serializing_if="Option::is_none")]
    pub build_sign: Option<next_rust_setup::identity_transaction::dynamic::BuildSignBinding>,
    pub channel: String,
    pub version: String,
    pub catalog_sha256: String,
    pub setup_sha256: String,
    pub expires_at: u64,
    #[serde(default)]
    pub orchestrated: bool,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Reply {
    ok: bool,
    body: Redeemed,
}
#[derive(Serialize, Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct Context {
    pub setup_sha256: String,
    pub setup_size: u64,
    pub grant: Option<Redeemed>,
}
#[derive(Serialize,Deserialize,Clone,Debug,PartialEq,Eq)]
pub enum Requested { Install, Update, Uninstall }
#[derive(Serialize,Deserialize,Clone,Debug,PartialEq,Eq)]
pub enum Target { Global, Build }
#[derive(Serialize,Deserialize,Clone)]
#[serde(deny_unknown_fields)]
pub struct Marker { pub source:String, pub action:Requested, pub target:Target, pub tag:Option<String> }
impl Redeemed {
    // Compare the redeemed intent with the sealed identity after recovery.
    // Do not reinterpret stale Update/Uninstall requests as a fresh Install.
    pub fn check_operation(&self, installed:Option<&(String,String)>)->R<()> {
        let (channel,version)=installed.ok_or(DENIED)?;
        if !self.marker_valid(){return Err(fail(DENIED))}
        let ok=match self.marker.as_ref().map(|m| &m.action) {
            Some(Requested::Install)=>channel!=&self.channel,
            Some(Requested::Update)=>self.channel=="GLOBAL" || channel==&self.channel,
            Some(Requested::Uninstall)=>channel==&self.channel && version==&self.version,
            None=>false,
        };
        if !ok{return Err(fail("Installed version changed. Retry from Launcher."))}
        Ok(())
    }
    fn marker_valid(&self)->bool {
        self.orchestrated && self.marker.as_ref().is_some_and(|m| m.source=="Launcher" && match m.target {
            Target::Global=>self.build_sign.is_none() && self.channel=="GLOBAL" && m.action==Requested::Update && m.tag.is_none(),
            Target::Build=>(match &self.build_sign {
                None=>matches!(self.channel.as_str(),"CBT1"|"CBTTEST"),
                Some(p)=>p.valid() && matches!(self.channel.as_str(),"CBT1"|"CBTTEST"|"STABLE"|"OBT")
                    && m.action!=Requested::Uninstall,
            }) && m.tag.as_deref()==Some(format!("{}_{}_{}",self.channel,self.version,self.channel).as_str())
        })
    }
}
fn digest(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|b| b.is_ascii_digit() || matches!(b, b'a'..=b'f'))
}
fn validate(g: &Redeemed, sha: &str, at: u64) -> R<()> {
    if !g.marker_valid() || Channel::parse(&g.channel).is_err()
        || Version::parse(&g.version).is_err()
        || !digest(&g.catalog_sha256)
        || !digest(&g.setup_sha256)
        || g.setup_sha256 != sha
        || g.expires_at <= at
        || g.expires_at - at > TICKET_TTL
    {
        return Err(fail(DENIED));
    }
    Ok(())
}
fn parse_response(data: &[u8], sha: &str, at: u64) -> R<Redeemed> {
    // Never display arbitrary account service text or JSON parser diagnostics.
    let reply: Reply = serde_json::from_slice(data).map_err(|_| fail(DENIED))?;
    if !reply.ok {
        return Err(fail(DENIED));
    }
    validate(&reply.body, sha, at)?;
    Ok(reply.body)
}

pub fn product() -> R<PathBuf> {
    Ok(next_rust_setup::windows_preflight::program_files()?
        .join("Duluka Studios™")
        .join("ShadowPlay NEXT"))
}
pub fn local_appdata() -> R<PathBuf> {
    #[link(name = "shell32")]
    unsafe extern "system" {
        fn SHGetFolderPathW(
            hwnd: HANDLE,
            folder: i32,
            token: HANDLE,
            flags: u32,
            path: *mut u16,
        ) -> i32;
    }
    let mut buf = [0u16; 260];
    if unsafe { SHGetFolderPathW(ptr::null_mut(), 0x1c, ptr::null_mut(), 0, buf.as_mut_ptr()) } < 0
    {
        return Err(fail("Windows Local AppData unavailable"));
    }
    let n = buf
        .iter()
        .position(|c| *c == 0)
        .ok_or_else(|| fail("Invalid Local AppData"))?;
    let path = PathBuf::from(OsString::from_wide(&buf[..n]));
    if !path.is_absolute() {
        return Err(fail("Absolute Local AppData required"));
    }
    Ok(path)
}
fn cached_setup(sha: &str) -> R<PathBuf> {
    Ok(local_appdata()?
        .join(r"ShadowPlay NEXT\Setup\Dynamic")
        .join(format!("NEXT Dynamic Setup-{sha}.exe")))
}
fn exact_path(path: &Path, expected: &Path) -> bool {
    path.to_str()
        .zip(expected.to_str())
        .is_some_and(|(p, e)| p.eq_ignore_ascii_case(e))
}
pub fn lock_image(path: &Path) -> R<File> {
    let m = fs::symlink_metadata(path)?;
    if !m.is_file() || m.file_attributes() & 0x400 != 0 {
        return Err(fail("Unsafe application image"));
    }
    let image = fs::OpenOptions::new()
        .read(true)
        .share_mode(1)
        .custom_flags(0x00200000)
        .open(path)?;
    let m = image.metadata()?;
    if !m.is_file() || m.file_attributes() & 0x400 != 0 {
        return Err(fail("Linked application image"));
    }
    use windows_sys::Win32::Storage::FileSystem::{GetFileInformationByHandle,BY_HANDLE_FILE_INFORMATION};
    let mut info=std::mem::MaybeUninit::<BY_HANDLE_FILE_INFORMATION>::uninit();
    if unsafe{GetFileInformationByHandle(image.as_raw_handle(),info.as_mut_ptr())}==0{return Err(io::Error::last_os_error().into())}
    if unsafe{info.assume_init()}.nNumberOfLinks!=1{return Err(fail("Expected a single-link image"))}
    Ok(image)
}
pub fn image_identity(file: &File) -> R<(String, u64)> {
    let size = file.metadata()?.len();
    if !(1..=MAX_IMAGE).contains(&size) {
        return Err(fail("Invalid Setup image length"));
    }
    let mut hash = Sha256::new();
    if io::copy(&mut &*file, &mut hash)? != size {
        return Err(fail("Incomplete Setup image"));
    }
    Ok((format!("{:x}", hash.finalize()), size))
}

fn owned(raw: HANDLE) -> io::Result<OwnedHandle> {
    if raw.is_null() || raw == INVALID_HANDLE_VALUE {
        return Err(io::Error::last_os_error());
    }
    Ok(unsafe { OwnedHandle::from_raw_handle(raw) })
}
fn process_path(process: HANDLE) -> R<PathBuf> {
    let mut buf = vec![0u16; 32768];
    let mut len = buf.len() as u32;
    if unsafe { QueryFullProcessImageNameW(process, 0, buf.as_mut_ptr(), &mut len) } == 0 {
        return Err(io::Error::last_os_error().into());
    }
    Ok(PathBuf::from(OsString::from_wide(&buf[..len as usize])))
}
fn pipe_server(pipe: HANDLE) -> R<u32> {
    let mut pid = 0;
    if unsafe { GetNamedPipeServerProcessId(pipe, &mut pid) } == 0 || pid == 0 {
        return Err(fail(
            "Setup requires a Windows pipe with an identified local server",
        ));
    }
    Ok(pid)
}
fn process(pid: u32) -> io::Result<OwnedHandle> {
    owned(unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | SYNCHRONIZE, 0, pid) })
}
fn peer(pipe: HANDLE, id: &Identity, parent: bool) -> R<(OwnedHandle, PathBuf)> {
    let pid = pipe_server(pipe)?;
    if parent && pid != parent_pid(std::process::id())? {
        return Err(fail("Setup pipe server differs from the parent process"));
    }
    let handle = process(pid)?;
    let p = handle.as_raw_handle();
    startup_elevation::verify_peer(p, pid, id, parent)?;
    let path = process_path(p)?;
    if pipe_server(pipe)? != pid || unsafe { WaitForSingleObject(p, 0) } != WAIT_TIMEOUT {
        return Err(fail("Peer process unavailable"));
    }
    Ok((handle, path))
}
pub(crate) fn connect(name: &str) -> R<OwnedHandle> {
    let w: Vec<u16> = name.encode_utf16().chain(Some(0)).collect();
    let end = Instant::now() + Duration::from_secs(3);
    loop {
        // The mask excludes FILE_CREATE_PIPE_INSTANCE. The server can only
        // identify the elevated client, never impersonate the elevated token.
        let raw = unsafe {
            CreateFileW(
                w.as_ptr(),
                0x0012019B,
                0,
                ptr::null(),
                OPEN_EXISTING,
                FILE_FLAG_OVERLAPPED | SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION,
                ptr::null_mut(),
            )
        };
        if raw != INVALID_HANDLE_VALUE {
            return Ok(owned(raw)?);
        }
        let e = io::Error::last_os_error();
        if e.raw_os_error() != Some(ERROR_PIPE_BUSY as i32) || Instant::now() >= end {
            return Err(e.into());
        }
        unsafe {
            WaitNamedPipeW(w.as_ptr(), 200);
        }
    }
}
pub(crate) fn transfer(h: HANDLE, mut buf: &mut [u8], write: bool, deadline: Instant) -> R<()> {
    while !buf.is_empty() {
        let ms = deadline
            .saturating_duration_since(Instant::now())
            .as_millis()
            .min(30000) as u32;
        if ms == 0 {
            return Err(io::Error::from(io::ErrorKind::TimedOut).into());
        }
        let event = owned(unsafe { CreateEventW(ptr::null(), 1, 0, ptr::null()) })?;
        let mut ov = OVERLAPPED {
            hEvent: event.as_raw_handle(),
            ..Default::default()
        };
        let mut got = 0;
        let ok = unsafe {
            if write {
                WriteFile(h, buf.as_ptr(), buf.len() as u32, &mut got, &mut ov)
            } else {
                ReadFile(h, buf.as_mut_ptr(), buf.len() as u32, &mut got, &mut ov)
            }
        };
        if ok == 0 {
            let e = io::Error::last_os_error();
            if e.raw_os_error() != Some(ERROR_IO_PENDING as i32) {
                return Err(e.into());
            }
            if unsafe { WaitForSingleObject(ov.hEvent, ms) } != WAIT_OBJECT_0 {
                // Drain cancelled I/O before dropping the borrowed buffer/event.
                unsafe {
                    CancelIoEx(h, &ov);
                    GetOverlappedResult(h, &ov, &mut got, 1);
                }
                return Err(io::Error::from(io::ErrorKind::TimedOut).into());
            }
            if unsafe { GetOverlappedResult(h, &ov, &mut got, 0) } == 0 {
                return Err(io::Error::last_os_error().into());
            }
        }
        if got == 0 || got as usize > buf.len() {
            return Err(io::Error::from(io::ErrorKind::UnexpectedEof).into());
        }
        buf = &mut buf[got as usize..];
    }
    Ok(())
}
fn frame_len(header: [u8; 4], max: usize) -> R<usize> {
    let n = u32::from_le_bytes(header) as usize;
    if !(1..=max).contains(&n) {
        return Err(fail("Invalid Setup frame length"));
    }
    Ok(n)
}
fn exchange(h: HANDLE, ticket: &str, sha: &str) -> R<Redeemed> {
    if !startup_elevation::valid_nonce(ticket) {
        return Err(fail(DENIED));
    }
    // Send exactly one command. An ambiguous write/read failure is never replayed.
    let mut request =
        format!(r#"{{"v":1,"command":"setup_redeem","payload":{{"ticket":"{ticket}"}}}}"#)
            .into_bytes();
    let mut header = (request.len() as u32).to_le_bytes();
    let deadline = Instant::now() + Duration::from_secs(25);
    transfer(h, &mut header, true, deadline)?;
    let sent = transfer(h, &mut request, true, deadline);
    request.fill(0);
    sent?;
    transfer(h, &mut header, false, deadline)?;
    let mut response = vec![0; frame_len(header, MAX_FRAME)?];
    transfer(h, &mut response, false, deadline)?;
    let result = parse_response(&response, sha, now()?);
    response.fill(0);
    result
}
pub fn redeem(id: &Identity, ticket: &str, exe: &Path, sha: &str) -> R<Redeemed> {
    if !startup_elevation::elevated()?
        || startup_elevation::desktop_identity()? != *id
        || !digest(sha)
        || !exact_path(exe, &cached_setup(sha)?)
    {
        return Err(fail(DENIED));
    }
    let expected = product()?.join(r"NEXT Container\NEXT Container User.exe");
    let _dirs = protected_stage::lock_parent_chain(expected.parent().ok_or_else(|| fail(DENIED))?)?;
    let _file = lock_image(&expected)?;
    let pipe = connect(&format!(
        r"\\.\pipe\Duluka.ShadowPlay.Next.Account.v1.{}",
        id.session
    ))?;
    let (_process, actual) = peer(pipe.as_raw_handle(), id, false)?;
    if !exact_path(&actual, &expected) {
        return Err(fail("Unrecognized Account pipe server"));
    }
    exchange(pipe.as_raw_handle(), ticket, sha)
}

fn enumerate_processes(mut f: impl FnMut(&PROCESSENTRY32W)) -> R<()> {
    let snapshot = owned(unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) })?;
    let mut item = PROCESSENTRY32W {
        dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
        ..Default::default()
    };
    let mut found = unsafe { Process32FirstW(snapshot.as_raw_handle(), &mut item) };
    while found != 0 {
        f(&item);
        found = unsafe { Process32NextW(snapshot.as_raw_handle(), &mut item) };
    }
    let err = io::Error::last_os_error();
    if err.raw_os_error() != Some(18) {
        return Err(err.into());
    } // ERROR_NO_MORE_FILES
    Ok(())
}
fn parent_pid(pid: u32) -> R<u32> {
    let mut parent = 0;
    enumerate_processes(|item| {
        if item.th32ProcessID == pid {
            parent = item.th32ParentProcessID
        }
    })?;
    if parent == 0 {
        return Err(fail("Missing Setup parent"));
    }
    Ok(parent)
}
fn launchers(id: &Identity) -> R<Vec<OwnedHandle>> {
    let expected = product()?.join("Launcher.exe");
    let mut handles = Vec::new();
    enumerate_processes(|item| {
        let name = &item.szExeFile;
        let n = name.iter().position(|&c| c == 0).unwrap_or(name.len());
        if !String::from_utf16_lossy(&name[..n]).eq_ignore_ascii_case("Launcher.exe") {
            return;
        }
        let pid = item.th32ProcessID;
        let Ok(proc) = process(pid) else { return };
        let p = proc.as_raw_handle();
        if process_path(p).is_ok_and(|path| exact_path(&path, &expected))
            && startup_elevation::verify_peer(p, pid, id, false).is_ok()
            && unsafe { WaitForSingleObject(p, 0) } == WAIT_TIMEOUT
        {
            handles.push(proc);
        }
    })?;
    Ok(handles)
}
fn retire_launcher(id: &Identity, grant: &Redeemed) -> R<()> {
    // A legacy ready event is not evidence of Container orchestration.
    if !grant.orchestrated {return Err(fail(DENIED))}
    let until=Instant::now()+Duration::from_secs(30);
    loop {
        if now()? >= grant.expires_at { return Err(fail(DENIED)); }
        if launchers(id)?.is_empty(){return Ok(())}
        if Instant::now()>=until{return Err(fail("Launcher has not closed. No installation started."))}
        std::thread::sleep(Duration::from_millis(100));
    }
}
#[cfg(test)]
use windows_sys::Win32::System::Threading::{OpenEventW, SetEvent, EVENT_MODIFY_STATE};
#[cfg(test)]
fn signal_and_wait(name: &str, expires_at: u64, handles: &[OwnedHandle]) -> R<()> {
    if handles.is_empty() {
        return Err(fail("Original Launcher is no longer running"));
    }
    let w: Vec<u16> = name.encode_utf16().chain(Some(0)).collect();
    let ready = owned(unsafe { OpenEventW(EVENT_MODIFY_STATE, 0, w.as_ptr()) })?;
    if now()? >= expires_at {
        return Err(fail(DENIED));
    }
    // An event is a cue only. Never use it to accept a grant or select roles.
    if unsafe { SetEvent(ready.as_raw_handle()) } == 0 {
        return Err(io::Error::last_os_error().into());
    }
    drop(ready);
    let end = Instant::now() + Duration::from_secs(30);
    for handle in handles {
        let ms = end.saturating_duration_since(Instant::now()).as_millis() as u32;
        if unsafe { WaitForSingleObject(handle.as_raw_handle(), ms) } != WAIT_OBJECT_0 {
            return Err(fail(
                "Launcher has not closed. No installation was started.",
            ));
        }
    }
    Ok(())
}

// Bound waiting on both inherited pipes. The server side is the elevated parent,
// on the other end only its exact protected child inherits the client handles.
fn wait_for_data(pipe: HANDLE, need: usize, until: Instant) -> R<()> {
    loop {
        let mut n = 0;
        if unsafe {
            PeekNamedPipe(
                pipe,
                ptr::null_mut(),
                0,
                ptr::null_mut(),
                &mut n,
                ptr::null_mut(),
            )
        } == 0
        {
            return Err(io::Error::last_os_error().into());
        }
        if n as usize >= need {
            return Ok(());
        }
        if Instant::now() >= until {
            return Err(fail("Protected Setup handoff timed out"));
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}
fn read_child(pipe: HANDLE, buf: &mut [u8], until: Instant) -> R<()> {
    wait_for_data(pipe, buf.len(), until)?;
    let mut got = 0;
    if unsafe {
        ReadFile(
            pipe,
            buf.as_mut_ptr(),
            buf.len() as u32,
            &mut got,
            ptr::null_mut(),
        )
    } == 0
        || got as usize != buf.len()
    {
        return Err(fail("Incomplete protected Setup frame"));
    }
    Ok(())
}
fn decode_context(data: &[u8], sha: &str, size: u64) -> R<Context> {
    let ctx: Context =
        serde_json::from_slice(data).map_err(|_| fail("Invalid protected Setup context"))?;
    if ctx.setup_sha256 != sha || ctx.setup_size != size {
        return Err(fail("Unexpected Setup parent image"));
    }
    if let Some(g) = ctx.grant.as_ref() {
        validate(g, sha, now()?)?
    }
    Ok(ctx)
}
const ACK: &[u8; 4] = b"UIv1";
const GO: &[u8; 4] = b"GOv1";
fn acknowledge(input: HANDLE, output: HANDLE, sha: &str, size: u64) -> R<Context> {
    let deadline = Instant::now() + Duration::from_secs(10);
    let mut header = [0; 4];
    read_child(input, &mut header, deadline)?;
    let mut data = vec![0; frame_len(header, MAX_INNER)?];
    read_child(input, &mut data, deadline)?;
    let ctx = decode_context(&data, sha, size)?;
    let mut written = 0;
    if unsafe { WriteFile(output, ACK.as_ptr(), 4, &mut written, ptr::null_mut()) } == 0
        || written != 4
    {
        return Err(fail("Could not acknowledge Setup handoff"));
    }
    let mut go = [0; 4];
    read_child(input, &mut go, Instant::now() + Duration::from_secs(40))?;
    if &go != GO {
        return Err(fail("Launcher handoff incomplete"));
    }
    if let Some(g) = ctx.grant.as_ref() {
        validate(g, sha, now()?)?
    }
    Ok(ctx)
}
pub fn receive() -> R<Context> {
    let args = env::args_os().skip(1).collect::<Vec<_>>();
    startup_elevation::validate_marker(&args, "--startup-ui")?;
    let id = startup_elevation::desktop_identity()?;
    let exe = env::current_exe()?;
    let dir = exe
        .parent()
        .ok_or_else(|| fail("Missing protected stage"))?;
    let _chain = protected_stage::lock_parent_chain(dir)?;
    let _stage = protected_stage::verify_locked_directory(dir)?;
    let _inner = protected_stage::lock_file(&exe)?;
    let input = unsafe { GetStdHandle(STD_INPUT_HANDLE) };
    let output = unsafe { GetStdHandle(STD_ERROR_HANDLE) };
    let (server, actual) = peer(input, &id, true)?;
    if pipe_server(output)? != pipe_server(input)? {
        return Err(fail("Unrelated Setup pipes"));
    }
    let _parents = protected_stage::lock_parent_chain(
        actual
            .parent()
            .ok_or_else(|| fail("Invalid bootstrap parent"))?,
    )?;
    let parent = lock_image(&actual)?;
    let (sha, size) = image_identity(&parent)?;
    let ctx = acknowledge(input, output, &sha, size)?;
    if unsafe { WaitForSingleObject(server.as_raw_handle(), 0) } != WAIT_TIMEOUT {
        return Err(fail("Setup bootstrap exited"));
    }
    if ctx.grant.is_some() && !exact_path(&actual, &cached_setup(&sha)?) {
        return Err(fail(DENIED));
    }
    Ok(ctx)
}
fn begin_delivery(child: &mut Child, ctx: &Context, on_ack: impl FnOnce() -> R<()>) -> R<(std::process::ChildStdin,std::process::ChildStderr)> {
    use std::io::Read;
    let mut input = child
        .stdin
        .take()
        .ok_or_else(|| fail("Missing protected handoff pipe"))?;
    let mut ack = child
        .stderr
        .take()
        .ok_or_else(|| fail("Missing protected ACK pipe"))?;
    let data = serde_json::to_vec(ctx)?;
    if data.is_empty() || data.len() > MAX_INNER {
        return Err(fail("Invalid Setup context size"));
    }
    input.write_all(&(data.len() as u32).to_le_bytes())?;
    input.write_all(&data)?;
    wait_for_data(
        ack.as_raw_handle(),
        4,
        Instant::now() + Duration::from_secs(20),
    )?;
    let mut reply = [0; 4];
    ack.read_exact(&mut reply)?;
    if &reply != ACK || child.try_wait()?.is_some() {
        return Err(fail("Setup handoff not acknowledged"));
    }
    on_ack()?;
    input.write_all(GO)?;
    Ok((input,ack))
}
pub fn deliver(child: &mut Child, ctx: &Context, on_ack: impl FnOnce() -> R<()>) -> R<()> {
    begin_delivery(child,ctx,on_ack).map(|_|())
}
/// Called by the authenticated inner instance only after complete package
/// preflight, immediately before Launcher replacement. No CLI escape hatch.
pub fn request_worker_retirement()->R<()>{
    let input=unsafe{GetStdHandle(STD_INPUT_HANDLE)};
    let output=unsafe{GetStdHandle(STD_ERROR_HANDLE)};
    if pipe_server(input)?!=parent_pid(std::process::id())?||pipe_server(output)?!=pipe_server(input)?{return Err(fail(DENIED))}
    let mut written=0;
    if unsafe{WriteFile(output,b"RETv".as_ptr(),4,&mut written,ptr::null_mut())}==0||written!=4{return Err(fail("Worker retirement relay unavailable"))}
    let mut reply=[0;4];
    read_child(input,&mut reply,Instant::now()+Duration::from_secs(50))?;
    if &reply!=b"RET+"{return Err(fail("Container User did not retire. Save recordings and close Overlay/Capture before retrying."))}
    Ok(())
}
fn retire_worker(id:&Identity,ticket:&str,sha:&str)->R<()> {
    if !startup_elevation::valid_nonce(ticket)||!startup_elevation::elevated()?||startup_elevation::desktop_identity()?!=*id||!exact_path(&env::current_exe()?,&cached_setup(sha)?){return Err(fail(DENIED))}
    let expected=product()?.join(r"NEXT Container\NEXT Container User.exe");
    let _dirs=protected_stage::lock_parent_chain(expected.parent().ok_or_else(||fail(DENIED))?)?;
    let _file=lock_image(&expected)?;
    let pipe=connect(&format!(r"\\.\pipe\Duluka.ShadowPlay.Next.Account.v1.{}",id.session))?;
    let (worker,actual)=peer(pipe.as_raw_handle(),id,false)?;
    if !exact_path(&actual,&expected){return Err(fail(DENIED))}
    let mut request=format!(r#"{{"v":1,"command":"setup_retire","payload":{{"ticket":"{ticket}"}}}}"#).into_bytes();
    let mut header=(request.len() as u32).to_le_bytes();let end=Instant::now()+Duration::from_secs(25);
    transfer(pipe.as_raw_handle(),&mut header,true,end)?;
    let sent=transfer(pipe.as_raw_handle(),&mut request,true,end);request.fill(0);sent?;
    transfer(pipe.as_raw_handle(),&mut header,false,end)?;
    let mut bytes=vec![0;frame_len(header,MAX_FRAME)?];
    transfer(pipe.as_raw_handle(),&mut bytes,false,end)?;
    let reply:serde_json::Value=serde_json::from_slice(&bytes)?;bytes.fill(0);
    if reply.as_object().is_none_or(|o|o.len()!=2)||reply["ok"]!=true||reply["body"].as_object().is_none_or(|o|o.len()!=3)||reply["body"]["retiring"]!=true||reply["body"]["retirementEpoch"].as_u64().is_none_or(|e|e==0){return Err(fail("Container User refused safe retirement"))}
    // The server may not retire merely because it wrote a response.
    // Explicit ACK on the authenticated connection proves this client read it.
    let mut ack=reply["body"]["receiptToken"].as_str().filter(|s|s.len()==43&&s.bytes().all(|b|b.is_ascii_alphanumeric()||matches!(b,b'-'|b'_'))).ok_or_else(||fail("Container retirement receipt invalid"))?.as_bytes().to_vec();transfer(pipe.as_raw_handle(),&mut ack,true,end)?;ack.fill(0);
    drop(pipe);
    if unsafe{WaitForSingleObject(worker.as_raw_handle(),15000)}!=WAIT_OBJECT_0{return Err(fail("Container User has not exited cooperatively"))}
    Ok(())
}
fn relay_retirement(child:&mut Child,mut input:std::process::ChildStdin,mut output:std::process::ChildStderr,mut retire:impl FnMut()->R<()>)->R<()>{
    use std::io::Read;
    loop {
        if child.try_wait()?.is_some(){return Ok(())}
        let mut available=0;
        if unsafe{PeekNamedPipe(output.as_raw_handle(),ptr::null_mut(),0,ptr::null_mut(),&mut available,ptr::null_mut())}==0{
            let deadline=Instant::now()+Duration::from_secs(2);while Instant::now()<deadline{if child.try_wait()?.is_some(){return Ok(())}std::thread::sleep(Duration::from_millis(20));}
            return Err(fail("Protected Setup retirement channel disconnected"));
        }
        if available>=4{
            let mut request=[0;4];output.read_exact(&mut request)?;
            if &request!=b"RETv"{return Err(fail("Unexpected protected Setup request"))}
            let result=retire();
            input.write_all(if result.is_ok(){b"RET+"}else{b"RET-"})?;
        }else{std::thread::sleep(Duration::from_millis(50));}
    }
}
pub fn start_inner(child: &mut Child, ctx: &Context, id: &Identity, ticket: Option<&str>) -> R<()> {
    let (input,output)=begin_delivery(child,ctx,|| match (&ctx.grant,ticket){
        (Some(g),Some(_))=>{validate(g,&ctx.setup_sha256,now()?)?;retire_launcher(id,g)},
        (None,None)=>Ok(()),
        _=>Err(fail(DENIED)),
    })?;
    match (&ctx.grant,ticket){(Some(_),Some(t))=>relay_retirement(child,input,output,||retire_worker(id,t,&ctx.setup_sha256)),(None,None)=>Ok(()),_=>Err(fail(DENIED))}
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};
    use std::{
        io::Read,
        process::{Command, Stdio},
    };

    #[test] fn marker_requires_matching_ticket_fields(){
        let mut g=grant();
        g.marker=Some(Marker{source:"Launcher".into(),action:Requested::Install,target:Target::Build,tag:Some("CBTTEST_4.10.1001.2_CBTTEST".into())});
        assert!(validate(&g,&g.setup_sha256,now().unwrap()).is_ok());
        assert!(validate(&g,&"b".repeat(64),now().unwrap()).is_err());
        g.marker.as_mut().unwrap().tag=None;
        assert!(validate(&g,&g.setup_sha256,now().unwrap()).is_err());
    }
    #[test]
    fn require_orchestrated_exact_operation_after_recovery() {
        let mut g=grant();
        let same=Some((g.channel.clone(),g.version.clone()));
        let global=Some(("GLOBAL".to_owned(),"4.10.1001.3".to_owned()));
        assert!(g.check_operation(global.as_ref()).is_ok());
        assert!(g.check_operation(None).is_err());
        assert!(g.check_operation(same.as_ref()).is_err());
        g.marker.as_mut().unwrap().action=Requested::Update;
        assert!(g.check_operation(same.as_ref()).is_ok());
        assert!(g.check_operation(global.as_ref()).is_err());
        g.marker.as_mut().unwrap().action=Requested::Uninstall;
        assert!(g.check_operation(same.as_ref()).is_ok());
        assert!(g.check_operation(Some(&(g.channel.clone(),"4.10.1001.1".into()))).is_err());
        g.channel="GLOBAL".into();
        g.marker=Some(Marker{source:"Launcher".into(),action:Requested::Update,target:Target::Global,tag:None});
        assert!(g.check_operation(same.as_ref()).is_ok());
        g.orchestrated=false;
        assert!(g.check_operation(same.as_ref()).is_err());
    }
    #[test]
    fn build_sign_is_bound_to_a_launcher_operation() {
        let mut g=grant();
        g.build_sign=Some(next_rust_setup::identity_transaction::dynamic::BuildSignBinding {
            channel:"TEST".into(),package_sha256:"1".repeat(64),descriptor_sha256:"2".repeat(64),
        });
        for channel in ["CBTTEST","CBT1","STABLE","OBT"]{
            g.channel=channel.to_owned();
            g.marker.as_mut().unwrap().tag=Some(format!("{channel}_{}_{channel}",g.version));
            let wire=json!({"ok":true,"body":g});
            let check=|data:&Value|parse_response(&serde_json::to_vec(data).unwrap(),&g.setup_sha256,now().unwrap());
            assert!(check(&wire).is_ok());
            for (field,bad) in [("channel","CBT1"),("packageSha256",""),("descriptorSha256","a"),("extra","ignored")]{
                let mut altered=wire.clone();
                altered["body"]["buildSign"][field]=json!(bad);
                assert!(check(&altered).is_err());
            }
        }
    }
    fn grant() -> Redeemed {
        Redeemed {
            build_sign: None,
            channel: "CBTTEST".into(),
            version: "4.10.1001.2".into(),
            setup_sha256: "a".repeat(64),
            catalog_sha256: "e".repeat(64),
            expires_at: now().unwrap() + 119,
            orchestrated: true, marker:Some(Marker{source:"Launcher".into(),action:Requested::Install,
            target:Target::Build,tag:Some("CBTTEST_4.10.1001.2_CBTTEST".into())}),
        }
    }

    #[test]
    fn reject_expiry_wrong_channel_hash_credential_and_replay() {
        let g = grant();
        let reply = json!({"ok":true,"body":g});
        let check = |v: &Value| {
            parse_response(
                &serde_json::to_vec(v).unwrap(),
                &g.setup_sha256,
                now().unwrap(),
            )
        };
        assert!(check(&reply).is_ok());
        for (name, bad) in [
            ("channel", json!("UNKNOWN")),
            ("orchestrated",json!(false)),
            ("marker",json!(null)),
            ("version", json!("4.10.1001.02")),
            ("setupSha256", json!("b".repeat(64))),
            ("catalogSha256", json!("E".repeat(64))),
            ("expiresAt", json!(now().unwrap())),
            ("expiresAt", json!(now().unwrap() + 1210)),
            ("token", json!("forbidden")),
        ] {
            let mut bad_reply = reply.clone();
            bad_reply["body"][name] = bad;
            assert!(check(&bad_reply).is_err(), "{name}");
        }
        assert!(check(&json!({"ok":false,"body":g})).is_err());
        assert!(check(&json!({"ok":false,"error":"ticket_missing_or_replayed"})).is_err());
        let raw = reply
            .to_string()
            .replace("\"channel\":", "\"channel\":\"STABLE\",\"channel\":");
        assert!(parse_response(raw.as_bytes(), &g.setup_sha256, now().unwrap()).is_err());
        assert!(frame_len(0u32.to_le_bytes(), MAX_FRAME).is_err());
        assert!(frame_len(32769u32.to_le_bytes(), MAX_FRAME).is_err());
    }

    #[test]
    fn inherited_pipe_child() {
        if env::var_os("ASTRA_HANDOFF_FIXTURE_CHILD").is_none() {
            return;
        }
        let parent = parent_pid(std::process::id()).unwrap();
        let input = unsafe { GetStdHandle(STD_INPUT_HANDLE) };
        let output = unsafe { GetStdHandle(STD_ERROR_HANDLE) };
        assert_eq!(pipe_server(input).unwrap(), parent);
        assert_eq!(pipe_server(output).unwrap(), parent);
        let ctx = acknowledge(input, output, &"a".repeat(64), 521).unwrap();
        assert_eq!(ctx.grant.unwrap().channel, "CBTTEST");
    }
    #[test]
    fn os_child_ack_before_ready_and_proceed() {
        let ctx = Context {
            setup_sha256: "a".repeat(64),
            setup_size: 521,
            grant: Some(grant()),
        };
        let bytes = serde_json::to_vec(&ctx).unwrap();
        assert!(decode_context(&bytes, &"b".repeat(64), 521).is_err());
        assert!(decode_context(&bytes, &ctx.setup_sha256, 520).is_err());
        let mut child = Command::new(env::current_exe().unwrap())
            .args(["--exact", "dynamic_handoff::tests::inherited_pipe_child"])
            .env("ASTRA_HANDOFF_FIXTURE_CHILD", "true")
            .stdin(Stdio::piped())
            .stderr(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut ready = false;
        let res = deliver(&mut child, &ctx, || {
            ready = true;
            Ok(())
        });
        let result = child.wait_with_output().unwrap();
        assert!(
            res.is_ok() && ready && result.status.success(),
            "{res:?}: {}",
            String::from_utf8_lossy(&result.stdout)
        );
    }

    #[test]
    fn protected_retirement_fixture_child() {
        let Some(expect)=env::var_os("AJAW_RETIRE_FIXTURE")else{return};
        let input=unsafe{GetStdHandle(STD_INPUT_HANDLE)};
        let output=unsafe{GetStdHandle(STD_ERROR_HANDLE)};
        acknowledge(input,output,&"a".repeat(64),521).unwrap();
        assert_eq!(request_worker_retirement().is_ok(),expect=="yes");
    }
    #[test]
    fn real_inherited_pipe_retirement_relay_accepts_and_denies(){
        for allow in [true,false]{
            let ctx=Context{setup_sha256:"a".repeat(64),setup_size:521,grant:Some(grant())};
            let mut child=Command::new(env::current_exe().unwrap())
                .args(["--exact","dynamic_handoff::tests::protected_retirement_fixture_child"])
                .env("AJAW_RETIRE_FIXTURE",if allow{"yes"}else{"no"})
                .stdin(Stdio::piped()).stderr(Stdio::piped()).stdout(Stdio::null()).spawn().unwrap();
            let (input,output)=begin_delivery(&mut child,&ctx,||Ok(())).unwrap();
            let mut calls=0;
            relay_retirement(&mut child,input,output,||{calls+=1;if allow{Ok(())}else{Err(fail("fixture active worker"))}}).unwrap();
            assert_eq!(calls,1);
            assert!(child.wait().unwrap().success());
        }
    }
    #[test]
    fn waiting_fixture_launcher() {
        let Some(name) = env::var_os("ASTRA_WAITING_FIXTURE") else {
            return;
        };
        let name = name.to_str().unwrap();
        assert!(name.starts_with(r"Local\AstraReadyFixture."));
        let w: Vec<u16> = name.encode_utf16().chain(Some(0)).collect();
        let event = owned(unsafe { OpenEventW(SYNCHRONIZE, 0, w.as_ptr()) }).unwrap();
        assert_eq!(
            unsafe { WaitForSingleObject(event.as_raw_handle(), 10000) },
            WAIT_OBJECT_0
        );
    }
    #[test]
    fn readiness_signal_waits_for_child_exit_and_rejects_expiry() {
        let name = format!(
            r"Local\AstraReadyFixture.{}.{}",
            std::process::id(),
            now().unwrap()
        );
        let w: Vec<u16> = name.encode_utf16().chain(Some(0)).collect();
        let event = owned(unsafe { CreateEventW(ptr::null(), 1, 0, w.as_ptr()) }).unwrap();
        let mut launcher = Command::new(env::current_exe().unwrap())
            .args([
                "--exact",
                "dynamic_handoff::tests::waiting_fixture_launcher",
            ])
            .env("ASTRA_WAITING_FIXTURE", &name)
            .stdout(Stdio::null())
            .spawn()
            .unwrap();
        let handles = [process(launcher.id()).unwrap()];
        let at = now().unwrap();
        assert!(signal_and_wait(&name, at, &handles).is_err());
        assert!(signal_and_wait(&name, at + 120, &[]).is_err());
        assert_eq!(
            unsafe { WaitForSingleObject(event.as_raw_handle(), 0) },
            WAIT_TIMEOUT
        );
        signal_and_wait(&name, at + 120, &handles).unwrap();
        assert!(launcher.try_wait().unwrap().unwrap().success());
    }
    #[test]
    fn isolated_named_pipe_roundtrip() {
        use windows_sys::Win32::{
            Storage::FileSystem::{FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_ACCESS_DUPLEX},
            System::Pipes::{CreateNamedPipeW, PIPE_REJECT_REMOTE_CLIENTS},
        };
        let name = format!(
            r"\\.\pipe\AstraSetupFixture.{}.{}",
            std::process::id(),
            now().unwrap()
        );
        let w: Vec<u16> = name.encode_utf16().chain(Some(0)).collect();
        let pipe = owned(unsafe {
            CreateNamedPipeW(
                w.as_ptr(),
                PIPE_ACCESS_DUPLEX | FILE_FLAG_FIRST_PIPE_INSTANCE,
                PIPE_REJECT_REMOTE_CLIENTS,
                1,
                32768,
                32768,
                0,
                ptr::null(),
            )
        })
        .unwrap();
        let client = connect(&name).unwrap();
        assert_eq!(
            pipe_server(client.as_raw_handle()).unwrap(),
            std::process::id()
        );
        let mut server = File::from(pipe);
        let worker = std::thread::spawn(move || {
            let mut header = [0; 4];
            server.read_exact(&mut header).unwrap();
            let mut data = vec![0; frame_len(header, MAX_FRAME).unwrap()];
            server.read_exact(&mut data).unwrap();
            assert_eq!(
                serde_json::from_slice::<Value>(&data).unwrap(),
                json!({"v":1,"command":"setup_redeem","payload":{"ticket":"T".repeat(43)}})
            );
            let response = serde_json::to_vec(&json!({"ok":true,"body":grant()})).unwrap();
            server
                .write_all(&(response.len() as u32).to_le_bytes())
                .unwrap();
            for chunk in response.chunks(11) {
                server.write_all(chunk).unwrap()
            }
            server
        });
        let result = exchange(client.as_raw_handle(), &"T".repeat(43), &"a".repeat(64)).unwrap();
        assert_eq!(result.version, "4.10.1001.2");
        drop(client);
        drop(worker.join().unwrap());
    }
}
