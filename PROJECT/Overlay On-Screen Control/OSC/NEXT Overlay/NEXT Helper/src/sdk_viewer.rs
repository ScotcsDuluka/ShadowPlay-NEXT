//! Read the versioned SDK Viewer snapshot. Raw sensor data stays in the local session.
use serde_json::{json, Value};
use std::{path::Path, time::Duration};

const LEN: usize = 1128; // SDK Viewer/src/telemetry.hpp Snapshot, x64
fn decode(b: &[u8; LEN], now: u64) -> Option<Value> {
    let u32_at = |i: usize| u32::from_le_bytes(b[i..i + 4].try_into().unwrap());
    let tick = |i: usize| u64::from_le_bytes(b[i..i + 8].try_into().unwrap());
    let fresh = |i, ttl| tick(i) != 0 && now.checked_sub(tick(i)).is_some_and(|age| age <= ttl);
    let count = u32_at(12) as usize;
    if !fresh(0, 1800) || u32_at(8) != 1 || count > 8 {
        return None;
    }
    let string = |start: usize, len: usize| {
        String::from_utf8_lossy(b[start..start + len].split(|c| *c == 0).next().unwrap())
            .chars()
            .filter(|c| !c.is_control())
            .collect::<String>()
    };
    let metric = |v: &mut Value, k: &str, i, limit| {
        let n = f32::from_bits(u32_at(i));
        if n.is_finite() && (0.0..=limit).contains(&n) {
            v[k] = json!(n);
        }
    };
    let mut out = json!({"available":true,"simulated":false,"gpusPerfStats":[],"gpus":[]});
    for (key, i, max) in [
        ("cpuUtil", 16, 100.),
        ("cpuClock", 20, 100000.),
        ("ramUsedMiB", 24, 1e9),
        ("ramTotalMiB", 28, 1e9),
    ] {
        metric(&mut out, key, i, max);
    }
    if fresh(32, 2000) && u32_at(40) == 1 && u32_at(44) != 0 {
        out["sourcePid"] = json!(u32_at(44));
        for (i, key) in [
            "fps",
            "fps1pc",
            "frameTime",
            "renderLatency",
            "fpsMin",
            "fpsMax",
        ]
        .iter()
        .enumerate()
        {
            metric(&mut out, key, 48 + 4 * i, 100000.);
        }
        // The SDK reports presented frames, not a separate display measurement.
        let label = string(76, 28);
        if !label.is_empty() {
            metric(&mut out, "customValue", 72, 1e9);
            if out.get("customValue").is_some() {
                out["customLabel"] = json!(label);
            }
        }
    }
    for i in 0..count.max(1) {
        let offset = 104 + 128 * i;
        let mut gpu = json!({"gpuIndex":i});
        let name = if i < count {
            string(offset, 88)
        } else {
            String::new()
        };
        let present = !name.is_empty();
        let name = if present { name } else { "—".to_owned() };
        out["gpus"]
            .as_array_mut()?
            .push(json!({"index":i,"gpuIndex":i,"name":name,"gpuName":name,"available":present}));
        if i < count {
            metric(&mut gpu, "sharedUsedMiB", offset + 88, 1e9);
            metric(&mut gpu, "sharedTotalMiB", offset + 92, 1e9);
            for (field, (key, max)) in [
                ("gpuUtil", 100.),
                ("gpuTemp", 200.),
                ("gpuClock", 100000.),
                ("vramClock", 100000.),
                ("gpuPower", 10000.),
                ("fanPercent", 200.),
                ("vramUsedMiB", 1e9),
                ("vramTotalMiB", 1e9),
            ]
            .iter()
            .enumerate()
            {
                metric(&mut gpu, key, offset + 96 + 4 * field, *max);
            }
        }
        out["gpusPerfStats"].as_array_mut()?.push(gpu);
    }
    Some(out)
}

const CPU_LEN: usize = 1696;
fn merge_cpu(out: &mut Value, b: &[u8; CPU_LEN], now: u64) {
    let word = |i: usize| u32::from_le_bytes(b[i..i + 4].try_into().unwrap());
    let tick = u64::from_le_bytes(b[..8].try_into().unwrap());
    if tick == 0
        || tick > now
        || now - tick > 1800
        || word(8) != 1
        || word(56) > 128
        || word(56) > word(16)
        || word(16) > 4096
        || word(12) > word(16)
    {
        return;
    }
    for (key, i) in [
        ("cpuCores", 12),
        ("cpuThreads", 16),
        ("cpuSockets", 20),
        ("cpuL2KiB", 24),
        ("cpuL3KiB", 28),
    ] {
        if word(i) > 0 {
            out[key] = json!(word(i));
        }
    }
    let model = String::from_utf8_lossy(b[64..160].split(|x| *x == 0).next().unwrap());
    if !model.is_empty() {
        out["cpuModel"] = json!(model);
    }
    if let Some(v) = match word(60) {
        1 => Some("Intel"),
        2 => Some("AMD"),
        _ => None,
    } {
        out["cpuManufacturer"] = json!(v);
    }
    let metric = |i, max| {
        let v = f32::from_bits(word(i));
        (v.is_finite() && v >= 0. && v <= max).then_some(v)
    };
    for (key, i, max) in [
        ("cpuBaseClock", 32, 100000.),
        ("cpuTemp", 36, 160.),
        ("cpuPower", 40, 5000.),
        ("cpuVoltage", 44, 3.),
        ("cpuFanRpm", 48, 60000.),
    ] {
        if i != 32 && !(1..=5).contains(&word(52)) {
            continue;
        }
        if let Some(v) = metric(i, max) {
            if v > 0. || (i != 44 && i != 32) {
                out[key] = json!(v);
            }
        }
    }
    let mut rows = Vec::new();
    for n in 0..word(56) as usize {
        let i = 160 + n * 12;
        let mut row = json!({"group":word(i)&65535,"index":b[i+2]});
        if b[i + 3] != 255 {
            row["core"] = json!(b[i + 3]);
        }
        let busy = metric(i + 4, 100.);
        let mhz = metric(i + 8, 100000.).filter(|v| *v > 0.);
        if let Some(v) = busy {
            row["busy"] = json!(v);
        }
        if let Some(v) = mhz {
            row["activeMHz"] = json!(v);
        }
        if let (Some(u), Some(f)) = (busy, mhz) {
            row["effectiveMHz"] = json!(u * f / 100.);
        }
        rows.push(row);
    }
    if !rows.is_empty() && rows.len() == word(16) as usize {
        let sum: Option<f64> = rows.iter().map(|row| row["effectiveMHz"].as_f64()).sum();
        if let Some(sum) = sum {
            out["cpuEffectiveMHz"] = json!(sum / rows.len() as f64);
        }
    }
    out["cpuLogical"] = json!(rows);
}

#[test]
fn cpu_expiry() {
    let mut b = [0u8; CPU_LEN];
    b[0] = 1;
    b[8] = 1;
    b[16] = 2;
    for now in [0, 1801, 1802] {
        let mut s = json!({});
        merge_cpu(&mut s, &b, now);
        assert_eq!(s.get("cpuThreads").is_some(), now == 1801);
        assert!(s.get("cpuTemp").is_none());
    }
}

#[cfg(windows)]
mod local {
    use super::*;
    use std::{ffi::c_void, ptr, sync::Mutex, time::Instant};
    type Handle = *mut c_void;
    #[link(name = "kernel32")]
    extern "system" {
        fn OpenMutexA(access: u32, inherit: i32, name: *const u8) -> Handle;
        fn OpenFileMappingA(access: u32, inherit: i32, name: *const u8) -> Handle;
        fn OpenEventA(access: u32, inherit: i32, name: *const u8) -> Handle;
        fn SetEvent(event: Handle) -> i32;
        fn WaitForSingleObject(handle: Handle, ms: u32) -> u32;
        fn ReleaseMutex(handle: Handle) -> i32;
        fn MapViewOfFile(
            handle: Handle,
            access: u32,
            high: u32,
            low: u32,
            size: usize,
        ) -> *const u8;
        fn UnmapViewOfFile(view: *const u8) -> i32;
        fn CloseHandle(handle: Handle) -> i32;
        fn GetTickCount64() -> u64;
    }
    fn channel<const N: usize>(guard: &[u8], name: &[u8]) -> Option<[u8; N]> {
        let mut buf = [0u8; N];
        // Request exactly N bytes. Only copy while holding the producer mutex.
        unsafe {
            let lock = OpenMutexA(0x100001, 0, guard.as_ptr());
            if lock.is_null() {
                return None;
            }
            if !matches!(WaitForSingleObject(lock, 10), 0 | 128) {
                CloseHandle(lock);
                return None;
            }
            let mapping = OpenFileMappingA(4, 0, name.as_ptr());
            let mut ok = false;
            if !mapping.is_null() {
                let view = MapViewOfFile(mapping, 4, 0, 0, N);
                if !view.is_null() {
                    ptr::copy_nonoverlapping(view, buf.as_mut_ptr(), N);
                    UnmapViewOfFile(view);
                    ok = true;
                }
                CloseHandle(mapping);
            }
            ReleaseMutex(lock);
            CloseHandle(lock);
            if !ok {
                return None;
            }
            Some(buf)
        }
    }
    fn current() -> Option<Value> {
        let stats = channel(
            b"Local\\Duluka.NEXT.Stats.1.lock\0",
            b"Local\\Duluka.NEXT.Stats.1\0",
        )?;
        let mut out = decode(&stats, unsafe { GetTickCount64() })?;
        if let Some(cpu) = channel(
            b"Local\\Duluka.NEXT.Cpu.1.lock\0",
            b"Local\\Duluka.NEXT.Cpu.1\0",
        ) {
            merge_cpu(&mut out, &cpu, unsafe { GetTickCount64() });
        }
        Some(out)
    }
    pub(super) fn interval(ms: u32) -> bool {
        let name = format!("Local\\Duluka.NEXT.Interval.{ms}\0");
        unsafe {
            let event = OpenEventA(2, 0, name.as_ptr());
            if event.is_null() {
                return false;
            }
            let sent = SetEvent(event) != 0;
            CloseHandle(event);
            sent
        }
    }
    pub(super) fn pawn_status() -> &'static str {
        #[link(name = "advapi32")]
        extern "system" {
            fn OpenSCManagerA(machine: *const u8, db: *const u8, access: u32) -> Handle;
            fn OpenServiceA(manager: Handle, name: *const u8, access: u32) -> Handle;
            fn QueryServiceStatus(service: Handle, status: *mut u32) -> i32;
            fn CloseServiceHandle(service: Handle) -> i32;
        }
        unsafe {
            let manager = OpenSCManagerA(ptr::null(), ptr::null(), 1);
            if manager.is_null() {
                return "unknown";
            }
            let service = OpenServiceA(manager, b"PawnIO\0".as_ptr(), 4);
            let state = if service.is_null() {
                if std::io::Error::last_os_error().raw_os_error() == Some(1060) {
                    "absent"
                } else {
                    "unknown"
                }
            } else {
                let mut status = [0u32; 7];
                let ok = QueryServiceStatus(service, status.as_mut_ptr());
                CloseServiceHandle(service);
                if ok == 0 {
                    "unknown"
                } else if status[1] == 4 {
                    "running"
                } else {
                    "installed"
                }
            };
            CloseServiceHandle(manager);
            state
        }
    }
    fn renew() {
        unsafe {
            let e = OpenEventA(2, 0, b"Local\\Duluka.NEXT.Stats.Pulse.1\0".as_ptr());
            if !e.is_null() {
                SetEvent(e);
                CloseHandle(e);
            }
        }
    }
    pub(super) fn read(root: &Path) -> Option<Value> {
        static LAUNCH: Mutex<Option<Instant>> = Mutex::new(None);
        renew();
        if let Some(snapshot) = current() {
            return Some(snapshot);
        }
        let exe = root.join("SDK Viewer").join("SDK Viewer.exe");
        if !exe.is_file() {
            return None;
        }
        {
            let mut last = LAUNCH.lock().ok()?;
            if last.is_none_or(|t| t.elapsed() >= Duration::from_secs(3)) {
                *last = Some(Instant::now());
                // Fixed trusted build path. No arguments from the HTTP request.
                std::process::Command::new(exe)
                    .arg("--overlay")
                    .spawn()
                    .ok()?;
            }
        }
        for _ in 0..24 {
            std::thread::sleep(Duration::from_millis(25));
            if let Some(s) = current() {
                return Some(s);
            }
        }
        None
    }
}
pub(super) fn configure(root: &Path, body: &[u8]) -> Option<Value> {
    let ms = match body {
        b"250" => 250,
        b"500" => 500,
        b"1000" => 1000,
        b"1500" => 1500,
        _ => return None,
    };
    #[cfg(windows)]
    {
        let sent = local::interval(ms) || (local::read(root).is_some() && local::interval(ms));
        Some(json!({"requested":ms,"sent":sent}))
    }
    #[cfg(not(windows))]
    Some(json!({"requested":ms,"sent":false}))
}
pub(super) fn plugins() -> Value {
    #[cfg(windows)]
    let state = local::pawn_status();
    #[cfg(not(windows))]
    let state = "unknown";
    json!({"pawnio":state})
}
pub(super) fn sample(root: &Path) -> Value {
    #[cfg(windows)]
    if let Some(s) = local::read(root) {
        return s;
    }
    json!({"available":false,"simulated":false,"gpusPerfStats":[{"gpuIndex":0}]})
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stale_invalid_and_unsupported_are_not_zeroes() {
        let mut b = [0xff; LEN];
        b[..8].copy_from_slice(&1000u64.to_le_bytes());
        b[8..12].copy_from_slice(&1u32.to_le_bytes());
        b[12..16].copy_from_slice(&1u32.to_le_bytes());
        b[16..20].copy_from_slice(&0f32.to_le_bytes());
        b[104..200].fill(0);
        let s = decode(&b, 1100).unwrap();
        assert_eq!(s["cpuUtil"], 0.);
        assert!(s.get("fps").is_none() && s["gpusPerfStats"][0].get("gpuUtil").is_none());
        assert!(decode(&b, 999).is_none() && decode(&b, 2801).is_none());
        b[12] = 9;
        assert!(decode(&b, 1100).is_none());
    }
    fn request(root: &Path, origin: &str) -> (u16, Value) {
        post(root, origin, "sdk-stats", "")
    }
    #[test]
    fn settings_are_restricted_to_dev_and_known_commands() {
        let root = Path::new("Build-DEV");
        let origin = "http://localhost:59014";
        assert_eq!(post(root, origin, "sdk-interval", "2000").0, 400);
        assert_eq!(post(root, origin, "sdk-plugins", "install").0, 400);
        assert_eq!(
            post(root, "http://localhost:59010", "sdk-interval", "250").0,
            403
        );
        assert_ne!(
            post(Path::new("Build-Product"), origin, "sdk-plugins", "").0,
            200
        );
        let (code, value) = post(root, origin, "sdk-plugins", "");
        assert_eq!(code, 200);
        assert!(matches!(
            value["pawnio"].as_str(),
            Some("absent" | "installed" | "running" | "unknown")
        ));
    }
    #[test]
    fn native_cpu_power_and_provider_dll() {
        let mut b = [0u8; CPU_LEN];
        b[0] = 1;
        b[8] = 1;
        b[40..44].copy_from_slice(&23.5f32.to_le_bytes());
        for provider in [4, 5, 6] {
            b[52] = provider;
            let mut out = json!({});
            merge_cpu(&mut out, &b, 2);
            assert_eq!(out.get("cpuPower").is_some(), provider != 6);
        }
    }
    fn post(root: &Path, origin: &str, route: &str, body: &str) -> (u16, Value) {
        use std::{
            io::{Read, Write},
            net::{TcpListener, TcpStream},
            thread,
        };
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let owned = root.to_path_buf();
        let server = thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            crate::handle_connection(stream, &owned).unwrap();
        });
        let mut client = TcpStream::connect(addr).unwrap();
        write!(client,"POST /__crimson/{route} HTTP/1.1\r\nHost: localhost:59014\r\nOrigin: {origin}\r\nReferer: http://localhost:59014/next-overlay/osc/index.html\r\nSec-Fetch-Site: same-origin\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",body.len()).unwrap();
        let mut raw = String::new();
        client.read_to_string(&mut raw).unwrap();
        server.join().unwrap();
        let (header, body) = raw.split_once("\r\n\r\n").unwrap();
        (
            header.split_whitespace().nth(1).unwrap().parse().unwrap(),
            serde_json::from_str(body).unwrap_or(Value::Null),
        )
    }
    #[test]
    fn viewer_requires_dev_and_same_origin() {
        assert_eq!(
            request(Path::new("Build-DEV"), "http://localhost:59010").0,
            403
        );
        assert_ne!(
            request(Path::new("Build-Product"), "http://localhost:59014").0,
            200
        );
    }
    #[cfg(windows)]
    #[test]
    #[ignore = "Requires SDK Viewer build and an idle local stats channel"]
    fn live_viewer_and_publisher() {
        use std::{process::Command, thread};
        let bin = std::path::PathBuf::from(std::env::var_os("NEXT_SDK_TEST_DIR").unwrap());
        let root = bin.join("isolated").join("Build-DEV").join("NEXT Overlay");
        let dest = root.join("SDK Viewer");
        std::fs::create_dir_all(&dest).unwrap();
        std::fs::copy(bin.join("SDK Viewer.exe"), dest.join("SDK Viewer.exe")).unwrap();
        let read = || {
            let (code, s) = request(&root, "http://localhost:59014");
            assert_eq!(code, 200);
            s
        };
        let mut producer = Command::new(bin.join("sdk-test.exe"))
            .arg("--publish-test")
            .spawn()
            .unwrap();
        let mut s = read();
        for _ in 0..12 {
            if s.get("cpuUtil").is_some() && s.get("fps").is_some() {
                break;
            }
            thread::sleep(Duration::from_millis(250));
            s = read();
        }
        println!("Live hardware, test publisher: {s}");
        assert!(s["cpuLogical"][0]["busy"].is_number());
        assert!(s["cpuUtil"].is_number() && s["ramTotalMiB"].as_f64().unwrap() > 0.);
        assert_eq!(s["fps"], 121.);
        assert_eq!(s["fps1pc"], 85.);
        assert_eq!(s["customLabel"], "Test queue");
        assert_eq!(s["customValue"], 42.);
        assert_eq!(s["sourcePid"], producer.id());
        while producer.try_wait().unwrap().is_none() {
            thread::sleep(Duration::from_millis(600));
            read();
        }
        thread::sleep(Duration::from_millis(2400));
        let after = read();
        assert!(after.get("fps").is_none() && after.get("cpuUtil").is_some());
        println!("Game data expired while CPU sampling continued");
    }
    #[test]
    fn sdk_game_sample_expires_independently() {
        let mut b = [0; LEN];
        b[..8].copy_from_slice(&3000u64.to_le_bytes());
        b[8] = 1;
        b[32..40].copy_from_slice(&1000u64.to_le_bytes());
        b[40] = 1;
        b[44] = 99;
        b[48..52].copy_from_slice(&120f32.to_le_bytes());
        assert_eq!(decode(&b, 3000).unwrap()["fps"], 120.);
        assert!(decode(&b, 3001).unwrap().get("fps").is_none());
    }
}
