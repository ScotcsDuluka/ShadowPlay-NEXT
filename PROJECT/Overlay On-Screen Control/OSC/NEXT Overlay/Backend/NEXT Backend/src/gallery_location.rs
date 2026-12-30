//! Reveal one validated Gallery file. Never run a file or build a command line.
use super::{capture_parent_guards, held_capture_guard, validated_file};
use serde_json::{json, Value};
use std::path::Path;

pub(super) fn reveal(root: &Path, body: &Value) -> Result<Value, (u16, &'static str)> {
    reveal_with(root, body, select_file)
}

fn reveal_with(
    root: &Path,
    body: &Value,
    select: impl FnOnce(&Path) -> bool,
) -> Result<Value, (u16, &'static str)> {
    let file = body["file"].as_str().ok_or((400, "file_required"))?;
    if file.len() > 32760
        || file.chars().any(char::is_control)
        || file.bytes().skip(2).any(|b| b == b':')
    {
        return Err((400, "invalid_gallery_file"));
    }
    let denied = (403, "file_outside_gallery_or_unavailable");
    let item = validated_file(root, file).ok_or(denied)?;
    let _parents = capture_parent_guards(&item.path).ok_or(denied)?;
    let _capture = held_capture_guard(root, &item.path)?;
    let current = validated_file(root, &item.path.to_string_lossy()).ok_or(denied)?;
    if current.path != item.path || !select(&current.path) {
        return Err((503, "gallery_location_unavailable"));
    }
    Ok(json!({"opened":true}))
}

#[cfg(not(windows))]
fn select_file(_: &Path) -> bool {
    false
}

#[cfg(windows)]
fn select_file(path: &Path) -> bool {
    use std::{
        ffi::c_void,
        os::windows::ffi::OsStrExt,
        ptr::{null, null_mut},
    };
    #[link(name = "ole32")]
    extern "system" {
        fn CoInitializeEx(reserved: *mut c_void, flags: u32) -> i32;
        fn CoUninitialize();
        fn CoTaskMemFree(p: *mut c_void);
    }
    #[link(name = "shell32")]
    extern "system" {
        fn SHParseDisplayName(
            name: *const u16,
            ctx: *mut c_void,
            pidl: *mut *mut c_void,
            attrs: u32,
            result: *mut u32,
        ) -> i32;
        fn SHOpenFolderAndSelectItems(
            item: *const c_void,
            count: u32,
            children: *const *const c_void,
            flags: u32,
        ) -> i32;
    }
    let name: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    // SAFETY: the UTF-16 path is NUL-terminated and held for the call. With zero
    // children the shell takes the absolute item PIDL and selects it in its parent.
    unsafe {
        if CoInitializeEx(null_mut(), 2) < 0 {
            return false;
        }
        let mut pidl = null_mut();
        let parsed = SHParseDisplayName(name.as_ptr(), null_mut(), &mut pidl, 0, null_mut());
        let ok =
            parsed >= 0 && !pidl.is_null() && SHOpenFolderAndSelectItems(pidl, 0, null(), 0) >= 0;
        CoTaskMemFree(pidl);
        CoUninitialize();
        ok
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use std::fs;
    #[test]
    fn only_existing_gallery_media_reach_shell() {
        let dir = std::env::temp_dir().join(format!("next-reveal-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let root = dir.join("Gallery");
        fs::create_dir_all(root.join("Desktop")).unwrap();
        let root = super::super::super::local_dir(&root.to_string_lossy()).unwrap();
        for rel in [r"Desktop\คลิป + 1, 2.mp4", "ภาพ [1].png"] {
            let file = root.join(rel);
            fs::write(&file, b"fixture").unwrap();
            let body = json!({"file":file});
            assert_eq!(
                reveal_with(&root, &body, |p| p == file).unwrap()["opened"],
                true
            );
            assert_eq!(reveal_with(&root, &body, |_| false).unwrap_err().0, 503);
        }
        fs::write(dir.join("outside.jpg"), b"outside").unwrap();
        fs::write(root.join("other.txt"), b"not media").unwrap();
        for bad in [
            dir.join("outside.jpg"),
            root.join("other.txt"),
            root.join("absent.jpg"),
            root.join("Desktop"),
            root.join(r"..\outside.jpg"),
            root.join("other.txt:data.jpg"),
        ] {
            assert!(reveal_with(&root, &json!({"file":bad}), |_| panic!(
                "must not reach shell"
            ))
            .is_err());
        }
        fs::remove_dir_all(dir).unwrap();
    }
}
