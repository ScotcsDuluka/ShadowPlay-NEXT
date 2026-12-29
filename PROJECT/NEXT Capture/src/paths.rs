use crate::{platform, Result};
use std::{
    env,
    fs::{self, File, OpenOptions},
    io::ErrorKind,
    os::windows::fs::{MetadataExt, OpenOptionsExt},
    path::{Component, Path, PathBuf, Prefix},
};
use windows_sys::Win32::Storage::FileSystem::{
    FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT,
    FILE_READ_ATTRIBUTES, FILE_SHARE_READ, FILE_SHARE_WRITE,
};

pub const LOG_NAMES: [&str; 5] = [
    "capture.log",
    "capture.1.log",
    "capture.2.log",
    "capture.3.log",
    "capture.4.log",
];

/// Same app tree rules as NEXT Container. A loose Cargo build is always DEV.
pub fn channel(exe: &Path) -> &'static str {
    let Some(module) = exe.parent() else {
        return "DEV";
    };
    if !module
        .file_name()
        .is_some_and(|v| v.eq_ignore_ascii_case("NEXT Capture"))
    {
        return "DEV";
    }
    let root = module
        .parent()
        .and_then(Path::file_name)
        .and_then(|v| v.to_str())
        .unwrap_or("");
    let versioned = root.split_once(' ').is_some_and(|(version, tag)| {
        version.split('.').count() == 4
            && version
                .split('.')
                .all(|v| !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit()))
            && tag.len() > 2
            && tag.starts_with('[')
            && tag.ends_with(']')
    });
    if root.eq_ignore_ascii_case("ShadowPlay NEXT") || versioned {
        "Product"
    } else if root.ends_with("-TEST") {
        "TEST"
    } else {
        "DEV"
    }
}

fn base() -> Result<PathBuf> {
    match env::var_os("SHADOWPLAY_NEXT_DATA") {
        Some(value) => {
            let sandbox = PathBuf::from(value);
            validate_absolute(&sandbox)?;
            Ok(sandbox.join("Local"))
        }
        None => platform::local_app_data(),
    }
}

pub(crate) fn validate_absolute(path: &Path) -> Result<()> {
    let mut parts = path.components();
    if !matches!(parts.next(), Some(Component::Prefix(p)) if matches!(p.kind(), Prefix::Disk(_)))
        || !matches!(parts.next(), Some(Component::RootDir))
        || !parts
            .all(|part| matches!(part, Component::Normal(v) if valid_folder(&v.to_string_lossy())))
    {
        return Err("invalid_data_root");
    }
    Ok(())
}

pub fn valid_folder(value: &str) -> bool {
    let stem = value
        .split('.')
        .next()
        .unwrap_or("")
        .trim_end()
        .to_ascii_uppercase();
    let device = matches!(
        stem.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
    ) || ["COM", "LPT"].iter().any(|p| {
        stem.strip_prefix(p)
            .is_some_and(|n| n.chars().count() == 1 && "0123456789¹²³".contains(n))
    });
    !value.is_empty()
        && value.encode_utf16().count() <= 255
        && !device
        && !value.ends_with([' ', '.'])
        && !value
            .chars()
            .any(|c| c.is_control() || r#"\/:*?"<>|"#.contains(c))
}

/// Keep each directory open without FILE_SHARE_DELETE during the session.
/// Never follow a reparse point, including a junction in the sandbox prefix.
pub(crate) fn pin_dir(path: &Path) -> Result<File> {
    let handle = OpenOptions::new()
        .access_mode(FILE_READ_ATTRIBUTES)
        .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)
        .map_err(|_| "storage_unavailable")?;
    let meta = handle.metadata().map_err(|_| "storage_unavailable")?;
    if !meta.is_dir() || meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
        return Err("unsafe_path");
    }
    Ok(handle)
}

pub(crate) fn ensure_dir(path: &Path) -> Result<File> {
    match fs::symlink_metadata(path) {
        Ok(_) => {}
        Err(e) if e.kind() == ErrorKind::NotFound => {
            if let Err(e) = fs::create_dir(path) {
                if e.kind() != ErrorKind::AlreadyExists {
                    return Err("storage_unavailable");
                }
            }
        }
        Err(_) => return Err("storage_unavailable"),
    }
    pin_dir(path)
}

pub fn check_file(path: &Path) -> Result<bool> {
    match fs::symlink_metadata(path) {
        Ok(m) if m.is_file() && m.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT == 0 => Ok(true),
        Ok(_) => Err("unsafe_path"),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(false),
        Err(_) => Err("storage_unavailable"),
    }
}

pub fn check_handle(file: &File) -> Result<()> {
    let m = file.metadata().map_err(|_| "storage_unavailable")?;
    if !m.is_file() || m.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
        return Err("unsafe_path");
    }
    platform::single_link(file)
}

/// Open only a regular single-link output, denying concurrent writes and
/// rename/delete while identity is observed. Never follow a reparse point.
pub(crate) fn verified_media(path: &Path) -> Result<(File, platform::MediaIdentity)> {
    let file = OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)
        .map_err(|_| "media_missing")?;
    check_handle(&file)?;
    let identity = platform::media_identity(&file)?;
    Ok((file, identity))
}

pub struct DataDirs {
    pub root: PathBuf,
    handles: Vec<File>,
    pub output_guard: Option<File>,
}

impl DataDirs {
    pub fn open(channel: &str, session: u32) -> Result<Self> {
        let app = if channel == "Product" {
            "ShadowPlay NEXT".to_owned()
        } else {
            format!("ShadowPlay NEXT {channel}")
        };
        let root = base()?
            .join(app)
            .join("NEXT Capture")
            .join("Sessions")
            .join(session.to_string());
        validate_absolute(&root)?;
        let mut handles = Vec::new();
        for path in root.ancestors().collect::<Vec<_>>().into_iter().rev() {
            handles.push(ensure_dir(path)?);
        }
        // Validate every existing child before creating any missing siblings.
        for name in ["Logs", "Journal", "Output"] {
            let path = root.join(name);
            match fs::symlink_metadata(&path) {
                Ok(_) => handles.push(pin_dir(&path)?),
                Err(e) if e.kind() == ErrorKind::NotFound => {}
                Err(_) => return Err("storage_unavailable"),
            }
        }
        check_file(&root.join("config.json"))?;
        for log in LOG_NAMES {
            check_file(&root.join("Logs").join(log))?;
        }
        Ok(Self {
            root,
            handles,
            output_guard: None,
        })
    }

    pub fn pin_output(&self, name: &str) -> Result<File> {
        if !valid_folder(name) {
            return Err("invalid_output_folder");
        }
        ensure_dir(&self.root.join("Output").join(name))
    }

    pub fn prepare(&mut self, folder: Option<&str>) -> Result<()> {
        if let Some(name) = folder {
            self.handles.push(ensure_dir(&self.root.join("Output"))?);
            self.output_guard = Some(self.pin_output(name)?);
        }
        for name in ["Journal", "Logs"] {
            self.handles.push(ensure_dir(&self.root.join(name))?);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn r01_layout_classification_defaults_to_dev() {
        for (root, expected) in [
            ("ShadowPlay NEXT", "Product"),
            ("4.10.1002.1 [CBT1]", "Product"),
            ("Build-TEST", "TEST"),
            ("Build-DEV", "DEV"),
            ("work", "DEV"),
            ("4.10.1002.bad [CBT1]", "DEV"),
        ] {
            let path = Path::new(root).join("NEXT Capture/NEXT Capture.exe");
            assert_eq!(channel(&path), expected);
        }
        assert_eq!(
            channel(Path::new("ShadowPlay NEXT/debug/NEXT-Capture.exe")),
            "DEV"
        );
    }

    #[test]
    fn r05_one_safe_windows_output_component() {
        for name in [
            "",
            ".",
            "..",
            "../x",
            r"a\b",
            "x:",
            "a.",
            "a ",
            "COM1",
            "PRN.txt",
            "nul",
            "AUX .txt",
            "LPT².log",
            "a\nb",
            "file:stream",
            "x?",
        ] {
            assert!(!valid_folder(name), "{name:?}");
        }
        assert!(valid_folder("ทดสอบ 1"));
    }
}
