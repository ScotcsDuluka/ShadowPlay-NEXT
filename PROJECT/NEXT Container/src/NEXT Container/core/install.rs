use super::paths::{reject_link, Paths};
use serde_json::{json, Value};
use std::{
    env,
    ffi::c_void,
    fs,
    io::{self, Read, Write},
    os::windows::ffi::OsStrExt,
    path::Path,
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

fn query(svc: &Sc) -> io::Result<(u32, bool, String, String)> {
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
            (*cfg).start == AUTO,
            from_wide((*cfg).binary),
            from_wide((*cfg).account),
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
fn elevate(exe: &Path, sid: &str) -> io::Result<()> {
    let args = wide(&format!("--setup-elevated {sid}"));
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

fn setup() -> io::Result<Option<&'static str>> {
    if env::var_os("SHADOWPLAY_NEXT_DATA").is_some() {
        return Err(msg("Run the installed build outside a test data override."));
    }
    let exe = env::current_exe()?;
    reject_link(&exe)?;
    let paths = Paths::for_install_check(&exe)?;
    reject_link(&paths.shared)?;
    if !exe
        .file_name()
        .is_some_and(|f| f.eq_ignore_ascii_case("NEXT Container.exe"))
        || !paths.root.join("Launcher.exe").is_file()
    {
        return Err(msg(
            "Run NEXT Container.exe from NEXT Container inside the extracted build.",
        ));
    }
    let (sid, admin) = current_sid()?;
    let mut args = env::args().skip(1);
    if let Some(arg) = args.next() {
        if arg != "--setup-elevated"
            || args.next().as_deref() != Some(&sid)
            || args.next().is_some()
            || !admin
        {
            return Err(msg(
                "Run setup as the same Windows account that uses Launcher.",
            ));
        }
    }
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
    if info.as_ref().is_some_and(|i| !owns(&i.2, &i.3, &exe)) {
        return Err(msg(
            "A different build or account owns NEXT Container. Nothing was replaced.",
        ));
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
        info.as_ref().is_some_and(|i| i.1),
        same && valid,
        pipe,
        enabled,
    )?;
    if work == Work::Skip {
        return Ok(None);
    }
    if !admin {
        elevate(&exe, &sid)?;
        return Ok(None);
    }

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
    if info.as_ref().is_some_and(|i| !i.1) {
        ok(unsafe {
            ChangeServiceConfigW(
                svc.0,
                u32::MAX,
                AUTO,
                u32::MAX,
                ptr::null(),
                ptr::null(),
                ptr::null_mut(),
                ptr::null(),
                ptr::null(),
                ptr::null(),
                ptr::null(),
            )
        })?;
    }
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
    Ok(Some(
        "NEXT Container is running. Overlay Control is ready and Windows startup is enabled.",
    ))
}

pub(super) fn run() -> io::Result<()> {
    match setup() {
        Ok(Some(text)) => {
            notify(text, false);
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
    fn generated_tokens_are_valid_and_distinct() {
        let a = token_bytes().unwrap();
        let b = token_bytes().unwrap();
        assert!(token_ok(a.as_bytes()) && token_ok(b.as_bytes()));
        assert_ne!(a, b);
    }
}
