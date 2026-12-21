use serde_json::{json, Value};
use std::time::{SystemTime, UNIX_EPOCH};

const STALE_MS: i128 = 2 * 60 * 1000;

pub(super) fn handle(method: &str, path: &str, body: &[u8]) -> Option<(u16, Value, Option<Value>)> {
    let event_name = match (method, path) {
        ("POST", "/v1/gpu/runtime") => "/Duluka/v1/GpuRuntimeState",
        ("POST", "/v1/gpu/preference") => "/Duluka/v1/GpuPreferenceApplied",
        ("POST", "/v1/gpu/inventory") => "/Duluka/v1/GpuAdapterInventory",
        _ => return None,
    };

    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis() as i128)
        .unwrap_or_default();
    let payload = match serde_json::from_slice::<Value>(body) {
        Ok(payload) => payload,
        Err(_) => return Some((400, json!({"error":"Invalid JSON body."}), None)),
    };
    if !valid_payload(event_name, &payload, now) {
        return Some((400, json!({"error":"Invalid GPU event payload."}), None));
    }

    let event_id = payload["eventId"].as_str().unwrap_or_default();
    let accepted = json!({
        "accepted": true,
        "eventName": event_name,
        "eventId": event_id
    });
    let events = json!({"events":[{"name":event_name,"data":payload}]});
    Some((200, accepted, Some(events)))
}

fn valid_payload(event_name: &str, payload: &Value, now_ms: i128) -> bool {
    if !payload.is_object()
        || payload["schemaVersion"].as_u64() != Some(1)
        || !bounded_string(&payload["eventId"], 1, 64)
    {
        return false;
    }
    match event_name {
        "/Duluka/v1/GpuRuntimeState" => valid_runtime(payload, now_ms),
        "/Duluka/v1/GpuPreferenceApplied" => valid_preference(payload, now_ms),
        "/Duluka/v1/GpuAdapterInventory" => valid_inventory(payload, now_ms),
        _ => false,
    }
}

fn valid_runtime(payload: &Value, now_ms: i128) -> bool {
    let Some(state) = payload["state"].as_str() else {
        return false;
    };
    if !matches!(
        state,
        "Unknown" | "Inactive" | "Verified" | "MultipleAdapters"
    ) || !bounded_string(&payload["exePath"], 1, 512)
        || !bounded_string(&payload["reason"], 0, 2048)
        || (state == "Unknown" && !bounded_string(&payload["reason"], 1, 2048))
        || !bounded_integer(&payload["pid"], 0, 4_194_304)
        || !bounded_integer(&payload["windowDurationMs"], 0, 600_000)
        || !fresh_timestamp(&payload["windowStartUtc"], now_ms)
    {
        return false;
    }
    let Some(engine_types) = payload["engineTypes"].as_array() else {
        return false;
    };
    let Some(adapters) = payload["adapters"].as_array() else {
        return false;
    };
    if engine_types.len() > 16
        || adapters.len() > 8
        || adapters
            .iter()
            .any(|adapter| !bounded_string(&adapter["adapterId"], 1, 128))
    {
        return false;
    }
    match state {
        "Verified" => adapters.len() == 1,
        "MultipleAdapters" => adapters.len() >= 2,
        "Unknown" | "Inactive" => adapters.is_empty(),
        _ => false,
    }
}

fn valid_preference(payload: &Value, now_ms: i128) -> bool {
    let Some(adapter_id) = payload["adapterId"].as_str() else {
        return false;
    };
    let Some(is_default) = payload["isSystemDefault"].as_bool() else {
        return false;
    };
    if !bounded_string(&payload["exePath"], 3, 512)
        || adapter_id.chars().count() > 128
        || (!is_default && adapter_id.is_empty())
        || !fresh_timestamp(&payload["appliedUtc"], now_ms)
    {
        return false;
    }
    for (field, max) in [("adapterName", 256), ("displayName", 128)] {
        if !payload[field].is_null() && !bounded_string(&payload[field], 0, max) {
            return false;
        }
    }
    if !payload["windowsGpuPolicy"].is_null() {
        let Some(policy) = payload["windowsGpuPolicy"].as_i64() else {
            return false;
        };
        if !matches!(policy, 0..=2) || !is_default || !adapter_id.is_empty() {
            return false;
        }
    }
    true
}

fn valid_inventory(payload: &Value, now_ms: i128) -> bool {
    if !fresh_timestamp(&payload["capturedUtc"], now_ms) {
        return false;
    }
    let Some(adapters) = payload["adapters"].as_array() else {
        return false;
    };
    if adapters.len() > 16 {
        return false;
    }
    adapters.iter().all(|adapter| {
        if !bounded_string(&adapter["name"], 1, 256)
            || !optional_string(&adapter["adapterId"], 128)
            || !optional_string(&adapter["pciBusId"], 32)
        {
            return false;
        }
        let Some(luids) = adapter["dxgiLuids"].as_array() else {
            return false;
        };
        if luids.len() > 8 || luids.iter().any(|luid| !bounded_string(luid, 1, 64)) {
            return false;
        }
        let utilization = adapter.get("utilizationPercent").unwrap_or(&Value::Null);
        let used = adapter.get("memoryUsedMiB").unwrap_or(&Value::Null);
        let total = adapter.get("memoryTotalMiB").unwrap_or(&Value::Null);
        valid_number(utilization, 100.0)
            && valid_number(used, 1_000_000.0)
            && valid_number(total, 1_000_000.0)
            && (used.is_null()
                || total.is_null()
                || used
                    .as_f64()
                    .zip(total.as_f64())
                    .is_some_and(|(used, total)| used <= total))
    })
}

fn bounded_string(value: &Value, min: usize, max: usize) -> bool {
    value.as_str().is_some_and(|text| {
        let length = text.chars().count();
        length >= min && length <= max
    })
}

fn optional_string(value: &Value, max: usize) -> bool {
    value.is_null() || bounded_string(value, 0, max)
}

fn bounded_integer(value: &Value, min: i64, max: i64) -> bool {
    value
        .as_i64()
        .is_some_and(|number| (min..=max).contains(&number))
}

fn valid_number(value: &Value, max: f64) -> bool {
    value.is_null()
        || value
            .as_f64()
            .is_some_and(|number| number.is_finite() && (0.0..=max).contains(&number))
}

fn fresh_timestamp(value: &Value, now_ms: i128) -> bool {
    value
        .as_str()
        .and_then(parse_timestamp_ms)
        .is_some_and(|timestamp| (now_ms - timestamp).abs() <= STALE_MS)
}

fn parse_timestamp_ms(value: &str) -> Option<i128> {
    let bytes = value.as_bytes();
    if bytes.len() < 20
        || bytes.get(4).copied() != Some(b'-')
        || bytes.get(7).copied() != Some(b'-')
        || !matches!(bytes.get(10).copied(), Some(b'T' | b't'))
        || bytes.get(13).copied() != Some(b':')
        || bytes.get(16).copied() != Some(b':')
    {
        return None;
    }
    let year = digits(bytes, 0, 4)? as i64;
    let month = digits(bytes, 5, 2)? as u32;
    let day = digits(bytes, 8, 2)? as u32;
    let hour = digits(bytes, 11, 2)? as u32;
    let minute = digits(bytes, 14, 2)? as u32;
    let second = digits(bytes, 17, 2)? as u32;
    if year == 0
        || !(1..=12).contains(&month)
        || day == 0
        || day > days_in_month(year, month)
        || hour > 23
        || minute > 59
        || second > 59
    {
        return None;
    }
    let mut index = 19;
    let mut millis = 0i128;
    if bytes.get(index).copied() == Some(b'.') {
        index += 1;
        let start = index;
        while bytes.get(index).is_some_and(u8::is_ascii_digit) {
            if index - start < 3 {
                millis = millis * 10 + (bytes[index] - b'0') as i128;
            }
            index += 1;
        }
        let precision = (index - start).min(3);
        if precision == 0 {
            return None;
        }
        for _ in precision..3 {
            millis *= 10;
        }
    }
    let offset_seconds = match bytes.get(index).copied() {
        Some(b'Z' | b'z') if index + 1 == bytes.len() => 0i128,
        Some(sign @ (b'+' | b'-'))
            if index + 6 == bytes.len() && bytes.get(index + 3).copied() == Some(b':') =>
        {
            let hours = digits(bytes, index + 1, 2)? as i128;
            let minutes = digits(bytes, index + 4, 2)? as i128;
            if hours > 23 || minutes > 59 {
                return None;
            }
            let offset = hours * 3600 + minutes * 60;
            if sign == b'+' {
                offset
            } else {
                -offset
            }
        }
        _ => return None,
    };
    let seconds = days_from_civil(year, month, day) as i128 * 86_400
        + hour as i128 * 3_600
        + minute as i128 * 60
        + second as i128
        - offset_seconds;
    Some(seconds * 1000 + millis)
}

fn digits(bytes: &[u8], start: usize, count: usize) -> Option<u32> {
    let slice = bytes.get(start..start + count)?;
    if slice.iter().all(u8::is_ascii_digit) {
        slice.iter().try_fold(0u32, |value, byte| {
            value.checked_mul(10)?.checked_add((byte - b'0') as u32)
        })
    } else {
        None
    }
}

fn days_in_month(year: i64, month: u32) -> u32 {
    match month {
        2 if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

fn days_from_civil(year: i64, month: u32, day: u32) -> i64 {
    let year = year - i64::from(month <= 2);
    let era = year.div_euclid(400);
    let year_of_era = year - era * 400;
    let month = month as i64 + if month > 2 { -3 } else { 9 };
    let day_of_year = (153 * month + 2) / 5 + day as i64 - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: &str = "2026-12-21T12:00:00.000Z";

    fn now_ms() -> i128 {
        parse_timestamp_ms(NOW).unwrap()
    }

    fn runtime(state: &str, adapters: Vec<Value>) -> Value {
        json!({
            "schemaVersion":1,"eventId":"event-1","exePath":"C:\\Games\\Test.exe",
            "displayName":"Test","pid":123,"state":state,"adapters":adapters,
            "engineTypes":["3d"],"windowStartUtc":NOW,"windowDurationMs":1000,"reason":""
        })
    }

    #[test]
    fn runtime_event_uses_fixed_name_and_preserves_contract_payload() {
        let adapter = json!({"adapterId":"10DE&1234","name":"GPU"});
        let payload = runtime("Verified", vec![adapter]);
        assert!(valid_payload(
            "/Duluka/v1/GpuRuntimeState",
            &payload,
            now_ms()
        ));
        assert_eq!(payload["windowStartUtc"], "2026-12-21T12:00:00.000Z");
        assert_eq!(
            parse_timestamp_ms("2026-12-21T14:00:00+02:00"),
            Some(now_ms())
        );
    }

    #[test]
    fn runtime_contract_rejects_stale_and_inconsistent_adapter_evidence() {
        let mut stale = runtime("Unknown", Vec::new());
        stale["windowStartUtc"] = json!("2026-12-21T11:57:59Z");
        stale["reason"] = json!("No usable engine samples");
        assert!(!valid_payload(
            "/Duluka/v1/GpuRuntimeState",
            &stale,
            now_ms()
        ));
        let two = runtime(
            "Verified",
            vec![json!({"adapterId":"A"}), json!({"adapterId":"B"})],
        );
        assert!(!valid_payload("/Duluka/v1/GpuRuntimeState", &two, now_ms()));
    }

    #[test]
    fn preference_and_inventory_contracts_validate_realistic_events() {
        let preference = json!({
            "schemaVersion":1,"eventId":"event-2","exePath":"C:\\Games\\Test.exe",
            "adapterId":"","isSystemDefault":true,"windowsGpuPolicy":2,"appliedUtc":NOW
        });
        assert!(valid_payload(
            "/Duluka/v1/GpuPreferenceApplied",
            &preference,
            now_ms()
        ));
        let inventory = json!({
            "schemaVersion":1,"eventId":"event-3","capturedUtc":NOW,
            "adapters":[{"name":"GPU","adapterId":"10DE&1234","pciBusId":"0000:01:00.0",
                "dxgiLuids":["0x00000000_0x00000001"],"utilizationPercent":42.0,
                "memoryUsedMiB":1024.0,"memoryTotalMiB":4096.0}]
        });
        assert!(valid_payload(
            "/Duluka/v1/GpuAdapterInventory",
            &inventory,
            now_ms()
        ));
        assert!(parse_timestamp_ms("2026-02-29T00:00:00Z").is_none());
    }
}
