use super::*;
use std::time::Instant;
#[path = "../../../../../../../../Common/next_hotkey_policy.rs"]
mod policy;
pub(super) use policy::is_active;

const LEASE: Duration = Duration::from_secs(20);
const OK: i64 = 0;
const INVALID: i64 = -2147024809;
const IN_USE: i64 = -2146897916;

pub(super) struct CaptureLease {
    owner: String,
    pub(super) until: Instant,
    edit_sequences: std::collections::HashMap<String, u64>,
    reset_sequence: u64,
}

pub(super) fn expire(runtime: &mut RuntimeState) -> bool {
    if runtime
        .hotkey_capture
        .as_ref()
        .is_some_and(|v| v.until <= Instant::now())
    {
        return clear(runtime);
    }
    false
}
pub(super) fn clear(runtime: &mut RuntimeState) -> bool {
    if runtime.hotkey_capture.take().is_some() {
        runtime.hotkey_epoch = runtime.hotkey_epoch.wrapping_add(1);
        true
    } else {
        false
    }
}
pub(super) fn suspended(runtime: &RuntimeState) -> bool {
    runtime
        .hotkey_capture
        .as_ref()
        .is_some_and(|v| v.until > Instant::now())
}

pub(super) fn canonical(name: &str) -> Option<&'static str> {
    let mapped = match name {
        "OpenIGO" => "OpenShare",
        "DVRSave" => "RecordSave",
        "PMOCOverlay" => "FPS",
        "OpenFreestyle" => "ModsUI",
        "FreestyleToggle" => "ModsToggle",
        "FreeStyleToggleStyle1" => "ModsPreset1",
        "FreeStyleToggleStyle2" => "ModsPreset2",
        "FreeStyleToggleStyle3" => "ModsPreset3",
        "OpenAnsel" => "NvCameraUI",
        "CustomOverlayA" => "OverlayASwitch",
        "CustomOverlayB" => "OverlayBSwitch",
        "CustomOverlayC" => "OverlayCSwitch",
        _ => name,
    };
    HOTKEY_NAMES
        .iter()
        .copied()
        .find(|n| n.eq_ignore_ascii_case(mapped))
}
pub(super) fn event_name(action: &str) -> Option<&str> {
    if !is_active(action) {
        return None;
    }
    Some(match action {
        "RecordSave" => "DVRSave",
        "FPS" => "PMOCOverlay",
        "ModsUI" => "OpenFreestyle",
        "ModsToggle" => "FreestyleToggle",
        "ModsPreset1" => "FreeStyleToggleStyle1",
        "ModsPreset2" => "FreeStyleToggleStyle2",
        "ModsPreset3" => "FreeStyleToggleStyle3",
        "NvCameraUI" => "OpenAnsel",
        "OverlayASwitch" => "CustomOverlayA",
        "OverlayBSwitch" => "CustomOverlayB",
        "OverlayCSwitch" => "CustomOverlayC",
        // PTT requires native down AND up delivery; never produce a stuck down event.
        "PTT" | "InstantReplayToggle" | "OcToolUIToggle" | "OverlayFocus" => return None,
        _ => action,
    })
}

/// One main Win32 VK plus at least one normalized Ctrl/Alt/Shift/Win modifier.
/// [] and the vendor's [0] sentinel both encode unbound.
pub(super) fn normalize(value: &Value) -> Option<Vec<u64>> {
    let keys = value.as_array()?;
    if keys.is_empty() || (keys.len() == 1 && keys[0].as_u64() == Some(0)) {
        return Some(vec![]);
    }
    if keys.len() > 8 {
        return None;
    }
    let mut modifiers = 0u8;
    let mut ordered = Vec::new();
    let mut main = 0u64;
    for key in keys {
        let key = key.as_u64()?;
        match key {
            17 | 162 | 163 => {
                if modifiers & 1 == 0 {
                    ordered.push(17);
                }
                modifiers |= 1;
            }
            18 | 164 | 165 => {
                if modifiers & 2 == 0 {
                    ordered.push(18);
                }
                modifiers |= 2;
            }
            16 | 160 | 161 => {
                if modifiers & 4 == 0 {
                    ordered.push(16);
                }
                modifiers |= 4;
            }
            91 | 92 => {
                if modifiers & 8 == 0 {
                    ordered.push(91);
                }
                modifiers |= 8;
            }
            // VK values used by native keyboard input (not mouse buttons or undefined keys).
            8
            | 9
            | 13
            | 19
            | 20
            | 27
            | 32..=46
            | 48..=57
            | 65..=90
            | 93
            | 96..=135
            | 144
            | 145
            | 166..=183
            | 186..=192
            | 219..=223
            | 226
                if main == 0 =>
            {
                main = key
            }
            _ => return None,
        }
    }
    if modifiers == 0 || main == 0 {
        return None;
    }
    // Windows reserves F12 for debuggers. Avoid task switching, shell, sign-in,
    // shutdown, security and common system-global chords without probing them.
    if main == 123
        || (modifiers & 3 == 3 && main == 46)
        || (modifiers & 2 != 0 && matches!(main, 9 | 27 | 115))
        || (modifiers & 1 != 0 && main == 27)
        || (modifiers & 8 != 0 && matches!(main, 9 | 27 | 68 | 69 | 73 | 76 | 82 | 83 | 88))
    {
        return None;
    }
    ordered.push(main);
    Some(ordered)
}

fn normalize_new(value: &Value) -> Option<Vec<u64>> {
    let raw = value.as_array()?;
    let ordered = normalize(value)?;
    if ordered.is_empty() {
        return Some(ordered);
    }
    let modifier = |v: &Value| {
        v.as_u64()
            .is_some_and(|k| matches!(k, 16 | 17 | 18 | 91 | 92 | 160..=165))
    };
    if raw.len() < 2
        || modifier(raw.last()?)
        || !raw[..raw.len() - 1].iter().all(modifier)
        || ordered.len() > 3
    {
        return None;
    }
    Some(ordered)
}
fn same_physical_chord(a: &[u64], b: &[u64]) -> bool {
    let mut a = a.to_vec();
    let mut b = b.to_vec();
    a.sort_unstable();
    b.sort_unstable();
    a == b
}
pub(super) fn effective_keys(runtime: &RuntimeState, action: &str) -> Vec<u64> {
    let snapshot = runtime.store.snapshot();
    effective_keys_from_snapshot(&snapshot, action)
}
fn effective_keys_from_snapshot(snapshot: &Value, action: &str) -> Vec<u64> {
    let override_value = snapshot["values"]["hotkeys"].as_object().and_then(|m| {
        m.iter()
            .find(|(name, _)| canonical(name) == Some(action))
            .map(|(_, v)| v)
    });
    match override_value {
        Some(value) => normalize(value).unwrap_or_default(),
        None => HOTKEY_DEFAULTS
            .iter()
            .find(|(name, _)| *name == action)
            .and_then(|(_, v)| normalize(&json!(v)))
            .unwrap_or_default(),
    }
}

fn result(stream: &mut TcpStream, code: i64) -> io::Result<()> {
    send_json(stream, 200, json!({"_return_internal":code}))
}

pub(super) fn handle(
    stream: &mut TcpStream,
    request: &Request,
    state: &SharedState,
    method: &str,
) -> io::Result<()> {
    let mut rt = state
        .runtime
        .lock()
        .map_err(|_| io::Error::other("Overlay Backend state lock poisoned"))?;
    if !control_token_matches(&rt, request) {
        return send_json(stream, 403, json!({"error":"control_denied"}));
    }
    if expire(&mut rt) {
        state.changed.notify_all();
    }
    let p = match parse_json(&request.body) {
        Ok(p) => p,
        Err(_) => return send_json(stream, 400, json!({"error":"invalid_json"})),
    };
    match method {
        "GetHotkeyShortcut" => {
            let keys = p
                .get("hotkey")
                .and_then(Value::as_str)
                .and_then(canonical)
                .map(|a| effective_keys(&rt, a))
                .unwrap_or_default();
            send_json(stream, 200, json!({"keys":keys}))
        }
        "GetHotkeyShortcuts" => {
            let Some(names) = p.get("hotkeys").and_then(Value::as_array) else {
                return send_json(stream, 400, json!({"error":"invalid_hotkey_list"}));
            };
            if names.is_empty() || names.len() > 128 {
                return send_json(stream, 400, json!({"error":"invalid_hotkey_list"}));
            }
            let snapshot = rt.store.snapshot();
            let mut values = serde_json::Map::new();
            for value in names {
                let Some(name) = value.as_str().filter(|n| !n.is_empty() && n.len() <= 64 && n.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')) else {
                    return send_json(stream, 400, json!({"error":"invalid_hotkey_name"}));
                };
                let keys = canonical(name).map(|a| effective_keys_from_snapshot(&snapshot, a)).unwrap_or_default();
                values.insert(name.to_owned(), json!(keys));
            }
            send_json(stream, 200, json!({"shortcuts":values}))
        }
        "GetHotkeyMonitoring" => {
            let enabled = hotkeys_enabled(&rt).unwrap_or(false);
            send_json(stream, 200, json!({"enabled":enabled,"enable":enabled}))
        }
        "SetHotkeyMonitoring" => {
            let Some(enable) = p.get("enable").and_then(Value::as_bool) else {
                return result(stream, INVALID);
            };
            let owner = p.get("leaseId").and_then(Value::as_str).unwrap_or("legacy");
            if owner.is_empty()
                || owner.len() > 64
                || !owner
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
            {
                return result(stream, INVALID);
            }
            if let Some(seq) = p.get("leaseSeq").and_then(Value::as_u64) {
                // Ignore older monitor requests that arrived after a release or renewal.
                if rt
                    .hotkey_monitor_sequences
                    .get(owner)
                    .is_some_and(|(last, _)| *last >= seq)
                {
                    return result(stream, OK);
                }
                rt.hotkey_monitor_sequences
                    .retain(|_, (_, seen)| seen.elapsed() < Duration::from_secs(120));
                if !rt.hotkey_monitor_sequences.contains_key(owner)
                    && rt.hotkey_monitor_sequences.len() >= 128
                {
                    return send_json(
                        stream,
                        429,
                        json!({"error":"hotkey_capture_sessions_exhausted"}),
                    );
                }
                rt.hotkey_monitor_sequences
                    .insert(owner.to_owned(), (seq, Instant::now()));
            }
            if enable {
                if rt.hotkey_capture.as_ref().is_some_and(|v| v.owner != owner) {
                    return send_json(stream, 409, json!({"error":"hotkey_capture_owned"}));
                }
                if clear(&mut rt) {
                    state.changed.notify_all();
                }
            } else {
                if !rt.open_share {
                    return send_json(stream, 409, json!({"error":"overlay_not_open"}));
                }
                if rt.hotkey_capture.as_ref().is_some_and(|v| v.owner != owner) {
                    return send_json(stream, 409, json!({"error":"hotkey_capture_owned"}));
                }
                let was = rt.hotkey_capture.is_some();
                if let Some(lease) = rt.hotkey_capture.as_mut() {
                    lease.until = Instant::now() + LEASE;
                } else {
                    rt.hotkey_capture = Some(CaptureLease {
                        owner: owner.to_owned(),
                        until: Instant::now() + LEASE,
                        edit_sequences: std::collections::HashMap::new(),
                        reset_sequence: 0,
                    });
                }
                if !was {
                    rt.hotkey_epoch = rt.hotkey_epoch.wrapping_add(1);
                    state.changed.notify_all();
                }
            }
            result(stream, OK)
        }
        "SetHotkeyShortcut" => {
            if !suspended(&rt)
                || rt.hotkey_capture.as_ref().is_some_and(|lease| {
                    lease.owner != p.get("leaseId").and_then(Value::as_str).unwrap_or("legacy")
                })
            {
                return result(stream, INVALID);
            }
            let Some(action) = p.get("hotkey").and_then(Value::as_str).and_then(canonical) else {
                return result(stream, INVALID);
            };
            let Some(keys) = p.get("keys").and_then(normalize_new) else {
                return result(stream, INVALID);
            };
            // New edits allow one or two modifiers; existing legacy bindings still read/register.
            if keys.len() > 3 {
                return result(stream, INVALID);
            }
            if action == "OpenShare" && keys.is_empty() {
                return result(stream, INVALID);
            }
            // A dormant action is retained for editor/legacy compatibility, but
            // only active native rows can claim a physical chord.
            if !keys.is_empty()
                && is_active(action)
                && policy::ACTIVE_ACTIONS.iter().any(|name| {
                    *name != action && same_physical_chord(&effective_keys(&rt, name), &keys)
                })
            {
                return result(stream, IN_USE);
            }
            if let Some(seq) = p.get("editSeq").and_then(Value::as_u64) {
                let lease = rt.hotkey_capture.as_mut().unwrap();
                if seq <= lease.reset_sequence
                    || lease
                        .edit_sequences
                        .get(action)
                        .is_some_and(|last| *last >= seq)
                {
                    return result(stream, INVALID);
                }
                lease.edit_sequences.insert(action.to_owned(), seq);
            }
            let snap = rt.store.snapshot();
            let revision = snap["revision"].as_u64().unwrap_or(0);
            let mut overrides = snap["values"]["hotkeys"]
                .as_object()
                .cloned()
                .unwrap_or_default();
            overrides.retain(|name, _| canonical(name) != Some(action));
            overrides.insert(action.to_owned(), json!(keys));
            match rt.store.patch(revision, json!({"hotkeys":overrides})) {
                Ok(_) => {
                    state.changed.notify_all();
                    result(stream, OK)
                }
                Err(e) => send_store_error(stream, e),
            }
        }
        "ResetHotkeysToDefault" => {
            if !suspended(&rt)
                || rt.hotkey_capture.as_ref().is_some_and(|lease| {
                    lease.owner != p.get("leaseId").and_then(Value::as_str).unwrap_or("legacy")
                })
            {
                return result(stream, INVALID);
            }
            if let Some(seq) = p.get("editSeq").and_then(Value::as_u64) {
                let lease = rt.hotkey_capture.as_mut().unwrap();
                if seq <= lease.reset_sequence || lease.edit_sequences.values().any(|v| *v >= seq) {
                    return result(stream, INVALID);
                }
                lease.reset_sequence = seq;
                lease.edit_sequences.clear();
            }
            let rev = rt.store.snapshot()["revision"].as_u64().unwrap_or(0);
            match rt.store.patch(rev, json!({"hotkeys":{}})) {
                Ok(_) => {
                    state.changed.notify_all();
                    result(stream, OK)
                }
                Err(e) => send_store_error(stream, e),
            }
        }
        _ => send_json(stream, 501, json!({"error":"unsupported_hotkey_ipc"})),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sided_modifiers_normalize_and_unbound_sentinel() {
        assert_eq!(
            normalize(&json!([165, 90, 162, 160, 92, 17])),
            Some(vec![18, 17, 16, 91, 90])
        );
        assert_eq!(normalize(&json!([0])), Some(vec![]));
        assert_eq!(normalize(&json!([])), Some(vec![]));
    }
    #[test]
    fn invalid_and_reserved_rejected() {
        for keys in [
            json!([90]),
            json!([17]),
            json!([18, 90, 91, 88]),
            json!([17, 18, 46]),
            json!([18, 9]),
            json!([91, 76]),
            json!([18, 123]),
            json!([18, 1]),
        ] {
            assert!(normalize(&keys).is_none(), "{keys}");
        }
        assert_eq!(normalize(&json!([18, 90])), Some(vec![18, 90]));
    }
    #[test]
    fn exact_native_aliases() {
        assert_eq!(canonical("OpenIGO"), Some("OpenShare"));
        assert_eq!(canonical("DVRSave"), Some("RecordSave"));
        assert_eq!(canonical("PMOCOverlay"), Some("FPS"));
        assert_eq!(event_name("OpenShare"), Some("OpenShare"));
        assert_eq!(event_name("FPS"), Some("PMOCOverlay"));
        assert_eq!(event_name("PTT"), None);
    }
}

#[cfg(test)]
mod ordered_tests {
    use super::*;
    #[test]
    fn ordered_normalize_preserves_modifier_sequence_and_legacy_defaults() {
        assert_eq!(normalize(&json!([164, 160, 90])), Some(vec![18, 16, 90]));
        assert_eq!(normalize(&json!([161, 165, 90])), Some(vec![16, 18, 90]));
        assert_eq!(
            normalize(&json!([16, 18, 17, 90])),
            Some(vec![16, 18, 17, 90])
        );
        assert!(same_physical_chord(&[18, 16, 90], &[16, 18, 90]));
        assert!(!same_physical_chord(&[18, 16, 90], &[18, 17, 90]));
        assert!(normalize_new(&json!([90, 18])).is_none());
        assert!(normalize_new(&json!([17, 18, 16, 90])).is_none());
        assert_eq!(
            normalize_new(&json!([160, 164, 90])),
            Some(vec![16, 18, 90])
        );
    }
}
