use serde_json::Value;
use std::{
    ffi::c_void,
    io, ptr,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    thread,
};

type H = isize;
#[repr(C)]
struct Security {
    len: u32,
    descriptor: *mut c_void,
    inherit: i32,
}
#[repr(C)]
struct Overlapped {
    internal: usize,
    high: usize,
    offset: u32,
    high_offset: u32,
    event: H,
}
#[link(name = "kernel32")]
extern "system" {
    fn CreateNamedPipeW(
        name: *const u16,
        open: u32,
        mode: u32,
        max: u32,
        out_size: u32,
        in_size: u32,
        timeout: u32,
        sec: *const Security,
    ) -> H;
    fn ConnectNamedPipe(pipe: H, ov: *mut Overlapped) -> i32;
    fn DisconnectNamedPipe(pipe: H) -> i32;
    fn CreateEventW(sec: *const c_void, manual: i32, initial: i32, name: *const u16) -> H;
    fn ResetEvent(event: H) -> i32;
    fn SetEvent(event: H) -> i32;
    fn WaitForMultipleObjects(count: u32, handles: *const H, all: i32, ms: u32) -> u32;
    fn CancelIoEx(handle: H, ov: *mut Overlapped) -> i32;
    fn GetOverlappedResult(handle: H, ov: *mut Overlapped, count: *mut u32, wait: i32) -> i32;
    fn ReadFile(h: H, buf: *mut u8, len: u32, count: *mut u32, ov: *mut Overlapped) -> i32;
    fn WriteFile(h: H, buf: *const u8, len: u32, count: *mut u32, ov: *mut Overlapped) -> i32;
    fn CloseHandle(h: H) -> i32;
    fn LocalFree(p: *mut c_void) -> *mut c_void;
}
#[link(name = "advapi32")]
extern "system" {
    fn ConvertStringSecurityDescriptorToSecurityDescriptorW(
        s: *const u16,
        rev: u32,
        sd: *mut *mut c_void,
        size: *mut u32,
    ) -> i32;
}
struct Handle(H);
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.0);
        }
    }
}
const PIPE: &str = r"\\.\pipe\Duluka.ShadowPlay.Next.Control.v1";
const MAX: usize = 4096;
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}
fn invalid() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidInput,
        "expected an explicit local user SID",
    )
}
fn event() -> io::Result<Handle> {
    let h = unsafe { CreateEventW(ptr::null(), 1, 0, ptr::null()) };
    if h == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(Handle(h))
    }
}
fn principal(sid: &str) -> bool {
    let Some(tail) = sid.strip_prefix("S-1-5-21-") else {
        return false;
    };
    let nums: Vec<_> = tail.split('-').collect();
    nums.len() == 4
        && nums.iter().all(|n| {
            !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()) && n.parse::<u32>().is_ok()
        })
}
pub(super) struct ControlPipe {
    stop: Arc<Handle>,
    workers: Vec<thread::JoinHandle<()>>,
}
impl Drop for ControlPipe {
    fn drop(&mut self) {
        unsafe {
            SetEvent(self.stop.0);
        }
        for worker in self.workers.drain(..) {
            let _ = worker.join();
        }
    }
}
impl ControlPipe {
    // `power` is the live OSC.Enabled verdict of the service runtime; every overlay
    // command is refused while it is off or unavailable.
    pub(super) fn start(
        allowed_user: &str,
        paths: &super::paths::Paths,
        power: Arc<AtomicBool>,
        gate: Arc<super::build_gate::ServiceGate>,
    ) -> io::Result<Self> {
        Self::bind_with(
            PIPE,
            allowed_user,
            super::overlay_control::BackendControl::from_paths(paths),
            power,Some(gate),
        )
    }
    #[cfg(test)]
    fn bind(name: &str, sid: &str, power: bool) -> io::Result<Self> {
        Self::bind_with(name, sid, None, Arc::new(AtomicBool::new(power)),None)
    }
    fn bind_with(
        name: &str,
        sid: &str,
        backend: Option<super::overlay_control::BackendControl>,
        power: Arc<AtomicBool>,
        gate: Option<Arc<super::build_gate::ServiceGate>>,
    ) -> io::Result<Self> {
        if !principal(sid) {
            return Err(invalid());
        }
        // Standard file read/write rights for the explicit interactive SID, excluding FILE_CREATE_PIPE_INSTANCE (0x4).
        let sddl = format!("D:P(A;;GA;;;SY)(A;;GA;;;LS)(A;;0x12019B;;;{sid})");
        // In the integration test, the same account owns both ends. The service
        // build never grants this test-only instance-creation permission.
        #[cfg(test)]
        let sddl = if name.starts_with(&format!("{PIPE}.test.")) {
            format!("{sddl}(A;;GA;;;{sid})")
        } else {
            sddl
        };
        let acl = wide(&format!("{sddl}S:(ML;;NW;;;ME)"));
        let mut descriptor = ptr::null_mut();
        if unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                acl.as_ptr(),
                1,
                &mut descriptor,
                ptr::null_mut(),
            )
        } == 0
        {
            return Err(io::Error::last_os_error());
        }
        let sa = Security {
            len: std::mem::size_of::<Security>() as u32,
            descriptor,
            inherit: 0,
        };
        let name = wide(name);
        let pipes = (|| {
            let mut result = Vec::new();
            for i in 0..2 {
                let flags = 0x40000003 | if i == 0 { 0x00080000 } else { 0 };
                let h = unsafe {
                    CreateNamedPipeW(
                        name.as_ptr(),
                        flags,
                        0x0e,
                        2,
                        MAX as u32,
                        MAX as u32,
                        0,
                        &sa,
                    )
                };
                if h == -1 {
                    return Err(io::Error::last_os_error());
                }
                result.push(Handle(h));
            }
            Ok(result)
        })();
        unsafe {
            LocalFree(descriptor);
        }
        let pipes = pipes?;
        let mut server = Self {
            stop: Arc::new(event()?),
            workers: Vec::new(),
        };
        let backend = backend.map(Arc::new);
        for pipe in pipes {
            let backend = backend.clone();
            let stop = server.stop.clone();
            let ready = event()?;
            let power = power.clone();
            let gate=gate.clone();let sid=sid.to_owned();
            server.workers.push(
                thread::Builder::new()
                    .name("spn-control".into())
                    .spawn(move || serve(pipe, ready, stop, backend, power,gate,sid))?,
            );
        }
        Ok(server)
    }
}
fn io_op(
    pipe: H,
    event: H,
    stop: H,
    ms: u32,
    connect: bool,
    f: impl FnOnce(*mut Overlapped, *mut u32) -> i32,
) -> io::Result<u32> {
    if unsafe { ResetEvent(event) } == 0 {
        return Err(io::Error::last_os_error());
    }
    let mut ov = Overlapped {
        internal: 0,
        high: 0,
        offset: 0,
        high_offset: 0,
        event,
    };
    let mut n = 0;
    if f(&mut ov, &mut n) != 0 {
        return Ok(n);
    }
    let err = io::Error::last_os_error();
    if connect && err.raw_os_error() == Some(535) {
        return Ok(0);
    }
    if err.raw_os_error() != Some(997) {
        return Err(err);
    }
    let wait = unsafe { WaitForMultipleObjects(2, [stop, event].as_ptr(), 0, ms) };
    if wait != 1 {
        // Keep the buffer and OVERLAPPED alive until cancellation completes.
        unsafe {
            CancelIoEx(pipe, &mut ov);
            GetOverlappedResult(pipe, &mut ov, &mut n, 1);
        }
        return Err(io::Error::new(
            if wait == 258 {
                io::ErrorKind::TimedOut
            } else {
                io::ErrorKind::Interrupted
            },
            "pipe wait ended",
        ));
    }
    if unsafe { GetOverlappedResult(pipe, &mut ov, &mut n, 0) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(n)
}
fn hotkey_command(bytes: &[u8]) -> Option<(String, Option<String>)> {
    let value: Value = serde_json::from_slice(bytes).ok()?;
    let object = value.as_object()?;
    if object.get("v")?.as_u64() != Some(1) { return None; }
    let action = object.get("command")?.as_str()?.strip_prefix("overlay.hotkey.")?;
    if !super::overlay_control::APPLICATIONS.contains(&action) { return None; }
    let cursor = match object.get("cursor") {
        None if object.len() == 2 => None,
        Some(value) if object.len() == 3 => Some(value.as_str()
            .filter(|s| super::hotkey_config::valid_cursor(s))?.to_owned()),
        _ => return None,
    };
    Some((action.to_owned(), cursor))
}
fn respond(bytes: &[u8]) -> &'static [u8] {
    let parsed = serde_json::from_slice::<Value>(bytes).ok();
    let command = parsed
        .as_ref()
        .and_then(Value::as_object)
        .filter(|o| (o.len() == 2 || hotkey_command(bytes).is_some()) && o.get("v").and_then(Value::as_u64) == Some(1))
        .and_then(|o| o.get("command"))
        .and_then(Value::as_str);
    match command {
        Some("core.ping") => b"{\"v\":1,\"ok\":true,\"result\":\"pong\"}\n",
        Some(cmd) if super::overlay_control::open_share(cmd).is_some() => {
            use super::overlay_control::{open_share, OpenShareIntent};
            match open_share(cmd) {
                Some(OpenShareIntent::Set(true)) => {
                    b"{\"v\":1,\"ok\":true,\"result\":\"received\",\"mode\":true}\n"
                }
                Some(OpenShareIntent::Set(false)) => {
                    b"{\"v\":1,\"ok\":true,\"result\":\"received\",\"mode\":false}\n"
                }
                Some(OpenShareIntent::Toggle) => {
                    b"{\"v\":1,\"ok\":true,\"result\":\"received\",\"mode\":\"toggle\"}\n"
                }
                None => unreachable!(),
            }
        }
        Some(cmd) if super::overlay_control::accepts(cmd) => {
            b"{\"v\":1,\"ok\":true,\"result\":\"received\"}\n"
        }
        _ => b"{\"v\":1,\"ok\":false,\"error\":\"unsupported_request\"}\n",
    }
}
fn serve(
    pipe: Handle,
    ev: Handle,
    stop: Arc<Handle>,
    backend: Option<Arc<super::overlay_control::BackendControl>>,
    power: Arc<AtomicBool>,
    gate: Option<Arc<super::build_gate::ServiceGate>>,
    sid:String,
) {
    loop {
        if unsafe { WaitForMultipleObjects(1, [stop.0].as_ptr(), 0, 0) } == 0 {
            break;
        }
        if let Err(e) = io_op(pipe.0, ev.0, stop.0, u32::MAX, true, |ov, _| unsafe {
            ConnectNamedPipe(pipe.0, ov)
        }) {
            if e.raw_os_error() == Some(232) {
                unsafe {
                    DisconnectNamedPipe(pipe.0);
                }
                continue;
            }
            break;
        }
        let mut buf = [0u8; MAX];
        while let Ok(n) = io_op(pipe.0, ev.0, stop.0, 30000, false, |ov, n| unsafe {
            ReadFile(pipe.0, buf.as_mut_ptr(), MAX as u32, n, ov)
        }) {
            if n == 0 || unsafe { WaitForMultipleObjects(1, [stop.0].as_ptr(), 0, 0) } == 0 {
                break;
            }
            let request = &buf[..n as usize];
            if let Some(gate)=&gate {
                let parsed=serde_json::from_slice::<Value>(request).ok();
                let build=parsed.as_ref().and_then(|v|v["command"].as_str()).is_some_and(|c|c.starts_with("build."));
                let response=if build{parsed.as_ref().and_then(|v|if matches!(v["command"].as_str(),Some("build.capture_authorize"|"build.capture_consume")){Some(gate.capture_request(pipe.0,&sid,v))}else if v["command"]=="build.uninstall_identity"{Some(gate.uninstall_request(pipe.0,&sid,v))}else{gate.request(gate.peer(pipe.0,&sid),v)})}
                    else if !gate.allowed() && !parsed.as_ref().is_some_and(|v|v["command"]=="core.ping"&&v["v"]==1&&v.as_object().is_some_and(|o|o.len()==2)){
                        Some(serde_json::json!({"v":1,"ok":false,"error":"build_access_denied"}))
                    }else{None};
                if let Some(response)=response{
                    let msg=serde_json::to_vec(&response).unwrap_or_default();
                    if msg.is_empty()||msg.len()>=MAX||io_op(pipe.0,ev.0,stop.0,2000,false,|ov,n|unsafe{WriteFile(pipe.0,msg.as_ptr(),msg.len()as u32,n,ov)}).ok()!=Some(msg.len()as u32){break}
                    continue;
                }
            }
            let config = serde_json::from_slice::<Value>(request).ok().and_then(|v| {
                let o = v.as_object()?;
                if o.get("v")?.as_u64() != Some(1)
                    || o.get("command")?.as_str() != Some("hotkey.config")
                {
                    return None;
                }
                match o.get("after") {
                    None if o.len() == 2 => Some(None),
                    Some(x) if o.len() == 3 => x
                        .as_str()
                        .filter(|s| super::hotkey_config::valid_cursor(s))
                        .map(|s| Some(s.to_owned())),
                    _ => None,
                }
            });
            let config_request = config.is_some();
            let response = config.and_then(|cursor| {
                serde_json::to_vec(
                    &super::hotkey_config::snapshot(cursor.as_deref(), backend.as_ref().map_or(59015, |b| b.port())).unwrap_or_else(
                        || serde_json::json!({"v":1,"ok":false,"error":"backend_unavailable"}),
                    ),
                )
                .ok()
                .filter(|x| x.len() < MAX)
            });
                        let open_share_intent = serde_json::from_slice::<Value>(request).ok().and_then(|v| {
                let o = v.as_object()?;
                if o.len() != 2 || o.get("v")?.as_u64() != Some(1) {
                    return None;
                }
                super::overlay_control::open_share(o.get("command")?.as_str()?)
                    .filter(|mode| matches!(mode, super::overlay_control::OpenShareIntent::Set(_)))
            });
            // Only test builds may acknowledge an isolated test pipe without a
            // Backend. Production always needs the existing power/provider gate.
            let test_only = cfg!(test) && backend.is_none();
            let failed = open_share_intent.is_some_and(|mode| {
                !power.load(Ordering::Relaxed)||gate.as_ref().is_some_and(|g|!g.allowed())
                    || (!test_only && backend.as_ref().map_or(true, |b| !b.apply(mode)))
            });
            // A production hotkey must carry the exact registration snapshot
            // cursor. Backend validates it atomically with its runtime gate,
            // preventing stale in-flight requests from firing after resume.
            let hotkey_failed = hotkey_command(request).is_some_and(|(action,cursor)| {
                !power.load(Ordering::Relaxed)||gate.as_ref().is_some_and(|g|!g.allowed())
                    || (!test_only && cursor.as_deref().map_or(true, |cursor|
                        backend.as_ref().map_or(true, |b| !b.hotkey(&action,cursor))))
            });
let msg = if failed || hotkey_failed {
                b"{\"v\":1,\"ok\":false,\"error\":\"overlay_not_applied\"}\n".as_slice()
            } else {
                match (config_request, response.as_deref()) {
                    (true, Some(data)) => data,
                    (true, None) => b"{\"v\":1,\"ok\":false,\"error\":\"oversize_snapshot\"}",
                    _ => respond(request),
                }
            };
            if io_op(pipe.0, ev.0, stop.0, 2000, false, |ov, n| unsafe {
                WriteFile(pipe.0, msg.as_ptr(), msg.len() as u32, n, ov)
            })
            .ok()
                != Some(msg.len() as u32)
            {
                break;
            }
        }
        unsafe {
            DisconnectNamedPipe(pipe.0);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn command_scope() {
        let cursor = "0123456789abcdef-1";
        let request = br#"{"v":1,"command":"overlay.hotkey.OpenShare","cursor":"0123456789abcdef-1"}"#;
        assert_eq!(hotkey_command(request),Some(("OpenShare".to_owned(),Some(cursor.to_owned()))));
        assert!(respond(request).ends_with(b"\"mode\":\"toggle\"}\n"));
        for invalid in [
            br#"{"v":1,"command":"overlay.hotkey.OpenShare","cursor":"bad"}"#.as_slice(),
            br#"{"v":1,"command":"overlay.open","cursor":"0123456789abcdef-1"}"#,
            br#"{"v":1,"command":"overlay.hotkey.Unknown","cursor":"0123456789abcdef-1"}"#,
            br#"{"v":1,"command":"overlay.hotkey.OpenShare","cursor":"0123456789abcdef-1","extra":1}"#,
        ] {
            assert!(hotkey_command(invalid).is_none());
            assert!(respond(invalid).ends_with(b"\"unsupported_request\"}\n"));
        }
        assert!(respond(br#"{"v":1,"command":"core.ping"}"#).ends_with(b"\"pong\"}\n"));
        assert!(respond(br#"{"v":1,"command":"overlay.open"}"#).ends_with(b"\"mode\":true}\n"));
        assert!(respond(br#"{"v":1,"command":"overlay.close"}"#).ends_with(b"\"mode\":false}\n"));
        assert!(respond(br#"{"v":1,"command":"overlay.hotkey.OpenShare"}"#)
            .ends_with(b"\"mode\":\"toggle\"}\n"));
        for msg in [
            r#"{"v":1,"command":"overlay.hotkey.Unknown"}"#,
            r#"{"v":1,"command":"core.ping","path":"anything"}"#,
            r#"{"v":2,"command":"core.ping"}"#,
            "{",
        ] {
            assert!(respond(msg.as_bytes()).ends_with(b"\"unsupported_request\"}\n"));
        }
        assert!(!principal("S-1-1-0"));
    }
    #[test]
    #[ignore = "requires current Windows account SID in SPN_TEST_CONTROL_SID"]
    fn persistent_round_trip() {
        use std::{
            io::{Read, Write},
            os::windows::fs::OpenOptionsExt,
        };
        let sid = std::env::var("SPN_TEST_CONTROL_SID")
            .expect("run this test with the current Windows SID");
        let name = format!("{PIPE}.test.{}", std::process::id());
        let server = ControlPipe::bind(&name, &sid, true).unwrap();
        for (variable, args) in [
            ("SPN_LAUNCHER_TEST_CLIENT", vec![name.as_str()]),
            (
                "SPN_HELPER_TEST_CLIENT",
                vec!["--check-control", name.as_str()],
            ),
        ] {
            if let Some(exe) = std::env::var_os(variable) {
                let status = std::process::Command::new(exe).args(args).status().unwrap();
                assert!(
                    status.success(),
                    "{variable} did not receive acknowledgement"
                );
                eprintln!("{variable}: Container acknowledged");
            }
        }
        let mut client = std::fs::OpenOptions::new()
            .access_mode(0x100003)
            .open(&name)
            .unwrap();
        let second = std::fs::OpenOptions::new()
            .access_mode(0x100003)
            .open(&name)
            .unwrap();
        for request in [
            br#"{"v":1,"command":"core.ping"}"#.as_slice(),
            br#"{"v":1,"command":"overlay.open"}"#,
            br#"{"v":1,"command":"core.ping"}"#,
        ] {
            client.write_all(request).unwrap();
            let expected = respond(request);
            let mut answer = vec![0; expected.len()];
            client.read_exact(&mut answer).unwrap();
            assert_eq!(answer, expected);
        }
        drop(server);
        drop(second);
    }

    #[test]
    #[ignore = "requires current Windows account SID in SPN_TEST_CONTROL_SID"]
    fn power_off_refuses_overlay_commands() {
        use std::{
            io::{Read, Write},
            os::windows::fs::OpenOptionsExt,
        };
        let sid = std::env::var("SPN_TEST_CONTROL_SID")
            .expect("run this test with the current Windows SID");
        let name = format!("{PIPE}.test.off.{}", std::process::id());
        let server = ControlPipe::bind(&name, &sid, false).unwrap();
        let mut client = std::fs::OpenOptions::new()
            .access_mode(0x100003)
            .open(&name)
            .unwrap();
        for request in [
            br#"{"v":1,"command":"overlay.open"}"#.as_slice(),
            br#"{"v":1,"command":"overlay.hotkey.OpenShare"}"#,
            br#"{"v":1,"command":"overlay.close"}"#,
            br#"{"v":1,"command":"core.ping"}"#,
        ] {
            client.write_all(request).unwrap();
            let refused = serde_json::from_slice::<Value>(request)
                .ok()
                .and_then(|v| {
                    v.get("command")
                        .and_then(Value::as_str)
                        .map(|c| super::super::overlay_control::open_share(c).is_some())
                })
                .unwrap_or(false);
            let expected: &[u8] = if refused {
                b"{\"v\":1,\"ok\":false,\"error\":\"overlay_not_applied\"}\n"
            } else {
                respond(request)
            };
            let mut answer = vec![0; expected.len()];
            client.read_exact(&mut answer).unwrap();
            assert_eq!(answer, expected, "power off must refuse {request:?}");
        }
        drop(client);
        drop(server);
    }
}

#[link(name="kernel32")]extern "system"{
 fn CreateFileW(path:*const u16,access:u32,share:u32,security:*const c_void,creation:u32,flags:u32,template:H)->H;
 fn WaitNamedPipeW(name:*const u16,timeout:u32)->i32;
 fn GetNamedPipeServerProcessId(pipe:H,pid:*mut u32)->i32;
}
/// User-side service request. Do not accept replies from a pipe squatter.
/// Service endpoint PID must match the SCM's exact LocalService image/root.
pub(super) fn build_request(root:&std::path::Path,request:&Value)->io::Result<Value>{
    let expected=super::install::build_service_pid(root)?;
    let name=wide(PIPE);
    if unsafe{WaitNamedPipeW(name.as_ptr(),250)}==0{return Err(io::Error::last_os_error())}
    let raw=unsafe{CreateFileW(name.as_ptr(),0x12019B,0,ptr::null(),3,0x40000000,0)};
    if raw==-1{return Err(io::Error::last_os_error())}let pipe=Handle(raw);
    let mut pid=0;if unsafe{GetNamedPipeServerProcessId(pipe.0,&mut pid)}==0||pid!=expected||super::install::build_service_pid(root).ok()!=Some(pid){
        return Err(io::Error::new(io::ErrorKind::PermissionDenied,"build gate service PID mismatch"))
    }
    let ready=event()?;let stop=event()?;
    let bytes=serde_json::to_vec(request).map_err(io::Error::other)?;
    if bytes.is_empty()||bytes.len()>=MAX{return Err(io::Error::new(io::ErrorKind::InvalidData,"build request size"))}
    let n=io_op(pipe.0,ready.0,stop.0,1000,false,|ov,n|unsafe{WriteFile(pipe.0,bytes.as_ptr(),bytes.len()as u32,n,ov)})?;
    if n as usize!=bytes.len(){return Err(io::Error::new(io::ErrorKind::InvalidData,"short build request"))}
    let mut reply=[0u8;MAX];let n=io_op(pipe.0,ready.0,stop.0,1000,false,|ov,n|unsafe{ReadFile(pipe.0,reply.as_mut_ptr(),MAX as u32,n,ov)})?;
    if n==0||n as usize>=MAX||super::install::build_service_pid(root).ok()!=Some(pid){return Err(io::Error::new(io::ErrorKind::PermissionDenied,"build response unavailable"))}
    serde_json::from_slice(&reply[..n as usize]).map_err(io::Error::other)
}
