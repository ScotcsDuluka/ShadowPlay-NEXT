use super::super::paths::reject_link;
use super::{gpu_profiles, Log};
use serde_json::{json, Value};
use std::{
    collections::HashSet,
    fs,
    fs::OpenOptions,
    io,
    os::windows::fs::OpenOptionsExt,
    path::Path,
    ptr,
    sync::Arc,
    time::{SystemTime, UNIX_EPOCH},
};

const GPU_PREFERENCE_KEY: &str = r"Software\Microsoft\DirectX\UserGpuPreferences";
const ERROR_NO_MORE_ITEMS: u32 = 259;
const ERROR_MORE_DATA: u32 = 234;
const ERROR_INSUFFICIENT_BUFFER: u32 = 122;
const ERROR_FILE_NOT_FOUND: u32 = 2;
const ERROR_INVALID_DATA: u32 = 13;
const REG_SZ: u32 = 1;
const MAX_REGISTRY_VALUE: u32 = 1024 * 1024;
const GPU_PREFERENCE_EVENT: &str = "/Duluka/v1/GpuPreferenceApplied";

#[repr(C)]
#[derive(Clone, Copy)]
struct Guid {
    data1: u32,
    data2: u16,
    data3: u16,
    data4: [u8; 8],
}

#[repr(C)]
struct DeviceInfoData {
    cb_size: u32,
    class_guid: Guid,
    dev_inst: u32,
    reserved: usize,
}

#[repr(C)]
struct DisplayDeviceW {
    cb: u32,
    device_name: [u16; 32],
    device_string: [u16; 128],
    state_flags: u32,
    device_id: [u16; 128],
    device_key: [u16; 128],
}

#[link(name = "setupapi")]
extern "system" {
    fn SetupDiGetClassDevsW(
        class: *const Guid,
        enumerator: *const u16,
        parent: isize,
        flags: u32,
    ) -> isize;
    fn SetupDiEnumDeviceInfo(set: isize, index: u32, data: *mut DeviceInfoData) -> i32;
    fn SetupDiGetDeviceRegistryPropertyW(
        set: isize,
        data: *mut DeviceInfoData,
        property: u32,
        reg_type: *mut u32,
        buffer: *mut u8,
        buffer_size: u32,
        required: *mut u32,
    ) -> i32;
    fn SetupDiDestroyDeviceInfoList(set: isize) -> i32;
}

#[link(name = "user32")]
extern "system" {
    fn EnumDisplayDevicesW(
        device: *const u16,
        index: u32,
        display: *mut DisplayDeviceW,
        flags: u32,
    ) -> i32;
}

#[link(name = "advapi32")]
extern "system" {
    fn RegOpenKeyExW(
        root: isize,
        subkey: *const u16,
        options: u32,
        access: u32,
        key: *mut isize,
    ) -> u32;
    fn RegCreateKeyExW(
        root: isize,
        subkey: *const u16,
        reserved: u32,
        class: *mut u16,
        options: u32,
        access: u32,
        security: *mut isize,
        key: *mut isize,
        disposition: *mut u32,
    ) -> u32;
    fn RegEnumValueW(
        key: isize,
        index: u32,
        name: *mut u16,
        name_len: *mut u32,
        reserved: *mut u32,
        value_type: *mut u32,
        data: *mut u8,
        data_len: *mut u32,
    ) -> u32;
    fn RegQueryValueExW(
        key: isize,
        name: *const u16,
        reserved: *mut u32,
        value_type: *mut u32,
        data: *mut u8,
        data_len: *mut u32,
    ) -> u32;
    fn RegSetValueExW(
        key: isize,
        name: *const u16,
        reserved: u32,
        value_type: u32,
        data: *const u8,
        data_len: u32,
    ) -> u32;
    fn RegDeleteValueW(key: isize, name: *const u16) -> u32;
    fn RegCloseKey(key: isize) -> u32;
}

#[link(name = "kernel32")]
extern "system" {
    fn GetLastError() -> u32;
}

struct DeviceSet(isize);
impl Drop for DeviceSet {
    fn drop(&mut self) {
        unsafe {
            SetupDiDestroyDeviceInfoList(self.0);
        }
    }
}

struct RegistryKey(isize);
impl Drop for RegistryKey {
    fn drop(&mut self) {
        unsafe {
            RegCloseKey(self.0);
        }
    }
}

#[derive(Debug)]
struct Adapter {
    name: String,
    adapter_id: String,
    pci_location: String,
    is_primary: bool,
}

#[derive(Debug)]
struct Preference {
    name: String,
    value: String,
}

#[derive(Debug)]
struct RawRegistryValue {
    kind: u32,
    data: Vec<u8>,
}

type Publisher = Arc<dyn Fn(Value) -> io::Result<()> + Send + Sync>;

pub(super) fn state() -> (u16, Value) {
    match load_state() {
        Ok(state) => (200, state),
        Err(error) => (
            500,
            json!({"error":format!("Could not load GPU manager state: {error}")}),
        ),
    }
}

pub(super) fn handle(
    method: &str,
    path: &str,
    body: &[u8],
    publish: &Publisher,
    log: &Log,
) -> Option<(u16, Value)> {
    let response = match (method, path) {
        ("POST", "/v1/gpu/preference/apply") => apply_preference(body, publish, log),
        ("POST", "/v1/gpu/preference/remove") => remove_preference(body, publish, log),
        ("POST", "/v1/gpu/backups/restore") => restore_backup(body),
        ("POST", "/v1/gpu/profiles/remove") => remove_profile(body, publish, log),
        ("POST", "/v1/gpu/runtime/check") => runtime_check(body, publish, log),
        _ => return None,
    };
    Some(response)
}

fn apply_preference(body: &[u8], publish: &Publisher, log: &Log) -> (u16, Value) {
    let Ok(root) = serde_json::from_slice::<Value>(body) else {
        return (400, json!({"error":"Invalid JSON object."}));
    };
    if !root.is_object() {
        return (400, json!({"error":"Invalid JSON object."}));
    }
    let exe_path = string_field(&root, "exePath");
    let requested_adapter = string_field(&root, "selectedAdapterId");
    if exe_path.is_empty()
        || exe_path.chars().count() > 512
        || exe_path.contains('\0')
        || requested_adapter.is_empty()
        || requested_adapter.chars().count() > 128
    {
        return (
            400,
            json!({"error":"exePath and selectedAdapterId are required and must be within their size limits."}),
        );
    }
    let adapters = match discover_adapters() {
        Ok(adapters) => adapters,
        Err(error) => {
            return (
                500,
                json!({"error":format!("Could not inspect GPU adapters: {error}")}),
            )
        }
    };
    let Some(adapter) = adapters
        .iter()
        .find(|adapter| adapter.adapter_id.eq_ignore_ascii_case(&requested_adapter))
    else {
        return (400, json!({"error":"Selected GPU was not found."}));
    };
    let profile_exists = match gpu_profiles::profile_exists(&exe_path) {
        Ok(exists) => exists,
        Err(error) => {
            return (
                500,
                json!({"error":format!("Could not load game profiles: {error}")}),
            )
        }
    };
    let existing = match registry_value(&exe_path) {
        Ok(value) => value,
        Err(error) => {
            return (
                500,
                json!({"error":format!("Could not read Windows GPU preference: {error}")}),
            )
        }
    };
    if !profile_exists && existing.is_none() {
        return (
            404,
            json!({"error":"Game profile or Windows Graphics app was not found."}),
        );
    }
    if existing.as_ref().is_some_and(|value| value.kind != REG_SZ) {
        return (
            409,
            json!({"error":"The target registry entry is not REG_SZ; nothing was changed."}),
        );
    }
    let old_value = match existing.as_ref().map(decode_registry_string).transpose() {
        Ok(value) => value,
        Err(error) => return (409, json!({"error":error.to_string()})),
    };
    let windows_id = to_windows_adapter_id(&adapter.adapter_id);
    let next_value = build_value_data(&windows_id, old_value.as_deref());
    let timestamp = timestamp_utc();
    let backup_dir = match gpu_profiles::backup_directory() {
        Ok(directory) => directory,
        Err(error) => {
            return (
                500,
                json!({"error":format!("Could not locate GPU preference backups: {error}")}),
            )
        }
    };
    if let Err(error) = save_backup(
        &backup_dir,
        &exe_path,
        old_value.as_deref(),
        "apply GPU preference",
    ) {
        return (
            500,
            json!({"error":format!("Could not back up the existing GPU preference: {error}")}),
        );
    }
    if let Err(error) = set_registry_string(&exe_path, &next_value) {
        return (
            500,
            json!({"error":format!("Could not write Windows GPU preference: {error}")}),
        );
    }
    let verified = match registry_value(&exe_path).and_then(|value| {
        value
            .filter(|value| value.kind == REG_SZ)
            .map(|value| decode_registry_string(&value))
            .transpose()
    }) {
        Ok(value) => value,
        Err(error) => {
            return (
                500,
                json!({"error":format!("Could not verify Windows GPU preference: {error}")}),
            )
        }
    };
    if verified.as_deref() != Some(next_value.as_str()) {
        return (
            409,
            json!({"error":"Registry write did not verify after read-back."}),
        );
    }
    let status_message =
        format!("Preference applied to '{exe_path}' and verified by reading the value back.");
    if let Err(error) = gpu_profiles::update_profile_preference(
        &exe_path,
        Some(&windows_id),
        Some(&timestamp),
        2,
        &status_message,
    ) {
        return (
            500,
            json!({"error":format!("Preference was applied and verified, but profile status could not be saved: {error}")}),
        );
    }
    let profile = match gpu_profiles::profile_view(&exe_path) {
        Ok(profile) => profile.unwrap_or(Value::Null),
        Err(error) => {
            return (
                500,
                json!({"error":format!("Preference was applied and verified, but profile response could not be loaded: {error}")}),
            )
        }
    };
    let published = publish_preference(
        publish,
        log,
        &exe_path,
        &profile_display_name(&exe_path),
        &windows_id,
        &adapter.name,
        false,
        &timestamp,
    );
    (
        200,
        json!({
            "applied":true,
            "message":status_message,
            "preferenceEventPublished":published,
            "profile":profile
        }),
    )
}

fn remove_preference(body: &[u8], publish: &Publisher, log: &Log) -> (u16, Value) {
    let Ok(root) = serde_json::from_slice::<Value>(body) else {
        return (400, json!({"error":"Invalid JSON object."}));
    };
    let exe_path = string_field(&root, "exePath");
    if !root.is_object()
        || exe_path.is_empty()
        || exe_path.chars().count() > 512
        || exe_path.contains('\0')
    {
        return (400, json!({"error":"exePath is required."}));
    }
    let result = (|| -> io::Result<(bool, String)> {
        let existing = registry_value(&exe_path)?;
        let Some(existing) = existing else {
            return Ok((false, timestamp_utc()));
        };
        if existing.kind != REG_SZ {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "The target registry entry is not REG_SZ; nothing was changed.",
            ));
        }
        let previous = decode_registry_string(&existing)?;
        let backup_dir = gpu_profiles::backup_directory()?;
        save_backup(
            &backup_dir,
            &exe_path,
            Some(&previous),
            "remove GPU preference entry",
        )?;
        delete_registry_value(&exe_path)?;
        if registry_value(&exe_path)?.is_some() {
            return Err(io::Error::new(
                io::ErrorKind::Other,
                "Registry entry remained after delete.",
            ));
        }
        let timestamp = timestamp_utc();
        gpu_profiles::update_profile_preference(
            &exe_path,
            None,
            None,
            1,
            "Windows GPU preference reset to system default.",
        )?;
        Ok((true, timestamp))
    })();
    match result {
        Ok((_, timestamp)) => {
            let display_name = profile_display_name(&exe_path);
            let published = publish_preference(
                publish,
                log,
                &exe_path,
                &display_name,
                "",
                "",
                true,
                &timestamp,
            );
            (
                200,
                json!({
                    "removed":true,
                    "message":"Windows GPU preference reset to system default.",
                    "preferenceEventPublished":published
                }),
            )
        }
        Err(error) if error.kind() == io::ErrorKind::InvalidData => {
            (409, json!({"error":error.to_string()}))
        }
        Err(error) => (
            500,
            json!({"error":format!("Could not remove Windows GPU preference: {error}")}),
        ),
    }
}

fn restore_backup(body: &[u8]) -> (u16, Value) {
    let Ok(root) = serde_json::from_slice::<Value>(body) else {
        return (400, json!({"error":"Invalid JSON object."}));
    };
    let value_name = string_field(&root, "valueName");
    let timestamp = string_field(&root, "timestampUtc");
    if !root.is_object() || value_name.is_empty() || timestamp.is_empty() {
        return (
            400,
            json!({"error":"valueName and timestampUtc are required."}),
        );
    }
    match restore_backup_value(&value_name, &timestamp) {
        Ok(Some(message)) => (200, json!({"restored":true,"message":message})),
        Ok(None) => (404, json!({"error":"Registry backup was not found."})),
        Err(error) if error.kind() == io::ErrorKind::InvalidData => {
            (400, json!({"error":error.to_string()}))
        }
        Err(error) => (
            500,
            json!({"error":format!("Could not restore registry backup: {error}")}),
        ),
    }
}

fn remove_profile(body: &[u8], publish: &Publisher, log: &Log) -> (u16, Value) {
    let Ok(root) = serde_json::from_slice::<Value>(body) else {
        return (400, json!({"error":"Invalid JSON object."}));
    };
    let exe_path = string_field(&root, "exePath");
    if !root.is_object()
        || exe_path.is_empty()
        || exe_path.chars().count() > 512
        || exe_path.contains('\0')
    {
        return (400, json!({"error":"exePath is required."}));
    }
    match (|| -> io::Result<bool> {
        if !gpu_profiles::profile_exists(&exe_path)? {
            return Ok(false);
        }
        let existing = registry_value(&exe_path)?;
        if let Some(value) = existing.as_ref() {
            if value.kind != REG_SZ {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "The target registry entry is not REG_SZ; profile was not removed.",
                ));
            }
            let previous = decode_registry_string(&value)?;
            let backup_dir = gpu_profiles::backup_directory()?;
            save_backup(
                &backup_dir,
                &exe_path,
                Some(&previous),
                "remove game profile",
            )?;
            delete_registry_value(&exe_path)?;
            if registry_value(&exe_path)?.is_some() {
                return Err(io::Error::new(
                    io::ErrorKind::Other,
                    "Registry entry remained after delete; profile was not removed.",
                ));
            }
        }
        if !gpu_profiles::remove_profile(&exe_path)? {
            return Ok(false);
        }
        Ok(existing.is_some())
    })() {
        Ok(false) => (404, json!({"error":"Game profile was not found."})),
        Ok(had_preference) => {
            let timestamp = timestamp_utc();
            let published = !had_preference
                || publish_preference(
                    publish,
                    log,
                    &exe_path,
                    &profile_display_name(&exe_path),
                    "",
                    "",
                    true,
                    &timestamp,
                );
            (
                200,
                json!({
                    "removed":true,
                    "windowsPreferenceRemoved":had_preference,
                    "message":if had_preference {
                        "Game profile and Windows GPU preference removed."
                    } else {
                        "Game profile removed."
                    },
                    "preferenceEventPublished":published
                }),
            )
        }
        Err(error) if error.kind() == io::ErrorKind::InvalidData => {
            (409, json!({"error":error.to_string()}))
        }
        Err(error) => (
            500,
            json!({"error":format!("Could not remove game profile: {error}")}),
        ),
    }
}

fn load_state() -> io::Result<Value> {
    let adapters = discover_adapters()?;
    let preferences = registry_preferences()?;
    let (profiles, backup_dir) = gpu_profiles::manager_data()?;
    let backups = backup_views(&backup_dir)?;
    let adapter_ids = adapters
        .iter()
        .map(|adapter| super::gpu_telemetry::AdapterIdentity {
            adapter_id: adapter.adapter_id.clone(),
            name: adapter.name.clone(),
            pci_location: adapter.pci_location.clone(),
        })
        .collect::<Vec<_>>();
    let telemetry = super::gpu_telemetry::inventory(&adapter_ids);
    Ok(build_state(
        &adapters,
        &preferences,
        profiles,
        backups,
        telemetry,
    ))
}

#[cfg(test)]
pub(super) fn telemetry_adapter_ids() -> io::Result<Vec<super::gpu_telemetry::AdapterIdentity>> {
    Ok(discover_adapters()?
        .into_iter()
        .map(|adapter| super::gpu_telemetry::AdapterIdentity {
            adapter_id: adapter.adapter_id,
            name: adapter.name,
            pci_location: adapter.pci_location,
        })
        .collect())
}

fn build_state(
    adapters: &[Adapter],
    preferences: &[Preference],
    profiles: Vec<Value>,
    backups: Vec<Value>,
    telemetry: super::gpu_telemetry::Inventory,
) -> Value {
    let adapter_rows: Vec<_> = adapters
        .iter()
        .map(|adapter| {
            let measured = telemetry
                .adapters
                .iter()
                .find(|row| row.adapter_id.eq_ignore_ascii_case(&adapter.adapter_id));
            json!({
                "name":adapter.name,
                "adapterId":adapter.adapter_id,
                "pciLocation":adapter.pci_location,
                "driverVersion":"",
                "status":"Present",
                "isSystemDefaultDisplayAdapter":adapter.is_primary,
                "dxgiLuid":measured.map(|row|row.luid.as_str()).unwrap_or(""),
                "utilizationPercent":measured.and_then(|row|row.utilization_percent),
                "memoryUsedMiB":null,
                "memoryTotalMiB":null
            })
        })
        .collect();
    let windows_apps: Vec<_> = preferences
        .iter()
        .map(|entry| {
            let windows_id = parse_specific_adapter(&entry.value);
            let selected = windows_id
                .as_deref()
                .and_then(|wanted| {
                    adapters.iter().find(|adapter| {
                        !adapter.adapter_id.is_empty()
                            && to_windows_adapter_id(&adapter.adapter_id)
                                .eq_ignore_ascii_case(wanted)
                    })
                })
                .map(|adapter| adapter.adapter_id.as_str())
                .unwrap_or("");
            let icon = gpu_profiles::icon_data_uri(Path::new(&entry.name));
            json!({
                "name":display_name(&entry.name),
                "exePath":entry.name,
                "selectedAdapterId":selected,
                "lastAppliedAdapterId":windows_id.unwrap_or_default(),
                "windowsPreference":entry.value,
                "registryValueKind":"String",
                "iconDataUri":icon,
                "source":"windows-graphics"
            })
        })
        .collect();
    json!({
        "profiles":profiles,
        "windowsApps":windows_apps,
        "adapters":adapter_rows,
        "telemetryAvailable":telemetry.available,
        "telemetryError":telemetry.error,
        "telemetrySource":"Windows GPU Engine performance counters (PDH)",
        "backups":backups
    })
}

fn runtime_check(body: &[u8], publish: &Publisher, log: &Log) -> (u16, Value) {
    let adapters = match discover_adapters() {
        Ok(adapters) => adapters
            .into_iter()
            .map(|adapter| super::gpu_telemetry::AdapterIdentity {
                adapter_id: adapter.adapter_id,
                name: adapter.name,
                pci_location: adapter.pci_location,
            })
            .collect::<Vec<_>>(),
        Err(error) => {
            return (
                500,
                json!({"error":format!("Could not inspect GPU adapters: {error}")}),
            );
        }
    };
    let (status, mut result) = super::gpu_telemetry::runtime_check(body, &adapters);
    if status != 200 {
        return (status, result);
    }
    let event_name = "/Duluka/v1/GpuRuntimeState";
    let published = match publish(json!({"events":[{"name":event_name,"data":result.clone()}]})) {
        Ok(()) => true,
        Err(error) => {
            log(format!(
                "[gpu-manager] runtime telemetry event delivery failed: {error}"
            ));
            false
        }
    };
    result["checked"] = json!(true);
    result["eventPublished"] = json!(published);
    (status, result)
}

fn discover_adapters() -> io::Result<Vec<Adapter>> {
    let class = Guid {
        data1: 0x4d36e968,
        data2: 0xe325,
        data3: 0x11ce,
        data4: [0xbf, 0xc1, 0x08, 0x00, 0x2b, 0xe1, 0x03, 0x18],
    };
    let set = unsafe { SetupDiGetClassDevsW(&class, ptr::null(), 0, 0x2) };
    if set == -1 {
        return Err(io::Error::last_os_error());
    }
    let set = DeviceSet(set);
    let primary_ids = primary_display_ids();
    let mut adapters = Vec::new();
    for index in 0..4096u32 {
        let mut info: DeviceInfoData = unsafe { std::mem::zeroed() };
        info.cb_size = std::mem::size_of::<DeviceInfoData>() as u32;
        if unsafe { SetupDiEnumDeviceInfo(set.0, index, &mut info) } == 0 {
            let error = unsafe { GetLastError() };
            if error == ERROR_NO_MORE_ITEMS {
                break;
            }
            return Err(io::Error::from_raw_os_error(error as i32));
        }
        let hardware_ids = device_property(set.0, &mut info, 1)?;
        let Some(hardware_id) = hardware_ids.and_then(|ids| first_multi_string(&ids)) else {
            continue;
        };
        let adapter_id = adapter_id(&hardware_id).unwrap_or_default();
        let name = device_property(set.0, &mut info, 12)?
            .and_then(|value| first_string(&value))
            .filter(|value| !value.trim().is_empty());
        let name = match name {
            Some(name) => name,
            None => device_property(set.0, &mut info, 0)?
                .and_then(|value| first_string(&value))
                .filter(|value| !value.trim().is_empty())
                .unwrap_or_else(|| "Display adapter".to_owned()),
        };
        let pci_location = device_property(set.0, &mut info, 13)?
            .and_then(|value| first_string(&value))
            .unwrap_or_default();
        let is_primary = !adapter_id.is_empty()
            && primary_ids.contains(&to_windows_adapter_id(&adapter_id).to_lowercase());
        adapters.push(Adapter {
            name,
            adapter_id,
            pci_location,
            is_primary,
        });
    }
    Ok(adapters)
}

fn device_property(
    set: isize,
    info: &mut DeviceInfoData,
    property: u32,
) -> io::Result<Option<Vec<u16>>> {
    let mut kind = 0u32;
    let mut required = 0u32;
    let first = unsafe {
        SetupDiGetDeviceRegistryPropertyW(
            set,
            info,
            property,
            &mut kind,
            ptr::null_mut(),
            0,
            &mut required,
        )
    };
    if first != 0 && required == 0 {
        return Ok(Some(Vec::new()));
    }
    let error = unsafe { GetLastError() };
    if error == ERROR_INVALID_DATA || error == ERROR_FILE_NOT_FOUND {
        return Ok(None);
    }
    if error != ERROR_INSUFFICIENT_BUFFER && error != ERROR_MORE_DATA {
        return Err(io::Error::from_raw_os_error(error as i32));
    }
    if required == 0 || required > 1024 * 1024 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Display device property size is invalid.",
        ));
    }
    let mut bytes = vec![0u8; required as usize];
    if unsafe {
        SetupDiGetDeviceRegistryPropertyW(
            set,
            info,
            property,
            &mut kind,
            bytes.as_mut_ptr(),
            bytes.len() as u32,
            &mut required,
        )
    } == 0
    {
        return Err(io::Error::last_os_error());
    }
    bytes.truncate(required as usize);
    if bytes.len() % 2 != 0 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Display device property has odd UTF-16 byte length.",
        ));
    }
    Ok(Some(
        bytes
            .chunks_exact(2)
            .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
            .collect(),
    ))
}

fn primary_display_ids() -> HashSet<String> {
    let mut ids = HashSet::new();
    for index in 0..256u32 {
        let mut display: DisplayDeviceW = unsafe { std::mem::zeroed() };
        display.cb = std::mem::size_of::<DisplayDeviceW>() as u32;
        if unsafe { EnumDisplayDevicesW(ptr::null(), index, &mut display, 0x1) } == 0 {
            break;
        }
        if display.state_flags & 0x4 == 0 {
            continue;
        }
        if let Some(device_id) = first_string(&display.device_id) {
            if let Some(id) = adapter_id(&device_id) {
                ids.insert(to_windows_adapter_id(&id).to_lowercase());
            }
        }
    }
    ids
}

fn adapter_id(device_id: &str) -> Option<String> {
    let parts: Vec<_> = device_id
        .split('&')
        .filter_map(|part| part.rsplit(['\\', '/']).next())
        .filter(|part| {
            ["VEN_", "DEV_", "SUBSYS_"]
                .iter()
                .any(|prefix| part.to_ascii_uppercase().starts_with(prefix))
        })
        .collect();
    let has_vendor = parts
        .iter()
        .any(|part| part.to_ascii_uppercase().starts_with("VEN_"));
    let has_device = parts
        .iter()
        .any(|part| part.to_ascii_uppercase().starts_with("DEV_"));
    (has_vendor && has_device).then(|| parts.join("&"))
}

fn to_windows_adapter_id(adapter_id: &str) -> String {
    adapter_id
        .split('&')
        .map(|part| {
            ["VEN_", "DEV_", "SUBSYS_"]
                .iter()
                .find_map(|prefix| {
                    part.strip_prefix(prefix).or_else(|| {
                        part.get(..prefix.len())
                            .filter(|head| head.eq_ignore_ascii_case(prefix))
                            .and_then(|_| part.get(prefix.len()..))
                    })
                })
                .unwrap_or(part)
        })
        .collect::<Vec<_>>()
        .join("&")
}

fn first_string(value: &[u16]) -> Option<String> {
    let end = value
        .iter()
        .position(|unit| *unit == 0)
        .unwrap_or(value.len());
    (end > 0).then(|| String::from_utf16_lossy(&value[..end]))
}

fn first_multi_string(value: &[u16]) -> Option<String> {
    first_string(value)
}

fn open_gpu_key(write: bool, create: bool) -> io::Result<Option<RegistryKey>> {
    let subkey: Vec<u16> = GPU_PREFERENCE_KEY.encode_utf16().chain(Some(0)).collect();
    let access = if write { 0x0001 | 0x0002 } else { 0x0001 };
    let mut handle = 0isize;
    let status = unsafe {
        if create {
            let mut disposition = 0u32;
            RegCreateKeyExW(
                0x80000001u32 as isize,
                subkey.as_ptr(),
                0,
                ptr::null_mut(),
                0,
                access,
                ptr::null_mut(),
                &mut handle,
                &mut disposition,
            )
        } else {
            RegOpenKeyExW(
                0x80000001u32 as isize,
                subkey.as_ptr(),
                0,
                access,
                &mut handle,
            )
        }
    };
    if status == ERROR_FILE_NOT_FOUND {
        return Ok(None);
    }
    if status != 0 {
        return Err(io::Error::from_raw_os_error(status as i32));
    }
    Ok(Some(RegistryKey(handle)))
}

fn registry_value(name: &str) -> io::Result<Option<RawRegistryValue>> {
    if name.contains('\0') {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Registry value name contains a NUL.",
        ));
    }
    let Some(key) = open_gpu_key(false, false)? else {
        return Ok(None);
    };
    let name: Vec<u16> = name.encode_utf16().chain(Some(0)).collect();
    let mut kind = 0u32;
    let mut size = 0u32;
    let status = unsafe {
        RegQueryValueExW(
            key.0,
            name.as_ptr(),
            ptr::null_mut(),
            &mut kind,
            ptr::null_mut(),
            &mut size,
        )
    };
    if status == ERROR_FILE_NOT_FOUND {
        return Ok(None);
    }
    if status != 0 && status != ERROR_MORE_DATA {
        return Err(io::Error::from_raw_os_error(status as i32));
    }
    if size > MAX_REGISTRY_VALUE {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "GPU preference value is too large.",
        ));
    }
    let mut data = vec![0u8; size as usize];
    let mut actual_size = size;
    let status = unsafe {
        RegQueryValueExW(
            key.0,
            name.as_ptr(),
            ptr::null_mut(),
            &mut kind,
            data.as_mut_ptr(),
            &mut actual_size,
        )
    };
    if status == ERROR_FILE_NOT_FOUND {
        return Ok(None);
    }
    if status != 0 {
        return Err(io::Error::from_raw_os_error(status as i32));
    }
    if actual_size > data.len() as u32 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "GPU preference changed size while being read.",
        ));
    }
    data.truncate(actual_size as usize);
    Ok(Some(RawRegistryValue { kind, data }))
}

fn decode_registry_string(value: &RawRegistryValue) -> io::Result<String> {
    if value.kind != REG_SZ || value.data.len() % 2 != 0 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "GPU preference is not a valid REG_SZ value.",
        ));
    }
    let units: Vec<u16> = value
        .data
        .chunks_exact(2)
        .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
        .collect();
    let end = units
        .iter()
        .position(|unit| *unit == 0)
        .unwrap_or(units.len());
    String::from_utf16(&units[..end])
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))
}

fn set_registry_string(name: &str, value: &str) -> io::Result<()> {
    if name.contains('\0') || value.contains('\0') {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Registry strings cannot contain NUL.",
        ));
    }
    let key = open_gpu_key(true, true)?.ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::NotFound,
            "GPU preference registry key could not be created.",
        )
    })?;
    let name: Vec<u16> = name.encode_utf16().chain(Some(0)).collect();
    let data: Vec<u16> = value.encode_utf16().chain(Some(0)).collect();
    let byte_len = data
        .len()
        .checked_mul(2)
        .filter(|len| *len <= MAX_REGISTRY_VALUE as usize)
        .ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                "GPU preference value is too large.",
            )
        })?;
    let status = unsafe {
        RegSetValueExW(
            key.0,
            name.as_ptr(),
            0,
            REG_SZ,
            data.as_ptr() as *const u8,
            byte_len as u32,
        )
    };
    if status != 0 {
        return Err(io::Error::from_raw_os_error(status as i32));
    }
    Ok(())
}

fn delete_registry_value(name: &str) -> io::Result<bool> {
    if name.contains('\0') {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Registry value name contains a NUL.",
        ));
    }
    let Some(key) = open_gpu_key(true, false)? else {
        return Ok(false);
    };
    let name: Vec<u16> = name.encode_utf16().chain(Some(0)).collect();
    let status = unsafe { RegDeleteValueW(key.0, name.as_ptr()) };
    if status == ERROR_FILE_NOT_FOUND {
        return Ok(false);
    }
    if status != 0 {
        return Err(io::Error::from_raw_os_error(status as i32));
    }
    Ok(true)
}

fn build_value_data(windows_adapter_id: &str, existing: Option<&str>) -> String {
    let parts: Vec<_> = existing
        .unwrap_or_default()
        .split(';')
        .filter(|part| !part.trim().is_empty())
        .collect();
    let had_gpu_preference = parts.iter().any(|part| {
        part.split_once('=')
            .is_some_and(|(key, _)| key.trim().eq_ignore_ascii_case("GpuPreference"))
    });
    let kept: Vec<_> = parts
        .iter()
        .filter(|part| {
            !part.split_once('=').is_some_and(|(key, _)| {
                key.trim().eq_ignore_ascii_case("SpecificAdapter")
                    || key.trim().eq_ignore_ascii_case("GpuPreference")
            })
        })
        .map(|part| part.trim())
        .filter(|part| !part.is_empty())
        .collect();
    let mut output = String::new();
    if !windows_adapter_id.is_empty() {
        output.push_str(&format!("SpecificAdapter={windows_adapter_id};"));
    }
    if !windows_adapter_id.is_empty() || had_gpu_preference {
        output.push_str("GpuPreference=1073741824;");
    }
    if !kept.is_empty() {
        output.push_str(&kept.join(";"));
        output.push(';');
    }
    output
}

fn publish_preference(
    publish: &Publisher,
    log: &Log,
    exe_path: &str,
    display_name: &str,
    adapter_id: &str,
    adapter_name: &str,
    is_system_default: bool,
    applied_utc: &str,
) -> bool {
    let event_id = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let payload = json!({
        "schemaVersion":1,
        "eventId":format!("{:x}-{:x}", std::process::id(), event_id),
        "exePath":exe_path,
        "displayName":display_name,
        "adapterId":adapter_id,
        "adapterName":adapter_name,
        "isSystemDefault":is_system_default,
        "appliedUtc":applied_utc
    });
    match publish(json!({"events":[{"name":GPU_PREFERENCE_EVENT,"data":payload}]})) {
        Ok(()) => true,
        Err(error) => {
            log(format!(
                "[gpu-manager] preference event delivery failed: {error}"
            ));
            false
        }
    }
}

fn profile_display_name(exe_path: &str) -> String {
    let leaf = exe_path.rsplit(['\\', '/']).next().unwrap_or(exe_path);
    leaf.rsplit_once('!')
        .map(|(_, name)| name)
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| {
            Path::new(leaf)
                .file_stem()
                .and_then(|name| name.to_str())
                .unwrap_or(leaf)
        })
        .to_owned()
}

fn string_field(value: &Value, name: &str) -> String {
    value
        .get(name)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .trim()
        .to_owned()
}

fn timestamp_utc() -> String {
    let duration = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    let days = (duration.as_secs() / 86_400) as i64;
    let seconds = duration.as_secs() % 86_400;
    let (year, month, day) = civil_from_days(days);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}.{:03}Z",
        seconds / 3600,
        (seconds / 60) % 60,
        seconds % 60,
        duration.subsec_millis()
    )
}

fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let day_of_era = z - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let mut year = year_of_era + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_prime = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_prime + 2) / 5 + 1;
    let month = month_prime + if month_prime < 10 { 3 } else { -9 };
    year += i64::from(month <= 2);
    (year, month as u32, day as u32)
}

fn save_backup(
    directory: &Path,
    value_name: &str,
    old_value: Option<&str>,
    reason: &str,
) -> io::Result<()> {
    reject_link(directory)?;
    fs::create_dir_all(directory)?;
    reject_link(directory)?;
    let duration = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    let filename = format!(
        "backup-{}-{}-{}.json",
        duration.as_millis(),
        std::process::id(),
        duration.as_nanos()
    );
    let path = directory.join(filename);
    reject_link(&path)?;
    let record = json!({
        "TimestampUtc":timestamp_utc(),
        "SubKeyPath":GPU_PREFERENCE_KEY,
        "ValueName":value_name,
        "Kind":REG_SZ,
        "PreviousValue":old_value.unwrap_or_default(),
        "ValueExisted":old_value.is_some(),
        "Reason":reason
    });
    let bytes = serde_json::to_vec_pretty(&record)?;
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .share_mode(0)
        .open(path)?;
    use std::io::Write;
    file.write_all(&bytes)?;
    file.sync_all()
}

fn restore_backup_value(value_name: &str, timestamp: &str) -> io::Result<Option<String>> {
    let directory = gpu_profiles::backup_directory()?;
    if !directory.exists() {
        return Ok(None);
    }
    reject_link(&directory)?;
    let mut matched = None;
    for entry in fs::read_dir(&directory)? {
        let entry = entry?;
        if !entry.file_type()?.is_file()
            || entry
                .path()
                .extension()
                .map_or(true, |ext| !ext.eq_ignore_ascii_case("json"))
        {
            continue;
        }
        let bytes = fs::read(entry.path())?;
        let Ok(record) = serde_json::from_slice::<Value>(&bytes) else {
            continue;
        };
        let name = case_field(&record, "ValueName")
            .as_str()
            .unwrap_or("")
            .to_owned();
        let stamp = case_field(&record, "TimestampUtc")
            .as_str()
            .unwrap_or("")
            .to_owned();
        if name.eq_ignore_ascii_case(value_name) && stamp == timestamp {
            matched = Some(record);
            break;
        }
    }
    let Some(record) = matched else {
        return Ok(None);
    };
    if case_field(&record, "SubKeyPath")
        .as_str()
        .unwrap_or("")
        .eq_ignore_ascii_case(GPU_PREFERENCE_KEY)
        == false
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Backup is not a GPU-preference registry backup.",
        ));
    }
    let existed = case_field(&record, "ValueExisted")
        .as_bool()
        .ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                "Backup has no valid ValueExisted flag.",
            )
        })?;
    let kind = case_field(&record, "Kind").as_u64().ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            "Backup has no valid registry value kind.",
        )
    })?;
    if existed && kind != REG_SZ as u64 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Only REG_SZ GPU preference backups can be restored by this build.",
        ));
    }
    let previous = case_field(&record, "PreviousValue")
        .as_str()
        .unwrap_or("")
        .to_owned();
    if existed {
        let current = registry_value(value_name)?;
        let current_string = current.as_ref().map(decode_registry_string).transpose()?;
        save_backup(
            &directory,
            value_name,
            current_string.as_deref(),
            "automatic backup before restoring a GPU preference",
        )?;
        set_registry_string(value_name, &previous)?;
        let verified = registry_value(value_name)?
            .filter(|value| value.kind == REG_SZ)
            .map(|value| decode_registry_string(&value))
            .transpose()?;
        if verified.as_deref() != Some(previous.as_str()) {
            return Err(io::Error::new(
                io::ErrorKind::Other,
                "Registry restore did not verify after read-back.",
            ));
        }
    } else {
        delete_registry_value(value_name)?;
        if registry_value(value_name)?.is_some() {
            return Err(io::Error::new(
                io::ErrorKind::Other,
                "Registry value remained after restore.",
            ));
        }
    }
    let current_adapter = if existed {
        parse_specific_adapter(&previous)
    } else {
        None
    };
    let status = if current_adapter.is_some() { 2 } else { 1 };
    let message = if existed {
        "Registry backup restored and verified."
    } else {
        "Value removed (it did not exist before the backed-up operation)."
    };
    let restored_at = timestamp_utc();
    if let Err(error) = gpu_profiles::update_profile_preference(
        value_name,
        current_adapter.as_deref(),
        current_adapter.as_ref().map(|_| restored_at.as_str()),
        status,
        message,
    ) {
        return Ok(Some(format!(
            "{message} Profile status could not be refreshed: {error}"
        )));
    }
    Ok(Some(message.to_owned()))
}

fn registry_preferences() -> io::Result<Vec<Preference>> {
    let Some(key) = open_gpu_key(false, false)? else {
        return Ok(Vec::new());
    };
    let mut entries = Vec::new();
    for index in 0..65_536u32 {
        let mut name = vec![0u16; 16_384];
        let mut name_len = name.len() as u32;
        let mut value_type = 0u32;
        let mut data_len = 0u32;
        let status = unsafe {
            RegEnumValueW(
                key.0,
                index,
                name.as_mut_ptr(),
                &mut name_len,
                ptr::null_mut(),
                &mut value_type,
                ptr::null_mut(),
                &mut data_len,
            )
        };
        if status == ERROR_NO_MORE_ITEMS {
            break;
        }
        if status != 0 && status != ERROR_MORE_DATA {
            return Err(io::Error::from_raw_os_error(status as i32));
        }
        if name_len as usize >= name.len() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "GPU preference value name is too long.",
            ));
        }
        if value_type != 1 {
            continue;
        }
        if data_len > 1024 * 1024 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "GPU preference value is too large.",
            ));
        }
        let mut data = vec![0u8; data_len as usize];
        name_len = name.len() as u32;
        let status = unsafe {
            RegEnumValueW(
                key.0,
                index,
                name.as_mut_ptr(),
                &mut name_len,
                ptr::null_mut(),
                &mut value_type,
                data.as_mut_ptr(),
                &mut data_len,
            )
        };
        if status != 0 {
            return Err(io::Error::from_raw_os_error(status as i32));
        }
        let name = String::from_utf16(&name[..name_len as usize])
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
        let value: Vec<u16> = data[..data_len as usize]
            .chunks_exact(2)
            .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
            .collect();
        let value = first_string(&value).unwrap_or_default();
        if !name.trim().is_empty() && !value.trim().is_empty() {
            entries.push(Preference { name, value });
        }
    }
    Ok(entries)
}

fn backup_views(path: &Path) -> io::Result<Vec<Value>> {
    if !path.exists() {
        return Ok(Vec::new());
    }
    let mut backups = Vec::new();
    for entry in fs::read_dir(path)? {
        let entry = entry?;
        if !entry.file_type()?.is_file()
            || entry
                .path()
                .extension()
                .map_or(true, |ext| !ext.eq_ignore_ascii_case("json"))
        {
            continue;
        }
        let bytes = fs::read(entry.path())?;
        let Ok(record) = serde_json::from_slice::<Value>(&bytes) else {
            continue;
        };
        backups.push(json!({
            "timestampUtc":case_field(&record, "TimestampUtc"),
            "valueName":case_field(&record, "ValueName"),
            "reason":case_field(&record, "Reason"),
            "valueExisted":case_field(&record, "ValueExisted")
        }));
    }
    backups.sort_by(|left, right| {
        right["timestampUtc"]
            .as_str()
            .unwrap_or_default()
            .cmp(left["timestampUtc"].as_str().unwrap_or_default())
    });
    Ok(backups)
}

fn case_field(value: &Value, name: &str) -> Value {
    value
        .as_object()
        .and_then(|object| {
            object
                .iter()
                .find(|(key, _)| key.eq_ignore_ascii_case(name))
                .map(|(_, value)| value.clone())
        })
        .unwrap_or(Value::Null)
}

fn parse_specific_adapter(value: &str) -> Option<String> {
    value
        .split(';')
        .filter_map(|part| part.split_once('='))
        .find(|(name, _)| name.trim().eq_ignore_ascii_case("SpecificAdapter"))
        .map(|(_, value)| value.trim().to_owned())
}

fn display_name(app_id: &str) -> String {
    let leaf = app_id.rsplit(['\\', '/']).next().unwrap_or(app_id);
    let name = leaf
        .rsplit_once('!')
        .map(|(_, packaged_name)| packaged_name)
        .filter(|packaged_name| !packaged_name.is_empty())
        .unwrap_or_else(|| {
            Path::new(leaf)
                .file_stem()
                .and_then(|stem| stem.to_str())
                .unwrap_or(leaf)
        });
    if name.len() >= 4 && name[name.len() - 4..].eq_ignore_ascii_case(".exe") {
        name[..name.len() - 4].to_owned()
    } else {
        name.to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        io::{BufRead, BufReader, Read, Write},
        net::{TcpListener, TcpStream},
        process::{Child, Command, Stdio},
        thread,
    };

    struct ProbeChild(Child);

    impl Drop for ProbeChild {
        fn drop(&mut self) {
            if self.0.try_wait().ok().flatten().is_none() {
                let _ = self.0.kill();
                let _ = self.0.wait();
            }
        }
    }

    fn start_gpu_probe(executable: &Path, luid: &str) -> (ProbeChild, u32) {
        let mut child = Command::new(executable)
            .arg(luid.replace("0x", ""))
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("start isolated D3D11 test process");
        let mut line = String::new();
        BufReader::new(child.stdout.take().expect("probe stdout"))
            .read_line(&mut line)
            .expect("read D3D11 probe identity");
        let pid = line
            .split_whitespace()
            .find_map(|part| part.strip_prefix("pid="))
            .and_then(|value| value.parse::<u32>().ok())
            .expect("D3D11 probe PID");
        assert!(
            line.contains("READY"),
            "probe did not report readiness: {line}"
        );
        (ProbeChild(child), pid)
    }

    fn send_event_to_test_listener(address: std::net::SocketAddr, event: Value) -> io::Result<()> {
        let body = serde_json::to_vec(&event)
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
        let mut stream = TcpStream::connect(address)?;
        write!(
            stream,
            "POST /Backend/v.1.0/ContainerEvents HTTP/1.1\r\n\
             Host: 127.0.0.1\r\nContent-Type: application/json\r\n\
             Content-Length: {}\r\nConnection: close\r\n\r\n",
            body.len()
        )?;
        stream.write_all(&body)?;
        let mut status = String::new();
        BufReader::new(stream).read_line(&mut status)?;
        if status.split_whitespace().nth(1) == Some("200") {
            Ok(())
        } else {
            Err(io::Error::new(
                io::ErrorKind::Other,
                format!("isolated event listener returned {status:?}"),
            ))
        }
    }

    fn receive_test_events(listener: TcpListener, count: usize) -> Vec<Value> {
        let mut events = Vec::with_capacity(count);
        for _ in 0..count {
            let (stream, _) = listener.accept().expect("accept isolated event");
            let mut reader = BufReader::new(stream);
            let mut content_length = 0usize;
            loop {
                let mut line = String::new();
                reader.read_line(&mut line).expect("read event headers");
                if line == "\r\n" || line.is_empty() {
                    break;
                }
                if let Some(value) = line
                    .strip_prefix("Content-Length:")
                    .or_else(|| line.strip_prefix("content-length:"))
                {
                    content_length = value.trim().parse().expect("event content length");
                }
            }
            let mut body = vec![0; content_length];
            reader.read_exact(&mut body).expect("read event body");
            events.push(serde_json::from_slice(&body).expect("valid event JSON"));
            let mut stream = reader.into_inner();
            stream
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{}")
                .expect("respond to isolated event");
        }
        events
    }

    #[test]
    fn windows_adapter_ids_preserve_vendor_device_and_subsystem_identity() {
        let pnp = "VEN_10DE&DEV_1B06&SUBSYS_85F11043";
        assert_eq!(to_windows_adapter_id(pnp), "10DE&1B06&85F11043");
        assert_eq!(
            adapter_id(r"PCI\VEN_10DE&DEV_1B06&SUBSYS_85F11043&REV_A1").as_deref(),
            Some(pnp)
        );
        assert_eq!(
            adapter_id(r"PCI\VEN_10DE&DEV_1B06").as_deref(),
            Some("VEN_10DE&DEV_1B06")
        );
        assert_eq!(adapter_id("ROOT\\BASICDISPLAY").as_deref(), None);
    }

    #[test]
    fn package_preference_names_and_backup_schema_are_read_without_mutation() {
        assert_eq!(display_name("Example.Package_123!Game"), "Game");
        assert_eq!(
            parse_specific_adapter("GpuPreference=2;SpecificAdapter=10DE&1B06;").as_deref(),
            Some("10DE&1B06")
        );
        let dir = std::env::temp_dir().join(format!(
            "gpu-backups-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join("backup.json");
        fs::write(&file, r#"{"TimestampUtc":"2026-12-21T12:00:00Z","ValueName":"C:\\Game.exe","Reason":"test","ValueExisted":true}"#).unwrap();
        let rows = backup_views(&dir).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0]["valueName"], "C:\\Game.exe");
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn manager_state_reports_realistic_inventory_and_explicit_telemetry_gap() {
        let state = build_state(
            &[Adapter {
                name: "Adapter".to_owned(),
                adapter_id: "VEN_10DE&DEV_1B06&SUBSYS_85F11043".to_owned(),
                pci_location: "PCI bus 1, device 0, function 0".to_owned(),
                is_primary: true,
            }],
            &[Preference {
                name: r"C:\Games\Sample.exe".to_owned(),
                value: "SpecificAdapter=10DE&1B06&85F11043;GpuPreference=1073741824;".to_owned(),
            }],
            Vec::new(),
            Vec::new(),
            super::super::gpu_telemetry::Inventory {
                available: false,
                error: Some("PDH test unavailable".to_owned()),
                adapters: Vec::new(),
            },
        );
        assert_eq!(
            state["adapters"][0]["adapterId"],
            "VEN_10DE&DEV_1B06&SUBSYS_85F11043"
        );
        assert_eq!(state["adapters"][0]["isSystemDefaultDisplayAdapter"], true);
        assert_eq!(
            state["windowsApps"][0]["selectedAdapterId"],
            "VEN_10DE&DEV_1B06&SUBSYS_85F11043"
        );
        assert_eq!(state["telemetryAvailable"], false);
        assert_eq!(state["telemetryError"], "PDH test unavailable");
        assert_eq!(state["adapters"][0]["utilizationPercent"], Value::Null);
    }

    #[test]
    fn preference_updates_preserve_unrelated_tokens_and_remove_stale_gpu_tokens() {
        assert_eq!(
            build_value_data(
                "10DE&1B06&85F11043",
                Some("GpuPreference=2;Other=keep;SpecificAdapter=old;")
            ),
            "SpecificAdapter=10DE&1B06&85F11043;GpuPreference=1073741824;Other=keep;"
        );
        assert_eq!(
            build_value_data("", Some("GpuPreference=2;Other=keep;")),
            "GpuPreference=1073741824;Other=keep;"
        );
    }

    #[test]
    fn preference_backup_is_unique_scoped_and_restorable_from_its_record() {
        let directory = std::env::temp_dir().join(format!(
            "gpu-manager-backups-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        save_backup(
            &directory,
            r"C:\Games\Sample.exe",
            Some("GpuPreference=2;Other=keep;"),
            "unit test",
        )
        .unwrap();
        let entries: Vec<_> = fs::read_dir(&directory).unwrap().collect();
        assert_eq!(entries.len(), 1);
        let record: Value =
            serde_json::from_slice(&fs::read(entries[0].as_ref().unwrap().path()).unwrap())
                .unwrap();
        assert_eq!(record["SubKeyPath"], GPU_PREFERENCE_KEY);
        assert_eq!(record["ValueName"], r"C:\Games\Sample.exe");
        assert_eq!(record["Kind"], REG_SZ);
        assert_eq!(record["ValueExisted"], true);
        assert_eq!(record["PreviousValue"], "GpuPreference=2;Other=keep;");
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn manager_actions_reject_invalid_contracts_without_claiming_runtime_evidence() {
        let publish: Publisher = Arc::new(|_| Ok(()));
        let log: Log = Arc::new(|_| {});
        assert_eq!(
            handle("POST", "/v1/gpu/preference/apply", b"[]", &publish, &log)
                .unwrap()
                .0,
            400
        );
        assert_eq!(
            handle(
                "POST",
                "/v1/gpu/backups/restore",
                br#"{"valueName":"x"}"#,
                &publish,
                &log
            )
            .unwrap()
            .0,
            400
        );
        let runtime = handle(
            "POST",
            "/v1/gpu/runtime/check",
            br#"{"exePath":"relative.exe"}"#,
            &publish,
            &log,
        )
        .unwrap();
        assert_eq!(runtime.0, 400);
        assert!(runtime.1["error"].as_str().unwrap().contains("absolute"));
    }

    #[test]
    fn runtime_route_publishes_a_truthful_unknown_for_a_nonrunning_target() {
        let events = Arc::new(std::sync::Mutex::new(Vec::new()));
        let captured = events.clone();
        let publish: Publisher = Arc::new(move |event| {
            captured.lock().unwrap().push(event);
            Ok(())
        });
        let log: Log = Arc::new(|_| {});
        let response = handle(
            "POST",
            "/v1/gpu/runtime/check",
            br#"{"exePath":"C:\\NoSuchGame\\NoSuchGame.exe"}"#,
            &publish,
            &log,
        )
        .unwrap();
        assert_eq!(response.0, 200);
        assert_eq!(response.1["state"], "Unknown");
        assert_eq!(response.1["eventPublished"], true);
        let events = events.lock().unwrap();
        assert_eq!(events[0]["events"][0]["name"], "/Duluka/v1/GpuRuntimeState");
        assert_eq!(events[0]["events"][0]["data"]["state"], "Unknown");
    }

    #[test]
    fn display_adapter_inventory_uses_read_only_setupapi_metadata() {
        let adapters = discover_adapters().unwrap();
        assert!(adapters.len() <= 4096);
        assert!(adapters.iter().all(|adapter| !adapter.name.is_empty()));
    }

    #[test]
    #[ignore = "requires two test-owned D3D11 probe executables; telemetry and events remain isolated"]
    fn live_d3d11_processes_are_attributed_to_their_pci_gpu_and_test_event_lane() {
        let target_path = std::env::var_os("SPN_GPU_3D_TEST_APP")
            .map(std::path::PathBuf::from)
            .expect("SPN_GPU_3D_TEST_APP");
        let decoy_path = std::env::var_os("SPN_GPU_3D_DECOY_APP")
            .map(std::path::PathBuf::from)
            .expect("SPN_GPU_3D_DECOY_APP");
        assert_ne!(
            target_path.to_string_lossy().to_lowercase(),
            decoy_path.to_string_lossy().to_lowercase(),
            "target and decoy need distinct executable paths"
        );

        let adapters = telemetry_adapter_ids().expect("read-only adapter inventory");
        let telemetry = super::super::gpu_telemetry::inventory(&adapters);
        assert!(telemetry.available, "{:?}", telemetry.error);
        assert!(
            telemetry.adapters.len() >= 2,
            "two physical GPUs are required"
        );
        let target_adapter = telemetry
            .adapters
            .iter()
            .max_by(|left, right| {
                left.utilization_percent
                    .unwrap_or_default()
                    .total_cmp(&right.utilization_percent.unwrap_or_default())
            })
            .expect("measured physical GPU");
        let (target_child, target_pid) = start_gpu_probe(&target_path, &target_adapter.luid);
        let (decoy_child, decoy_pid) = start_gpu_probe(&decoy_path, &target_adapter.luid);
        assert_ne!(target_pid, decoy_pid);

        let listener = TcpListener::bind(("127.0.0.1", 0)).expect("bind isolated event listener");
        let address = listener.local_addr().unwrap();
        let event_server = thread::spawn(move || receive_test_events(listener, 2));
        let publish: Publisher = Arc::new(move |event| send_event_to_test_listener(address, event));
        let log: Log = Arc::new(|message| eprintln!("{message}"));

        let target_body = serde_json::to_vec(&json!({
            "exePath":target_path.to_string_lossy().to_string()
        }))
        .expect("target request JSON");
        let (target_status, target_result) = runtime_check(&target_body, &publish, &log);
        assert_eq!(target_status, 200);
        assert_eq!(target_result["state"], "Verified", "{target_result}");
        assert_eq!(target_result["pid"], target_pid);
        assert!(target_result["engineTypes"]
            .as_array()
            .is_some_and(|engines| engines.iter().any(|engine| engine == "3d")));
        assert_eq!(
            target_result["adapters"][0]["adapterId"],
            target_adapter.adapter_id
        );
        assert_eq!(target_result["eventPublished"], true);

        let decoy_body = serde_json::to_vec(&json!({
            "exePath":decoy_path.to_string_lossy().to_string()
        }))
        .expect("decoy request JSON");
        let (decoy_status, decoy_result) = runtime_check(&decoy_body, &publish, &log);
        assert_eq!(decoy_status, 200);
        assert_eq!(decoy_result["state"], "Verified", "{decoy_result}");
        assert_eq!(decoy_result["pid"], decoy_pid);
        assert!(decoy_result["engineTypes"]
            .as_array()
            .is_some_and(|engines| engines.iter().any(|engine| engine == "3d")));
        assert_eq!(
            decoy_result["adapters"][0]["adapterId"],
            target_adapter.adapter_id
        );
        assert_eq!(decoy_result["eventPublished"], true);

        let received = event_server.join().expect("isolated event server");
        assert_eq!(received.len(), 2);
        for (event, expected_pid) in [(&received[0], target_pid), (&received[1], decoy_pid)] {
            assert_eq!(event["events"][0]["name"], "/Duluka/v1/GpuRuntimeState");
            assert_eq!(event["events"][0]["data"]["pid"], expected_pid);
            assert_eq!(
                event["events"][0]["data"]["adapters"][0]["adapterId"],
                target_adapter.adapter_id
            );
        }
        println!(
            "Verified real D3D11 PID/LUID attribution for {} and {} on [{}]; events were POSTed only to ephemeral loopback {address}.",
            target_pid, decoy_pid, target_adapter.adapter_id
        );
        drop(target_child);
        drop(decoy_child);
    }
}
