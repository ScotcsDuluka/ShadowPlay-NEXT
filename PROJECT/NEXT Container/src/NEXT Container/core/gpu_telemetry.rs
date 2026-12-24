use serde_json::{json, Value};
use std::{
    collections::{BTreeSet, HashMap, HashSet},
    ffi::c_void,
    io,
    mem::size_of,
    path::Path,
    ptr, thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

const GPU_ENGINE_COUNTER: &str = r"\GPU Engine(*)\Utilization Percentage";
const PDH_MORE_DATA: i32 = 0x8000_07d2u32 as i32;
const PDH_VALID_DATA: u32 = 0;
const PDH_NEW_DATA: u32 = 1;
const DXGI_ERROR_NOT_FOUND: i32 = 0x887a_0002u32 as i32;
const DXGI_ADAPTER_FLAG_REMOTE: u32 = 1;
const DXGI_ADAPTER_FLAG_SOFTWARE: u32 = 2;
const SAMPLE_COUNT: usize = 3;
const SAMPLE_INTERVAL: Duration = Duration::from_millis(250);
const COUNTER_WARMUP: Duration = Duration::from_millis(200);
const ACTIVITY_THRESHOLD: f64 = 0.5;
const KMT_QUERY_ADAPTER_ADDRESS: u32 = 6;

#[derive(Clone, Debug)]
struct EngineSample {
    pid: u32,
    luid: String,
    engine_type: String,
    utilization: f64,
}

#[derive(Clone, Debug)]
struct DxgiAdapter {
    luid: String,
    vendor_id: u32,
    device_id: u32,
    subsystem_id: u32,
    pci_address: Option<PciAddress>,
}

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
struct PciAddress {
    bus: u32,
    device: u32,
    function: u32,
}

#[derive(Clone, Debug)]
struct ResolvedAdapter {
    adapter_id: String,
    name: String,
}

#[derive(Clone, Debug)]
pub(super) struct AdapterIdentity {
    pub adapter_id: String,
    pub name: String,
    pub pci_location: String,
}

#[derive(Clone, Debug)]
pub(super) struct AdapterTelemetry {
    pub adapter_id: String,
    pub luid: String,
    pub utilization_percent: Option<f64>,
}

#[derive(Clone, Debug)]
pub(super) struct Inventory {
    pub available: bool,
    pub error: Option<String>,
    pub adapters: Vec<AdapterTelemetry>,
}

#[repr(C)]
struct Guid {
    data1: u32,
    data2: u16,
    data3: u16,
    data4: [u8; 8],
}

#[repr(C)]
struct Luid {
    low_part: u32,
    high_part: i32,
}

#[repr(C)]
struct D3dkmtOpenAdapterFromLuid {
    adapter_luid: Luid,
    adapter_handle: u32,
}

#[repr(C)]
struct D3dkmtQueryAdapterInfo {
    adapter_handle: u32,
    query_type: u32,
    private_data: *mut c_void,
    private_data_size: u32,
}

#[repr(C)]
struct D3dkmtAdapterAddress {
    bus_number: u32,
    device_number: u32,
    function_number: u32,
}

#[repr(C)]
struct D3dkmtCloseAdapter {
    adapter_handle: u32,
}

#[repr(C)]
struct DxgiAdapterDesc1 {
    description: [u16; 128],
    vendor_id: u32,
    device_id: u32,
    subsystem_id: u32,
    revision: u32,
    dedicated_video_memory: usize,
    dedicated_system_memory: usize,
    shared_system_memory: usize,
    adapter_luid: Luid,
    flags: u32,
}

#[repr(C)]
union PdhCounterValueData {
    double_value: f64,
    large_value: i64,
    long_value: i32,
    ansi_string_value: *mut i8,
    wide_string_value: *mut u16,
}

#[repr(C)]
struct PdhCounterValue {
    status: u32,
    data: PdhCounterValueData,
}

#[repr(C)]
struct PdhCounterItem {
    name: *mut u16,
    value: PdhCounterValue,
}

#[repr(C)]
struct ProcessEntry32W {
    size: u32,
    usage: u32,
    process_id: u32,
    default_heap_id: usize,
    module_id: u32,
    thread_count: u32,
    parent_process_id: u32,
    base_priority: i32,
    flags: u32,
    exe_file: [u16; 260],
}

#[link(name = "pdh")]
extern "system" {
    fn PdhOpenQueryW(source: *const u16, user_data: usize, query: *mut isize) -> i32;
    fn PdhAddEnglishCounterW(
        query: isize,
        counter_path: *const u16,
        user_data: usize,
        counter: *mut isize,
    ) -> i32;
    fn PdhCollectQueryData(query: isize) -> i32;
    fn PdhGetFormattedCounterArrayW(
        counter: isize,
        format: u32,
        buffer_size: *mut u32,
        item_count: *mut u32,
        items: *mut PdhCounterItem,
    ) -> i32;
    fn PdhCloseQuery(query: isize) -> i32;
}

#[link(name = "dxgi")]
extern "system" {
    fn CreateDXGIFactory1(iid: *const Guid, factory: *mut *mut c_void) -> i32;
}

#[link(name = "gdi32")]
extern "system" {
    fn D3DKMTOpenAdapterFromLuid(adapter: *mut D3dkmtOpenAdapterFromLuid) -> i32;
    fn D3DKMTQueryAdapterInfo(query: *mut D3dkmtQueryAdapterInfo) -> i32;
    fn D3DKMTCloseAdapter(adapter: *const D3dkmtCloseAdapter) -> i32;
}

#[link(name = "kernel32")]
extern "system" {
    fn OpenProcess(access: u32, inherit: i32, process_id: u32) -> isize;
    fn QueryFullProcessImageNameW(
        process: isize,
        flags: u32,
        buffer: *mut u16,
        size: *mut u32,
    ) -> i32;
    fn CloseHandle(handle: isize) -> i32;
    fn CreateToolhelp32Snapshot(flags: u32, process_id: u32) -> isize;
    fn Process32FirstW(snapshot: isize, entry: *mut ProcessEntry32W) -> i32;
    fn Process32NextW(snapshot: isize, entry: *mut ProcessEntry32W) -> i32;
}

struct PdhQuery(isize);

impl Drop for PdhQuery {
    fn drop(&mut self) {
        unsafe {
            PdhCloseQuery(self.0);
        }
    }
}

struct ProcessHandle(isize);

impl Drop for ProcessHandle {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.0);
        }
    }
}

pub(super) fn inventory(adapters: &[AdapterIdentity]) -> Inventory {
    let adapter_map = match resolve_adapters(adapters) {
        Ok(map) if !map.is_empty() => map,
        Ok(_) => {
            return Inventory {
                available: false,
                error: Some(
                    "No physical DXGI adapters could be matched to the display inventory."
                        .to_owned(),
                ),
                adapters: Vec::new(),
            };
        }
        Err(error) => {
            return Inventory {
                available: false,
                error: Some(format!(
                    "Could not enumerate DXGI adapter identities: {error}"
                )),
                adapters: Vec::new(),
            };
        }
    };
    let samples = match sample_window() {
        Ok(samples) => samples,
        Err(error) => {
            return Inventory {
                available: false,
                error: Some(format!("GPU Engine counters unavailable: {error}")),
                adapters: Vec::new(),
            };
        }
    };
    let latest = samples.last().map(Vec::as_slice).unwrap_or_default();
    let mut by_process_and_luid: HashMap<(u32, String), f64> = HashMap::new();
    for sample in latest {
        *by_process_and_luid
            .entry((sample.pid, sample.luid.clone()))
            .or_default() += sample.utilization;
    }
    let mut by_adapter: HashMap<String, f64> = HashMap::new();
    for ((_, luid), utilization) in by_process_and_luid {
        if let Some(adapter) = adapter_map.get(&luid) {
            *by_adapter.entry(adapter.adapter_id.clone()).or_default() += utilization.min(100.0);
        }
    }
    let mut result_by_adapter: HashMap<String, AdapterTelemetry> = HashMap::new();
    for (luid, adapter) in &adapter_map {
        let utilization_percent = by_adapter
            .get(&adapter.adapter_id)
            .map(|value| value.min(100.0));
        let entry = result_by_adapter
            .entry(adapter.adapter_id.to_ascii_lowercase())
            .or_insert_with(|| AdapterTelemetry {
                adapter_id: adapter.adapter_id.clone(),
                luid: luid.clone(),
                utilization_percent,
            });
        if utilization_percent.unwrap_or_default() > entry.utilization_percent.unwrap_or_default() {
            entry.luid = luid.clone();
            entry.utilization_percent = utilization_percent;
        }
    }
    let mut result = result_by_adapter.into_values().collect::<Vec<_>>();
    result.sort_by(|left, right| left.adapter_id.cmp(&right.adapter_id));
    Inventory {
        available: true,
        error: None,
        adapters: result,
    }
}

pub(super) fn runtime_check(body: &[u8], adapters: &[AdapterIdentity]) -> (u16, Value) {
    let Ok(payload) = serde_json::from_slice::<Value>(body) else {
        return (400, json!({"error":"Invalid JSON object."}));
    };
    if !payload.is_object() {
        return (400, json!({"error":"Invalid JSON object."}));
    }
    let exe_path = payload
        .get("exePath")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .trim();
    if exe_path.is_empty()
        || exe_path.chars().count() > 512
        || exe_path.contains('\0')
        || !Path::new(exe_path).is_absolute()
        || !Path::new(exe_path)
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("exe"))
    {
        return (
            400,
            json!({"error":"exePath must be an absolute .exe path of at most 512 characters."}),
        );
    }
    let start_time = Instant::now();
    let start_utc = timestamp_utc();
    let adapter_map = match resolve_adapters(adapters) {
        Ok(map) => map,
        Err(error) => {
            return runtime_unknown(
                exe_path,
                &start_utc,
                start_time.elapsed(),
                &format!("Could not enumerate DXGI adapter identities: {error}"),
            );
        }
    };
    if adapter_map.is_empty() {
        return runtime_unknown(
            exe_path,
            &start_utc,
            start_time.elapsed(),
            "No physical DXGI adapters could be matched to the display inventory.",
        );
    }
    let target_pids = match matching_process_ids(exe_path) {
        Ok(pids) => pids,
        Err(error) => {
            return runtime_unknown(
                exe_path,
                &start_utc,
                start_time.elapsed(),
                &format!("Could not inspect target process identity: {error}"),
            );
        }
    };
    if target_pids.is_empty() {
        return runtime_unknown(
            exe_path,
            &start_utc,
            start_time.elapsed(),
            "No running process with this executable path was found; GPU use was not sampled.",
        );
    }
    let samples = match sample_window() {
        Ok(samples) => samples,
        Err(error) => {
            return runtime_unknown(
                exe_path,
                &start_utc,
                start_time.elapsed(),
                &format!("GPU Engine counters unavailable: {error}"),
            );
        }
    };
    let elapsed_ms = start_time.elapsed().as_millis().min(600_000) as u64;
    let result = classify_runtime(
        exe_path,
        &adapter_map,
        &target_pids,
        &samples,
        &start_utc,
        elapsed_ms,
    );
    (200, result)
}

fn runtime_unknown(
    exe_path: &str,
    start_utc: &str,
    elapsed: Duration,
    reason: &str,
) -> (u16, Value) {
    (
        200,
        runtime_payload(
            exe_path,
            "Unknown",
            reason,
            0,
            Vec::new(),
            Vec::new(),
            start_utc,
            elapsed.as_millis().min(600_000) as u64,
        ),
    )
}

fn classify_runtime(
    exe_path: &str,
    adapters: &HashMap<String, ResolvedAdapter>,
    candidate_pids: &HashSet<u32>,
    samples: &[Vec<EngineSample>],
    start_utc: &str,
    duration_ms: u64,
) -> Value {
    classify_runtime_with(
        samples,
        adapters,
        exe_path,
        candidate_pids,
        start_utc,
        duration_ms,
        process_path,
    )
}

fn classify_runtime_with(
    samples: &[Vec<EngineSample>],
    adapters: &HashMap<String, ResolvedAdapter>,
    exe_path: &str,
    candidate_pids: &HashSet<u32>,
    start_utc: &str,
    duration_ms: u64,
    mut resolve_process_path: impl FnMut(u32) -> Option<String>,
) -> Value {
    let normalized_target = normalize_path(exe_path);
    let mut samples_by_process: HashMap<u32, HashSet<usize>> = HashMap::new();
    let mut activities: HashMap<(u32, usize, String), (f64, bool)> = HashMap::new();
    let mut engine_types = BTreeSet::new();
    let mut target_pids = HashSet::new();

    for (sample_index, snapshot) in samples.iter().enumerate() {
        let mut path_cache = HashMap::<u32, Option<String>>::new();
        for sample in snapshot {
            if !candidate_pids.contains(&sample.pid) {
                continue;
            }
            let path = path_cache
                .entry(sample.pid)
                .or_insert_with(|| resolve_process_path(sample.pid))
                .as_deref();
            if !path.is_some_and(|path| normalize_path(path) == normalized_target) {
                continue;
            }
            target_pids.insert(sample.pid);
            samples_by_process
                .entry(sample.pid)
                .or_default()
                .insert(sample_index);
            if !sample.engine_type.is_empty() && engine_types.len() < 16 {
                engine_types.insert(sample.engine_type.clone());
            }
            let activity = activities
                .entry((sample.pid, sample_index, sample.luid.clone()))
                .or_default();
            activity.0 = (activity.0 + sample.utilization).min(100.0);
            activity.1 |= sample.engine_type.eq_ignore_ascii_case("3d")
                && sample.utilization >= ACTIVITY_THRESHOLD;
        }
    }

    let activity_peak = |pid: &u32| {
        activities
            .iter()
            .filter(|((process_id, _, _), _)| process_id == pid)
            .map(|(_, (utilization, _))| *utilization)
            .fold(0.0f64, f64::max)
    };
    let pid = target_pids
        .iter()
        .copied()
        .max_by(|left, right| activity_peak(left).total_cmp(&activity_peak(right)))
        .unwrap_or(0);
    let engines = engine_types.into_iter().collect::<Vec<_>>();
    if target_pids.is_empty() {
        return runtime_payload(
            exe_path,
            "Unknown",
            "No GPU Engine counter instance for this executable was observed during the sampling window.",
            0,
            Vec::new(),
            engines,
            start_utc,
            duration_ms,
        );
    }

    let incomplete = target_pids
        .iter()
        .any(|pid| samples_by_process.get(pid).map_or(0, HashSet::len) < samples.len());
    let mut rendering_adapters: HashMap<String, ResolvedAdapter> = HashMap::new();
    let mut unmapped_luid = false;
    let mut any_activity = false;
    let mut rendering_activity = false;
    let mut rendering_by_sample = HashMap::<usize, HashSet<String>>::new();
    for ((_process_id, sample_index, luid), (utilization, has_3d)) in &activities {
        any_activity |= *utilization >= ACTIVITY_THRESHOLD;
        if let Some(adapter) = adapters.get(luid) {
            if *has_3d {
                rendering_activity = true;
                rendering_adapters
                    .entry(adapter.adapter_id.to_ascii_lowercase())
                    .or_insert_with(|| adapter.clone());
                rendering_by_sample
                    .entry(*sample_index)
                    .or_default()
                    .insert(adapter.adapter_id.to_ascii_lowercase());
            }
        } else if *has_3d {
            unmapped_luid = true;
        }
    }

    if incomplete {
        return runtime_payload(
            exe_path,
            "Unknown",
            "The target process was not observed in every telemetry sample; evidence is incomplete.",
            pid,
            Vec::new(),
            engines,
            &start_utc,
            duration_ms,
        );
    }
    if unmapped_luid {
        return runtime_payload(
            exe_path,
            "Unknown",
            "3D activity was observed on a GPU LUID that could not be matched unambiguously to a discovered physical adapter.",
            pid,
            Vec::new(),
            engines,
            &start_utc,
            duration_ms,
        );
    }
    if !rendering_activity {
        let (state, reason) = if any_activity {
            (
                "Unknown",
                "Only auxiliary GPU engine activity was observed; rendering GPU use cannot be established.",
            )
        } else {
            (
                "Inactive",
                "The target process was observed in every sample with valid GPU Engine telemetry and no engine reached 0.5%; this is not proof it never uses a GPU.",
            )
        };
        return runtime_payload(
            exe_path,
            state,
            reason,
            pid,
            Vec::new(),
            engines,
            &start_utc,
            duration_ms,
        );
    }
    let simultaneous_adapters = rendering_by_sample
        .values()
        .map(HashSet::len)
        .max()
        .unwrap_or_default();
    if rendering_adapters.len() > 1 && simultaneous_adapters < 2 {
        return runtime_payload(
            exe_path,
            "Unknown",
            "3D activity was seen on multiple adapters at different samples; simultaneous adapter use could not be verified.",
            pid,
            Vec::new(),
            engines,
            &start_utc,
            duration_ms,
        );
    }
    if rendering_adapters.len() > 1 {
        let rows = rendering_adapters
            .values()
            .map(|adapter| json!({"adapterId":adapter.adapter_id,"name":adapter.name}))
            .collect::<Vec<_>>();
        return runtime_payload(
            exe_path,
            "MultipleAdapters",
            "3D rendering activity was attributed to multiple discovered physical adapters in the same sampling window.",
            pid,
            rows,
            engines,
            &start_utc,
            duration_ms,
        );
    }
    let Some(adapter) = rendering_adapters.values().next() else {
        return runtime_payload(
            exe_path,
            "Unknown",
            "GPU activity could not be attributed to a physical adapter.",
            pid,
            Vec::new(),
            engines,
            &start_utc,
            duration_ms,
        );
    };
    runtime_payload(
        exe_path,
        "Verified",
        &format!(
            "3D rendering activity was attributed to {} [{}].",
            adapter.name, adapter.adapter_id
        ),
        pid,
        vec![json!({"adapterId":adapter.adapter_id,"name":adapter.name})],
        engines,
        &start_utc,
        duration_ms,
    )
}

fn runtime_payload(
    exe_path: &str,
    state: &str,
    reason: &str,
    pid: u32,
    adapters: Vec<Value>,
    engine_types: Vec<String>,
    window_start_utc: &str,
    duration_ms: u64,
) -> Value {
    let event_id = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    json!({
        "schemaVersion":1,
        "eventId":format!("{:x}-{:x}", std::process::id(), event_id),
        "state":state,
        "exePath":exe_path,
        "reason":reason,
        "pid":pid.min(4_194_304),
        "windowDurationMs":duration_ms,
        "windowStartUtc":window_start_utc,
        "engineTypes":engine_types,
        "adapters":adapters
    })
}

fn sample_window() -> io::Result<Vec<Vec<EngineSample>>> {
    let mut query = 0isize;
    let status = unsafe { PdhOpenQueryW(ptr::null(), 0, &mut query) };
    if status != 0 {
        return Err(pdh_error("PdhOpenQueryW", status));
    }
    let query = PdhQuery(query);
    let counter_path = wide(GPU_ENGINE_COUNTER);
    let mut counter = 0isize;
    let status = unsafe { PdhAddEnglishCounterW(query.0, counter_path.as_ptr(), 0, &mut counter) };
    if status != 0 {
        return Err(pdh_error("PdhAddEnglishCounterW", status));
    }
    let status = unsafe { PdhCollectQueryData(query.0) };
    if status != 0 {
        return Err(pdh_error("PdhCollectQueryData(initial)", status));
    }
    thread::sleep(COUNTER_WARMUP);
    let mut result = Vec::with_capacity(SAMPLE_COUNT);
    for sample_index in 0..SAMPLE_COUNT {
        if sample_index > 0 {
            thread::sleep(SAMPLE_INTERVAL);
        }
        let status = unsafe { PdhCollectQueryData(query.0) };
        if status != 0 {
            return Err(pdh_error("PdhCollectQueryData", status));
        }
        result.push(read_counter_items(counter)?);
    }
    Ok(result)
}

fn read_counter_items(counter: isize) -> io::Result<Vec<EngineSample>> {
    let mut buffer_size = 0u32;
    let mut item_count = 0u32;
    let status = unsafe {
        PdhGetFormattedCounterArrayW(
            counter,
            0x200,
            &mut buffer_size,
            &mut item_count,
            ptr::null_mut(),
        )
    };
    if status != PDH_MORE_DATA && status != 0 {
        return Err(pdh_error("PdhGetFormattedCounterArrayW(size)", status));
    }
    if buffer_size > 16 * 1024 * 1024 || item_count > 65_536 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "GPU Engine counter array exceeds its safety limit.",
        ));
    }
    if item_count == 0 || buffer_size == 0 {
        return Ok(Vec::new());
    }
    let words = (buffer_size as usize).div_ceil(size_of::<usize>());
    let mut buffer = vec![0usize; words];
    let status = unsafe {
        PdhGetFormattedCounterArrayW(
            counter,
            0x200,
            &mut buffer_size,
            &mut item_count,
            buffer.as_mut_ptr().cast(),
        )
    };
    if status != 0 {
        return Err(pdh_error("PdhGetFormattedCounterArrayW(data)", status));
    }
    let items = buffer.as_ptr().cast::<PdhCounterItem>();
    let mut result = Vec::with_capacity(item_count as usize);
    for index in 0..item_count as usize {
        let item = unsafe { &*items.add(index) };
        if !matches!(item.value.status, PDH_VALID_DATA | PDH_NEW_DATA) {
            continue;
        }
        let utilization = unsafe { item.value.data.double_value };
        if !utilization.is_finite() || !(0.0..=100.0).contains(&utilization) {
            continue;
        }
        let Some(instance) = (unsafe { read_wide_string(item.name, 1024) }) else {
            continue;
        };
        if let Some((pid, luid, engine_type)) = parse_instance(&instance) {
            result.push(EngineSample {
                pid,
                luid,
                engine_type,
                utilization,
            });
        }
    }
    Ok(result)
}

fn resolve_adapters(adapters: &[AdapterIdentity]) -> io::Result<HashMap<String, ResolvedAdapter>> {
    resolve_adapters_with(&enumerate_dxgi_adapters()?, adapters)
}

fn resolve_adapters_with(
    dxgi_adapters: &[DxgiAdapter],
    adapters: &[AdapterIdentity],
) -> io::Result<HashMap<String, ResolvedAdapter>> {
    let mut locations_by_identity = HashMap::<String, HashSet<PciAddress>>::new();
    for adapter in adapters {
        if let Some(address) = parse_pci_location(&adapter.pci_location) {
            locations_by_identity
                .entry(adapter.adapter_id.to_ascii_lowercase())
                .or_default()
                .insert(address);
        }
    }

    let mut result = HashMap::new();
    for adapter in adapters {
        let Some(address) = parse_pci_location(&adapter.pci_location) else {
            continue;
        };
        if adapter.adapter_id.is_empty()
            || locations_by_identity
                .get(&adapter.adapter_id.to_ascii_lowercase())
                .map_or(0, HashSet::len)
                != 1
        {
            continue;
        }
        let matches = dxgi_adapters
            .iter()
            .filter(|dxgi| {
                dxgi.pci_address.as_ref() == Some(&address)
                    && hardware_identity_matches(&adapter.adapter_id, dxgi)
            })
            .collect::<Vec<_>>();
        if matches.len() != 1 {
            continue;
        }
        result.insert(
            matches[0].luid.clone(),
            ResolvedAdapter {
                adapter_id: adapter.adapter_id.clone(),
                name: adapter.name.clone(),
            },
        );
    }
    Ok(result)
}

fn enumerate_dxgi_adapters() -> io::Result<Vec<DxgiAdapter>> {
    let iid = Guid {
        data1: 0x770a_ae78,
        data2: 0xf26f,
        data3: 0x4dba,
        data4: [0xa8, 0x29, 0x25, 0x3c, 0x83, 0xd1, 0xb3, 0x87],
    };
    let mut factory = ptr::null_mut();
    let status = unsafe { CreateDXGIFactory1(&iid, &mut factory) };
    if status < 0 || factory.is_null() {
        return Err(io::Error::new(
            io::ErrorKind::Other,
            format!("CreateDXGIFactory1 failed: 0x{:08x}", status as u32),
        ));
    }
    let mut result = Vec::new();
    for index in 0..256u32 {
        let adapter = unsafe { enum_adapter1(factory, index) };
        let adapter = match adapter {
            Ok(adapter) => adapter,
            Err(status) if status == DXGI_ERROR_NOT_FOUND => break,
            Err(status) => {
                unsafe {
                    release_com(factory);
                }
                return Err(io::Error::new(
                    io::ErrorKind::Other,
                    format!(
                        "IDXGIFactory1::EnumAdapters1({index}) failed: 0x{:08x}",
                        status as u32
                    ),
                ));
            }
        };
        let mut description: DxgiAdapterDesc1 = unsafe { std::mem::zeroed() };
        let status = unsafe { get_adapter_desc1(adapter, &mut description) };
        unsafe {
            release_com(adapter);
        }
        if status < 0 {
            unsafe {
                release_com(factory);
            }
            return Err(io::Error::new(
                io::ErrorKind::Other,
                format!(
                    "IDXGIAdapter1::GetDesc1({index}) failed: 0x{:08x}",
                    status as u32
                ),
            ));
        }
        if description.flags & (DXGI_ADAPTER_FLAG_REMOTE | DXGI_ADAPTER_FLAG_SOFTWARE) != 0 {
            continue;
        }
        let luid = format!(
            "0x{:08x}_0x{:08x}",
            description.adapter_luid.high_part as u32, description.adapter_luid.low_part
        );
        result.push(DxgiAdapter {
            pci_address: query_pci_address(
                description.adapter_luid.low_part,
                description.adapter_luid.high_part,
            )
            .ok(),
            luid,
            vendor_id: description.vendor_id,
            device_id: description.device_id,
            subsystem_id: description.subsystem_id,
        });
    }
    unsafe {
        release_com(factory);
    }
    Ok(result)
}

fn query_pci_address(low_part: u32, high_part: i32) -> io::Result<PciAddress> {
    let mut open = D3dkmtOpenAdapterFromLuid {
        adapter_luid: Luid {
            low_part,
            high_part,
        },
        adapter_handle: 0,
    };
    let status = unsafe { D3DKMTOpenAdapterFromLuid(&mut open) };
    if status != 0 {
        return Err(io::Error::new(
            io::ErrorKind::Other,
            format!("D3DKMTOpenAdapterFromLuid failed: 0x{:08x}", status as u32),
        ));
    }

    let mut address = D3dkmtAdapterAddress {
        bus_number: 0,
        device_number: 0,
        function_number: 0,
    };
    let mut query = D3dkmtQueryAdapterInfo {
        adapter_handle: open.adapter_handle,
        query_type: KMT_QUERY_ADAPTER_ADDRESS,
        private_data: (&mut address as *mut D3dkmtAdapterAddress).cast(),
        private_data_size: size_of::<D3dkmtAdapterAddress>() as u32,
    };
    let query_status = unsafe { D3DKMTQueryAdapterInfo(&mut query) };
    let close = D3dkmtCloseAdapter {
        adapter_handle: open.adapter_handle,
    };
    let close_status = unsafe { D3DKMTCloseAdapter(&close) };
    if query_status != 0 {
        return Err(io::Error::new(
            io::ErrorKind::Other,
            format!(
                "D3DKMTQueryAdapterInfo(ADAPTERADDRESS) failed: 0x{:08x}",
                query_status as u32
            ),
        ));
    }
    if close_status != 0 {
        return Err(io::Error::new(
            io::ErrorKind::Other,
            format!("D3DKMTCloseAdapter failed: 0x{:08x}", close_status as u32),
        ));
    }
    Ok(PciAddress {
        bus: address.bus_number,
        device: address.device_number,
        function: address.function_number,
    })
}

unsafe fn enum_adapter1(factory: *mut c_void, index: u32) -> Result<*mut c_void, i32> {
    type EnumAdapters1 = unsafe extern "system" fn(*mut c_void, u32, *mut *mut c_void) -> i32;
    let vtable = *(factory as *mut *mut *mut c_void);
    let function: EnumAdapters1 = std::mem::transmute(*vtable.add(12));
    let mut adapter = ptr::null_mut();
    let status = function(factory, index, &mut adapter);
    if status < 0 {
        Err(status)
    } else if adapter.is_null() {
        Err(-1)
    } else {
        Ok(adapter)
    }
}

unsafe fn get_adapter_desc1(adapter: *mut c_void, description: *mut DxgiAdapterDesc1) -> i32 {
    type GetDesc1 = unsafe extern "system" fn(*mut c_void, *mut DxgiAdapterDesc1) -> i32;
    let vtable = *(adapter as *mut *mut *mut c_void);
    let function: GetDesc1 = std::mem::transmute(*vtable.add(10));
    function(adapter, description)
}

unsafe fn release_com(object: *mut c_void) {
    type Release = unsafe extern "system" fn(*mut c_void) -> u32;
    if object.is_null() {
        return;
    }
    let vtable = *(object as *mut *mut *mut c_void);
    let function: Release = std::mem::transmute(*vtable.add(2));
    function(object);
}

fn hardware_identity_matches(adapter_id: &str, dxgi: &DxgiAdapter) -> bool {
    let mut vendor = None;
    let mut device = None;
    let mut subsystem = None;
    for token in adapter_id.split('&') {
        let upper = token.to_ascii_uppercase();
        if let Some(value) = upper.strip_prefix("VEN_") {
            vendor = u32::from_str_radix(value, 16).ok();
        } else if let Some(value) = upper.strip_prefix("DEV_") {
            device = u32::from_str_radix(value, 16).ok();
        } else if let Some(value) = upper.strip_prefix("SUBSYS_") {
            subsystem = u32::from_str_radix(value, 16).ok();
        }
    }
    vendor == Some(dxgi.vendor_id)
        && device == Some(dxgi.device_id)
        && subsystem == Some(dxgi.subsystem_id)
}

fn parse_pci_location(location: &str) -> Option<PciAddress> {
    let lower = location.to_ascii_lowercase();
    let number_after = |label: &str| {
        let start = lower.find(label)? + label.len();
        let digits = lower[start..]
            .trim_start()
            .chars()
            .take_while(char::is_ascii_digit)
            .collect::<String>();
        (!digits.is_empty())
            .then(|| digits.parse::<u32>().ok())
            .flatten()
    };
    Some(PciAddress {
        bus: number_after("pci bus ")?,
        device: number_after("device ")?,
        function: number_after("function ")?,
    })
}

fn parse_instance(instance: &str) -> Option<(u32, String, String)> {
    let pid_segment = instance.strip_prefix("pid_")?;
    let luid_at = pid_segment.find("_luid_")?;
    let pid = pid_segment[..luid_at].parse::<u32>().ok()?;
    if pid == 0 || pid > 4_194_304 {
        return None;
    }
    let luid_parts = &pid_segment[luid_at + "_luid_".len()..];
    let (high, low_and_tail) = luid_parts.split_once('_')?;
    let (low, tail) = low_and_tail.split_once('_').unwrap_or((low_and_tail, ""));
    let high = parse_hex_part(high)?;
    let low = parse_hex_part(low)?;
    let engine_type = tail
        .split('_')
        .collect::<Vec<_>>()
        .windows(2)
        .find(|parts| parts[0].eq_ignore_ascii_case("engtype"))
        .map(|parts| parts[1].to_ascii_lowercase())
        .unwrap_or_default();
    Some((pid, format!("0x{high:08x}_0x{low:08x}"), engine_type))
}

fn parse_hex_part(part: &str) -> Option<u32> {
    let digits = part
        .strip_prefix("0x")
        .or_else(|| part.strip_prefix("0X"))?;
    if digits.is_empty() || digits.len() > 8 {
        return None;
    }
    u32::from_str_radix(digits, 16).ok()
}

fn process_path(pid: u32) -> Option<String> {
    const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
    let process = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if process == 0 {
        return None;
    }
    let process = ProcessHandle(process);
    let mut buffer = vec![0u16; 32_768];
    let mut size = buffer.len() as u32;
    if unsafe { QueryFullProcessImageNameW(process.0, 0, buffer.as_mut_ptr(), &mut size) } == 0
        || size == 0
        || size as usize > buffer.len()
    {
        return None;
    }
    Some(String::from_utf16_lossy(&buffer[..size as usize]))
}

fn matching_process_ids(exe_path: &str) -> io::Result<HashSet<u32>> {
    const TH32CS_SNAPPROCESS: u32 = 0x0000_0002;
    let target_name = Path::new(exe_path)
        .file_name()
        .map(|name| name.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    if target_name.is_empty() {
        return Ok(HashSet::new());
    }
    let snapshot = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
    if snapshot == -1 {
        return Err(io::Error::last_os_error());
    }
    let snapshot = ProcessHandle(snapshot);
    let mut entry: ProcessEntry32W = unsafe { std::mem::zeroed() };
    entry.size = size_of::<ProcessEntry32W>() as u32;
    if unsafe { Process32FirstW(snapshot.0, &mut entry) } == 0 {
        let error = io::Error::last_os_error();
        if error.raw_os_error() == Some(18) {
            return Ok(HashSet::new());
        }
        return Err(error);
    }
    let target_path = normalize_path(exe_path);
    let mut matches = HashSet::new();
    loop {
        let name = unsafe { read_wide_string(entry.exe_file.as_ptr(), entry.exe_file.len()) }
            .unwrap_or_default()
            .to_lowercase();
        if name == target_name
            && process_path(entry.process_id)
                .is_some_and(|path| normalize_path(&path) == target_path)
        {
            matches.insert(entry.process_id);
        }
        entry.size = size_of::<ProcessEntry32W>() as u32;
        if unsafe { Process32NextW(snapshot.0, &mut entry) } == 0 {
            let error = io::Error::last_os_error();
            if error.raw_os_error() == Some(18) {
                break;
            }
            return Err(error);
        }
    }
    Ok(matches)
}

fn normalize_path(path: &str) -> String {
    path.replace('/', "\\")
        .trim_end_matches('\\')
        .to_lowercase()
}

fn pdh_error(operation: &str, status: i32) -> io::Error {
    io::Error::new(
        io::ErrorKind::Other,
        format!("{operation} failed: 0x{:08x}", status as u32),
    )
}

unsafe fn read_wide_string(pointer: *const u16, max: usize) -> Option<String> {
    if pointer.is_null() {
        return None;
    }
    let mut length = 0usize;
    while length < max && *pointer.add(length) != 0 {
        length += 1;
    }
    if length == 0 || length == max {
        return None;
    }
    Some(String::from_utf16_lossy(std::slice::from_raw_parts(
        pointer, length,
    )))
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(Some(0)).collect()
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::{io::Write, net::TcpListener};

    fn adapter_map() -> HashMap<String, ResolvedAdapter> {
        HashMap::from([
            (
                "0x00000000_0x00000001".to_owned(),
                ResolvedAdapter {
                    adapter_id: "VEN_10DE&DEV_1B06&SUBSYS_85F11043".to_owned(),
                    name: "GPU A".to_owned(),
                },
            ),
            (
                "0x00000000_0x00000002".to_owned(),
                ResolvedAdapter {
                    adapter_id: "VEN_8086&DEV_9B41&SUBSYS_125D152D".to_owned(),
                    name: "GPU B".to_owned(),
                },
            ),
        ])
    }

    fn sample(pid: u32, luid: &str, engine_type: &str, utilization: f64) -> EngineSample {
        EngineSample {
            pid,
            luid: luid.to_owned(),
            engine_type: engine_type.to_owned(),
            utilization,
        }
    }

    #[test]
    fn parses_only_bounded_gpu_engine_instances_and_normalizes_luids() {
        assert_eq!(
            parse_instance("pid_1234_luid_0x00000000_0x00013667_phys_0_eng_0_engtype_3D"),
            Some((1234, "0x00000000_0x00013667".to_owned(), "3d".to_owned()))
        );
        assert_eq!(
            parse_instance("pid_1234_luid_0X0_0X13667_engtype_Copy"),
            Some((1234, "0x00000000_0x00013667".to_owned(), "copy".to_owned()))
        );
        assert!(parse_instance("pid_0_luid_0x0_0x1_engtype_3D").is_none());
        assert!(parse_instance("pid_5000000_luid_0x0_0x1_engtype_3D").is_none());
        assert!(parse_instance("pid_12_luid_0xGG_0x1_engtype_3D").is_none());
        assert!(parse_instance("unrelated").is_none());
    }

    #[test]
    fn matches_dxgi_adapter_identity_without_guessing_across_subsystems() {
        let dxgi = DxgiAdapter {
            luid: "0x00000000_0x00000001".to_owned(),
            vendor_id: 0x10de,
            device_id: 0x1b06,
            subsystem_id: 0x85f1_1043,
            pci_address: Some(PciAddress {
                bus: 1,
                device: 0,
                function: 0,
            }),
        };
        assert!(hardware_identity_matches(
            "VEN_10DE&DEV_1B06&SUBSYS_85F11043",
            &dxgi
        ));
        assert!(!hardware_identity_matches(
            "VEN_10DE&DEV_1B06&SUBSYS_00000000",
            &dxgi
        ));
        assert!(!hardware_identity_matches("VEN_10DE&DEV_1B07", &dxgi));
        assert!(!hardware_identity_matches("VEN_10DE&DEV_1B06", &dxgi));
    }

    #[test]
    fn resolves_same_named_physical_gpus_by_exact_subsystem_and_pci_address() {
        let adapters = [
            AdapterIdentity {
                adapter_id: "VEN_10DE&DEV_1B06&SUBSYS_85F11043".to_owned(),
                name: "NVIDIA GeForce GTX 1080 Ti".to_owned(),
                pci_location: "PCI bus 1, device 0, function 0".to_owned(),
            },
            AdapterIdentity {
                adapter_id: "VEN_10DE&DEV_1B06&SUBSYS_120F10DE".to_owned(),
                name: "NVIDIA GeForce GTX 1080 Ti".to_owned(),
                pci_location: "PCI bus 4, device 0, function 0".to_owned(),
            },
            AdapterIdentity {
                adapter_id: String::new(),
                name: "Parsec Virtual Display Adapter".to_owned(),
                pci_location: String::new(),
            },
        ];
        let dxgi = [
            DxgiAdapter {
                luid: "0x00000000_0x00000001".to_owned(),
                vendor_id: 0x10de,
                device_id: 0x1b06,
                subsystem_id: 0x85f1_1043,
                pci_address: Some(PciAddress {
                    bus: 1,
                    device: 0,
                    function: 0,
                }),
            },
            DxgiAdapter {
                luid: "0x00000000_0x00000002".to_owned(),
                vendor_id: 0x10de,
                device_id: 0x1b06,
                subsystem_id: 0x120f_10de,
                pci_address: Some(PciAddress {
                    bus: 4,
                    device: 0,
                    function: 0,
                }),
            },
            DxgiAdapter {
                luid: "0x00000000_0x00000003".to_owned(),
                vendor_id: 0x10de,
                device_id: 0x1b06,
                subsystem_id: 0x85f1_1043,
                pci_address: Some(PciAddress {
                    bus: 4,
                    device: 0,
                    function: 0,
                }),
            },
            DxgiAdapter {
                luid: "0x00000000_0x00000004".to_owned(),
                vendor_id: 0x1414,
                device_id: 0x008c,
                subsystem_id: 0,
                pci_address: None,
            },
        ];
        let resolved = resolve_adapters_with(&dxgi, &adapters).unwrap();
        assert_eq!(resolved.len(), 2);
        assert_eq!(
            resolved["0x00000000_0x00000001"].adapter_id,
            adapters[0].adapter_id
        );
        assert_eq!(
            resolved["0x00000000_0x00000002"].adapter_id,
            adapters[1].adapter_id
        );
        assert!(!resolved.contains_key("0x00000000_0x00000003"));
        assert!(!resolved.contains_key("0x00000000_0x00000004"));
    }

    #[test]
    fn pci_location_parser_requires_all_three_components() {
        assert_eq!(
            parse_pci_location("PCI bus 4, device 0, function 0"),
            Some(PciAddress {
                bus: 4,
                device: 0,
                function: 0,
            })
        );
        assert_eq!(parse_pci_location("ROOT\\DISPLAY\\0000"), None);
    }

    #[test]
    fn runtime_classification_requires_target_process_and_unambiguous_3d_identity() {
        let adapters = adapter_map();
        let start = "2026-12-21T12:00:00.000Z";
        let target_path = r"C:\Games\Sample.exe";
        let candidate_pids = HashSet::from([42]);
        let resolve = |pid| (pid == 42).then(|| target_path.to_owned());
        let verified_samples = vec![
            vec![sample(42, "0x00000000_0x00000001", "3d", 3.2)],
            vec![sample(42, "0x00000000_0x00000001", "3d", 8.5)],
            vec![sample(42, "0x00000000_0x00000001", "3d", 4.1)],
        ];
        let verified = classify_runtime_with(
            &verified_samples,
            &adapters,
            target_path,
            &candidate_pids,
            start,
            700,
            resolve,
        );
        assert_eq!(verified["state"], "Verified");
        assert_eq!(
            verified["adapters"][0]["adapterId"],
            adapters["0x00000000_0x00000001"].adapter_id
        );

        let partial_samples = vec![
            verified_samples[0].clone(),
            verified_samples[1].clone(),
            Vec::new(),
        ];
        let partial = classify_runtime_with(
            &partial_samples,
            &adapters,
            target_path,
            &candidate_pids,
            start,
            500,
            resolve,
        );
        assert_eq!(
            partial["state"], "Unknown",
            "a truncated sample window is not verification"
        );

        let auxiliary = vec![
            vec![sample(42, "0x00000000_0x00000001", "copy", 10.0)],
            vec![sample(42, "0x00000000_0x00000001", "copy", 12.0)],
            vec![sample(42, "0x00000000_0x00000001", "copy", 8.0)],
        ];
        let auxiliary = classify_runtime_with(
            &auxiliary,
            &adapters,
            target_path,
            &candidate_pids,
            start,
            700,
            resolve,
        );
        assert_eq!(
            auxiliary["state"], "Unknown",
            "copy-engine use does not prove rendering GPU"
        );

        let unmapped = vec![
            vec![sample(42, "0x00000000_0x00000009", "3d", 2.0)],
            vec![sample(42, "0x00000000_0x00000009", "3d", 3.0)],
            vec![sample(42, "0x00000000_0x00000009", "3d", 1.0)],
        ];
        let unmapped = classify_runtime_with(
            &unmapped,
            &adapters,
            target_path,
            &candidate_pids,
            start,
            700,
            resolve,
        );
        assert_eq!(
            unmapped["state"], "Unknown",
            "unmapped LUIDs must not be guessed"
        );
    }

    #[test]
    fn runtime_classification_distinguishes_simultaneous_from_sequential_gpu_use() {
        let adapters = adapter_map();
        let start = "2026-12-21T12:00:00.000Z";
        let target_path = r"C:\Games\Sample.exe";
        let candidate_pids = HashSet::from([42]);
        let resolve = |pid| (pid == 42).then(|| target_path.to_owned());
        let simultaneous = vec![
            vec![
                sample(42, "0x00000000_0x00000001", "3d", 4.0),
                sample(42, "0x00000000_0x00000002", "3d", 1.0),
            ],
            vec![
                sample(42, "0x00000000_0x00000001", "3d", 5.0),
                sample(42, "0x00000000_0x00000002", "3d", 1.0),
            ],
            vec![
                sample(42, "0x00000000_0x00000001", "3d", 3.0),
                sample(42, "0x00000000_0x00000002", "3d", 1.0),
            ],
        ];
        let result = classify_runtime_with(
            &simultaneous,
            &adapters,
            target_path,
            &candidate_pids,
            start,
            700,
            resolve,
        );
        assert_eq!(result["state"], "MultipleAdapters");
        assert_eq!(result["adapters"].as_array().unwrap().len(), 2);

        let sequential = vec![
            vec![sample(42, "0x00000000_0x00000001", "3d", 4.0)],
            vec![sample(42, "0x00000000_0x00000002", "3d", 1.0)],
            vec![sample(42, "0x00000000_0x00000002", "3d", 1.0)],
        ];
        let result = classify_runtime_with(
            &sequential,
            &adapters,
            target_path,
            &candidate_pids,
            start,
            700,
            resolve,
        );
        assert_eq!(result["state"], "Unknown");
    }

    #[test]
    fn simulated_runtime_classification_posts_only_to_an_isolated_test_endpoint() {
        let target_path = r"C:\TestHarness\Synthetic.exe";
        let candidate_pids = HashSet::from([4242, 4243]);
        let resolve = |pid| match pid {
            4242 => Some(target_path.to_owned()),
            4243 => Some(r"C:\TestHarness\Other.exe".to_owned()),
            _ => None,
        };
        let samples = vec![
            vec![
                sample(4242, "0x00000000_0x00000001", "3d", 12.0),
                sample(4243, "0x00000000_0x00000002", "3d", 95.0),
            ],
            vec![
                sample(4242, "0x00000000_0x00000001", "3d", 9.0),
                sample(4243, "0x00000000_0x00000002", "3d", 90.0),
            ],
            vec![
                sample(4242, "0x00000000_0x00000001", "3d", 7.0),
                sample(4243, "0x00000000_0x00000002", "3d", 99.0),
            ],
        ];
        let classified = classify_runtime_with(
            &samples,
            &adapter_map(),
            target_path,
            &candidate_pids,
            &timestamp_utc(),
            750,
            resolve,
        );
        assert_eq!(classified["state"], "Verified");
        assert_eq!(classified["pid"], 4242);
        assert_eq!(
            classified["adapters"][0]["adapterId"],
            "VEN_10DE&DEV_1B06&SUBSYS_85F11043"
        );

        let (status, accepted, event) = super::super::gpu_bridge::handle(
            "POST",
            "/v1/gpu/runtime",
            &serde_json::to_vec(&classified).unwrap(),
        )
        .unwrap();
        assert_eq!(status, 200, "{accepted}");
        assert_eq!(accepted["accepted"], true);
        let event = event.unwrap();

        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let address = listener.local_addr().unwrap();
        let expected_event = event.clone();
        let endpoint = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let request = super::super::read_request(&mut stream).unwrap().unwrap();
            assert_eq!(request.method, "POST");
            assert_eq!(request.path, "/Backend/v.1.0/ContainerEvents");
            let received: Value = serde_json::from_slice(&request.body).unwrap();
            assert_eq!(received, expected_event);

            let delivered_event = &received["events"][0];
            assert_eq!(delivered_event["name"], "/Duluka/v1/GpuRuntimeState");
            let (_, response, _) = super::super::gpu_bridge::handle(
                "POST",
                "/v1/gpu/runtime",
                &serde_json::to_vec(&delivered_event["data"]).unwrap(),
            )
            .unwrap();
            assert_eq!(response["accepted"], true);

            stream
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
                .unwrap();
        });

        super::super::post_overlay_events(address, event).unwrap();
        endpoint.join().unwrap();
    }

    #[test]
    fn runtime_check_rejects_bad_paths_before_sampling() {
        assert_eq!(runtime_check(b"{", &[]).0, 400);
        assert_eq!(runtime_check(br#"{"exePath":"relative.exe"}"#, &[]).0, 400);
        assert_eq!(
            runtime_check(br#"{"exePath":"C:\\Games\\bad.txt"}"#, &[]).0,
            400
        );
    }

    #[test]
    fn process_snapshot_resolves_the_current_process_by_full_path() {
        let current = std::env::current_exe().unwrap();
        let matches = matching_process_ids(&current.to_string_lossy()).unwrap();
        assert!(matches.contains(&std::process::id()));
    }

    #[test]
    fn runtime_result_matches_the_existing_nodeapi_event_contract() {
        let payload = runtime_payload(
            r"C:\Games\Sample.exe",
            "Unknown",
            "No attributable 3D sample.",
            42,
            Vec::new(),
            vec!["copy".to_owned()],
            &timestamp_utc(),
            750,
        );
        let body = serde_json::to_vec(&payload).unwrap();
        let (status, response, event) =
            super::super::gpu_bridge::handle("POST", "/v1/gpu/runtime", &body).unwrap();
        assert_eq!(status, 200, "payload={payload}; response={response}");
        assert_eq!(response["accepted"], true);
        assert_eq!(
            event.unwrap()["events"][0]["name"],
            "/Duluka/v1/GpuRuntimeState"
        );
    }

    #[test]
    #[ignore = "reads real Windows GPU Engine counters; does not launch a game"]
    fn live_gpu_engine_counter_probe_reads_three_snapshots() {
        let samples = sample_window().expect("Windows GPU Engine counter query should succeed");
        assert_eq!(samples.len(), SAMPLE_COUNT);
        println!(
            "PDH GPU Engine snapshots: {}; latest parsed engine instances: {}",
            samples.len(),
            samples.last().map_or(0, Vec::len)
        );
    }

    #[test]
    #[ignore = "reads real Windows GPU Engine counters and read-only DXGI/SetupAPI metadata"]
    fn live_gpu_inventory_correlates_real_counters_to_physical_adapters() {
        let adapters = super::super::gpu_manager::telemetry_adapter_ids()
            .expect("read-only SetupAPI GPU inventory should succeed");
        let dxgi = enumerate_dxgi_adapters().expect("read-only DXGI enumeration should succeed");
        for adapter in &dxgi {
            println!(
                "DXGI LUID={} PCI={:?} VEN={:04X} DEV={:04X} SUBSYS={:08X}",
                adapter.luid,
                adapter.pci_address,
                adapter.vendor_id,
                adapter.device_id,
                adapter.subsystem_id
            );
        }
        for adapter in &adapters {
            println!(
                "PnP identity={} name={} location={}",
                adapter.adapter_id, adapter.name, adapter.pci_location
            );
        }
        let measured = inventory(&adapters);
        assert!(measured.available, "{:?}", measured.error);
        assert!(!measured.adapters.is_empty());
        println!(
            "Read-only telemetry mapped {} physical adapter(s); {} had a current GPU Engine utilization sample.",
            measured.adapters.len(),
            measured.adapters.iter().filter(|adapter| adapter.utilization_percent.is_some()).count()
        );
        for adapter in measured.adapters {
            println!(
                "Mapped identity={} LUID={} utilization={:?}",
                adapter.adapter_id, adapter.luid, adapter.utilization_percent
            );
        }
    }
}
