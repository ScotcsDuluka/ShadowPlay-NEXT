//! DEV manual recordings. Select the foreground application before Stop,
//! publish only after the owner has committed the matching decoded file.
use super::super::{prefs, SharedState, DEV_STATE};
use super::*;
use crate::capture_ui::http;
use std::sync::Arc;
// Presentation metadata only. Never grant access to capture-owned files.
struct RecentManual {
    path: PathBuf,
    size: u64,
    modified: u64,
    duration: String,
}
static RECENT: Mutex<std::collections::VecDeque<RecentManual>> =
    Mutex::new(std::collections::VecDeque::new());

pub(super) fn recent_duration(m: &Media) -> Option<String> {
    if m.owned || m.kind != "video" {
        return None;
    }
    RECENT.lock().ok()?.iter().rev()
        .find(|v| v.modified == m.modified && v.size == m.size && v.path == m.path)
        .map(|v| v.duration.clone())
}
pub(crate) struct Ticket {
    state: Arc<SharedState>,
    root: PathBuf,
    job: String,
    session: String,
    runtime: String,
    source: PathBuf,
    foreground: String,
}

#[cfg(windows)]
fn foreground() -> String {
    #[link(name = "user32")]
    extern "system" {
        fn GetForegroundWindow() -> isize;
        fn GetWindowThreadProcessId(window: isize, pid: *mut u32) -> u32;
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn OpenProcess(access: u32, inherit: i32, pid: u32) -> isize;
        fn QueryFullProcessImageNameW(
            handle: isize,
            flags: u32,
            name: *mut u16,
            len: *mut u32,
        ) -> i32;
        fn CloseHandle(handle: *mut std::ffi::c_void) -> i32;
    }
    unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(GetForegroundWindow(), &mut pid);
        if pid == 0 {
            return String::new();
        }
        let handle = OpenProcess(0x1000, 0, pid);
        if handle == 0 {
            return String::new();
        }
        let mut buf = [0u16; 4096];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(handle, 0, buf.as_mut_ptr(), &mut len);
        CloseHandle(handle as *mut std::ffi::c_void);
        if ok == 0 {
            String::new()
        } else {
            String::from_utf16_lossy(&buf[..len as usize])
        }
    }
}
#[cfg(not(windows))]
fn foreground() -> String {
    String::new()
}

fn group(exe: &str, profiles: &Value) -> String {
    let fallback = "Desktop".to_owned();
    if exe.is_empty() {
        return fallback;
    }
    let Some(p) = profiles["profiles"].as_array().and_then(|a| {
        a.iter().find(|p| {
            p["exePath"]
                .as_str()
                .is_some_and(|x| x.eq_ignore_ascii_case(exe))
        })
    }) else {
        return fallback;
    };
    let name = p["name"].as_str().unwrap_or("").trim();
    let lower = name.to_lowercase();
    if lower.contains("wallpaper")
        || matches!(
            lower.as_str(),
            "java" | "javaw" | "parsecd" | "parsec" | "shadowplay next capture outputs"
        )
    {
        return fallback;
    }
    let clean: String = name
        .chars()
        .map(|c| {
            if c.is_control() || r#"\/:*?"<>|"#.contains(c) {
                '_'
            } else {
                c
            }
        })
        .take(80)
        .collect();
    let clean = clean.trim_matches([' ', '.']);
    let key = clean
        .split('.')
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_uppercase();
    if clean.is_empty()
        || matches!(key.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || key.starts_with("COM") && key.len() == 4
        || key.starts_with("LPT") && key.len() == 4
    {
        fallback
    } else {
        clean.to_owned()
    }
}
pub(crate) fn prepare_stop(s: &Value) -> Option<Ticket> {
    let foreground = foreground();
    let state = DEV_STATE.get()?.upgrade()?;
    let doc = state.runtime.lock().ok()?.store.snapshot();
    let root = local_dir(prefs(&doc)["path"].as_str()?)?;
    let job = s["activeJob"]["jobId"].as_str()?.to_owned();
    if job.len() != 32
        || !job.bytes().all(|b| b.is_ascii_hexdigit())
        || s["activeJob"]["source"] != "Desktop"
    {
        return None;
    }
    let source = PathBuf::from(std::env::var_os("LOCALAPPDATA")?)
        .join("ShadowPlay NEXT DEV/NEXT Capture/Sessions")
        .join(s["windowsSessionId"].as_u64()?.to_string());
    Some(Ticket {
        state,
        root,
        job,
        source,
        foreground,
        session: s["activeJob"]["sessionId"].as_str().unwrap_or("").into(),
        runtime: s["runtimeId"].as_str()?.into(),
    })
}
pub(crate) fn after_stop(t: Ticket) {
    std::thread::spawn(move || {
        let profiles = http("GET", "/v1/gpu/profiles", Value::Null).unwrap_or_default();
        let folder = group(&t.foreground, &profiles);
        let journal = t.source.join("Journal").join(format!("{}.json", t.job));
        let mut failures = 0;
        let mut delay = 100;
        loop {
            std::thread::sleep(Duration::from_millis(delay));
            delay = (delay + 50).min(1000);
            let Some(row) = fs::read(&journal)
                .ok()
                .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
            else {
                failures += 1;
                if failures >= 8 {
                    return;
                }
                continue;
            };
            failures = 0;
            if row["jobId"] != t.job || row["acceptedCommands"][0]["body"]["runtimeId"] != t.runtime
            {
                return;
            }
            if row["stage"] != "Completed" {
                if delay == 1000
                    && http("GET", "/v1/capture/status", Value::Null)
                        .is_ok_and(|s| s["snapshot"]["runtimeId"] != t.runtime)
                {
                    return;
                }
                continue;
            }
            let result = &row["result"];
            if !t.session.is_empty() && result["sessionId"] != t.session {
                return;
            }
            if let Some(event) = publish(&t.root, &t.source, &t.job, &folder, &row) {
                if let Ok(mut rt) = t.state.runtime.lock() {
                    if prefs(&rt.store.snapshot())["path"]
                        .as_str()
                        .and_then(local_dir)
                        .as_ref()
                        == Some(&t.root)
                    {
                        let _ = crate::push_event(
                            &mut rt,
                            "Gallery",
                            "GalleryNotifications",
                            event.to_string(),
                        );
                        t.state.changed.notify_all();
                    }
                }
            }
            return;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stop_routes_exact_profile_only() {
        let p = json!({"profiles":[{"name":"Smash Legends","exePath":r"C:\Games\SL.exe"},{"name":"Wallpaper 64","exePath":"wallpaper.exe"},{"name":"..","exePath":"bad.exe"}]});
        assert_eq!(group(r"c:\games\sl.exe", &p), "Smash Legends");
        for exe in [r"D:\Other\SL.exe", "wallpaper.exe", "bad.exe", ""] {
            assert_eq!(group(exe, &p), "Desktop")
        }
    }
    #[test]
    #[cfg(windows)]
    fn verified_manual_event_and_recent() {
        let base = std::env::temp_dir().join(format!(
            "manual-gallery-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let job = "0123456789abcdef0123456789abcdef";
        let root = base.join("Videos");
        let src = base.join("Output/Desktop").join(job).join("recording.mp4");
        fs::create_dir_all(src.parent().unwrap()).unwrap();
        fs::create_dir_all(&root).unwrap();
        let root = local_dir(root.to_str().unwrap()).unwrap();
        fs::write(&src, b"inventory fixture").unwrap();
        let id = capture_file_identity(&src).unwrap().1;
        let mut row = json!({"owner":{"channel":"DEV"},"stage":"Completed","sessionId":"S","mediaIdentity":id,
    "result":{"sessionId":"S","jobId":job,"reason":"verified_dev_video","outcome":"Saved","source":"Desktop","endedAt":"2026-12-29T11:04:54.287Z",
    "verification":{"passed":false,"decodedFrames":180,"expectedFrames":180,"level":"FullDecode"},
    "outputs":[{"durationMs":6000,"relativePath":format!("{job}/recording.mp4")}]}});
        assert!(publish(&root, &base, job, "Desktop", &row).is_none());
        row["result"]["verification"]["passed"] = json!(true);
        let event = publish(&root, &base, job, "Smash Legends", &row).unwrap();
        let saved = &event["captureSaved"];
        assert_eq!(saved["unannounced"], false);
        assert_eq!(saved["ugc"]["duration"], "00:00:06");
        assert_eq!(saved["ugc"]["fileSubType"], "Manual");
        let (entries, _) = inventory(&root);
        assert_eq!(entries.len(), 1);
        assert_eq!(entry(&entries[0])["id"], saved["ugc"]["id"]);
        assert_eq!(entries[0].group, "Smash Legends");
        let recent = handle(root.to_str().unwrap(), "GetRecentUGC", &json!({"count":1})).unwrap();
        assert_eq!(recent["recents"][0], saved["ugc"]);
        let mut changed = entries[0].clone();
        changed.size += 1;
        assert_eq!(entry(&changed)["fileSubType"], "Normal");
        assert_eq!(entry(&changed)["duration"], "");
        assert!(publish(&root, &base, job, "Smash Legends", &row).is_none());
        assert!(
            !src.exists(),
            "same-volume publication should leave only one file"
        );
        fs::remove_dir_all(&base).unwrap();
    }
}

#[cfg(windows)]
fn local_stamp() -> String {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetLocalTime(time: *mut u16);
    }
    let mut t = [0u16; 8];
    unsafe { GetLocalTime(t.as_mut_ptr()) }
    format!(
        "{:04}-{:02}-{:02} {:02}-{:02}-{:02}",
        t[0], t[1], t[3], t[4], t[5], t[6]
    )
}
fn publish(root: &Path, base: &Path, job: &str, folder: &str, row: &Value) -> Option<Value> {
    let r = &row["result"];
    let v = &r["verification"];
    let output = &r["outputs"][0];
    if row["owner"]["channel"] != "DEV"
        || row["stage"] != "Completed"
        || r["jobId"] != job
        || row["sessionId"] != r["sessionId"]
        || r["outcome"] != "Saved"
        || r["reason"] != "verified_dev_video"
        || r["source"] != "Desktop"
        || v["passed"] != true
        || v["level"] != "FullDecode"
        || v["decodedFrames"].as_u64()? == 0
        || v["decodedFrames"] != v["expectedFrames"]
        || output["relativePath"] != format!("{job}/recording.mp4")
    {
        return None;
    }
    let ms = output["durationMs"].as_u64()?;
    let src = base.join("Output/Desktop").join(job).join("recording.mp4");
    let _src_dirs = capture_parent_guards(&src)?;
    let (mut file, id) = capture_file_identity_for(&src, 5)?;
    if id != row["mediaIdentity"] {
        return None;
    }
    let dir = root.join(folder);
    let _parents = capture_parent_guards(&dir)?;
    if !dir.exists() {
        fs::create_dir(&dir).ok()?;
    }
    let stamp = r["endedAt"]
        .as_str()?
        .get(..19)?
        .replace('T', " ")
        .replace(':', "-");
    if !stamp
        .chars()
        .all(|c| c.is_ascii_digit() || c == ' ' || c == '-')
    {
        return None;
    }
    #[cfg(windows)]
    let stamp = local_stamp();
    let dest = dir.join(format!("{folder} {stamp} {}.mp4", &job[..8]));
    let _dirs = capture_parent_guards(&dest)?;
    if dest.exists() {
        return None;
    }
    let cache = CACHE.get_or_init(Default::default);
    // Link a complete file atomically on the same volume. For other volumes,
    // transfer to an excluded extension first, without holding the Gallery lock.
    let mut lock = cache.lock().ok()?;
    let linked = fs::hard_link(&src, &dest).is_ok();
    if !linked {
        drop(lock);
        let tmp = dest.with_extension("partial");
        let mut out = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp)
            .ok()?;
        let ok = std::io::copy(&mut file, &mut out).ok() == id["sizeBytes"].as_u64()
            && out.sync_all().is_ok();
        drop(out);
        if !ok {
            let _ = fs::remove_file(tmp);
            return None;
        }
        lock = cache.lock().ok()?;
        if dest.exists() || fs::rename(&tmp, &dest).is_err() {
            let _ = fs::remove_file(tmp);
            return None;
        }
    }
    drop(file);
    let m = make_media_raw(root, dest.clone(), &fs::metadata(&dest).ok()?)?;
    if Some(m.size) != id["sizeBytes"].as_u64() {
        return None;
    }
    if let Some(s) = lock.as_mut().filter(|s| s.root == root) {
        s.items.retain(|v| v.path != dest);
        s.items.push(m.clone());
        s.items.sort_by(|a, b| {
            b.modified
                .cmp(&a.modified)
                .then_with(|| a.path.cmp(&b.path))
        });
    }
    let sec = ms / 1000;
    let duration = format!("{:02}:{:02}:{:02}", sec / 3600, sec / 60 % 60, sec % 60);
    {
        let mut recent = RECENT.lock().unwrap_or_else(|e| e.into_inner());
        if recent.len() >= 256 {
            recent.pop_front();
        }
        recent.push_back(RecentManual {
            path: dest,
            size: m.size,
            modified: m.modified,
            duration,
        });
    }
    drop(lock);
    // Only unlink staging when both paths point to the same NTFS file.
    if linked {
        let _ = fs::remove_file(&src);
    }
    let ugc = entry(&m);
    Some(json!({"captureSaved":{"unannounced":false,"ugc":ugc}}))
}
