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
// roots (settings under %APPDATA%, caches and logs under %LOCALAPPDATA%).
// SHADOWPLAY_NEXT_DATA=<dir> replaces the system roots with <dir>\ProgramData and
// <dir>\Local (tests and sandboxes).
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
pub struct Paths {
    pub root: PathBuf,
    pub shared: PathBuf,
    pub local: Option<PathBuf>,
}
impl Paths {
    /// The Session 0 service: app tree and ProgramData only. It must never
    /// resolve a desktop user's profile.
    pub fn for_service(exe: &Path) -> io::Result<Self> {
        Self::layout(exe, "NEXT Container", None, true)
    }
    /// The desktop side (Container User, the one-shot check): ProgramData and
    /// the user's local data.
    pub fn for_user(exe: &Path) -> io::Result<Self> {
        Self::layout(exe, "NEXT Container", Some(0x1c), true)
    }
    /// Another desktop-side program of the app tree in its own module folder,
    /// such as the Node service host in "Overlay On-Screen Control\NEXT ShadowPlay".
    pub fn for_module(exe: &Path, folder: &str) -> io::Result<Self> {
        Self::layout(exe, folder, Some(0x1c), true)
    }
    /// Explicit roots for tests and tools; no known folder is read.
    pub fn with_roots(root: PathBuf, shared: PathBuf, local: Option<PathBuf>) -> io::Result<Self> {
        let result = Self {
            root,
            shared,
            local,
        };
        result.ensure()?;
        Ok(result)
    }
    #[cfg(windows)]
    pub(super) fn for_install_check(exe: &Path) -> io::Result<Self> {
        Self::layout(exe, "NEXT Container", None, false)
    }
    fn layout(exe: &Path, folder: &str, local: Option<i32>, ensure: bool) -> io::Result<Self> {
        let module = exe.parent().ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                "missing Container module folder",
            )
        })?;
        if !module
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.eq_ignore_ascii_case(folder))
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("launch from the {folder} folder under the app root"),
            ));
        }
        let root = module.parent().filter(|p| p.is_absolute()).ok_or_else(|| {
            io::Error::new(io::ErrorKind::InvalidInput, "missing absolute app root")
        })?;
        reject_link(&root)?;
        reject_link(module)?;
        let override_ = env::var_os("SHADOWPLAY_NEXT_DATA").filter(|v| !v.is_empty());
        let sandbox = override_.as_deref().map(Path::new);
        let folder = data_folder(&root);
        let mut result = Self {
            root: root.to_path_buf(),
            shared: data_root(sandbox, 0x23, "ProgramData", &folder)?,
            local: None,
        };
        if let Some(csidl) = local {
            result.local = Some(data_root(sandbox, csidl, "Local", &folder)?);
        }
        if ensure {
            result.ensure()?;
        }
        Ok(result)
    }
    // The folders this side writes to; links on the way are refused.
    fn ensure(&self) -> io::Result<()> {
        let mut folders = vec![self.shared.clone(), self.shared.join("Logs")];
        if let Some(local) = &self.local {
            folders.push(local.clone());
            folders.push(local.join("Logs"));
        }
        for p in folders {
            reject_link(&p)?;
            fs::create_dir_all(&p)?;
            reject_link(&p)?;
        }
        Ok(())
    }
    pub fn config(&self) -> PathBuf {
        self.shared.join("Container.config.json")
    }
    pub fn launcher_config(&self) -> PathBuf {
        self.shared.join("Launcher.config.json")
    }
    pub fn control_token(&self) -> PathBuf {
        self.shared.join("OverlayControl.token")
    }
    // The service logs beside its config; whatever runs as the desktop user
    // logs under its local data.
    pub fn log(&self) -> PathBuf {
        match &self.local {
            Some(local) => local.join("Logs").join("Container.log"),
            None => self.shared.join("Logs").join("Container.log"),
        }
    }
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
#[cfg(test)]
mod tests {
    use super::*;
    fn sandbox() -> Option<&'static Path> {
        Some(Path::new(r"C:\Sandbox"))
    }
    #[test]
    fn sandbox_replaces_the_system_roots() {
        assert_eq!(
            data_root(sandbox(), 0x23, "ProgramData", "ShadowPlay NEXT DEV").unwrap(),
            PathBuf::from(r"C:\Sandbox\ProgramData\ShadowPlay NEXT DEV")
        );
        assert_eq!(
            data_root(sandbox(), 0x1c, "Local", "ShadowPlay NEXT").unwrap(),
            PathBuf::from(r"C:\Sandbox\Local\ShadowPlay NEXT")
        );
        assert!(
            known_folder(0x23).unwrap().is_dir(),
            "ProgramData must resolve without the sandbox"
        );
    }
    #[test]
    fn relative_sandbox_is_refused() {
        assert_eq!(
            data_root(
                Some(Path::new("relative")),
                0x23,
                "ProgramData",
                "ShadowPlay NEXT DEV"
            )
            .unwrap_err()
            .kind(),
            io::ErrorKind::InvalidInput
        );
    }
    #[test]
    fn data_folder_follows_the_tree_it_runs_from() {
        let of = |name: &str| data_folder(&Path::new(r"C:\X").with_file_name(name));
        // Product layouts use the plain folder; a promoted DEV snapshot needs no rebuild.
        for name in [
            "ShadowPlay NEXT",
            "shadowplay next",
            "4.10.1002.1 [CBT1]",
            "0.0.0.1 [OBT1]",
        ] {
            assert_eq!(of(name), "ShadowPlay NEXT", "{name}");
        }
        // A development tree never touches Product data, whatever it is called.
        for name in [
            "Build-DEV",
            "ShadowPlay NEXT dev",
            "4.10.1002.1",
            "4.10.1002.1 CBT1",
            "4.10.1002.1 []",
            "Manager-OSC-20261221-003000",
        ] {
            assert_eq!(of(name), "ShadowPlay NEXT DEV", "{name}");
        }
        assert_eq!(of("Build-TEST"), "ShadowPlay NEXT TEST");
        assert_eq!(data_folder(Path::new(r"C:\")), "ShadowPlay NEXT DEV");
    }
    #[test]
    fn each_side_writes_only_its_own_files() {
        let dir = std::env::temp_dir().join(format!(
            "spn-paths-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let side = |user: bool| {
            Paths::with_roots(
                dir.join("App"),
                dir.join("Shared"),
                user.then(|| dir.join("Local")),
            )
            .unwrap()
        };
        let (service, user) = (side(false), side(true));
        for paths in [&service, &user] {
            assert_eq!(
                paths.config(),
                dir.join("Shared").join("Container.config.json")
            );
            assert_eq!(
                paths.launcher_config(),
                dir.join("Shared").join("Launcher.config.json")
            );
            assert_eq!(
                paths.control_token(),
                dir.join("Shared").join("OverlayControl.token")
            );
        }
        // One writer per file: the two sides never append to the same log.
        assert_eq!(service.log(), dir.join(r"Shared\Logs\Container.log"));
        assert_eq!(user.log(), dir.join(r"Local\Logs\Container.log"));
        for paths in [&service, &user] {
            assert!(paths.log().parent().unwrap().is_dir());
        }
        assert!(
            !dir.join("App").exists(),
            "the app tree gets no data folders"
        );
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn layout_refuses_other_module_folders() {
        for exe in [
            r"C:\App\Other\NEXT Container.exe",
            r"C:\App\NEXT Container",
            r"NEXT Container\NEXT Container.exe",
        ] {
            assert!(Paths::for_service(Path::new(exe)).is_err(), "{exe}");
        }
    }
}
