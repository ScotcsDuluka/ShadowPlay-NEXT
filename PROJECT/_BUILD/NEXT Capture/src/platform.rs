//! Windows identity and process lifetime. No service or elevation is required.
use crate::Result;
use std::{
    ffi::OsString,
    fs::File,
    os::windows::{
        ffi::OsStringExt,
        io::{AsRawHandle, FromRawHandle, OwnedHandle},
    },
    path::PathBuf,
    ptr,
};
use windows_sys::Win32::{
    Foundation::{GetLastError, ERROR_ALREADY_EXISTS, ERROR_FILE_NOT_FOUND},
    Security::{GetLengthSid, GetTokenInformation, TokenUser, TOKEN_QUERY, TOKEN_USER},
    Storage::FileSystem::{GetFileInformationByHandle, BY_HANDLE_FILE_INFORMATION},
    System::{
        Com::{CoCreateGuid, CoTaskMemFree},
        RemoteDesktop::ProcessIdToSessionId,
        Threading::{CreateMutexW, GetCurrentProcess, GetCurrentProcessId, OpenProcessToken, OpenMutexW},
    },
    UI::Shell::{FOLDERID_LocalAppData, SHGetKnownFolderPath},
};

pub fn session_id() -> Result<u32> {
    let mut id = 0;
    // SAFETY: id is a writable DWORD and the calling process is alive.
    if unsafe { ProcessIdToSessionId(GetCurrentProcessId(), &mut id) } == 0 || id == 0 {
        return Err("interactive_session_required");
    }
    Ok(id)
}

pub(crate) fn user_sid() -> Result<String> {
    process_sid(unsafe { GetCurrentProcess() })
}

pub(crate) fn process_sid(process: windows_sys::Win32::Foundation::HANDLE) -> Result<String> {
    sid_string(process, false)
}
fn sid_string(process: windows_sys::Win32::Foundation::HANDLE, hex: bool) -> Result<String> {
    // SAFETY: the process token handle is owned here. TokenUser returns a TOKEN_USER
    // followed by its SID (at most 68 bytes) in the same pointer-aligned buffer.
    unsafe {
        let mut token = ptr::null_mut();
        if OpenProcessToken(process, TOKEN_QUERY, &mut token) == 0 {
            return Err("identity_unavailable");
        }
        let token = OwnedHandle::from_raw_handle(token);
        let mut buf = [0usize; 32];
        let mut len = 0;
        if GetTokenInformation(
            token.as_raw_handle(),
            TokenUser,
            buf.as_mut_ptr().cast(),
            std::mem::size_of_val(&buf) as u32,
            &mut len,
        ) == 0
        {
            return Err("identity_unavailable");
        }
        let sid = (*buf.as_ptr().cast::<TOKEN_USER>()).User.Sid;
        if hex {
            return Ok(
                std::slice::from_raw_parts(sid.cast::<u8>(), GetLengthSid(sid) as usize)
                    .iter()
                    .map(|b| format!("{b:02x}"))
                    .collect(),
            );
        }
        let mut raw = ptr::null_mut();
        if windows_sys::Win32::Security::Authorization::ConvertSidToStringSidW(sid, &mut raw) == 0 {
            return Err("identity_unavailable");
        }
        let mut n = 0;
        while *raw.add(n) != 0 {
            n += 1;
        }
        let result = String::from_utf16_lossy(std::slice::from_raw_parts(raw, n));
        windows_sys::Win32::Foundation::LocalFree(raw.cast());
        Ok(result)
    }
}

fn owner_name(channel:&str,session:u32)->Result<Vec<u16>>{
    // The named object's lifetime, not thread ownership, is the instance lease.
    let name = format!(
        "Local\\ShadowPlay.NEXT.Capture.{}.{}.{}\0",
        channel,
        session,
        // Keep the original P1 lease name (binary SID encoded as hex).
        sid_string(unsafe { GetCurrentProcess() }, true)?
    );
    Ok(name.encode_utf16().collect())
}
/// Query only the same-user, same-session application owner lease. No process enumeration.
pub fn owner_present(channel:&str,session:u32)->Result<bool>{
    let wide=owner_name(channel,session)?;
    let h=unsafe{OpenMutexW(0x00100000,0,wide.as_ptr())};
    if h.is_null(){let code=unsafe{GetLastError()};return if code==ERROR_FILE_NOT_FOUND{Ok(false)}else{Err("owner_lease_unknown")}}
    let _h=unsafe{OwnedHandle::from_raw_handle(h)};Ok(true)
}
pub fn acquire(channel: &str, session: u32) -> Result<OwnedHandle> {
    let wide=owner_name(channel,session)?;
    // SAFETY: null security attributes make the handle non-inheritable. Read
    // last-error immediately, including on a successful open of an existing name.
    unsafe {
        let handle = CreateMutexW(ptr::null(), 0, wide.as_ptr());
        let error = GetLastError();
        if handle.is_null() {
            return Err("instance_unavailable");
        }
        let owner = OwnedHandle::from_raw_handle(handle);
        if error == ERROR_ALREADY_EXISTS {
            return Err("already_running");
        }
        Ok(owner)
    }
}

pub(crate) fn product_root() -> Result<PathBuf> {
    unsafe {
        let mut raw = ptr::null_mut();
        let hr = SHGetKnownFolderPath(&windows_sys::Win32::UI::Shell::FOLDERID_ProgramFiles, 0, ptr::null_mut(), &mut raw);
        if hr < 0 || raw.is_null() { CoTaskMemFree(raw.cast()); return Err("product_root_unavailable"); }
        let mut n = 0; while n < 32768 && *raw.add(n) != 0 {n+=1}
        let path = PathBuf::from(OsString::from_wide(std::slice::from_raw_parts(raw,n)));
        CoTaskMemFree(raw.cast());
        Ok(path.join("Duluka Studios\u{2122}").join("ShadowPlay NEXT"))
    }
}

pub fn local_app_data() -> Result<PathBuf> {
    // SAFETY: successful SHGetKnownFolderPath returns a terminated string owned
    // by the COM allocator. Copy it before releasing the returned pointer.
    unsafe {
        let mut raw = ptr::null_mut();
        let hr = SHGetKnownFolderPath(&FOLDERID_LocalAppData, 0, ptr::null_mut(), &mut raw);
        if hr < 0 || raw.is_null() {
            CoTaskMemFree(raw.cast());
            return Err("local_data_unavailable");
        }
        let mut n = 0;
        while *raw.add(n) != 0 {
            n += 1;
        }
        let path = OsString::from_wide(std::slice::from_raw_parts(raw, n));
        CoTaskMemFree(raw.cast());
        Ok(path.into())
    }
}

pub fn runtime_id() -> Result<String> {
    let mut id = windows_sys::core::GUID::from_u128(0);
    // SAFETY: id is an initialized output GUID.
    if unsafe { CoCreateGuid(&mut id) } < 0 {
        return Err("runtime_id_unavailable");
    }
    Ok(format!(
        "{:08x}{:04x}{:04x}{:016x}",
        id.data1,
        id.data2,
        id.data3,
        u64::from_be_bytes(id.data4)
    ))
}

/// Immutable identity of an owned, verified output; strings retain Windows
/// 64-bit identifiers without losing precision in JSON consumers.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct MediaIdentity {
    pub volume_serial: u32,
    pub file_index: String,
    pub last_write: String,
    pub size_bytes: u64,
}

pub(crate) fn media_identity(file: &File) -> Result<MediaIdentity> {
    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    // The caller holds a read-only handle that denies write/delete sharing.
    if unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut info) } == 0
        || info.nNumberOfLinks != 1
        || info.dwFileAttributes & (0x400 | 0x10) != 0
    {
        return Err("unsafe_path");
    }
    let size = ((info.nFileSizeHigh as u64) << 32) | info.nFileSizeLow as u64;
    let index = ((info.nFileIndexHigh as u64) << 32) | info.nFileIndexLow as u64;
    let write = ((info.ftLastWriteTime.dwHighDateTime as u64) << 32)
        | info.ftLastWriteTime.dwLowDateTime as u64;
    if size == 0 || index == 0 || write == 0 {
        return Err("media_identity_unavailable");
    }
    Ok(MediaIdentity {
        volume_serial: info.dwVolumeSerialNumber,
        file_index: format!("{index:016x}"),
        last_write: format!("{write:016x}"),
        size_bytes: size,
    })
}

pub fn single_link(file: &File) -> Result<()> {
    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    // SAFETY: the borrowed handle stays open for the duration of the call.
    if unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut info) } == 0
        || info.nNumberOfLinks != 1
    {
        return Err("unsafe_path");
    }
    Ok(())
}
