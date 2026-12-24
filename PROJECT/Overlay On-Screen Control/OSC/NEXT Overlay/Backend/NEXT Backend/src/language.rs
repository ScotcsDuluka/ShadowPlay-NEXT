use super::{push_event, send_json, send_store_error, Request, SharedState};
use serde_json::{json, Value};
use std::{
    env, fs, io,
    net::TcpStream,
    path::{Path, PathBuf},
};

/// Genuine language options from the original WWW LanguagePreference list.
/// All 28 have both WWW and native Overlay resource dictionaries.
pub const SUPPORTED: &[&str] = &[
    "cs_CZ", "da_DK", "de_DE", "el_GR", "en_US", "en_GB", "es_ES", "es_MX", "fi_FI", "fr_FR",
    "hu_HU", "it_IT", "ja_JP", "ko_KR", "nl_NL", "nb_NO", "pl_PL", "pt_PT", "pt_BR", "ru_RU",
    "sk_SK", "sl_SI", "sv_SE", "th_TH", "tr_TR", "uk_UA", "zh_CN", "zh_TW",
];
pub fn canonical(locale: &str) -> Option<&'static str> {
    if locale.len() != 5 {
        return None;
    }
    let normalized = locale.replace('-', "_");
    SUPPORTED.iter().copied().find(|v| *v == normalized)
}
fn stored(document: &Value) -> Option<&'static str> {
    document["values"]["locale"].as_str().and_then(canonical)
}
fn revision(document: &Value) -> u64 {
    document["revision"].as_u64().unwrap_or(0)
}
fn public(document: &Value) -> Value {
    json!({"locale":stored(document),"revision":revision(document)})
}
pub(super) fn lane(path: &Path) -> Option<&'static str> {
    for part in path
        .ancestors()
        .filter_map(|p| p.file_name())
        .filter_map(|s| s.to_str())
    {
        if part.eq_ignore_ascii_case("Build-Product") || part.starts_with("Build-Product-") {
            return Some("ShadowPlay NEXT");
        }
        if part.ends_with("-TEST") {
            return Some("ShadowPlay NEXT TEST");
        }
        if part.eq_ignore_ascii_case("Build-DEV") || part.starts_with("Build-DEV-") {
            return Some("ShadowPlay NEXT DEV");
        }
    }
    None
}
fn legacy_file(
    base: Option<PathBuf>,
    folder: &str,
    name: &str,
    key: &[&str],
) -> Option<&'static str> {
    let base = base?;
    let path = base.join(folder).join(name);
    let meta = fs::metadata(&path).ok()?;
    if !meta.is_file() || meta.len() > 1024 * 1024 {
        return None;
    }
    let value: Value = serde_json::from_slice(&fs::read(path).ok()?).ok()?;
    let mut selected = &value;
    for k in key {
        selected = selected.get(*k)?;
    }
    canonical(selected.as_str()?)
}
fn legacy() -> Option<&'static str> {
    let exe = env::current_exe().ok()?;
    let folder = lane(&exe)?;
    let sandbox = env::var_os("SHADOWPLAY_NEXT_DATA")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute());
    let (shared, roaming) = if let Some(root) = sandbox {
        (Some(root.join("ProgramData")), Some(root.join("Roaming")))
    } else {
        (
            env::var_os("ProgramData").map(PathBuf::from),
            env::var_os("APPDATA").map(PathBuf::from),
        )
    };
    // Read only the previously selected locale. No migration or writes from reads.
    legacy_file(
        shared,
        folder,
        "Launcher.config.json",
        &["Language", "Locale"],
    )
    .or_else(|| legacy_file(roaming, folder, "launcher-language.json", &["language"]))
}
#[cfg(windows)]
fn system() -> Option<&'static str> {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetUserDefaultLocaleName(name: *mut u16, len: i32) -> i32;
    }
    let mut text = [0u16; 85];
    let len = unsafe { GetUserDefaultLocaleName(text.as_mut_ptr(), text.len() as i32) };
    if len <= 1 {
        return None;
    }
    let name = String::from_utf16(&text[..(len as usize - 1)]).ok()?;
    canonical(&name)
}
#[cfg(not(windows))]
fn system() -> Option<&'static str> {
    None
}
fn effective(document: &Value) -> &'static str {
    stored(document)
        .or_else(legacy)
        .or_else(system)
        .unwrap_or("en_US")
}
fn native(document: &Value) -> Value {
    json!({"languageCode":effective(document).replace('_',"-"),"revision":revision(document)})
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
        return send_json(stream, 403, json!({"error":"local_language_origin_denied"}));
    }
    let is_native = route == "/v1/language/native";
    let system_info = route == "/v1/language/system-info";
    if (request.method == "GET" && !system_info) || (system_info && request.method == "POST") {
        let document = state
            .runtime
            .lock()
            .map_err(|_| io::Error::other("Overlay state lock poisoned"))?
            .store
            .snapshot();
        let output = if system_info {
            let payload: Value = match serde_json::from_slice(&request.body) {
                Ok(v) => v,
                Err(_) => {
                    return send_json(stream, 400, json!({"error":"invalid_system_info_request"}))
                }
            };
            let Some(keys) = payload["keys"].as_array() else {
                return send_json(stream, 400, json!({"error":"invalid_system_info_request"}));
            };
            let mut data = serde_json::Map::new();
            for key in keys.iter().filter_map(Value::as_str) {
                match key {
                    "UserDefaultUILanguage" => {
                        data.insert(key.to_owned(), json!(effective(&document)));
                    }
                    "OSName" | "Platform" => {
                        data.insert(key.to_owned(), json!("Windows"));
                    }
                    _ => {}
                }
            }
            Value::Object(data)
        } else if is_native {
            native(&document)
        } else {
            public(&document)
        };
        return send_json(stream, 200, output);
    }
    if request.method != "POST" || system_info || request.body.len() > 256 {
        return send_json(stream, 400, json!({"error":"invalid_language_request"}));
    }
    let data: Value = match serde_json::from_slice(&request.body) {
        Ok(v) => v,
        Err(_) => return send_json(stream, 400, json!({"error":"invalid_language_request"})),
    };
    let Some(obj) = data.as_object() else {
        return send_json(stream, 400, json!({"error":"invalid_language_request"}));
    };
    let key = if is_native { "languageCode" } else { "locale" };
    if obj
        .keys()
        .any(|k| k != key && (!(!is_native && k == "ifAbsent")))
        || data.get("ifAbsent").is_some_and(|v| !v.is_boolean())
    {
        return send_json(stream, 400, json!({"error":"invalid_language_request"}));
    }
    let Some(locale) = obj.get(key).and_then(Value::as_str).and_then(canonical) else {
        return send_json(stream, 400, json!({"error":"unsupported_locale"}));
    };
    let if_absent = data["ifAbsent"].as_bool().unwrap_or(false);
    let mut runtime = state
        .runtime
        .lock()
        .map_err(|_| io::Error::other("Overlay state lock poisoned"))?;
    let current = runtime.store.snapshot();
    if stored(&current) == Some(locale) || if_absent && stored(&current).is_some() {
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
        .patch(revision(&current), json!({"locale":locale}))
    {
        Ok(v) => v,
        Err(e) => return send_store_error(stream, e),
    };
    let payload =
        json!({"languageCode":locale.replace('_',"-"),"revision":revision(&snapshot)}).to_string();
    push_event(
        &mut runtime,
        "GraphicsSetting",
        "UserPreferredLanguageChangeNotification",
        payload,
    )?;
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

/// Ordinary generic data writers may preserve the locale, but only the
/// dedicated validated route can change it and publish its native event.
pub fn generic_replace_allowed(current: &Value, values: &Value) -> bool {
    current["values"].get("locale") == values.get("locale")
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exactly_28_shared_native_catalogs() {
        assert_eq!(SUPPORTED.len(), 28);
        let overlay = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .parent()
            .unwrap();
        let project = overlay
            .parent()
            .unwrap()
            .parent()
            .unwrap()
            .parent()
            .unwrap();
        let www = project.join("Launcher.Cef/www/assets/i18n");
        let files = overlay.join("Frontend/osc/assets/i18n");
        for locale in SUPPORTED {
            assert_eq!(canonical(locale), Some(*locale));
            assert_eq!(canonical(&locale.replace('_', "-")), Some(*locale));
            assert!(files.join(format!("{locale}.json")).is_file(), "{locale}");
            assert!(www.join(format!("{locale}.json")).is_file(), "{locale}");
        }
        for invalid in [
            "ar_SA", "bg_BG", "hr_HR", "en_US/", "../../", "en-us", "xx_XX", "",
        ] {
            assert_eq!(canonical(invalid), None);
        }
    }
    #[test]
    fn lane_and_legacy_selection_is_read_only_and_limited() {
        assert_eq!(
            lane(Path::new("C:/Production/Build-DEV/NEXT Backend.exe")),
            Some("ShadowPlay NEXT DEV")
        );
        assert_eq!(
            lane(Path::new("C:/Production/Build-Product/NEXT Backend.exe")),
            Some("ShadowPlay NEXT")
        );
        assert_eq!(lane(Path::new("C:/Temp/NEXT Backend.exe")), None);
    }
}
