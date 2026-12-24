use super::{push_event, send_json, send_store_error, Request, RuntimeState, SharedState};
use serde_json::{json, Value};
use std::{env, fs, io, net::TcpStream, path::PathBuf, sync::Arc};
pub const KEY: &str = "userThemePreference";
pub fn canonical(value: &str) -> Option<&'static str> {
    match value {
        "dark" => Some("dark"),
        "light" => Some("light"),
        "system" => Some("system"),
        _ => None,
    }
}
fn stored(doc: &Value) -> Option<&'static str> {
    doc["values"]["theme"].as_str().and_then(canonical)
}
fn revision(doc: &Value) -> u64 {
    doc["revision"].as_u64().unwrap_or(0)
}
fn public(doc: &Value) -> Value {
    json!({"theme":stored(doc),"revision":revision(doc)})
}
fn legacy() -> Option<&'static str> {
    let exe = env::current_exe().ok()?;
    let folder = super::language::lane(&exe)?;
    let root = env::var_os("SHADOWPLAY_NEXT_DATA")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .map(|p| p.join("ProgramData"))
        .or_else(|| env::var_os("ProgramData").map(PathBuf::from))?;
    let config = root.join(folder).join("Launcher.config.json");
    let meta = fs::metadata(&config).ok()?;
    if !meta.is_file() || meta.len() > 1024 * 1024 {
        return None;
    }
    let data: Value = serde_json::from_slice(&fs::read(config).ok()?).ok()?;
    canonical(data["Launcher"]["Theme"].as_str()?)
}
fn pref(doc: &Value) -> &'static str {
    stored(doc).or_else(legacy).unwrap_or("dark")
}
fn effective(preference: &'static str, system: Option<&'static str>) -> Option<&'static str> {
    if preference == "system" {
        system
    } else {
        Some(preference)
    }
}
#[derive(Default)]
pub struct Session {
    seq: u64,
    last: Option<(&'static str, Option<&'static str>)>,
}
impl Session {
    fn refresh(
        &mut self,
        preference: &'static str,
        system: Option<&'static str>,
        revision: u64,
    ) -> (Value, bool) {
        let rendered = effective(preference, system);
        let next = (preference, rendered);
        let changed = self.last.is_some_and(|old| old != next);
        if self.last != Some(next) {
            self.seq = self.seq.saturating_add(1);
            self.last = Some(next);
        }
        (
            json!({"key":KEY,"value":preference,"effectiveTheme":rendered,"revision":revision,"themeSeq":self.seq}),
            changed,
        )
    }
}
fn native(runtime: &mut RuntimeState) -> (Value, bool) {
    let doc = runtime.store.snapshot();
    let preference = pref(&doc);
    runtime.theme.refresh(
        preference,
        if preference == "system" {
            windows::read()
        } else {
            None
        },
        revision(&doc),
    )
}
fn publish(runtime: &mut RuntimeState, payload: Value) -> io::Result<()> {
    push_event(runtime, "NvKVStorage", "Notification", payload.to_string())
}
fn authorized(request: &Request) -> bool {
    let host = request.header("host").unwrap_or("");
    if !matches!(
        host,
        "localhost" | "localhost:59015" | "127.0.0.1" | "127.0.0.1:59015"
    ) {
        return false;
    }
    if request
        .header("sec-fetch-site")
        .is_some_and(|s| matches!(s, "cross-site" | "same-site"))
    {
        return false;
    }
    if let Some(origin) = request.header("origin") {
        if origin != format!("http://{host}") {
            return false;
        }
    }
    true
}
pub fn handle(
    stream: &mut TcpStream,
    request: &Request,
    state: &SharedState,
    route: &str,
) -> io::Result<()> {
    if !authorized(request) {
        return send_json(stream, 403, json!({"error":"local_theme_origin_denied"}));
    }
    let is_native = route == "/v1/theme/native";
    if request.method == "GET" {
        let mut runtime = state
            .runtime
            .lock()
            .map_err(|_| io::Error::other("Overlay state lock poisoned"))?;
        if is_native {
            let (payload, changed) = native(&mut runtime);
            if changed {
                publish(&mut runtime, payload.clone())?;
                state.changed.notify_all();
            }
            return send_json(stream, 200, payload);
        }
        return send_json(stream, 200, public(&runtime.store.snapshot()));
    }
    if request.method != "POST" || request.body.len() > 256 {
        return send_json(stream, 400, json!({"error":"invalid_theme_request"}));
    }
    let data: Value = match serde_json::from_slice(&request.body) {
        Ok(v) => v,
        Err(_) => return send_json(stream, 400, json!({"error":"invalid_theme_request"})),
    };
    let Some(obj) = data.as_object() else {
        return send_json(stream, 400, json!({"error":"invalid_theme_request"}));
    };
    let key = if is_native { "value" } else { "theme" };
    if is_native {
        if data["key"].as_str() != Some(KEY) || obj.keys().any(|k| k != "key" && k != "value") {
            return send_json(stream, 400, json!({"error":"invalid_theme_request"}));
        }
    } else if obj.keys().any(|k| k != "theme" && k != "ifAbsent")
        || data.get("ifAbsent").is_some_and(|v| !v.is_boolean())
    {
        return send_json(stream, 400, json!({"error":"invalid_theme_request"}));
    }
    let Some(value) = data[key].as_str().and_then(canonical) else {
        return send_json(stream, 400, json!({"error":"unsupported_theme"}));
    };
    let if_absent = !is_native && data["ifAbsent"].as_bool().unwrap_or(false);
    let mut runtime = state
        .runtime
        .lock()
        .map_err(|_| io::Error::other("Overlay state lock poisoned"))?;
    let current = runtime.store.snapshot();
    if stored(&current) == Some(value) || if_absent && stored(&current).is_some() {
        return send_json(
            stream,
            200,
            if is_native {
                json!(true)
            } else {
                public(&current)
            },
        );
    }
    let snapshot = match runtime
        .store
        .patch(revision(&current), json!({"theme":value}))
    {
        Ok(v) => v,
        Err(e) => return send_store_error(stream, e),
    };
    let (payload, _) = native(&mut runtime);
    publish(&mut runtime, payload)?;
    state.changed.notify_all();
    send_json(
        stream,
        200,
        if is_native {
            json!(true)
        } else {
            public(&snapshot)
        },
    )
}
pub fn generic_replace_allowed(current: &Value, values: &Value) -> bool {
    current["values"].get("theme") == values.get("theme")
}
/// Native operating-system event subscription, not polling and never persists
/// a system effective color. Only explicit preference changes update DataOverlay.
pub fn watch(state: Arc<SharedState>) {
    windows::watch(move || {
        if let Ok(mut runtime) = state.runtime.lock() {
            if pref(&runtime.store.snapshot()) == "system" {
                let (payload, changed) = native(&mut runtime);
                if changed && publish(&mut runtime, payload).is_ok() {
                    state.changed.notify_all();
                }
            }
        }
    })
}

#[cfg(not(windows))]
mod windows {
    pub fn read() -> Option<&'static str> {
        None
    }
    pub fn watch(_: impl Fn() + Send + 'static) {}
}
#[cfg(windows)]
mod windows {
    use std::{ffi::c_void, ptr, thread};
    type Handle = *mut c_void;
    const HKEY_CURRENT_USER: Handle = 0x80000001u32 as i32 as isize as Handle;
    const KEY_NOTIFY: u32 = 0x0010;
    const REG_NOTIFY_CHANGE_LAST_SET: u32 = 0x4;
    const RRF_RT_REG_DWORD: u32 = 0x10;
    const INFINITE: u32 = 0xffffffff;
    #[link(name = "advapi32")]
    unsafe extern "system" {
        fn RegGetValueW(
            key: Handle,
            sub: *const u16,
            value: *const u16,
            flags: u32,
            kind: *mut u32,
            data: *mut c_void,
            size: *mut u32,
        ) -> i32;
        fn RegOpenKeyExW(
            key: Handle,
            sub: *const u16,
            options: u32,
            access: u32,
            result: *mut Handle,
        ) -> i32;
        fn RegNotifyChangeKeyValue(
            key: Handle,
            subtree: i32,
            filter: u32,
            event: Handle,
            asynchronous: i32,
        ) -> i32;
        fn RegCloseKey(key: Handle) -> i32;
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn CreateEventW(
            attributes: *mut c_void,
            manual: i32,
            initial: i32,
            name: *const u16,
        ) -> Handle;
        fn WaitForSingleObject(object: Handle, ms: u32) -> u32;
        fn CloseHandle(handle: Handle) -> i32;
    }
    fn key_path() -> Vec<u16> {
        "Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize\0"
            .encode_utf16()
            .collect()
    }
    pub fn read() -> Option<&'static str> {
        let path = key_path();
        let field: Vec<u16> = "AppsUseLightTheme\0".encode_utf16().collect();
        let mut size = 4u32;
        let mut value = 0u32;
        if unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                path.as_ptr(),
                field.as_ptr(),
                RRF_RT_REG_DWORD,
                ptr::null_mut(),
                &mut value as *mut u32 as *mut c_void,
                &mut size,
            )
        } != 0
            || size != 4
        {
            return None;
        }
        match value {
            0 => Some("dark"),
            1 => Some("light"),
            _ => None,
        }
    }
    pub fn watch(callback: impl Fn() + Send + 'static) {
        let _ = thread::Builder::new()
            .name("theme-system-watch".into())
            .spawn(move || {
                let path = key_path();
                let mut key = ptr::null_mut();
                if unsafe {
                    RegOpenKeyExW(HKEY_CURRENT_USER, path.as_ptr(), 0, KEY_NOTIFY, &mut key)
                } != 0
                {
                    return;
                }
                let event = unsafe { CreateEventW(ptr::null_mut(), 0, 0, ptr::null()) };
                if event.is_null() {
                    unsafe { RegCloseKey(key) };
                    return;
                }
                let rearm = || unsafe {
                    RegNotifyChangeKeyValue(key, 0, REG_NOTIFY_CHANGE_LAST_SET, event, 1) == 0
                };
                if rearm() {
                    loop {
                        if unsafe { WaitForSingleObject(event, INFINITE) } != 0 {
                            break;
                        }
                        if !rearm() {
                            break;
                        }
                        callback();
                    }
                }
                unsafe {
                    RegCloseKey(key);
                    CloseHandle(event);
                }
            });
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn system_live_changes_update_native_event_only_and_explicit_theme_ignores_os() {
        let mut s = Session::default();
        let (v, changed) = s.refresh("system", Some("dark"), 9);
        assert!(!changed);
        assert_eq!(v["value"], "system");
        assert_eq!(v["effectiveTheme"], "dark");
        let (v, changed) = s.refresh("system", Some("light"), 9);
        assert!(changed);
        assert_eq!(v["value"], "system");
        assert_eq!(v["effectiveTheme"], "light");
        assert_eq!(v["revision"], 9);
        assert_eq!(v["themeSeq"], 2);
        assert!(!s.refresh("system", Some("light"), 9).1);
        assert!(s.refresh("dark", Some("light"), 10).1);
        assert!(!s.refresh("dark", Some("dark"), 10).1);
        assert_eq!(effective("system", None), None);
    }
}
