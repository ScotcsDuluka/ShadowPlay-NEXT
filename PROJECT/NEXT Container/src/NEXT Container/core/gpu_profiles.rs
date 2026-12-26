//! Per-user GPU profiles. No process control or registry writes.
use super::super::paths::{reject_link, Paths};
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    ffi::c_void,
    fs::{self, OpenOptions},
    io::{self, Write},
    os::windows::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    ptr, slice,
    sync::Mutex,
};

type Reply = (u16, Value);
fn err(code: u16, msg: &str) -> Reply {
    (code, json!({"error":msg}))
}
static STORE: Mutex<()> = Mutex::new(());
static ICONS: Mutex<BTreeMap<String, Option<String>>> = Mutex::new(BTreeMap::new());
const STATES: [&str; 6] = [
    "NotConfigured",
    "Configured",
    "Applied",
    "RuntimeNotVerified",
    "RuntimeVerified",
    "Error",
];

#[link(name = "user32")]
extern "system" {
    fn EnumWindows(cb: extern "system" fn(isize, isize) -> i32, data: isize) -> i32;
    fn GetWindowThreadProcessId(w: isize, pid: *mut u32) -> u32;
    fn IsWindowVisible(w: isize) -> i32;
    fn GetWindow(w: isize, cmd: u32) -> isize;
    fn GetWindowTextW(w: isize, s: *mut u16, n: i32) -> i32;
    fn PrivateExtractIconsW(
        file: *const u16,
        icon_index: i32,
        width: i32,
        height: i32,
        icons: *mut isize,
        resource_ids: *mut u32,
        icon_count: u32,
        flags: u32,
    ) -> u32;
    fn DestroyIcon(icon: isize) -> i32;
}
#[link(name = "kernel32")]
extern "system" {
    fn OpenProcess(access: u32, inherit: i32, pid: u32) -> isize;
    fn QueryFullProcessImageNameW(h: isize, flags: u32, s: *mut u16, n: *mut u32) -> i32;
    fn CloseHandle(h: isize) -> i32;
    fn K32EnumProcesses(ids: *mut u32, size: u32, used: *mut u32) -> i32;
    fn GlobalSize(memory: isize) -> usize;
    fn GlobalLock(memory: isize) -> *mut c_void;
    fn GlobalUnlock(memory: isize) -> i32;
}

#[link(name = "gdiplus")]
extern "system" {
    fn GdiplusStartup(
        token: *mut usize,
        input: *const GdiplusStartupInput,
        output: *mut c_void,
    ) -> i32;
    fn GdiplusShutdown(token: usize);
    fn GdipCreateBitmapFromHICON(icon: isize, bitmap: *mut *mut c_void) -> i32;
    fn GdipSaveImageToStream(
        image: *mut c_void,
        stream: *mut c_void,
        encoder: *const Guid,
        params: *mut c_void,
    ) -> i32;
    fn GdipDisposeImage(image: *mut c_void) -> i32;
}

#[link(name = "ole32")]
extern "system" {
    fn CreateStreamOnHGlobal(
        memory: isize,
        delete_on_release: i32,
        stream: *mut *mut c_void,
    ) -> i32;
    fn GetHGlobalFromStream(stream: *mut c_void, memory: *mut isize) -> i32;
}

#[repr(C)]
struct GdiplusStartupInput {
    version: u32,
    debug_callback: *mut c_void,
    suppress_background_thread: i32,
    suppress_external_codecs: i32,
}

#[repr(C)]
struct Guid {
    data1: u32,
    data2: u16,
    data3: u16,
    data4: [u8; 8],
}

#[repr(C)]
struct UnknownVtable {
    query_interface: usize,
    add_ref: usize,
    release: unsafe extern "system" fn(*mut c_void) -> u32,
}

struct Icon(isize);
impl Drop for Icon {
    fn drop(&mut self) {
        unsafe {
            DestroyIcon(self.0);
        }
    }
}

struct GpToken(usize);
impl Drop for GpToken {
    fn drop(&mut self) {
        unsafe {
            GdiplusShutdown(self.0);
        }
    }
}

struct GpImage(*mut c_void);
impl Drop for GpImage {
    fn drop(&mut self) {
        unsafe {
            GdipDisposeImage(self.0);
        }
    }
}

struct ComStream(*mut c_void);
impl Drop for ComStream {
    fn drop(&mut self) {
        unsafe {
            let vtable = *(self.0 as *mut *const UnknownVtable);
            ((*vtable).release)(self.0);
        }
    }
}

pub(super) fn icon_data_uri(path: &Path) -> Option<String> {
    if !path.is_file() {
        return None;
    }
    let key = path.to_string_lossy().to_lowercase();
    if let Some(icon) = ICONS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get(&key)
        .cloned()
    {
        return icon;
    }
    let icon = encode_executable_icon(path)
        .map(|bytes| format!("data:image/png;base64,{}", base64(&bytes)));
    ICONS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .insert(key, icon.clone());
    icon
}

fn encode_executable_icon(path: &Path) -> Option<Vec<u8>> {
    let filename: Vec<u16> = path
        .to_string_lossy()
        .encode_utf16()
        .chain(Some(0))
        .collect();
    let mut icon_handle = 0isize;
    let count = unsafe {
        PrivateExtractIconsW(
            filename.as_ptr(),
            0,
            256,
            256,
            &mut icon_handle,
            ptr::null_mut(),
            1,
            0,
        )
    };
    if count == 0 || icon_handle == 0 {
        return None;
    }
    let icon = Icon(icon_handle);

    let input = GdiplusStartupInput {
        version: 1,
        debug_callback: ptr::null_mut(),
        suppress_background_thread: 0,
        suppress_external_codecs: 0,
    };
    let mut token = 0usize;
    if unsafe { GdiplusStartup(&mut token, &input, ptr::null_mut()) } != 0 {
        return None;
    }
    let _token = GpToken(token);
    let mut image = ptr::null_mut();
    if unsafe { GdipCreateBitmapFromHICON(icon.0, &mut image) } != 0 || image.is_null() {
        return None;
    }
    let image = GpImage(image);
    let mut stream = ptr::null_mut();
    if unsafe { CreateStreamOnHGlobal(0, 1, &mut stream) } < 0 || stream.is_null() {
        return None;
    }
    let stream = ComStream(stream);
    let png_encoder = Guid {
        data1: 0x557cf406,
        data2: 0x1a04,
        data3: 0x11d3,
        data4: [0x9a, 0x73, 0x00, 0x00, 0xf8, 0x1e, 0xf3, 0x2e],
    };
    if unsafe { GdipSaveImageToStream(image.0, stream.0, &png_encoder, ptr::null_mut()) } != 0 {
        return None;
    }
    let mut memory = 0isize;
    if unsafe { GetHGlobalFromStream(stream.0, &mut memory) } < 0 || memory == 0 {
        return None;
    }
    let capacity = unsafe { GlobalSize(memory) };
    if capacity == 0 || capacity > 4 * 1024 * 1024 {
        return None;
    }
    let data = unsafe { GlobalLock(memory) as *const u8 };
    if data.is_null() {
        return None;
    }
    let bytes = unsafe { slice::from_raw_parts(data, capacity) };
    let output = png_length(bytes).map(|length| bytes[..length].to_vec());
    unsafe {
        GlobalUnlock(memory);
    }
    output
}

fn png_length(bytes: &[u8]) -> Option<usize> {
    if !bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        return None;
    }
    let mut offset = 8usize;
    loop {
        let length_bytes = bytes.get(offset..offset + 4)?;
        let chunk_length = u32::from_be_bytes(length_bytes.try_into().ok()?) as usize;
        let kind = bytes.get(offset + 4..offset + 8)?;
        let next = offset.checked_add(12)?.checked_add(chunk_length)?;
        if next > bytes.len() {
            return None;
        }
        if kind == b"IEND" {
            return Some(next);
        }
        offset = next;
    }
}

fn base64(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut output = String::with_capacity((bytes.len() + 2) / 3 * 4);
    for chunk in bytes.chunks(3) {
        let first = chunk[0] as u32;
        let second = chunk.get(1).copied().unwrap_or_default() as u32;
        let third = chunk.get(2).copied().unwrap_or_default() as u32;
        let value = (first << 16) | (second << 8) | third;
        output.push(TABLE[((value >> 18) & 63) as usize] as char);
        output.push(TABLE[((value >> 12) & 63) as usize] as char);
        output.push(if chunk.len() > 1 {
            TABLE[((value >> 6) & 63) as usize] as char
        } else {
            '='
        });
        output.push(if chunk.len() > 2 {
            TABLE[(value & 63) as usize] as char
        } else {
            '='
        });
    }
    output
}

pub(super) fn image(pid: u32) -> Option<String> {
    let mut buf = vec![0u16; 32768];
    let mut len = buf.len() as u32;
    unsafe {
        let h = OpenProcess(0x1000, 0, pid);
        if h == 0 {
            return None;
        }
        let ok = QueryFullProcessImageNameW(h, 0, buf.as_mut_ptr(), &mut len);
        CloseHandle(h);
        if ok == 0 {
            return None;
        }
    }
    String::from_utf16(buf.get(..len as usize)?).ok()
}
type Windows = BTreeMap<String, (String, String)>;
extern "system" fn window(w: isize, data: isize) -> i32 {
    // EnumWindows invokes this synchronously with the caller's private map.
    unsafe {
        if IsWindowVisible(w) == 0 || GetWindow(w, 4) != 0 {
            return 1;
        }
        let mut pid = 0;
        GetWindowThreadProcessId(w, &mut pid);
        if let Some(path) = image(pid) {
            let key = path.to_lowercase();
            if !key.ends_with(".exe") || !Path::new(&path).is_file() {
                return 1;
            }
            let mut title = [0u16; 1024];
            let n = GetWindowTextW(w, title.as_mut_ptr(), 1024).clamp(0, 1023);
            let mut name = String::from_utf16_lossy(&title[..n as usize])
                .trim()
                .to_owned();
            if name.is_empty() {
                name = Path::new(&path)
                    .file_stem()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned()
            }
            (*(data as *mut Windows)).entry(key).or_insert((path, name));
        }
    }
    1
}
fn visible() -> io::Result<Windows> {
    let mut list = Windows::new();
    if unsafe { EnumWindows(window, &mut list as *mut Windows as isize) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(list)
}
fn running() -> io::Result<std::collections::HashSet<String>> {
    let mut ids = vec![0u32; 1024];
    loop {
        let mut used = 0;
        let size = (ids.len() * 4) as u32;
        if unsafe { K32EnumProcesses(ids.as_mut_ptr(), size, &mut used) } == 0 {
            return Err(io::Error::last_os_error());
        }
        if used < size {
            ids.truncate((used / 4) as usize);
            break;
        }
        ids.resize(ids.len() * 2, 0);
    }
    Ok(ids
        .into_iter()
        .filter_map(image)
        .map(|s| s.to_lowercase())
        .collect())
}
fn field<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("").trim()
}
fn key(v: &Value) -> String {
    field(v, "ExePath").to_lowercase()
}
fn compact(p: &Value) -> Value {
    json!({"name":p["Name"],"exePath":p["ExePath"],"selectedAdapterId":p["SelectedAdapterId"],"status":p["Status"]})
}
fn view(p: &Value) -> Value {
    let status = p["Status"]
        .as_u64()
        .and_then(|i| STATES.get(i as usize))
        .copied()
        .unwrap_or("Unknown");
    json!({"name":p["Name"],"exePath":p["ExePath"],"selectedAdapterId":field(p,"SelectedAdapterId"),
 "lastAppliedAdapterId":field(p,"LastAppliedAdapterId"),"lastAppliedUtc":p["LastAppliedUtc"],
 "status":status,"statusMessage":field(p,"StatusMessage"),"isRunning":false,
 "iconDataUri":icon_data_uri(Path::new(field(p, "ExePath")))})
}
fn invalid() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        "Invalid or unsupported profile store",
    )
}
fn persist(path: &Path, data: &Value) -> io::Result<()> {
    let dir = path.parent().ok_or_else(invalid)?;
    reject_link(dir)?;
    fs::create_dir_all(dir)?;
    let lock = path.with_extension("json.lock");
    reject_link(&lock)?;
    let _exclusive = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .share_mode(0)
        .open(lock)?;
    let bytes = serde_json::to_vec_pretty(data)?;
    let tmp = dir.join(format!(
        ".profiles.{}.{}.tmp",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
    ));
    let mut file = OpenOptions::new().write(true).create_new(true).open(&tmp)?;
    let written = file.write_all(&bytes).and_then(|_| file.sync_all());
    drop(file);
    if let Err(error) = written.and_then(|_| fs::rename(&tmp, path)) {
        let _ = fs::remove_file(tmp);
        return Err(error);
    }
    Ok(())
}

fn load(path: &Path, legacy: Option<&Path>) -> io::Result<Value> {
    reject_link(path)?;
    let source = if path.try_exists()? {
        Some(path)
    } else {
        legacy
    };
    let Some(source) = source else {
        return Ok(json!({"SchemaVersion":1,"Profiles":[]}));
    };
    reject_link(source)?;
    if !source.try_exists()? {
        return Ok(json!({"SchemaVersion":1,"Profiles":[]}));
    }
    let bytes = fs::read(source)?;
    let mut data: Value =
        serde_json::from_slice(bytes.strip_prefix(&[239, 187, 191]).unwrap_or(&bytes))?;
    if !data.is_object()
        || data
            .get("SchemaVersion")
            .is_some_and(|n| !matches!(n.as_u64(), Some(0 | 1)))
    {
        return Err(invalid());
    }
    data["SchemaVersion"] = json!(1);
    if data["Profiles"].is_null() {
        data["Profiles"] = json!([])
    }
    for p in data["Profiles"].as_array_mut().ok_or_else(invalid)? {
        if !p.is_object() || field(p, "ExePath").is_empty() {
            return Err(invalid());
        }
        if p.get("Status").is_none() {
            p["Status"] = json!(0)
        }
    }
    Ok(data)
}
fn update(
    path: &Path,
    legacy: Option<&Path>,
    exe: &str,
    name: &str,
    adapter: &str,
    add: bool,
) -> io::Result<Reply> {
    let _guard = STORE.lock().unwrap_or_else(|e| e.into_inner());
    let mut data = load(path, legacy)?;
    let profiles = data["Profiles"].as_array_mut().ok_or_else(invalid)?;
    let target = exe.to_lowercase();
    let i = match profiles.iter().position(|p| key(p) == target) {
        Some(_) if add => return Ok(err(409, "This game is already in the profile list.")),
        Some(i) => i,
        None => {
            profiles.push(json!({"Status":0,"LastAppliedAdapterId":null,"LastAppliedUtc":null}));
            profiles.len() - 1
        }
    };
    let p = &mut profiles[i];
    let changed = !field(p, "SelectedAdapterId").eq_ignore_ascii_case(adapter);
    p["Name"] = json!(name);
    p["ExePath"] = json!(exe);
    p["SelectedAdapterId"] = json!((!adapter.is_empty()).then_some(adapter));
    if p["Status"] == 0 || (changed && !p["LastAppliedAdapterId"].is_null()) {
        p["StatusMessage"] = json!(if add {
            "Added from OSC. GPU preference has not been changed."
        } else if p["Status"] == 0 {
            "Profile saved. Windows GPU preference has not been changed."
        } else {
            "GPU selection saved. The Windows preference was not changed."
        });
        p["Status"] = json!(1);
    }
    let reply = if add {
        json!({"added":true,"profile":compact(p)})
    } else {
        json!({"saved":true,"profile":view(p)})
    };
    persist(path, &data)?;
    Ok((200, reply))
}

fn handle(path: &Path, legacy: Option<&Path>, route: &str, body: &[u8]) -> io::Result<Reply> {
    if route == "profiles/save" || route == "profiles/add" {
        let add = route == "profiles/add";
        let Ok(v) = serde_json::from_slice::<Value>(body) else {
            return Ok(err(400, "Invalid JSON body."));
        };
        let exe = field(&v, "exePath");
        let file = Path::new(exe);
        if !matches!(file.components().next(),Some(std::path::Component::Prefix(prefix)) if matches!(prefix.kind(),std::path::Prefix::Disk(_)))
            || !file.is_absolute()
            || !exe.to_lowercase().ends_with(".exe")
            || exe.contains('\0')
        {
            return Ok(err(400, "exePath must be an absolute .exe path."));
        }
        let full = std::path::absolute(file)?;
        if !full.is_file() {
            return Ok(err(400, "Executable does not exist."));
        }
        let exe = full.to_str().ok_or_else(invalid)?;
        if add {
            let Some((_, name)) = visible()?.remove(&exe.to_lowercase()) else {
                return Ok(err(
                    409,
                    "The executable is no longer running or is not a visible application.",
                ));
            };
            return update(path, legacy, exe, &name, "", true);
        }
        let name = field(&v, "name");
        if name.is_empty() || name.encode_utf16().count() > 128 {
            return Ok(err(400, "name must be 1-128 characters."));
        }
        return update(
            path,
            legacy,
            exe,
            name,
            field(&v, "selectedAdapterId"),
            false,
        );
    }
    let data = load(path, legacy)?;
    let profiles = data["Profiles"].as_array().ok_or_else(invalid)?;
    let result = match route {
        "profiles" => {
            json!({"profiles":profiles.iter().map(|p|{
                let mut v=compact(p);
                v["iconDataUri"]=icon_data_uri(Path::new(field(p, "ExePath")))
                    .map(Value::String).unwrap_or(Value::Null);
                v
            }).collect::<Vec<_>>()})
        }
        "running-profile-paths" => {
            let ids = if profiles.is_empty() {
                Default::default()
            } else {
                running()?
            };
            json!({"paths":profiles.iter().filter(|p|ids.contains(&key(p))).map(|p|&p["ExePath"]).collect::<Vec<_>>()})
        }
        "running-games" => {
            let mut items = visible()?;
            for p in profiles {
                items.remove(&key(p));
            }
            let mut apps: Vec<_> = items.into_values().collect();
            apps.sort_by_cached_key(|(_, n)| n.to_lowercase());
            json!({"games":apps.into_iter().map(|(p,n)|{
                let icon = icon_data_uri(Path::new(&p));
                json!({"exePath":p,"name":n,"iconDataUri":icon})
            }).collect::<Vec<_>>()})
        }
        _ => return Ok(err(404, "Unknown GPU route.")),
    };
    Ok((200, result))
}
fn locations() -> io::Result<(PathBuf, Option<PathBuf>)> {
    let local = Paths::for_user(&std::env::current_exe()?)?
        .local
        .ok_or_else(invalid)?;
    let legacy = if local.ends_with("ShadowPlay NEXT DEV")
        && std::env::var_os("SHADOWPLAY_NEXT_DATA").is_none()
    {
        local
            .parent()
            .map(|p| p.join(r"NVIDIA ShadowPlay\NvGraphics\profiles.json"))
    } else {
        None
    };
    Ok((local.join(r"NEXT Graphics\profiles.json"), legacy))
}
pub(super) fn request(route: &str, body: &[u8]) -> Reply {
    locations()
        .and_then(|(path, legacy)| handle(&path, legacy.as_deref(), route, body))
        .unwrap_or_else(|e| err(500, &format!("GPU profiles: {e}")))
}

pub(super) fn manager_data() -> io::Result<(Vec<Value>, PathBuf)> {
    let (path, legacy) = locations()?;
    let profiles = {
        let _guard = STORE.lock().unwrap_or_else(|e| e.into_inner());
        let data = load(&path, legacy.as_deref())?;
        data["Profiles"].as_array().ok_or_else(invalid)?.clone()
    };
    let paths = if !profiles.is_empty() {
        running()?
    } else {
        Default::default()
    };
    let profiles = profiles
        .iter()
        .map(|profile| {
            let mut profile = view(profile);
            let exe_path = field(&profile, "exePath").to_lowercase();
            profile["isRunning"] = json!(paths.contains(&exe_path));
            profile
        })
        .collect();
    let backup_dir = path.parent().ok_or_else(invalid)?.join("registry-backups");
    Ok((profiles, backup_dir))
}

pub(super) fn profile_exists(exe_path: &str) -> io::Result<bool> {
    let (path, legacy) = locations()?;
    let _guard = STORE.lock().unwrap_or_else(|e| e.into_inner());
    let data = load(&path, legacy.as_deref())?;
    let target = exe_path.to_lowercase();
    Ok(data["Profiles"]
        .as_array()
        .ok_or_else(invalid)?
        .iter()
        .any(|profile| key(profile) == target))
}

pub(super) fn profile_view(exe_path: &str) -> io::Result<Option<Value>> {
    let (path, legacy) = locations()?;
    let _guard = STORE.lock().unwrap_or_else(|e| e.into_inner());
    let data = load(&path, legacy.as_deref())?;
    let target = exe_path.to_lowercase();
    Ok(data["Profiles"]
        .as_array()
        .ok_or_else(invalid)?
        .iter()
        .find(|profile| key(profile) == target)
        .map(view))
}

pub(super) fn backup_directory() -> io::Result<PathBuf> {
    let (path, _) = locations()?;
    Ok(path.parent().ok_or_else(invalid)?.join("registry-backups"))
}

pub(super) fn update_profile_preference(
    exe_path: &str,
    adapter_id: Option<&str>,
    applied_utc: Option<&str>,
    status: u64,
    status_message: &str,
) -> io::Result<bool> {
    update_profile_preference_inner(exe_path, adapter_id, applied_utc, status, status_message, false)
}
pub(super) fn reset_profile_preference(exe_path: &str) -> io::Result<bool> {
    update_profile_preference_inner(exe_path, None, None, 1,
        "Windows GPU preference reset to system default.", true)
}
fn update_profile_preference_inner(
    exe_path: &str,
    adapter_id: Option<&str>,
    applied_utc: Option<&str>,
    status: u64,
    status_message: &str,
    clear_selection: bool,
) -> io::Result<bool> {
    let (path, legacy) = locations()?;
    let _guard = STORE.lock().unwrap_or_else(|e| e.into_inner());
    let mut data = load(&path, legacy.as_deref())?;
    let target = exe_path.to_lowercase();
    let profile = data["Profiles"]
        .as_array_mut()
        .ok_or_else(invalid)?
        .iter_mut()
        .find(|profile| key(profile) == target);
    let Some(profile) = profile else {
        return Ok(false);
    };
    set_profile_preference_metadata(profile, adapter_id, applied_utc, status, status_message, clear_selection);
    persist(&path, &data)?;
    Ok(true)
}

fn set_profile_preference_metadata(
    profile: &mut Value,
    adapter_id: Option<&str>,
    applied_utc: Option<&str>,
    status: u64,
    status_message: &str,
    clear_selection: bool,
) {
    if clear_selection { profile["SelectedAdapterId"] = Value::Null; }
    profile["Status"] = json!(status);
    profile["StatusMessage"] = json!(status_message);
    profile["LastAppliedAdapterId"] = adapter_id.map_or(Value::Null, |value| json!(value));
    profile["LastAppliedUtc"] = applied_utc.map_or(Value::Null, |value| json!(value));
}

pub(super) fn remove_profile(exe_path: &str) -> io::Result<bool> {
    let (path, legacy) = locations()?;
    let _guard = STORE.lock().unwrap_or_else(|e| e.into_inner());
    let mut data = load(&path, legacy.as_deref())?;
    let target = exe_path.to_lowercase();
    let profiles = data["Profiles"].as_array_mut().ok_or_else(invalid)?;
    let before = profiles.len();
    profiles.retain(|profile| key(profile) != target);
    if before == profiles.len() {
        return Ok(false);
    }
    persist(&path, &data)?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn resetting_gpu_preference_clears_selection_and_preserves_unrelated_fields() {
        let mut profile=json!({"SelectedAdapterId":"A","LastAppliedAdapterId":"A","LastAppliedUtc":"old","Status":2,"Name":"Game","extra":42});
        set_profile_preference_metadata(&mut profile,None,None,1,"reset",true);
        assert!(profile["SelectedAdapterId"].is_null());
        assert!(profile["LastAppliedAdapterId"].is_null());
        assert_eq!(profile["Status"],1);
        assert_eq!(profile["Name"],"Game");
        assert_eq!(profile["extra"],42);
        assert!(profile["LastAppliedUtc"].is_null());
    }

    #[test]
    fn icon_data_uri_is_png_and_base64_padding_is_correct() {
        assert_eq!(base64(b"Man"), "TWFu");
        assert_eq!(base64(b"Ma"), "TWE=");
        assert_eq!(base64(b"M"), "TQ==");
        let notepad = PathBuf::from(std::env::var_os("SystemRoot").unwrap())
            .join("System32")
            .join("notepad.exe");
        if notepad.is_file() {
            let icon =
                icon_data_uri(&notepad).expect("Windows executable icon should be extractable");
            assert!(icon.starts_with("data:image/png;base64,iVBORw0KGgo"));
        }
    }

    #[test]
    fn profiles_keep_legacy_and_reject_new_schema() {
        let dir = std::env::temp_dir().join(format!(
            "next-gpu-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&dir).unwrap();
        let legacy = dir.join("old.json");
        let path = dir.join("profiles.json");
        let exe = std::env::current_exe().unwrap();
        let seed=json!({"SchemaVersion":1,"Profiles":[{"Name":"old","ExePath":exe,"LastAppliedAdapterId":"A","SelectedAdapterId":"A","Status":2,"extra":42}]}).to_string();
        fs::write(&legacy, &seed).unwrap();
        let call =
            |r: &str, b: Value| handle(&path, Some(&legacy), r, b.to_string().as_bytes()).unwrap();
        assert_eq!(call("profiles", Value::Null).1["profiles"][0]["status"], 2);
        assert_eq!(
            call(
                "profiles/save",
                json!({"exePath":"relative.exe","name":"x"})
            )
            .0,
            400
        );
        assert_eq!(
            call(
                "profiles/save",
                json!({"exePath":exe,"name":"x".repeat(129)})
            )
            .0,
            400
        );
        assert!(!path.exists());
        let body = json!({"exePath":exe,"name":"Test","selectedAdapterId":"B"});
        assert_eq!(
            call("profiles/save", body.clone()).1["profile"]["status"],
            "Configured"
        );
        assert_eq!(call("profiles/save", body).0, 200);
        assert_eq!(
            call("running-profile-paths", Value::Null).1["paths"],
            json!([exe])
        );
        let data = load(&path, None).unwrap();
        assert_eq!(data["Profiles"].as_array().unwrap().len(), 1);
        assert_eq!(data["Profiles"][0]["extra"], 42);
        assert_eq!(
            update(&path, None, exe.to_str().unwrap(), "dup", "", true)
                .unwrap()
                .0,
            409
        );
        assert_eq!(fs::read_to_string(&legacy).unwrap(), seed);
        for bad in [
            "{",
            r#"{"SchemaVersion":2,"Profiles":[]}"#,
            r#"{"Profiles":[null]}"#,
        ] {
            fs::write(&path, bad).unwrap();
            assert!(update(&path, None, "x", "test", "", false).is_err());
            assert_eq!(fs::read_to_string(&path).unwrap(), bad);
        }
        fs::remove_dir_all(dir).unwrap();
    }
}

// Common dialog lives on the per-request thread. Never change the process CWD.
#[repr(C)]
struct OpenFile {
    size: u32,
    owner: isize,
    instance: isize,
    filter: *const u16,
    custom: *mut u16,
    custom_len: u32,
    filter_index: u32,
    file: *mut u16,
    file_cap: u32,
    file_title: *mut u16,
    title_cap: u32,
    dir: *const u16,
    title: *const u16,
    flags: u32,
    offset: u16,
    extension: u16,
    default_ext: *const u16,
    data: isize,
    hook: usize,
    template: *const u16,
    reserved: usize,
    reserved_word: u32,
    flags_ex: u32,
}
#[link(name = "comdlg32")]
extern "system" {
    fn GetOpenFileNameW(info: *mut OpenFile) -> i32;
    fn CommDlgExtendedError() -> u32;
}
#[link(name = "user32")]
extern "system" {
    fn GetForegroundWindow() -> isize;
}
static DIALOG: Mutex<()> = Mutex::new(());
pub(super) fn picker() -> Reply {
    let Ok(_lock) = DIALOG.try_lock() else {
        return err(409, "An executable picker is already open.");
    };
    let mut buf = vec![0u16; 32768];
    let filter: Vec<_> = "Executable files (*.exe)\0*.exe\0\0"
        .encode_utf16()
        .collect();
    let title: Vec<_> = "Select game executable\0".encode_utf16().collect();
    // All optional pointers and reserved fields must be null or zero.
    let mut info: OpenFile = unsafe { std::mem::zeroed() };
    info.size = std::mem::size_of::<OpenFile>() as u32;
    info.owner = unsafe { GetForegroundWindow() };
    info.filter = filter.as_ptr();
    info.filter_index = 1;
    info.file = buf.as_mut_ptr();
    info.file_cap = buf.len() as u32;
    info.title = title.as_ptr();
    // EXPLORER | FILEMUSTEXIST | PATHMUSTEXIST | NOCHANGEDIR | HIDEREADONLY
    info.flags = 0x80000 | 0x1000 | 0x800 | 8 | 4;
    if unsafe { GetOpenFileNameW(&mut info) } == 0 {
        let code = unsafe { CommDlgExtendedError() };
        return if code == 0 {
            (200, json!({"cancelled":true}))
        } else {
            err(500, &format!("Could not open executable picker: {code}"))
        };
    }
    let end = buf.iter().position(|&x| x == 0).unwrap_or(buf.len());
    let Ok(path) = String::from_utf16(&buf[..end]) else {
        return err(400, "The selected executable path is invalid.");
    };
    if !Path::new(&path).is_absolute()
        || !path.to_lowercase().ends_with(".exe")
        || !Path::new(&path).is_file()
    {
        return err(400, "The selected path must be an existing executable.");
    }
    let icon = icon_data_uri(Path::new(&path));
    (200, json!({"cancelled":false,"exePath":path,"iconDataUri":icon}))
}
#[test]
fn duplicate_picker_is_rejected_without_opening_ui() {
    let _guard = DIALOG.lock().unwrap();
    assert_eq!(picker().0, 409);
    #[cfg(target_pointer_width = "64")]
    assert_eq!(std::mem::size_of::<OpenFile>(), 152);
}
