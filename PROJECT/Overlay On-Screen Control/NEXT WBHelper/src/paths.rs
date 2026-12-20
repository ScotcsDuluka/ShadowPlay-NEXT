use std::{
    env,
    ffi::c_void,
    fs, io,
    path::{Path, PathBuf},
    ptr,
};
// Runtime data lives outside the app tree, in one folder per system root. The
// Session 0 service shares only ProgramData with the desktop user. The default
// ACLs there let each side read the other's files and only their creator write,
// so every file has one writer: the service log and the user-side log are
// different files. The Launcher, the OSC host and the NodeAPI shims use the same
// Logs are per user and per build profile.
#[link(name = "shell32")]
extern "system" {
    fn SHGetFolderPathW(
        hwnd: *mut c_void,
        csidl: i32,
        token: *mut c_void,
        flags: u32,
        path: *mut u16,
    ) -> i32;
}
fn known_folder(csidl: i32) -> io::Result<PathBuf> {
    let mut buffer = [0u16; 260]; // MAX_PATH, the size SHGetFolderPathW documents
    if unsafe {
        SHGetFolderPathW(
            ptr::null_mut(),
            csidl | 0x8000,
            ptr::null_mut(),
            0,
            buffer.as_mut_ptr(),
        )
    } < 0
    {
        return Err(io::Error::new(
            io::ErrorKind::Other,
            format!("Windows folder {csidl:#x} is unavailable"),
        ));
    }
    let end = buffer.iter().position(|c| *c == 0).unwrap_or(buffer.len());
    Ok(PathBuf::from(String::from_utf16_lossy(&buffer[..end])))
}
// Product layouts (the installed "ShadowPlay NEXT" and the Build-Product folder
// "4.10.1002.1 [CBT1]") use the plain folder, so a promoted DEV snapshot needs no
// rebuild. A tree named ...-TEST gets " TEST"; every other tree is a development
// tree and never touches Product data.
fn is_product(name: &str) -> bool {
    if name.eq_ignore_ascii_case("ShadowPlay NEXT") {
        return true;
    }
    name.split_once(' ').is_some_and(|(version, tag)| {
        version.split('.').count() == 4
            && version
                .split('.')
                .all(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
            && tag.len() > 2
            && tag.starts_with('[')
            && tag.ends_with(']')
    })
}
fn data_folder(root: &Path) -> String {
    let name = root.file_name().and_then(|n| n.to_str()).unwrap_or("");
    if is_product(name) {
        return "ShadowPlay NEXT".to_owned();
    }
    format!(
        "ShadowPlay NEXT {}",
        if name.ends_with("-TEST") {
            "TEST"
        } else {
            "DEV"
        }
    )
}
// csidl: the system folder; name: its stand-in under the sandbox root.
fn data_root(sandbox: Option<&Path>, csidl: i32, name: &str, folder: &str) -> io::Result<PathBuf> {
    let base = match sandbox {
        Some(base) if base.is_absolute() => base.join(name),
        Some(_) => {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "SHADOWPLAY_NEXT_DATA must be an absolute folder",
            ))
        }
        None => known_folder(csidl)?,
    };
    Ok(base.join(folder))
}
pub fn reject_link(p: &Path) -> io::Result<()> {
    match fs::symlink_metadata(p) {
        Ok(m) => {
            #[cfg(windows)]
            {
                use std::os::windows::fs::MetadataExt;
                if m.file_attributes() & 0x400 != 0 {
                    return Err(io::Error::new(
                        io::ErrorKind::PermissionDenied,
                        "reparse point refused",
                    ));
                }
            }
            if m.file_type().is_symlink() {
                return Err(io::Error::new(
                    io::ErrorKind::PermissionDenied,
                    "symbolic link refused",
                ));
            }
            Ok(())
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e),
    }
}

pub fn log_folder(base: &Path) -> io::Result<PathBuf> {
    let parent = base.parent().ok_or(io::ErrorKind::InvalidInput)?;
    let root = parent.parent().ok_or(io::ErrorKind::InvalidInput)?;
    if !base.ends_with("NEXT WBHelper") || !parent.ends_with("Overlay On-Screen Control") {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    for p in [root, parent, base] {
        reject_link(p)?;
    }
    let sandbox = env::var_os("SHADOWPLAY_NEXT_DATA").filter(|v| !v.is_empty());
    let local = data_root(
        sandbox.as_deref().map(Path::new),
        0x1c,
        "Local",
        &data_folder(root),
    )?;
    let logs = local.join("Logs");
    for p in [&local, &logs] {
        reject_link(p)?;
        fs::create_dir_all(p)?;
        reject_link(p)?;
    }
    Ok(logs)
}
#[test]
fn build_profiles_are_separate() {
    for (name, expected) in [
        ("Build-DEV", "ShadowPlay NEXT DEV"),
        ("Build-TEST", "ShadowPlay NEXT TEST"),
        ("ShadowPlay NEXT", "ShadowPlay NEXT"),
    ] {
        assert_eq!(data_folder(Path::new(name)), expected);
    }
}
