use crate::{paths, platform, Result};
use std::{
    fs::{File, OpenOptions},
    os::windows::{
        fs::OpenOptionsExt,
        io::{AsRawHandle, FromRawHandle, OwnedHandle},
    },
    path::Path,
    ptr, thread,
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::{
        GetLastError, LocalFree, ERROR_PIPE_CONNECTED, ERROR_PIPE_LISTENING, INVALID_HANDLE_VALUE,
    },
    Security::{
        Authorization::ConvertStringSecurityDescriptorToSecurityDescriptorW, SECURITY_ATTRIBUTES,
    },
    Storage::FileSystem::{
        FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_ACCESS_DUPLEX, SECURITY_IDENTIFICATION,
        SECURITY_SQOS_PRESENT,
    },
    System::{
        Pipes::*,
        RemoteDesktop::ProcessIdToSessionId,
        Threading::{OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION},
    },
};

pub(super) struct Identity {
    sid: String,
    session: u32,
    name: String,
}
impl Identity {
    pub fn current() -> Result<Self> {
        Self::for_channel(paths::channel(
            &std::env::current_exe().map_err(|_| "identity_unavailable")?,
        ))
    }
    pub fn for_channel(channel: &str) -> Result<Self> {
        if !matches!(channel, "DEV" | "TEST" | "Product") {
            return Err("identity_mismatch");
        }
        let sid = platform::user_sid()?;
        let session = platform::session_id()?;
        let name = format!(r"\\.\pipe\ShadowPlay.NEXT.Capture.v1.{channel}.{session}.{sid}");
        Ok(Self { sid, session, name })
    }
    pub fn verify_server_path(&self,file:&File,expected:&Path)->Result<()>{self.verify_peer_path(file,expected,true)}
    pub fn verify_client_path(&self,file:&File,expected:&Path)->Result<()>{self.verify_peer_path(file,expected,false)}
    fn verify_peer_path(&self, file: &File, expected: &Path, server:bool) -> Result<()> {
        self.verify(file, server)?;
        unsafe {
            let mut pid = 0;
            let ok=if server {GetNamedPipeServerProcessId(file.as_raw_handle(), &mut pid)}else{GetNamedPipeClientProcessId(file.as_raw_handle(), &mut pid)};if ok==0 {
                return Err("identity_mismatch");
            }
            let raw = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if raw.is_null() {
                return Err("access_denied");
            }
            let process = OwnedHandle::from_raw_handle(raw);
            let mut path = vec![0u16; 32768];
            let mut len = path.len() as u32;
            if QueryFullProcessImageNameW(process.as_raw_handle(), 0, path.as_mut_ptr(), &mut len)
                == 0
            {
                return Err("identity_mismatch");
            }
            let actual = std::path::PathBuf::from(
                String::from_utf16(&path[..len as usize]).map_err(|_| "identity_mismatch")?,
            );
            let actual = std::fs::canonicalize(actual).map_err(|_| "identity_mismatch")?;
            let expected = std::fs::canonicalize(expected).map_err(|_| "identity_mismatch")?;
            if !actual
                .as_os_str()
                .eq_ignore_ascii_case(expected.as_os_str())
            {
                return Err("identity_mismatch");
            }
        }
        Ok(())
    }
    pub fn verify(&self, file: &File, server: bool) -> Result<()> {
        // Query the OS endpoint, never trust a PID from the JSON payload.
        unsafe {
            let mut pid = 0;
            let handle = file.as_raw_handle();
            let ok = if server {
                GetNamedPipeServerProcessId(handle, &mut pid)
            } else {
                GetNamedPipeClientProcessId(handle, &mut pid)
            };
            if ok == 0 {
                return Err("identity_mismatch");
            }
            let raw = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if raw.is_null() {
                return Err("access_denied");
            }
            let process = OwnedHandle::from_raw_handle(raw);
            let mut session = 0;
            if ProcessIdToSessionId(pid, &mut session) == 0
                || session != self.session
                || platform::process_sid(process.as_raw_handle())? != self.sid
            {
                return Err("access_denied");
            }
            Ok(())
        }
    }
    pub fn create(&self, first: bool) -> Result<File> {
        let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<_>>();
        let name = wide(&self.name);
        let acl = wide(&format!("D:P(A;;GA;;;{})", self.sid));
        // The descriptor remains alive for CreateNamedPipe; handles are not inherited.
        unsafe {
            let mut sd = ptr::null_mut();
            if ConvertStringSecurityDescriptorToSecurityDescriptorW(
                acl.as_ptr(),
                1,
                &mut sd,
                ptr::null_mut(),
            ) == 0
            {
                return Err("access_denied");
            }
            let attr = SECURITY_ATTRIBUTES {
                nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
                lpSecurityDescriptor: sd,
                bInheritHandle: 0,
            };
            let flags = PIPE_ACCESS_DUPLEX
                | if first {
                    FILE_FLAG_FIRST_PIPE_INSTANCE
                } else {
                    0
                };
            let size = super::MAX as u32 + 4;
            let raw = CreateNamedPipeW(
                name.as_ptr(),
                flags,
                PIPE_NOWAIT | PIPE_REJECT_REMOTE_CLIENTS,
                8,
                size,
                size,
                0,
                &attr,
            );
            LocalFree(sd);
            if raw == INVALID_HANDLE_VALUE {
                return Err("pipe_unavailable");
            }
            Ok(File::from_raw_handle(raw))
        }
    }
    pub fn connect(&self) -> Result<File> {
        let start = Instant::now();
        loop {
            match OpenOptions::new()
                .read(true)
                .write(true)
                .custom_flags(SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION)
                .open(&self.name)
            {
                Ok(f) => {
                    self.verify(&f, true)?;
                    return Ok(f);
                }
                Err(e)
                    if e.raw_os_error() == Some(231)
                        && start.elapsed() < Duration::from_millis(1500) =>
                {
                    thread::sleep(Duration::from_millis(20))
                }
                Err(_) => return Err("pipe_unavailable"),
            }
        }
    }
}

pub(super) fn accept(file: &File) -> Result<bool> {
    unsafe {
        if ConnectNamedPipe(file.as_raw_handle(), ptr::null_mut()) != 0 {
            return Ok(true);
        }
        match GetLastError() {
            ERROR_PIPE_CONNECTED => Ok(true),
            ERROR_PIPE_LISTENING => Ok(false),
            _ => Err("disconnected"),
        }
    }
}
pub(super) fn disconnect(file: &File) {
    unsafe {
        DisconnectNamedPipe(file.as_raw_handle());
    }
}
pub(super) fn available(file: &File) -> Result<usize> {
    let mut count = 0;
    unsafe {
        if PeekNamedPipe(
            file.as_raw_handle(),
            ptr::null_mut(),
            0,
            ptr::null_mut(),
            &mut count,
            ptr::null_mut(),
        ) == 0
        {
            return Err("disconnected");
        }
    }
    Ok(count as usize)
}
