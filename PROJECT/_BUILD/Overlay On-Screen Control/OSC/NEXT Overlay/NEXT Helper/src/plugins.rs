//! Optional Overlay integrations. This module never downloads or runs installers.
use serde_json::{json, Value};

pub(super) fn status() -> Value {
    #[cfg(windows)]
    {
        let pawnio = windows::pawn_status();
        let driver = if matches!(pawnio, "running" | "installed") {
            windows::pawn_version()
        } else {
            None
        };
        let (obs, version) = windows::obs_status();
        json!({"pawnio":pawnio,"obs":obs,"versions":{"pawnio":driver,"obs":version}})
    }
    #[cfg(not(windows))]
    json!({"pawnio":"unknown","obs":"unknown","versions":{}})
}

fn provider(id: &[u8]) -> Option<&'static str> {
    match id {
        b"pawnio" => Some("https://pawnio.eu/"),
        b"obs" => Some("https://obsproject.com/download"),
        _ => None,
    }
}

pub(super) fn download(id: &[u8]) -> Option<Value> {
    open(provider(id)?)
}

// Let the user choose the application and confirm removal in Windows.
pub(super) fn uninstall(id: &[u8]) -> Option<Value> {
    provider(id)?;
    let name = std::str::from_utf8(id).ok()?;
    if !matches!(status()[name].as_str(), Some("running" | "installed")) {
        return Some(json!({"opened":false}));
    }
    open("ms-settings:appsfeatures")
}

fn open(url: &'static str) -> Option<Value> {
    #[cfg(all(windows, not(test)))]
    let opened = windows::open_page(url);
    #[cfg(any(not(windows), test))]
    let opened = {
        let _ = url;
        false
    };
    Some(json!({"opened":opened}))
}

#[cfg(windows)]
mod windows {
    use std::{
        env,
        ffi::{c_void, OsString},
        os::windows::ffi::OsStringExt,
        path::PathBuf,
        ptr,
    };

    type Handle = *mut c_void;
    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(Some(0)).collect()
    }

    #[cfg(not(test))]
    pub(super) fn open_page(url: &str) -> bool {
        #[link(name = "shell32")]
        extern "system" {
            fn ShellExecuteW(
                hwnd: Handle,
                op: *const u16,
                file: *const u16,
                args: *const u16,
                directory: *const u16,
                show: i32,
            ) -> isize;
        }
        // Limit rapid duplicates even if the browser returns immediately.
        use std::{
            sync::Mutex,
            time::{Duration, Instant},
        };
        static LAST: Mutex<Option<Instant>> = Mutex::new(None);
        let Ok(mut last) = LAST.lock() else {
            return false;
        };
        if last.is_some_and(|t| t.elapsed() < Duration::from_secs(1)) {
            return false;
        }
        *last = Some(Instant::now());
        drop(last);
        unsafe {
            ShellExecuteW(
                ptr::null_mut(),
                wide("open").as_ptr(),
                wide(url).as_ptr(),
                ptr::null(),
                ptr::null(),
                1,
            ) > 32
        }
    }

    // A stale registry key alone does not mean OBS is installed.
    fn registry_path(key: &str, value: Option<&str>, view: u32) -> Result<Option<PathBuf>, ()> {
        #[link(name = "advapi32")]
        extern "system" {
            fn RegGetValueW(
                key: Handle,
                subkey: *const u16,
                value: *const u16,
                flags: u32,
                kind: *mut u32,
                data: *mut c_void,
                size: *mut u32,
            ) -> i32;
        }
        const HKLM: Handle = -2147483646isize as Handle;
        let mut buf = vec![0u16; 32768];
        let mut size = (buf.len() * 2) as u32;
        let name = value.map(wide);
        let result = unsafe {
            RegGetValueW(
                HKLM,
                wide(key).as_ptr(),
                name.as_ref().map_or(ptr::null(), |n| n.as_ptr()),
                view | 2 | 4,
                ptr::null_mut(),
                buf.as_mut_ptr().cast(),
                &mut size,
            )
        };
        match result {
            2 | 3 => Ok(None),
            0 => {
                let n = buf.iter().position(|&x| x == 0).ok_or(())?;
                let path = PathBuf::from(OsString::from_wide(&buf[..n]));
                Ok(Some(path))
            }
            _ => Err(()),
        }
    }

    pub(super) fn obs_status() -> (&'static str, Option<String>) {
        let mut paths: Vec<_> = ["ProgramW6432", "ProgramFiles", "ProgramFiles(x86)"]
            .into_iter()
            .filter_map(env::var_os)
            .map(|dir| PathBuf::from(dir).join("obs-studio"))
            .collect();
        let mut unknown = false;
        for view in [0x00010000, 0x00020000] {
            match registry_path(r"SOFTWARE\OBS Studio", None, view) {
                Ok(Some(dir)) if dir.is_absolute() && !dir.to_string_lossy().starts_with(r"\\") => {
                    paths.insert(0, dir)
                }
                Ok(Some(_)) => unknown = true,
                Err(()) => unknown = true,
                _ => {}
            }
        }
        paths.dedup();
        for dir in paths {
            for exe in [r"bin\64bit\obs64.exe", r"bin\32bit\obs32.exe"] {
                match dir.join(exe).metadata() {
                    Ok(m) if m.is_file() => return ("installed", file_version(&dir.join(exe))),
                    Err(e) if e.kind() != std::io::ErrorKind::NotFound => unknown = true,
                    _ => {}
                }
            }
        }
        (if unknown { "unknown" } else { "absent" }, None)
    }

    // Read the Windows version resource without loading executable code.
    fn file_version(file: &std::path::Path) -> Option<String> {
        use std::os::windows::ffi::OsStrExt;
        #[link(name = "version")]
        extern "system" {
            fn GetFileVersionInfoSizeW(file: *const u16, handle: *mut u32) -> u32;
            fn GetFileVersionInfoW(
                file: *const u16,
                handle: u32,
                size: u32,
                data: *mut c_void,
            ) -> i32;
            fn VerQueryValueW(
                data: *const c_void,
                subblock: *const u16,
                value: *mut *mut c_void,
                len: *mut u32,
            ) -> i32;
        }
        let path: Vec<_> = file.as_os_str().encode_wide().chain(Some(0)).collect();
        unsafe {
            let size = GetFileVersionInfoSizeW(path.as_ptr(), ptr::null_mut());
            if !(52..=4194304).contains(&size) {
                return None;
            }
            let mut blob = vec![0u8; size as usize];
            if GetFileVersionInfoW(path.as_ptr(), 0, size, blob.as_mut_ptr().cast()) == 0 {
                return None;
            }
            let mut data = ptr::null_mut();
            let mut len = 0;
            if VerQueryValueW(
                blob.as_ptr().cast(),
                wide("\\").as_ptr(),
                &mut data,
                &mut len,
            ) == 0
                || data.is_null()
                || len < 52
            {
                return None;
            }
            let fixed = ptr::read_unaligned(data.cast::<[u32; 13]>());
            if fixed[0] != 0xfeef04bd || fixed[2] == 0 && fixed[3] == 0 {
                return None;
            }
            let mut version = format!("{}.{}.{}", fixed[2] >> 16, fixed[2] & 65535, fixed[3] >> 16);
            if fixed[3] & 65535 != 0 {
                version.push_str(&format!(".{}", fixed[3] & 65535));
            }
            Some(version)
        }
    }

    pub(super) fn pawn_version() -> Option<String> {
        let system = PathBuf::from(env::var_os("SystemRoot")?);
        let raw = registry_path(
            r"SYSTEM\CurrentControlSet\Services\PawnIO",
            Some("ImagePath"),
            0,
        )
        .ok()??;
        let text = raw.to_str()?.trim_matches('"');
        let path = if let Some(rel) = text.strip_prefix(r"\SystemRoot\") {
            system.join(rel)
        } else {
            let value = PathBuf::from(text.strip_prefix(r"\??\").unwrap_or(text));
            if !value.has_root() {
                system.join(value)
            } else {
                value
            }
        };
        if !path.is_absolute()
            || path.to_string_lossy().starts_with(r"\\")
            || !path.extension()?.to_str()?.eq_ignore_ascii_case("sys")
        {
            return None;
        }
        file_version(&path)
    }
    pub(super) fn pawn_status() -> &'static str {
        #[link(name = "advapi32")]
        extern "system" {
            fn OpenSCManagerA(machine: *const u8, db: *const u8, access: u32) -> Handle;
            fn OpenServiceA(manager: Handle, name: *const u8, access: u32) -> Handle;
            fn QueryServiceStatus(service: Handle, status: *mut u32) -> i32;
            fn CloseServiceHandle(service: Handle) -> i32;
        }
        unsafe {
            let manager = OpenSCManagerA(ptr::null(), ptr::null(), 1);
            if manager.is_null() {
                return "unknown";
            }
            let service = OpenServiceA(manager, b"PawnIO\0".as_ptr(), 4);
            let state = if service.is_null() {
                if std::io::Error::last_os_error().raw_os_error() == Some(1060) {
                    "absent"
                } else {
                    "unknown"
                }
            } else {
                let mut status = [0u32; 7];
                let ok = QueryServiceStatus(service, status.as_mut_ptr());
                CloseServiceHandle(service);
                if ok == 0 {
                    "unknown"
                } else if status[1] == 4 {
                    "running"
                } else {
                    "installed"
                }
            };
            CloseServiceHandle(manager);
            state
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_only_for_detected_plugins() {
        let data = status();
        println!("Provider status: {data}");
        for id in ["obs", "pawnio"] {
            if !matches!(data[id].as_str(), Some("running" | "installed")) {
                assert!(data["versions"][id].is_null());
            }
        }
    }
    #[test]
    fn only_known_provider_ids_resolve_to_download_pages() {
        assert_eq!(provider(b"pawnio"), Some("https://pawnio.eu/"));
        assert_eq!(provider(b"obs"), Some("https://obsproject.com/download"));
        for bad in [
            "",
            "install",
            "obs ",
            "https://example.org",
            "obs\0",
            "file:///C:/",
        ] {
            assert!(download(bad.as_bytes()).is_none());
            assert!(uninstall(bad.as_bytes()).is_none());
        }
    }
}
