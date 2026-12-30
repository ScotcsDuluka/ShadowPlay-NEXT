use super::paths::{reject_link, Paths};
use serde_json::{json, Value};
use base64::Engine;
use std::{
    env,
    ffi::c_void,
    fs,
    io::{self, Read, Write},
    os::windows::{ffi::OsStrExt, process::CommandExt},
    path::{Path, PathBuf},
    process::Command,
    ptr, thread,
    time::{Duration, Instant},
};

type H = *mut c_void;
const SERVICE: &str = "NEXT Container";
const LOCAL: &str = "NT AUTHORITY\\LocalService";
const CONTROL_PIPE: &str = r"\\.\pipe\Duluka.ShadowPlay.Next.Control.v1";
const STOPPED: u32 = 1;
const RUNNING: u32 = 4;
const AUTO: u32 = 2;

#[repr(C)]
struct ScmConfig {
    kind: u32,
    start: u32,
    error: u32,
    binary: *const u16,
    group: *const u16,
    tag: u32,
    dependencies: *const u16,
    account: *const u16,
    display: *const u16,
}
#[repr(C)]
#[derive(Default)]
struct ScmStatus {
    kind: u32,
    state: u32,
    accepted: u32,
    win32_exit: u32,
    service_exit: u32,
    checkpoint: u32,
    hint: u32,
}
#[link(name = "advapi32")]
unsafe extern "system" {
    fn OpenSCManagerW(machine: *const u16, db: *const u16, access: u32) -> H;
    fn OpenServiceW(scm: H, name: *const u16, access: u32) -> H;
    fn CloseServiceHandle(handle: H) -> i32;
    fn CreateServiceW(
        scm: H,
        name: *const u16,
        display: *const u16,
        access: u32,
        kind: u32,
        start: u32,
        error: u32,
        binary: *const u16,
        group: *const u16,
        tag: *mut u32,
        deps: *const u16,
        account: *const u16,
        password: *const u16,
    ) -> H;
    fn QueryServiceConfigW(svc: H, cfg: *mut ScmConfig, size: u32, needed: *mut u32) -> i32;
    fn QueryServiceStatus(svc: H, status: *mut ScmStatus) -> i32;
    fn QueryServiceStatusEx(svc:H,level:u32,buffer:*mut u8,bytes:u32,needed:*mut u32)->i32;
    fn ChangeServiceConfigW(
        svc: H,
        kind: u32,
        start: u32,
        error: u32,
        binary: *const u16,
        group: *const u16,
        tag: *mut u32,
        deps: *const u16,
        account: *const u16,
        password: *const u16,
        display: *const u16,
    ) -> i32;
    fn StartServiceW(svc: H, argc: u32, argv: *const *const u16) -> i32;
    fn ControlService(svc: H, command: u32, status: *mut ScmStatus) -> i32;
    fn OpenProcessToken(process: H, access: u32, token: *mut H) -> i32;
    fn GetTokenInformation(token: H, class: u32, info: H, size: u32, needed: *mut u32) -> i32;
    fn ConvertSidToStringSidW(sid: H, text: *mut *mut u16) -> i32;
}
#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetCurrentProcess() -> H;
    fn CloseHandle(handle: isize) -> i32;
    fn LocalFree(p: H) -> H;
    fn WaitNamedPipeW(name: *const u16, timeout: u32) -> i32;
    fn CreateMutexW(attr: *const c_void, owner: i32, name: *const u16) -> isize;
    fn GetLastError() -> u32;fn WaitForSingleObject(handle:isize,ms:u32)->u32;fn ReleaseMutex(handle:isize)->i32;
}
#[link(name = "shell32")]
unsafe extern "system" {
    fn ShellExecuteW(
        hwnd: H,
        op: *const u16,
        file: *const u16,
        params: *const u16,
        dir: *const u16,
        show: i32,
    ) -> H;
}
#[link(name = "user32")]
unsafe extern "system" {
    fn MessageBoxW(wnd: H, msg: *const u16, title: *const u16, style: u32) -> i32;
}
#[link(name = "bcrypt")]
unsafe extern "system" {
    fn BCryptGenRandom(alg: H, buf: *mut u8, len: u32, flags: u32) -> i32;
}

#[link(name = "version")]
unsafe extern "system" {
    fn GetFileVersionInfoSizeW(path: *const u16, handle: *mut u32) -> u32;
    fn GetFileVersionInfoW(path: *const u16, handle: u32, len: u32, data: H) -> i32;
    fn GetFileVersionInfoSizeExW(flags:u32,path:*const u16,handle:*mut u32)->u32;
    fn GetFileVersionInfoExW(flags:u32,path:*const u16,handle:u32,len:u32,data:H)->i32;
    fn VerQueryValueW(data: *const c_void, key: *const u16, value: *mut H, len: *mut u32) -> i32;
}
fn version_identity_matches(data:&[usize],original:&str,product:&str)->bool{
    let read = |key: &str| -> Option<String> {
        let mut p = ptr::null_mut(); let mut n = 0;
        let success = unsafe { VerQueryValueW(data.as_ptr().cast(), wide(key).as_ptr(), &mut p, &mut n) };
        if success == 0 || p.is_null() || n == 0 || n > 4096 { return None; }
        let chars = unsafe { std::slice::from_raw_parts(p.cast::<u16>(), n as usize) };
        Some(String::from_utf16_lossy(&chars[..chars.iter().position(|c| *c == 0).unwrap_or(chars.len())]))
    };
    // The package resources are English US Unicode. Also consider each advertised
    // table and the common ANSI/neutral variants; never weaken exact identity checks.
    let mut tables=vec![(0x0409u16,1200u16),(0x0409,1252),(0,1200),(0,1252)];
    let mut p=ptr::null_mut();let mut n=0;
    if unsafe{VerQueryValueW(data.as_ptr().cast(),wide(r"\VarFileInfo\Translation").as_ptr(),&mut p,&mut n)}!=0
        && !p.is_null() && (4..=4096).contains(&n) && n%4==0 {
        let pairs=unsafe{std::slice::from_raw_parts(p.cast::<u16>(),(n/2) as usize)};
        for pair in pairs.chunks_exact(2){let item=(pair[0],pair[1]);if !tables.contains(&item){tables.push(item)}}
    }
    tables.into_iter().any(|(lang,code)|{
        let prefix=format!(r"\StringFileInfo\{lang:04X}{code:04X}\");
        read(&(prefix.clone()+"CompanyName")).as_deref()==Some("Duluka Studios")
            && read(&(prefix.clone()+"ProductName")).as_deref()==Some(product)
            && read(&(prefix+"OriginalFilename")).as_deref()==Some(original)
    })
}
fn validate_product(exe: &Path, original: &str, product: &str) -> io::Result<()> {
    reject_link(exe)?;
    if !exe.is_file() {return Err(msg(&format!("{original}: an installed package executable is missing; ownership cannot be verified.")));}
    let name=wide_path(exe);
    // Prefer the language-neutral executable resource (FILE_VER_GET_NEUTRAL),
    // then standard VERSIONINFO as compatibility fallback. No MUI language
    // selection is allowed to bypass exact company/product/original filename.
    for neutral in [true,false]{
        let mut ignored=0;
        let len=unsafe{if neutral{GetFileVersionInfoSizeExW(2,name.as_ptr(),&mut ignored)}else{GetFileVersionInfoSizeW(name.as_ptr(),&mut ignored)}};
        if len==0||len>1_048_576{continue}
        let mut data=vec![0usize;(len as usize).div_ceil(std::mem::size_of::<usize>())];
        let result=unsafe{if neutral{GetFileVersionInfoExW(2,name.as_ptr(),0,len,data.as_mut_ptr().cast())}else{GetFileVersionInfoW(name.as_ptr(),0,len,data.as_mut_ptr().cast())}};
        if result!=0&&version_identity_matches(&data,original,product){return Ok(())}
    }
    Err(msg(&format!("{original}: executable does not match NEXT package publisher/product metadata (expected Duluka Studios / {product} / {original}).")))
}
pub(super) fn verify_package_only(exe:&Path, pins:&PackageHashes)->io::Result<()> {validate_package_pinned(exe,Some(pins)).map(|_|())}
pub(super) struct PackageHashes {pub container:&'static str,pub worker:&'static str,pub launcher:&'static str}
fn validate_hash(exe:&Path,expected:&str)->io::Result<()> {
    use sha2::{Digest,Sha256};
    reject_link(exe)?;
    let mut file=fs::File::open(exe)?;
    let mut hash=Sha256::new();
    let mut buf=[0u8;65536];loop{let n=file.read(&mut buf)?;if n==0{break}hash.update(&buf[..n]);}
    let actual=format!("{:x}",hash.finalize());
    if !actual.eq_ignore_ascii_case(expected){return Err(msg(&format!("{}: package SHA-256 mismatch; download the complete original installer again.",exe.file_name().unwrap_or_default().to_string_lossy())))}
    Ok(())
}
fn validate_package(exe: &Path) -> io::Result<Paths> {validate_package_pinned(exe,None)}
fn validate_package_pinned(exe:&Path,pins:Option<&PackageHashes>)->io::Result<Paths> {
    let paths = Paths::for_install_check(exe)?;
    if !exe.file_name().is_some_and(|f| f.eq_ignore_ascii_case("NEXT Container.exe")) {
        return Err(msg("Invalid Container module layout."));
    }
    if let Some(pins)=pins {
        // The official installer pins every executable by exact SHA-256.
        // No locale-sensitive resource query is needed for this extracted package.
        validate_hash(exe,pins.container)?;
        validate_hash(&exe.with_file_name("NEXT Container User.exe"),pins.worker)?;
        validate_hash(&paths.root.join("Launcher.exe"),pins.launcher)?;
    }else{
        validate_product(exe, "NEXT Container.exe", "ShadowPlay NEXT")?;
        validate_product(&exe.with_file_name("NEXT Container User.exe"), "NEXT Container User.exe", "ShadowPlay NEXT")?;
        validate_product(&paths.root.join("Launcher.exe"), "Launcher.exe", "NEXT Launcher")?;
    }
    Ok(paths)
}
// A portable build may have been moved or deleted. Verify every surviving
// package executable; only an exact stopped service with matching account,
// data channel and startup task may recover a missing prior package.
fn previous_package(exe: &Path) -> io::Result<(Paths, bool)> {previous_package_pinned(exe,None)}
fn previous_package_pinned(exe: &Path,pins:Option<&PackageHashes>) -> io::Result<(Paths, bool)> {
    if !exe.file_name().is_some_and(|f| f.eq_ignore_ascii_case("NEXT Container.exe")) {
        return Err(msg("Invalid previous Container module layout."));
    }
    if exe.components().any(|c| matches!(c, std::path::Component::ParentDir | std::path::Component::CurDir)) {
        return Err(msg("Unexpected previous service path components."));
    }
    for part in exe.ancestors() { reject_link(part)?; }
    let paths = Paths::for_install_check(exe)?;
    let mut missing = false;
    for (file, original, product) in [
        (exe.to_path_buf(), "NEXT Container.exe", "ShadowPlay NEXT"),
        (exe.with_file_name("NEXT Container User.exe"), "NEXT Container User.exe", "ShadowPlay NEXT"),
        (paths.root.join("Launcher.exe"), "Launcher.exe", "NEXT Launcher"),
    ] {
        reject_link(&file)?;
        match fs::symlink_metadata(&file) {
            Ok(_) => {
                // A previous portable copy of the exact CBT release is already
                // authenticated by its embedded digest even on a localized OS.
                let matched=pins.is_some_and(|p|{
                    let expected=match original{"NEXT Container.exe"=>p.container,"NEXT Container User.exe"=>p.worker,"Launcher.exe"=>p.launcher,_=>return false};
                    validate_hash(&file,expected).is_ok()
                });
                // The prior Launcher and interactive worker are not service identities.
                // The registered exact LocalService Container executable, configured owner SID/token and
                // startup task are validated separately below. Older auxiliary builds may use different metadata.
                if !matched && original=="NEXT Container.exe"{
                    validate_product(&file,original,product).map_err(|e|msg(&format!("Previous installation at {}: {e}",file.display())))?;
                }
            },
            Err(e) if e.kind() == io::ErrorKind::NotFound => missing = true,
            Err(e) => return Err(e),
        }
    }
    Ok((paths, missing))
}
fn recovery_allowed(state: u32, prior: &Paths, target: &Paths) -> bool {
    state == STOPPED && exact_path(&prior.shared, &target.shared)
}
// A missing package in another channel is not an automatic relocation.
// Permit an explicit, one-time switch only when the target already belongs
// to this desktop account, its control token is intact, and a limited
// interactive startup task corroborates the old/new installation.
fn cross_channel_recovery_allowed(state:u32,prior:&Paths,target:&Paths,
    target_owned:bool,target_token_valid:bool,task_verified:bool,approved:bool)->bool {
    state==STOPPED && !exact_path(&prior.shared,&target.shared)
        && target_owned && target_token_valid && task_verified && approved
}
fn installed_path(binary: &str, account: &str, kind: u32) -> io::Result<PathBuf> {
    if !account.eq_ignore_ascii_case(LOCAL) || kind != 16 {
        return Err(msg("Installed service has an unexpected account or service type."));
    }
    let value = binary.strip_suffix(" --service").ok_or_else(|| msg("Unexpected service arguments."))?;
    let unquoted = value.strip_prefix('"').and_then(|v| v.strip_suffix('"')).ok_or_else(|| msg("Installed service path is not an exact quoted executable."))?;
    if unquoted.contains('"') { return Err(msg("Unexpected service command.")); }
    let path = PathBuf::from(unquoted);
    if !path.is_absolute() { return Err(msg("Installed service path must be absolute.")); }
    Ok(path)
}
fn change_binary(svc: &Sc, binary: &str) -> io::Result<()> {
    ok(unsafe { ChangeServiceConfigW(svc.0, u32::MAX, u32::MAX, u32::MAX, wide(binary).as_ptr(), ptr::null(), ptr::null_mut(), ptr::null(), ptr::null(), ptr::null(), ptr::null()) })
}
fn stop_service(svc: &Sc) -> io::Result<()> {
    let mut s = ScmStatus::default();
    ok(unsafe { ControlService(svc.0, 1, &mut s) })?;
    wait_state(svc, STOPPED)
}
fn start_service(svc: &Sc) -> io::Result<()> {
    ok(unsafe { StartServiceW(svc.0, 0, ptr::null()) })?;
    wait_state(svc, RUNNING)?;
    let deadline = Instant::now()+Duration::from_secs(5);
    while !pipe_ready(200) {
        if Instant::now()>=deadline {return Err(msg("NEXT Container Overlay Control did not become ready."));}
        thread::sleep(Duration::from_millis(200));
    }
    Ok(())
}

pub(super) struct CaptureTransitionLease(isize);
impl Drop for CaptureTransitionLease{fn drop(&mut self){unsafe{ReleaseMutex(self.0);CloseHandle(self.0);}}}
pub(super) fn capture_transition_lease(timeout:u32)->io::Result<CaptureTransitionLease>{
 let name=wide(r"Local\Duluka.ShadowPlay.Next.CaptureTransition.v1");
 let mutex=unsafe{CreateMutexW(ptr::null(),0,name.as_ptr())};if mutex==0{return Err(io::Error::last_os_error())}
 let status=unsafe{WaitForSingleObject(mutex,timeout)};
 if status!=0&&status!=0x80{unsafe{CloseHandle(mutex);}return Err(msg("Capture lifecycle transition is busy; retry."))}
 Ok(CaptureTransitionLease(mutex))
}
pub(super) fn capture_service_owns(root:&Path)->io::Result<bool>{
 let scm=handle(unsafe{OpenSCManagerW(ptr::null(),ptr::null(),1)})?;
 let svc=match handle(unsafe{OpenServiceW(scm.0,wide(SERVICE).as_ptr(),0x5)}){Ok(h)=>h,Err(e)if e.raw_os_error()==Some(1060)=>return Ok(false),Err(e)=>return Err(e)};
 let i=query(&svc)?;Ok(i.0==RUNNING&&i.4==16&&owns(&i.2,&i.3,&root.join("NEXT Container").join("NEXT Container.exe")))
}

pub(super) fn build_service_pid(root:&Path)->io::Result<u32>{
 let scm=handle(unsafe{OpenSCManagerW(ptr::null(),ptr::null(),1)})?;
 let svc=handle(unsafe{OpenServiceW(scm.0,wide(SERVICE).as_ptr(),0x5)})?;
 let i=query(&svc)?;
 if i.0!=RUNNING||i.4!=16||!owns(&i.2,&i.3,&root.join("NEXT Container").join("NEXT Container.exe")){return Err(msg("Build gate service identity mismatch"))}
 let mut info=[0u32;9];let mut n=0;
 ok(unsafe{QueryServiceStatusEx(svc.0,0,info.as_mut_ptr().cast(),36,&mut n)})?;
 if info[0]!=16||info[1]!=RUNNING||info[7]==0{return Err(msg("Build gate service not running"))}Ok(info[7])
}

fn exact_path(a: &Path,b: &Path)->bool { a.to_string_lossy().eq_ignore_ascii_case(&b.to_string_lossy()) }
struct Sc(H);
impl Drop for Sc {
    fn drop(&mut self) {
        unsafe {
            CloseServiceHandle(self.0);
        }
    }
}
struct Token(H);
impl Drop for Token {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.0 as isize);
        }
    }
}
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}
fn wide_path(p: &Path) -> Vec<u16> {
    p.as_os_str().encode_wide().chain(Some(0)).collect()
}
fn msg(s: &str) -> io::Error {
    io::Error::other(s)
}
fn ok(v: i32) -> io::Result<()> {
    if v == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}
fn handle(h: H) -> io::Result<Sc> {
    if h.is_null() {
        Err(io::Error::last_os_error())
    } else {
        Ok(Sc(h))
    }
}
unsafe fn from_wide(p: *const u16) -> String {
    if p.is_null() {
        return String::new();
    }
    let mut n = 0;
    while unsafe { *p.add(n) } != 0 {
        n += 1;
    }
    String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(p, n) })
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Work {
    Skip,
    Create,
    Start,
    Repair,
    Restart,
}

fn plan(
    state: Option<u32>,
    automatic: bool,
    provisioned: bool,
    pipe: bool,
    overlay: bool,
) -> io::Result<Work> {
    match state {
        None => Ok(Work::Create),
        Some(STOPPED) => Ok(Work::Start),
        Some(RUNNING) if automatic && provisioned && pipe => Ok(Work::Skip),
        Some(RUNNING) if provisioned && pipe => Ok(Work::Repair), // startup mode only
        Some(RUNNING) if overlay => Err(msg(
            "Turn OFF Overlay in Launcher before repairing the running service.",
        )),
        Some(RUNNING) => Ok(Work::Restart),
        _ => Err(msg(
            "NEXT Container is changing state. Wait a moment, then retry.",
        )),
    }
}

fn current_sid() -> io::Result<(String, bool)> {
    let mut token = ptr::null_mut();
    ok(unsafe { OpenProcessToken(GetCurrentProcess(), 8, &mut token) })?;
    let token = Token(token);
    let mut n = 0;
    unsafe {
        GetTokenInformation(token.0, 1, ptr::null_mut(), 0, &mut n);
    }
    if !(8..=65536).contains(&n) {
        return Err(msg("Cannot read Windows account."));
    }
    let mut words = vec![0usize; (n as usize).div_ceil(std::mem::size_of::<usize>())];
    ok(unsafe { GetTokenInformation(token.0, 1, words.as_mut_ptr().cast(), n, &mut n) })?;
    let mut text = ptr::null_mut();
    ok(unsafe { ConvertSidToStringSidW(words[0] as H, &mut text) })?;
    let sid = unsafe { from_wide(text) };
    unsafe {
        LocalFree(text.cast());
    }
    let mut elevated = 0u32;
    ok(unsafe { GetTokenInformation(token.0, 20, (&mut elevated as *mut u32).cast(), 4, &mut n) })?;
    if !sid.strip_prefix("S-1-5-21-").is_some_and(|s| {
        s.split('-').count() == 4 && s.split('-').all(|x| x.parse::<u32>().is_ok())
    }) {
        return Err(msg(
            "Sign in with the Windows desktop account that uses NEXT.",
        ));
    }
    Ok((sid, elevated != 0))
}

fn query(svc: &Sc) -> io::Result<(u32, u32, String, String, u32)> {
    let mut st = ScmStatus::default();
    ok(unsafe { QueryServiceStatus(svc.0, &mut st) })?;
    let mut n = 0;
    unsafe {
        QueryServiceConfigW(svc.0, ptr::null_mut(), 0, &mut n);
    }
    if !(32..=131072).contains(&n) {
        return Err(msg("Cannot read installed NEXT Container configuration."));
    }
    let mut buf = vec![0usize; (n as usize).div_ceil(std::mem::size_of::<usize>())];
    let cfg = buf.as_mut_ptr().cast::<ScmConfig>();
    ok(unsafe { QueryServiceConfigW(svc.0, cfg, n, &mut n) })?;
    unsafe {
        Ok((
            st.state,
            (*cfg).start,
            from_wide((*cfg).binary),
            from_wide((*cfg).account),
            (*cfg).kind,
        ))
    }
}

fn owns(binary: &str, account: &str, exe: &Path) -> bool {
    let Some(path) = binary.trim().strip_suffix(" --service") else {
        return false;
    };
    let path = path.trim();
    let path = path
        .strip_prefix('"')
        .and_then(|p| p.strip_suffix('"'))
        .unwrap_or(path);
    account.eq_ignore_ascii_case(LOCAL) && path.eq_ignore_ascii_case(&exe.to_string_lossy())
}
fn read(path: &Path, cap: u64) -> io::Result<Option<Vec<u8>>> {
    reject_link(path)?;
    match fs::File::open(path) {
        Ok(file) => {
            let mut bytes = Vec::new();
            file.take(cap + 1).read_to_end(&mut bytes)?;
            if bytes.len() as u64 > cap {
                return Err(msg("Configuration file is too large."));
            }
            Ok(Some(bytes))
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}
fn read_json(path: &Path) -> io::Result<Value> {
    match read(path, 1024 * 1024)? {
        Some(b) => {
            let value: Value =
                serde_json::from_slice(b.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(&b))
                    .map_err(|_| msg("Invalid JSON in Container or Launcher settings."))?;
            if !value.is_object() {
                return Err(msg("Expected a JSON settings object."));
            }
            Ok(value)
        }
        None => Ok(json!({})),
    }
}
fn token_ok(v: &[u8]) -> bool {
    let Ok(s) = std::str::from_utf8(v) else {
        return false;
    };
    let s = s.trim();
    s.len() == 64
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}
fn safe_write(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let tmp = path.with_extension(format!("nextsetup-{}.tmp", std::process::id()));
    reject_link(path)?;
    let mut file = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&tmp)?;
    let result = (|| {
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        reject_link(path)?;
        fs::rename(&tmp, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}
fn safe_create(path: &Path, bytes: &[u8]) -> io::Result<()> {
    reject_link(path)?;
    let mut file=fs::OpenOptions::new().create_new(true).write(true).open(path)?;
    let result=file.write_all(bytes).and_then(|_|file.sync_all());
    drop(file);
    if result.is_err(){let _=fs::remove_file(path);}
    result
}
fn token_bytes() -> io::Result<String> {
    let mut bytes = [0u8; 32];
    if unsafe { BCryptGenRandom(ptr::null_mut(), bytes.as_mut_ptr(), 32, 2) } != 0 {
        return Err(msg("Windows could not generate the local control token."));
    }
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}
fn configured_client(c: &Value) -> io::Result<Option<&str>> {
    match c.get("Control") {
        None | Some(Value::Null) => Ok(None),
        Some(v) if v.is_object() => match v.get("AllowedClientSid") {
            None | Some(Value::Null) => Ok(None),
            Some(Value::String(s)) if s.is_empty() => Ok(None),
            Some(Value::String(s)) => Ok(Some(s)),
            _ => Err(msg("Invalid configured Overlay account.")),
        },
        _ => Err(msg("Invalid Overlay control settings.")),
    }
}
fn pipe_ready(ms: u32) -> bool {
    unsafe { WaitNamedPipeW(wide(CONTROL_PIPE).as_ptr(), ms) != 0 }
}
fn wait_state(svc: &Sc, wanted: u32) -> io::Result<()> {
    let deadline = Instant::now() + Duration::from_secs(15);
    loop {
        let mut s = ScmStatus::default();
        ok(unsafe { QueryServiceStatus(svc.0, &mut s) })?;
        if s.state == wanted {
            return Ok(());
        }
        if s.state == STOPPED && wanted == RUNNING && s.win32_exit != 0 {
            return Err(io::Error::from_raw_os_error(s.win32_exit as i32));
        }
        if Instant::now() >= deadline {
            return Err(msg("Timed out waiting for NEXT Container."));
        }
        thread::sleep(Duration::from_millis(200));
    }
}
fn notify(text: &str, error: bool) {
    unsafe {
        MessageBoxW(
            ptr::null_mut(),
            wide(text).as_ptr(),
            wide(SERVICE).as_ptr(),
            if error { 0x10 } else { 0x40 },
        );
    }
}
fn grant_service_read(exe: &Path) -> io::Result<()> {
    // The SCM launches this image as LocalService. A binary in a user's
    // Downloads folder may not inherit read/execute access for that account.
    // Grant only the service identity access to this exact executable.
    let system_root =
        env::var_os("WINDIR").ok_or_else(|| msg("Windows system directory is unavailable."))?;
    let icacls = Path::new(&system_root).join("System32").join("icacls.exe");
    let status = Command::new(icacls)
        .arg(exe)
        .arg("/grant")
        .arg("*S-1-5-19:(RX)")
        .status()?;
    if !status.success() {
        return Err(msg(
            "Windows could not grant LocalService read/execute access to NEXT Container.exe.",
        ));
    }
    Ok(())
}

fn elevate(exe: &Path, sid: &str, quiet: bool) -> io::Result<()> {
    let args = wide(&format!("--setup-elevated {sid}{}", if quiet {" --quiet"}else{""}));
    let value = unsafe {
        ShellExecuteW(
            ptr::null_mut(),
            wide("runas").as_ptr(),
            wide_path(exe).as_ptr(),
            args.as_ptr(),
            ptr::null(),
            1,
        )
    } as isize;
    if value <= 32 {
        return Err(msg(
            "Administrator approval was cancelled or Windows could not elevate the installer.",
        ));
    }
    Ok(())
}

/// Provision the desktop owner via Task Scheduler rather than elevating the
/// LocalService/session-0 runtime or injecting a token into another session.
/// The task uses the already validated configured client SID, limited
/// interactive token, fixed installed executable and its exact working path.
fn user_startup(exe: &Path, sid: &str, ensure: bool) -> io::Result<bool> {
    startup_task(exe,sid,if ensure {"ensure"}else{"query"},None,true)
}
fn startup_task(exe: &Path, sid: &str, mode: &str, previous: Option<&Path>, start: bool) -> io::Result<bool> {
    let worker = exe.with_file_name("NEXT Container User.exe");
    reject_link(&worker)?;
    if !worker.is_file() {
        return Err(msg("NEXT Container User.exe is missing from this build."));
    }
    let win = env::var_os("WINDIR").ok_or_else(|| msg("Windows system directory is unavailable."))?;
    let powershell = Path::new(&win).join(r"System32\WindowsPowerShell\v1.0\powershell.exe");
    let script = include_str!("user_startup.ps1");
    let bytes: Vec<u8> = script.encode_utf16().flat_map(u16::to_le_bytes).collect();
    let encoded = base64::engine::general_purpose::STANDARD.encode(bytes);
    let output = Command::new(powershell)
        .args(["-NoLogo", "-NoProfile", "-NonInteractive", "-EncodedCommand", &encoded])
        .env("SPN_TASK_EXE", &worker)
        .env("SPN_TASK_SID", sid)
        .env("SPN_TASK_MODE", mode)
        .env("SPN_TASK_PREVIOUS_EXE", previous.map(|p| p.with_file_name("NEXT Container User.exe")).unwrap_or_default())
        .env("SPN_TASK_START",if start {"1"}else{"0"})
        .creation_flags(0x08000000) // CREATE_NO_WINDOW
        .output()?;
    match output.status.code() {
        Some(0) => Ok(true),
        Some(3) if mode == "query" || mode == "recover-query" || mode == "switch-query" => Ok(false),
        Some(5) => Err(io::Error::new(io::ErrorKind::PermissionDenied, String::from_utf8_lossy(&output.stderr).trim().to_owned())),
        _ => {
            let detail = String::from_utf8_lossy(&output.stderr);
            Err(io::Error::other(format!("Container User startup task: {}", detail.trim())))
        }
    }
}
fn isolated_channel_payload(sid:&str,prior_token:&[u8])->io::Result<(Vec<u8>,Vec<u8>)>{
    let cfg=serde_json::to_vec_pretty(&json!({"Control":{"AllowedClientSid":sid}})).map_err(io::Error::other)?;
    let token=token_bytes()?.into_bytes();
    if !token_ok(&token)||token==prior_token{return Err(msg("Could not generate an independent control token."));}
    Ok((cfg,token))
}
fn tokens_equivalent(a:&[u8],b:&[u8])->bool{token_ok(a)&&token_ok(b)&&std::str::from_utf8(a).unwrap().trim()==std::str::from_utf8(b).unwrap().trim()}
type InstalledService=(u32,u32,String,String,u32);
fn migrate_service(svc:&Sc, info:&InstalledService, old:&Path, new:&Path, prior:&Paths, target:&Paths, sid:&str, require_preprovisioned_target:bool)->io::Result<()> {
    let _capture_transition=capture_transition_lease(5000)?;
    if ![STOPPED,RUNNING].contains(&info.0) {return Err(msg("Wait for NEXT Container to finish changing state."));}
    let old_token=read(&prior.control_token(),80)?.filter(|b|token_ok(b)).ok_or_else(||msg("Previous account token is invalid."))?;
    let old_cfg=read_json(&prior.config())?;if configured_client(&old_cfg)?!=Some(sid){return Err(msg("Previous account ownership changed during switch."));}
    let target_cfg=read_json(&target.config())?;
    let target_sid=configured_client(&target_cfg)?;
    if target_sid.is_some_and(|v|v!=sid) {return Err(msg("Target data belongs to another account."));}
    // Preflight task ownership (only prior exact worker or new exact worker).
    startup_task(new,sid,"switch-query",Some(old),false)?;
    let mut created:Vec<(PathBuf,Vec<u8>)>=Vec::new();
    let mut rotated:Vec<(PathBuf,Vec<u8>,Vec<u8>)>=Vec::new();
    let result=(||{
      if !exact_path(&prior.shared,&target.shared) {
        fs::create_dir_all(&target.shared)?;reject_link(&target.shared)?;
        let state=read(&target.config(),1024*1024)?;
        let token=read(&target.control_token(),80)?;
        match (state,token) {
           (None,None) if !require_preprovisioned_target=>{
             let (new_cfg,new_token)=isolated_channel_payload(sid,&old_token)?;
             for (path,bytes) in [(target.config(),new_cfg),(target.control_token(),new_token)] {
               safe_create(&path,&bytes)?;created.push((path,bytes));
             }
           },
                      (Some(state),Some(t)) if target_sid==Some(sid)&&token_ok(&t)=>{
             let current:Value=serde_json::from_slice(&state).map_err(io::Error::other)?;if configured_client(&current)?!=Some(sid){return Err(msg("Target account ownership changed during setup."));}
             // Repair a previously cloned token only in the inactive target bank.
             // Never change the running prior bank or overwrite target settings.
             if tokens_equivalent(&t,&old_token){
               let (_,replacement)=isolated_channel_payload(sid,&old_token)?;
               let path=target.control_token();safe_write(&path,&replacement)?;
               rotated.push((path,t,replacement));
             }
           },
           _=>return Err(msg("Target account provisioning is incomplete; repair it before migration.")),
        }
        // A new channel starts with its own settings and fresh token. Existing target settings remain untouched.
      }
      grant_service_read(new)?;
      let now=query(svc)?;
      if now.2!=info.2 || now.3!=info.3 || now.4!=info.4 || now.1!=info.1 {return Err(msg("Service identity changed during setup; refused."));}
      if now.0!=info.0 {return Err(msg("Service state changed during setup; retry."));}
      if info.0==RUNNING {stop_service(svc)?;}
      startup_task(new,sid,"switch-query",Some(old),false)?;
      let stopped=query(svc)?;
      if stopped.0!=STOPPED || stopped.1!=info.1 || stopped.2!=info.2 || stopped.3!=info.3 || stopped.4!=info.4 {return Err(msg("Service changed while stopping; refused."));}
      change_binary(svc,&format!("\"{}\" --service",new.display()))?;
      if info.1!=4 { start_service(svc)?; }
      startup_task(new,sid,"ensure",Some(old),info.1!=4)?;
      Ok(())
    })();
    if let Err(err)=result {
       // Restore only the exact original/new verified service identity. Never
       // touch a different path/account/type if another installer won the race.
       let rollback=(||{
         let now=query(svc)?;
         if now.3!=info.3 || now.4!=info.4 || now.1!=info.1 {return Err(msg("Service ownership changed during migration."));}
         if owns(&now.2,&now.3,new) {
            if now.0==RUNNING {stop_service(svc)?;}
            change_binary(svc,&info.2)?;
         } else if now.2!=info.2 {return Err(msg("Service path changed during migration."));}
         if info.0==RUNNING && query(svc)?.0==STOPPED {start_service(svc)?;}
         Ok(())
       })();
       // If service ownership cannot be restored, retain candidate config for
       // manual recovery rather than deleting data a running service may use.
       if let Err(recovery)=rollback {return Err(io::Error::other(format!("Migration failed: {err}; rollback failed: {recovery}")));}
       for (file,original,replacement) in rotated.into_iter().rev(){
          if read(&file,80)?.as_deref()==Some(replacement.as_slice()){safe_write(&file,&original)?;}
          else{return Err(msg("Migration failed and target token changed again; retain data for manual recovery."));}
       }
       for (file,bytes) in created.into_iter().rev() {
          if read(&file,1024*1024)?.as_deref()==Some(bytes.as_slice()) {let _=fs::remove_file(file);}
       }
       return Err(io::Error::other(format!("Migration did not complete: {err}")));
    }
    Ok(())
}
fn setup(exe:PathBuf,pins:Option<&PackageHashes>) -> io::Result<Option<&'static str>> {
    if env::var_os("SHADOWPLAY_NEXT_DATA").is_some() {
        return Err(msg("Run the installed build outside a test data override."));
    }
    reject_link(&exe)?;
    let paths = validate_package_pinned(&exe,pins)?;
    reject_link(&paths.shared)?;
    let (sid, admin) = current_sid()?;
    let args: Vec<String> = env::args().skip(1).collect();
    let automatic = args.first().is_some_and(|a| a == "--auto-setup")
        || args.get(2).is_some_and(|a| a == "--quiet");
    match args.as_slice() {
        [] => {},
        [a] if a=="--auto-setup" => {},
        [a, owner] if a=="--setup-elevated" && owner==&sid && admin => {},
        [a, owner, q] if a=="--setup-elevated" && owner==&sid && q=="--quiet" && admin => {},
        _ => return Err(msg("Run setup as the same Windows account that uses Launcher.")),
    }
    // Global session-local setup exclusion, independent of package root.
    // Release before prompting so the elevated child can acquire it.
    let setup_name=wide(r"Global\Duluka.ShadowPlay.Next.ContainerSetup");
    let mutex = unsafe { CreateMutexW(ptr::null(), 0, setup_name.as_ptr()) };
    let last_error=unsafe{GetLastError()};
    if mutex == 0 { return Err(io::Error::from_raw_os_error(last_error as i32)); }
    let already = last_error == 183;
    let guard=Token(mutex as H);
    if already { return Ok(None); }
    // Non-admin opens query rights only. A complete installation never prompts for UAC.
    let scm =
        handle(unsafe { OpenSCManagerW(ptr::null(), ptr::null(), if admin { 3 } else { 1 }) })?;
    let name = wide(SERVICE);
    let access = if admin { 0x37 } else { 0x5 }; // query config/status, plus change/start/stop only when elevated
    let svc = match handle(unsafe { OpenServiceW(scm.0, name.as_ptr(), access) }) {
        Ok(h) => Some(h),
        Err(e) if e.raw_os_error() == Some(1060) => None,
        Err(e) => return Err(e),
    };
    let info = svc.as_ref().map(query).transpose()?;
    if let Some(ref i)=info {
        let old=installed_path(&i.2,&i.3,i.4)?;
        if !exact_path(&old,&exe) {
            let (prior, missing)=previous_package_pinned(&old,pins)?;
            let cross_missing=missing && !exact_path(&prior.shared,&paths.shared);
            if missing && i.0!=STOPPED {
                return Err(msg("The previous NEXT package is missing. Wait until the NEXT Container service is fully stopped, then retry."));
            }
            let prior_cfg=read_json(&prior.config())?;
            if configured_client(&prior_cfg)? != Some(&sid) || !read(&prior.control_token(),80)?.is_some_and(|b| token_ok(&b)) {
                return Err(msg("Previous installation is not owned by this Windows account."));
            }
            // Do not create credentials in a different channel when the old
            // package is gone. Both data channels must already be provisioned.
            let (target_owned,target_token_valid)=if cross_missing {
                let cfg=read_json(&paths.config())?;
                (configured_client(&cfg)?==Some(&sid),read(&paths.control_token(),80)?.is_some_and(|b|token_ok(&b)))
            }else{(false,false)};
            if cross_missing && !(target_owned&&target_token_valid) {
                return Err(msg("The previous package is missing and the target channel is not already provisioned for this account. Restore the previous package first."));
            }
            if !admin {
                drop(guard);
                elevate(&exe,&sid,automatic)?;
                return Ok(None);
            }
            if cross_missing {
                let task_verified=startup_task(&exe,&sid,"recover-query",Some(&old),false)?;
                if !cross_channel_recovery_allowed(i.0,&prior,&paths,target_owned,target_token_valid,task_verified,true) {
                    return Err(msg("Cross-channel recovery requires the exact stopped NEXT service and its verified limited interactive startup task."));
                }
                // Cross-channel repair must be approved even in auto-setup;
                // never silently switch Product to DEV or modify account data.
                let prompt=format!("The previous NEXT package is missing.\n\nSwitch the stopped NEXT Container and startup task to this existing data channel?\n\nPrevious: {}\nNew: {}\n\nBoth channels' existing account settings will be kept.",old.display(),exe.display());
                let answer=unsafe{MessageBoxW(ptr::null_mut(),wide(&prompt).as_ptr(),wide(SERVICE).as_ptr(),0x00000004|0x00000030|0x00000100)};
                if !cross_channel_recovery_allowed(i.0,&prior,&paths,target_owned,target_token_valid,task_verified,answer==6){
                    return Err(msg("NEXT Container channel switch cancelled; nothing was replaced."));
                }
            } else if missing && recovery_allowed(i.0,&prior,&paths) && !startup_task(&exe, &sid, "recover-query", Some(&old), false)? {
                // No task exists. The stopped exact LocalService registration,
                // same data channel, configured SID and token were checked.
                // With the old binary and corroborating task both absent,
                // ask the elevated desktop owner to approve this exact repair.
                let prompt = format!("The previous NEXT package and startup task are missing. Repair the stopped NEXT Container service and create a new startup task?\n\nPrevious: {}\nNew: {}\n\nExisting settings will be kept.", old.display(), exe.display());
                let answer = unsafe { MessageBoxW(ptr::null_mut(), wide(&prompt).as_ptr(), wide(SERVICE).as_ptr(), 0x00000004 | 0x00000030 | 0x00000100) };
                if answer != 6 { return Err(msg("NEXT Container recovery cancelled; nothing was replaced.")); }
            }
            migrate_service(svc.as_ref().unwrap(), i, &old, &exe, &prior, &paths, &sid,cross_missing)?;
            return Ok(Some("NEXT Container and its user startup now point to this package."));
        }
        if i.1==4 { return Ok(None); } // explicit Disabled startup type is preserved.
    }
    let mut cfg = read_json(&paths.config())?;
    let current = configured_client(&cfg)?;
    if current.is_some_and(|s| s != sid) {
        return Err(msg(
            "Overlay Control is assigned to a different Windows account. Nothing was replaced.",
        ));
    }
    let same = current == Some(&sid);
    let valid = read(&paths.control_token(), 80)?.is_some_and(|b| token_ok(&b));
    let enabled = read_json(&paths.launcher_config())?
        .pointer("/OSC/Enabled")
        .and_then(Value::as_bool)
        == Some(true);
    let pipe = info.as_ref().is_some_and(|i| i.0 == RUNNING) && pipe_ready(300);
    let work = plan(
        info.as_ref().map(|i| i.0),
        info.is_some(),
        same && valid,
        pipe,
        enabled,
    )?;
    let startup_ready = user_startup(&exe, &sid, false)?;
    if work == Work::Skip {
        if startup_ready {
            return Ok(None);
        }
        match user_startup(&exe, &sid, true) {
            Ok(_) => return Ok(Some("NEXT Container User startup repaired. The existing service was not restarted.")),
            Err(err) if !admin && err.kind() == io::ErrorKind::PermissionDenied => {
                drop(guard);
                elevate(&exe, &sid, automatic)?;
                return Ok(None);
            }
            Err(err) => return Err(err),
        }
    }
    if !admin {
        drop(guard);
        elevate(&exe, &sid, automatic)?;
        return Ok(None);
    }
    grant_service_read(&exe)?;

    if !same || !valid {
        fs::create_dir_all(&paths.shared)?;
        reject_link(&paths.shared)?;
        // Write the token before publishing a newly provisioned account.
        if !valid {
            safe_write(&paths.control_token(), token_bytes()?.as_bytes())?;
        }
        if !same {
            if cfg.get("Control").is_none_or(Value::is_null) {
                cfg["Control"] = json!({});
            }
            cfg["Control"]["AllowedClientSid"] = json!(sid);
            let data = serde_json::to_vec_pretty(&cfg)
                .map_err(|_| msg("Cannot serialize Container settings."))?;
            safe_write(&paths.config(), &data)?;
        }
    }
    let svc = match svc {
        Some(svc) => svc,
        None => {
            let bin = wide(&format!("\"{}\" --service", exe.display()));
            handle(unsafe {
                CreateServiceW(
                    scm.0,
                    name.as_ptr(),
                    name.as_ptr(),
                    access,
                    16,
                    AUTO,
                    1,
                    bin.as_ptr(),
                    ptr::null(),
                    ptr::null_mut(),
                    ptr::null(),
                    wide(LOCAL).as_ptr(),
                    ptr::null(),
                )
            })?
        }
    };
    if work == Work::Restart {
        let mut s = ScmStatus::default();
        ok(unsafe { ControlService(svc.0, 1, &mut s) })?;
        wait_state(&svc, STOPPED)?;
    }
    if matches!(work, Work::Create | Work::Start | Work::Restart) {
        ok(unsafe { StartServiceW(svc.0, 0, ptr::null()) })?;
        wait_state(&svc, RUNNING)?;
    }
    let deadline = Instant::now() + Duration::from_secs(5);
    while !pipe_ready(200) {
        if Instant::now() >= deadline {
            return Err(msg("NEXT Container started, but Overlay Control is not ready. Check the Container log."));
        }
        thread::sleep(Duration::from_millis(200));
    }
    user_startup(&exe, &sid, true)?;
    Ok(Some(
        "NEXT Container is running. Overlay Control and Container User sign-in startup are ready.",
    ))
}

pub(super) fn run() -> io::Result<()> { run_for(env::current_exe()?,None) }
pub(super) fn run_for(exe:PathBuf,pins:Option<&PackageHashes>) -> io::Result<()> {
    match setup(exe,pins) {
        Ok(Some(text)) => {
            if !env::args().any(|a|a=="--auto-setup"||a=="--quiet") { notify(text, false); }
            Ok(())
        }
        Ok(None) => Ok(()),
        Err(err) => {
            notify(&err.to_string(), true);
            Err(err)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore]
    fn prior_auxiliary_metadata_does_not_block_owned_service(){
        let package=PathBuf::from(env::var_os("SPN_TEST_PACKAGE_ROOT").expect("explicit package root"));
        let root=env::temp_dir().join(format!("NEXT-prior-metadata-fixture-{}",std::process::id()));
        let module=root.join("NEXT Container");fs::create_dir_all(&module).unwrap();
        let exe=module.join("NEXT Container.exe");
        fs::copy(package.join("NEXT Container").join("NEXT Container.exe"),&exe).unwrap();
        fs::write(root.join("Launcher.exe"),b"test-only older auxiliary file").unwrap();
        fs::write(module.join("NEXT Container User.exe"),b"test-only older auxiliary file").unwrap();
        assert!(previous_package(&exe).is_ok());
        fs::write(&exe,b"not our service").unwrap();
        assert!(previous_package(&exe).is_err());
    }
    #[test]
    #[ignore]
    fn actual_package_metadata_read_only(){
        let root=PathBuf::from(env::var_os("SPN_TEST_PACKAGE_ROOT").expect("explicit package root"));
        validate_package(&root.join("NEXT Container").join("NEXT Container.exe")).unwrap();
        assert!(validate_product(&root.join("Launcher.exe"),"not-the-launcher.exe","NEXT Launcher").is_err());
    }
    #[test]
    fn relocation_accepts_only_quoted_localservice_own_process() {
        let expected=PathBuf::from(r"C:\Extracted\NEXT Container\NEXT Container.exe");
        let valid=r#""C:\Extracted\NEXT Container\NEXT Container.exe" --service"#;
        assert_eq!(installed_path(valid,LOCAL,16).unwrap(),expected);
        assert!(installed_path(valid,"LocalSystem",16).is_err());
        assert!(installed_path(valid,LOCAL,32).is_err());
        assert!(installed_path(r"C:\Extracted\NEXT Container\NEXT Container.exe --service",LOCAL,16).is_err());
        assert!(installed_path(r#""C:\Extracted\NEXT Container\NEXT Container.exe" --service extra"#,LOCAL,16).is_err());
        assert!(installed_path(r#""relative.exe" --service"#,LOCAL,16).is_err());
    }
    #[test]
    fn missing_package_recovery_is_stopped_and_same_channel_only() {
        let mk = |root: &str, shared: &str| Paths { root: PathBuf::from(root), shared: PathBuf::from(shared), local: None };
        let old=mk(r"C:\Old",r"C:\Data\ShadowPlay NEXT DEV");
        let new=mk(r"C:\New",r"C:\Data\ShadowPlay NEXT DEV");
        let product=mk(r"C:\Product",r"C:\Data\ShadowPlay NEXT");
        assert!(recovery_allowed(STOPPED,&old,&new));
        assert!(!recovery_allowed(RUNNING,&old,&new));
        assert!(!recovery_allowed(STOPPED,&old,&product));
        assert!(previous_package(Path::new(r"C:\Old\NEXT Container\other.exe")).is_err());
    }
    #[test]
    fn missing_cross_channel_recovery_requires_existing_verified_target_and_confirmation() {
        let mk=|root:&str,shared:&str|Paths{root:PathBuf::from(root),shared:PathBuf::from(shared),local:None};
        let product=mk(r"C:\Old",r"C:\ProgramData\ShadowPlay NEXT");
        let dev=mk(r"A:\Build-DEV",r"C:\ProgramData\ShadowPlay NEXT DEV");
        assert!(cross_channel_recovery_allowed(STOPPED,&product,&dev,true,true,true,true));
        assert!(!cross_channel_recovery_allowed(RUNNING,&product,&dev,true,true,true,true));
        assert!(!cross_channel_recovery_allowed(STOPPED,&product,&product,true,true,true,true));
        assert!(!cross_channel_recovery_allowed(STOPPED,&product,&dev,false,true,true,true));
        assert!(!cross_channel_recovery_allowed(STOPPED,&product,&dev,true,false,true,true));
        assert!(!cross_channel_recovery_allowed(STOPPED,&product,&dev,true,true,false,true));
        assert!(!cross_channel_recovery_allowed(STOPPED,&product,&dev,true,true,true,false));
    }
    #[test]
    fn migration_create_never_overwrites_existing_file() {
        let dir=env::temp_dir().join(format!("next-migration-test-{}",std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let p=dir.join("settings.json");
        safe_create(&p,b"existing").unwrap();
        assert!(safe_create(&p,b"attempt").is_err());
        assert_eq!(fs::read(&p).unwrap(),b"existing");
        fs::remove_file(&p).unwrap();fs::remove_dir(&dir).unwrap();
    }
    #[test]
    fn setup_plan_is_idempotent_and_does_not_stop_an_active_overlay() {
        assert_eq!(
            plan(None, false, false, false, false).unwrap(),
            Work::Create
        );
        assert_eq!(
            plan(Some(RUNNING), true, true, true, true).unwrap(),
            Work::Skip
        );
        assert_eq!(
            plan(Some(RUNNING), false, true, true, true).unwrap(),
            Work::Repair
        );
        assert_eq!(
            plan(Some(STOPPED), true, true, false, false).unwrap(),
            Work::Start
        );
        assert_eq!(
            plan(Some(RUNNING), true, false, true, false).unwrap(),
            Work::Restart
        );
        assert!(plan(Some(RUNNING), true, false, true, true).is_err());
        assert!(plan(Some(2), true, true, false, false).is_err());
    }
    #[test]
    fn ownership_is_exact_and_rejects_other_installations() {
        let p = Path::new(r"C:\DEV\NEXT Container\NEXT Container.exe");
        assert!(owns(
            r#""C:\DEV\NEXT Container\NEXT Container.exe" --service"#,
            LOCAL,
            p
        ));
        assert!(!owns(
            r#""D:\DEV\NEXT Container\NEXT Container.exe" --service"#,
            LOCAL,
            p
        ));
        assert!(!owns(
            r#""C:\DEV\NEXT Container\NEXT Container.exe" --service"#,
            "LocalSystem",
            p
        ));
        assert!(!owns(
            r#""C:\DEV\NEXT Container\NEXT Container.exe" --service extra"#,
            LOCAL,
            p
        ));
    }
    #[test]
    fn malformed_state_is_not_silently_replaced() {
        assert!(token_ok("a".repeat(64).as_bytes()));
        assert!(!token_ok("Q".repeat(64).as_bytes()));
        assert!(configured_client(&json!({"Control":false})).is_err());
        assert!(configured_client(&json!({"Control":{"AllowedClientSid":1}})).is_err());
    }
    #[test]
    fn dynamic_switch_initializes_independent_channel() {
        let sid="S-1-5-21-1-2-3-1001";
        let old=token_bytes().unwrap();
        let (cfg,token)=isolated_channel_payload(sid,old.as_bytes()).unwrap();
        let cfg:Value=serde_json::from_slice(&cfg).unwrap();
        assert_eq!(configured_client(&cfg).unwrap(),Some(sid));
        assert_eq!(cfg.as_object().unwrap().len(),1);
        assert!(token_ok(&token));assert_ne!(token,old.as_bytes());assert!(tokens_equivalent(old.as_bytes(),old.as_bytes()));assert!(!tokens_equivalent(&token,old.as_bytes()));
    }
    #[test]
    fn generated_tokens_are_valid_and_distinct() {
        let a = token_bytes().unwrap();
        let b = token_bytes().unwrap();
        assert!(token_ok(a.as_bytes()) && token_ok(b.as_bytes()));
        assert_ne!(a, b);
    }
}
