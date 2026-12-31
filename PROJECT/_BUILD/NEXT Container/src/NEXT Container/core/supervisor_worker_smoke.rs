use super::{Health, Supervisor, Tick};
use std::{
    env,
    io::{Read, Write},
    net::{Ipv4Addr, SocketAddr, TcpStream},
    os::windows::process::CommandExt,
    path::PathBuf,
    process::Command,
    thread,
    time::{Duration, Instant},
};

#[test]
#[ignore = "requires freshly built NvCapture in isolated Build-TEST"]
fn current_worker_idle_lifecycle() {
    let exe = PathBuf::from(env::var_os("SPN_TEST_CAPTURE_EXE").unwrap());
    let root = PathBuf::from(env::var_os("SPN_TEST_CAPTURE_ROOT").unwrap());
    assert_eq!(exe.file_name().unwrap(), "NvCapture.exe");
    assert!(exe.starts_with(root.parent().unwrap().join("CaptureArtifacts")));
    assert_eq!(
        std::fs::read_to_string(root.join(".shadowplay-capture-isolated")).unwrap(),
        "shadowplay-next-isolated-capture-v1"
    );
    let address = SocketAddr::from((Ipv4Addr::LOCALHOST, 59778));
    let timeout = Duration::from_millis(500);
    assert!(
        TcpStream::connect_timeout(&address, timeout).is_err(),
        "smoke port already in use"
    );
    let health = || -> Option<serde_json::Value> {
        let mut socket = TcpStream::connect_timeout(&address, timeout).ok()?;
        socket.set_read_timeout(Some(timeout)).ok()?;
        socket.set_write_timeout(Some(timeout)).ok()?;
        socket
            .write_all(
                b"GET /health HTTP/1.1\r\nHost: 127.0.0.1:59778\r\nConnection: close\r\n\r\n",
            )
            .ok()?;
        let mut data = String::new();
        (&mut socket).take(16384).read_to_string(&mut data).ok()?;
        let (head, body) = data.split_once("\r\n\r\n")?;
        if !head.starts_with("HTTP/1.1 200 ") {
            return None;
        }
        serde_json::from_str(body).ok()
    };
    let mut cmd = Command::new(exe);
    cmd.current_dir(&root)
        .args(["--rest", "--capture-sandbox"])
        .env("NVIDIA_SHADOWPLAY_APP_ROOT", &root)
        .env("NV_CAPTURE_ISOLATED_ROOT", &root)
        .env("NV_CAPTURE_ISOLATED_REST_PORT", "59778")
        .creation_flags(0x08000000);
    let mut pids = Vec::new();
    for _ in 0..2 {
        let mut supervisor = Supervisor::new();
        let now = Instant::now();
        let pid = match supervisor.tick(now, Health::Unknown, &mut cmd).unwrap() {
            Tick::Started(pid) => pid,
            other => panic!("expected fresh child, got {other:?}"),
        };
        pids.push(pid);
        let deadline = now + Duration::from_secs(18);
        loop {
            if let Some(value) = health() {
                assert_eq!(value.get("ok").and_then(|v| v.as_bool()), Some(true));
                assert_eq!(
                    value.get("recording").and_then(|v| v.as_bool()),
                    Some(false)
                );
                println!("NvCapture PID={pid} loopback_health={value}");
                break;
            }
            assert!(Instant::now() < deadline, "no idle health from test worker");
            assert!(matches!(
                supervisor
                    .tick(Instant::now(), Health::Unknown, &mut cmd)
                    .unwrap(),
                Tick::HealthyOrWaiting
            ));
            thread::sleep(Duration::from_millis(200));
        }
        supervisor.stop().unwrap();
        assert!(
            TcpStream::connect_timeout(&address, timeout).is_err(),
            "listener survived owned-child stop"
        );
    }
    assert_ne!(pids[0], pids[1]);
}
