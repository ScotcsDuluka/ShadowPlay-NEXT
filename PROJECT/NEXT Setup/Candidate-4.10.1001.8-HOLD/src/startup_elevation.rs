//! Startup UAC contract. Interactive outer bootstrap elevates itself before
//! extracting any payload; same desktop user's SID/session is checked again.
use std::os::windows::{ffi::OsStrExt, fs::OpenOptionsExt};
use std::{
    ffi::{c_void, OsStr, OsString},
    io,
    path::Path,
    ptr,
};
#[path = "desktop_identity_observer.rs"]
#[allow(dead_code)]
mod desktop_observer;
type H = *mut c_void;
type R<T> = Result<T, Box<dyn std::error::Error>>;
#[repr(C)]
struct ExecuteInfo {
    size: u32,
    mask: u32,
    hwnd: H,
    verb: *const u16,
    file: *const u16,
    parameters: *const u16,
    directory: *const u16,
    show: i32,
    instance: H,
    id_list: H,
    class: *const u16,
    class_key: H,
    hot_key: u32,
    icon: H,
    process: H,
}
#[link(name = "shell32")]
unsafe extern "system" {
    fn ShellExecuteExW(info: *mut ExecuteInfo) -> i32;
}
#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetCurrentProcess() -> H;
    fn GetCurrentProcessId() -> u32;
    fn CloseHandle(handle: H) -> i32;
    fn OpenProcess(access: u32, inherit: i32, pid: u32) -> H;
    fn ProcessIdToSessionId(pid: u32, session: *mut u32) -> i32;
    fn LocalFree(p: H) -> H;
    fn WaitForSingleObject(h: H, ms: u32) -> u32;
    fn GetExitCodeProcess(h: H, code: *mut u32) -> i32;
}
#[link(name = "advapi32")]
unsafe extern "system" {
    fn OpenProcessToken(process: H, access: u32, token: *mut H) -> i32;
    fn GetTokenInformation(token: H, class: u32, data: H, len: u32, needed: *mut u32) -> i32;
    fn ConvertSidToStringSidW(sid: H, text: *mut *mut u16) -> i32;
}
#[link(name = "user32")]
unsafe extern "system" {
    fn GetShellWindow() -> H;
    fn GetWindowThreadProcessId(window: H, pid: *mut u32) -> u32;
}
struct Handle(H);
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.0);
        }
    }
}
fn fail(s: &str) -> Box<dyn std::error::Error> {
    io::Error::other(s).into()
}
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}
fn wide_path(p: &Path) -> Vec<u16> {
    p.as_os_str().encode_wide().chain(Some(0)).collect()
}
fn token(process: H) -> R<Handle> {
    unsafe {
        let mut h = ptr::null_mut();
        if OpenProcessToken(process, 8, &mut h) == 0 {
            return Err(io::Error::last_os_error().into());
        }
        Ok(Handle(h))
    }
}
fn sid(token: &Handle) -> R<String> {
    unsafe {
        let mut size = 0;
        GetTokenInformation(token.0, 1, ptr::null_mut(), 0, &mut size);
        if !(8..=65536).contains(&size) {
            return Err(fail("Windows user SID unavailable"));
        }
        let mut words = vec![0usize; (size as usize).div_ceil(std::mem::size_of::<usize>())];
        if GetTokenInformation(token.0, 1, words.as_mut_ptr().cast(), size, &mut size) == 0 {
            return Err(io::Error::last_os_error().into());
        }
        let mut text = ptr::null_mut();
        if ConvertSidToStringSidW(words[0] as H, &mut text) == 0 {
            return Err(io::Error::last_os_error().into());
        }
        let mut n = 0;
        while n < 256 && *text.add(n) != 0 {
            n += 1
        }
        let parsed = String::from_utf16(std::slice::from_raw_parts(text, n));
        LocalFree(text.cast());
        let s = parsed?;
        if !valid_sid(&s) {
            return Err(fail("Use the interactive Windows desktop account"));
        }
        Ok(s)
    }
}
fn valid_sid(s: &str) -> bool {
    s.strip_prefix("S-1-5-21-").is_some_and(|x| {
        x.split('-').count() == 4 && x.split('-').all(|a| a.parse::<u32>().is_ok())
    })
}
fn session(pid: u32) -> R<u32> {
    unsafe {
        let mut s = 0;
        if ProcessIdToSessionId(pid, &mut s) == 0 {
            return Err(io::Error::last_os_error().into());
        }
        if s == 0 {
            return Err(fail("Interactive desktop session required"));
        }
        Ok(s)
    }
}
fn elevation_kind(t:&Handle)->R<u32> {
    let (mut value,mut bytes)=(0u32,0u32);
    if unsafe{GetTokenInformation(t.0,18,(&mut value as *mut u32).cast(),4,&mut bytes)}==0 || bytes!=4 || !matches!(value,1|2|3){
        return Err(fail("Windows elevation type unavailable"));
    }
    Ok(value)
}
pub fn elevated() -> R<bool> {
    token_elevated(&token(unsafe { GetCurrentProcess() })?)
}
fn token_elevated(t: &Handle) -> R<bool> {
    unsafe {
        let mut v = 0u32;
        let mut n = 0;
        if GetTokenInformation(t.0, 20, (&mut v as *mut u32).cast(), 4, &mut n) == 0 {
            return Err(io::Error::last_os_error().into());
        }
        Ok(v != 0)
    }
}
#[derive(Debug, PartialEq, Eq)]
pub struct Identity {
    pub sid: String,
    pub session: u32,
}
pub fn desktop_identity() -> R<Identity> {
    let (identity,full_admin)=desktop_owner_mode()?;
    if full_admin && !admin_only_compatibility_compiled() {
        return Err(fail("The Windows desktop is running with full administrator rights. NEXT Container User requires a normal or proven constrained desktop token. No new installation was started."));
    }
    Ok(identity)
}
// Build-time HOLD switch; no user arguments or environment can enable this.
// The actual worker is still verified separately by readiness.
pub fn admin_only_compatibility_compiled()->bool {
    option_env!("NEXT_SETUP_ENABLE_ADMIN_ONLY")==Some("1") &&
    option_env!("NEXT_SETUP_USER_BOOTSTRAP_SHA256").is_some_and(|p|p.len()==64 && p.bytes().all(|b|b.is_ascii_hexdigit()))
}
// Read-only same-owner/session observation, NOT admission to the Setup lane.
pub fn desktop_owner_mode() -> R<(Identity,bool)> {
    let mine = token(unsafe { GetCurrentProcess() })?;
    let my_sid = sid(&mine)?;
    let my_session = session(unsafe { GetCurrentProcessId() })?;
    // Bind to the actual Windows shell process in the same desktop. No account
    // names, environment variables, user-supplied SIDs, or admin credential override.
    unsafe {
        let shell = GetShellWindow();
        let mut pid = 0;
        if shell.is_null()
            || GetWindowThreadProcessId(shell, &mut pid) == 0
            || pid == 0
            || session(pid)? != my_session
        {
            return Err(fail("Original interactive desktop account unavailable"));
        }
        let p = OpenProcess(0x1000, 0, pid);
        if p.is_null() {
            return Err(io::Error::last_os_error().into());
        }
        let p = Handle(p);
        let shell_token = token(p.0)?;
        let shell_sid = sid(&shell_token)?;
        if my_sid != shell_sid {
            return Err(fail("Use administrator approval with the same signed-in Windows account. No installation was started."));
        }
        let full_admin=token_elevated(&shell_token)?;
        if full_admin && (elevation_kind(&shell_token)?!=1 || elevation_kind(&mine)?!=1 || !desktop_observer::verified_full_admin_owner(&my_sid,my_session)?) {
            return Err(fail("Full administrator desktop does not match a verified original owner"));
        }
        Ok((Identity {
            sid: my_sid,
            session: my_session,
        }, full_admin))
    }
}
pub fn interactive_args(args: &[OsString]) -> bool {
    args.is_empty()
        || (args.len() == 2
            && args[0] == OsStr::new("--dynamic-ticket")
            && args[1].to_str().is_some_and(valid_nonce))
}
pub fn marker(args: &[OsString], kind: &str) -> R<(Identity, Vec<OsString>)> {
    if args.len() < 3 || args[0] != OsStr::new(kind) {
        return Err(fail("Invalid Setup startup handoff"));
    }
    let s = args[1]
        .to_str()
        .filter(|v| valid_sid(v))
        .ok_or_else(|| fail("Invalid startup account"))?;
    let session = args[2]
        .to_str()
        .and_then(|x| x.parse::<u32>().ok())
        .filter(|s| *s != 0)
        .ok_or_else(|| fail("Invalid startup session"))?;
    let rest = args[3..].to_vec();
    if !interactive_args(&rest) || (!rest.is_empty() && kind != "--startup-elevated") {
        return Err(fail("Unexpected Launcher Setup arguments"));
    }
    Ok((
        Identity {
            sid: s.to_owned(),
            session,
        },
        rest,
    ))
}
pub fn validate_marker(args: &[OsString], kind: &str) -> R<Vec<OsString>> {
    let (expected, rest) = marker(args, kind)?;
    if !elevated()? || desktop_identity()? != expected {
        return Err(fail("Administrator approval must use the original Windows account and desktop session. No installation was started."));
    }
    Ok(rest)
}
pub fn forwarded(id: &Identity, kind: &str, rest: &[OsString]) -> Vec<OsString> {
    let mut a = vec![
        kind.into(),
        id.sid.clone().into(),
        id.session.to_string().into(),
    ];
    a.extend_from_slice(rest);
    a
}
pub fn relaunch_elevated(id: &Identity, rest: &[OsString]) -> R<()> {
    if !interactive_args(rest) {
        return Err(fail("Unexpected Launcher Setup arguments"));
    }
    let exe = std::env::current_exe()?;
    // Verify no reparse ancestors, hold exact regular executable against writes/deletes.
    use std::os::windows::fs::MetadataExt;
    for p in exe.ancestors() {
        if std::fs::symlink_metadata(p)?.file_attributes() & 0x400 != 0 {
            return Err(fail("Linked Setup launch path rejected"));
        }
    }
    let _hold = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(1)
        .open(&exe)?;
    let mut parameters = format!("--startup-elevated {} {}", id.sid, id.session);
    // The only variable argument is a validated base64url nonce. Never forward
    // a channel, an image filename or request data from a shell.
    if !rest.is_empty() {
        parameters.push_str(" --dynamic-ticket ");
        parameters.push_str(rest[1].to_str().ok_or_else(|| fail("Invalid nonce"))?);
    }
    let v = wide("runas");
    let f = wide_path(&exe);
    let args = wide(&parameters);
    let dir = wide_path(exe.parent().ok_or_else(|| fail("Missing Setup folder"))?);
    let mut info = ExecuteInfo {
        size: std::mem::size_of::<ExecuteInfo>() as u32,
        mask: 0x40,
        hwnd: ptr::null_mut(),
        verb: v.as_ptr(),
        file: f.as_ptr(),
        parameters: args.as_ptr(),
        directory: dir.as_ptr(),
        show: 1,
        instance: ptr::null_mut(),
        id_list: ptr::null_mut(),
        class: ptr::null_mut(),
        class_key: ptr::null_mut(),
        hot_key: 0,
        icon: ptr::null_mut(),
        process: ptr::null_mut(),
    };
    unsafe {
        if ShellExecuteExW(&mut info) == 0 || info.process.is_null() {
            let e = io::Error::last_os_error();
            if e.raw_os_error() == Some(1223) {
                return Ok(());
            }
            return Err(e.into());
        }
        let p = Handle(info.process);
        if WaitForSingleObject(p.0, u32::MAX) != 0 {
            return Err(fail("Elevated Setup wait failed"));
        }
        let mut code = 1;
        if GetExitCodeProcess(p.0, &mut code) == 0 {
            return Err(io::Error::last_os_error().into());
        }
        // Child owns any user-visible error; don't open another bootstrap dialogue.
        if code != 0 {
            std::process::exit(code as i32)
        }
        Ok(())
    }
}

pub fn valid_nonce(s: &str) -> bool {
    s.len() == 43
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
}

pub fn verify_peer(process: H, pid: u32, expected: &Identity, must_be_elevated: bool) -> R<()> {
    let t = token(process)?;
    if session(pid)? != expected.session
        || sid(&t)? != expected.sid
        || (must_be_elevated && !token_elevated(&t)?)
    {
        return Err(fail(
            "Unexpected Windows peer account, desktop session or elevation",
        ));
    }
    Ok(())
}

// Opening Setup as administrator must never turn Launcher into an elevated app.
// Use only the primary token of the verified interactive desktop shell.
pub fn open_launcher(launcher: &Path, id: &Identity) -> R<()> {
    use windows_sys::Win32::{
        Security::{
            DuplicateTokenEx, SecurityImpersonation, TokenPrimary, TOKEN_ASSIGN_PRIMARY,
            TOKEN_DUPLICATE, TOKEN_QUERY,
        },
        System::Threading::{CreateProcessWithTokenW, PROCESS_INFORMATION, STARTUPINFOW},
    };
    let dir = launcher
        .parent()
        .ok_or_else(|| fail("Missing Launcher directory"))?;
    if !elevated()? {
        std::process::Command::new(launcher)
            .current_dir(dir)
            .spawn()?;
        return Ok(());
    }
    unsafe {
        let shell = GetShellWindow();
        let mut pid = 0;
        if shell.is_null()
            || GetWindowThreadProcessId(shell, &mut pid) == 0
            || pid == 0
            || session(pid)? != id.session
        {
            return Err(fail("Open Launcher from the original Windows desktop"));
        }
        let p = OpenProcess(0x1000, 0, pid);
        if p.is_null() {
            return Err(io::Error::last_os_error().into());
        }
        let proc = Handle(p);
        let mut raw = ptr::null_mut();
        if OpenProcessToken(proc.0, TOKEN_DUPLICATE | TOKEN_QUERY, &mut raw) == 0 {
            return Err(io::Error::last_os_error().into());
        }
        let shell_token = Handle(raw);
        if sid(&shell_token)? != id.sid || token_elevated(&shell_token)? {
            return Err(fail(
                "An unelevated shell for this account is required to open Launcher",
            ));
        }
        if DuplicateTokenEx(
            shell_token.0,
            TOKEN_DUPLICATE | TOKEN_QUERY | TOKEN_ASSIGN_PRIMARY,
            ptr::null(),
            SecurityImpersonation,
            TokenPrimary,
            &mut raw,
        ) == 0
        {
            return Err(io::Error::last_os_error().into());
        }
        let primary = Handle(raw);
        let info = STARTUPINFOW {
            cb: std::mem::size_of::<STARTUPINFOW>() as u32,
            ..Default::default()
        };
        let mut child = PROCESS_INFORMATION::default();
        let mut cmd = wide(&format!("\"{}\"", launcher.display()));
        if CreateProcessWithTokenW(
            primary.0,
            0,
            wide_path(launcher).as_ptr(),
            cmd.as_mut_ptr(),
            0,
            ptr::null(),
            wide_path(dir).as_ptr(),
            &info,
            &mut child,
        ) == 0
        {
            return Err(io::Error::last_os_error().into());
        }
        CloseHandle(child.hThread);
        CloseHandle(child.hProcess);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn args(s: &[&str]) -> Vec<OsString> {
        s.iter().map(|x| OsString::from(*x)).collect()
    }

    #[test]
    fn nonce_reaches_uac_but_never_inner_arguments() {
        let i = Identity {
            sid: "S-1-5-21-1-2-3-1001".into(),
            session: 2,
        };
        let rest = args(&["--dynamic-ticket", &("A_-".repeat(14) + "b")]);
        assert!(interactive_args(&rest));
        let a = forwarded(&i, "--startup-elevated", &rest);
        assert_eq!(marker(&a, "--startup-elevated").unwrap().1, rest);
        assert!(marker(&forwarded(&i, "--startup-ui", &rest), "--startup-ui").is_err());
        assert_eq!(
            marker(&forwarded(&i, "--startup-ui", &[]), "--startup-ui").unwrap(),
            (i, vec![])
        );
    }
    #[test]
    fn unknown_args_denied() {
        assert!(interactive_args(&[]));
        for flag in [
            "--launcher-channel",
            "--channel",
            "--offline-full",
            "--install-pinned-elevated",
            "--verify-launcher-payload",
        ] {
            assert!(!interactive_args(&args(&[flag, "GLOBAL"])));
        }
        for suffix in ["", "ab", " ", "/", "=", "\"", "\n", "ß"] {
            let bad = format!("{}{suffix}", "a".repeat(42));
            assert!(!interactive_args(&args(&["--dynamic-ticket", &bad])));
        }
        assert!(!interactive_args(&args(&[
            "--dynamic-ticket",
            &"a".repeat(43),
            "--channel",
            "STABLE"
        ])));
        for x in [
            &["--startup-ui", "S-1-5-21-1-2-3-1001", "0"][..],
            &["--startup-ui", "S-1-5-18", "1"],
            &[
                "--startup-ui",
                "S-1-5-21-1-2-3-1001",
                "1",
                "--launcher-channel",
                "CBTTEST",
            ],
        ] {
            assert!(marker(&args(x), "--startup-ui").is_err())
        }
    }
}
