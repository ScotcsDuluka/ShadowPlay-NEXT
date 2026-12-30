//! Process tests use a disposable installation and data root, never real profiles.
use next_capture::{Config, Runtime};
use serde_json::Value;
use std::{
    env, fs,
    os::windows::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::{Mutex, MutexGuard},
};
use tempfile::TempDir;
use windows_sys::Win32::Storage::FileSystem::FILE_SHARE_READ;

static TEST_CHANNEL: Mutex<()> = Mutex::new(());

struct OwnedChild(std::process::Child);
impl Drop for OwnedChild {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[test]
fn s03_cli_snapshot_events_and_reconnect() {
    use std::io::{BufRead, BufReader};
    use std::process::Stdio;
    use std::time::Duration;
    let t = Sandbox::new();
    let cli = t.exe.with_file_name("NEXT-Capture-CLI.exe");
    fs::copy(env!("CARGO_BIN_EXE_NEXT-Capture-CLI"), &cli).unwrap();
    let mut owner = OwnedChild(
        Command::new(&t.exe)
            .env("SHADOWPLAY_NEXT_DATA", t.dir.path())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap(),
    );
    let mut line = String::new();
    BufReader::new(owner.0.stdout.take().unwrap())
        .read_line(&mut line)
        .unwrap();
    let initial: Value = serde_json::from_str(&line).unwrap();
    let call = |args: &[&str], code: i32| {
        let output = Command::new(&cli).args(args).output().unwrap();
        assert_eq!(output.status.code(), Some(code), "{args:?} {output:?}");
        serde_json::from_slice::<Value>(&output.stdout).unwrap()
    };
    let mut subscriber = OwnedChild(
        Command::new(&cli)
            .arg("events")
            .stdout(Stdio::piped())
            .spawn()
            .unwrap(),
    );
    let stdout = subscriber.0.stdout.take().unwrap();
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            if tx
                .send(serde_json::from_str::<Value>(&line).unwrap())
                .is_err()
            {
                break;
            }
        }
    });
    let snapshot = rx.recv_timeout(Duration::from_secs(5)).unwrap();
    assert_eq!(snapshot["runtimeId"], initial["runtimeId"]);
    assert_eq!(call(&["status"], 0)["revision"], snapshot["revision"]);
    assert_eq!(call(&["health"], 0)["data"]["canStart"], false);
    let preview = call(&["plan", "Manual", "h264_qsv"], 2);
    let data = &preview["data"];
    assert_eq!(data["reason"], "encoder_unverified");
    assert_eq!(data["storage"]["writable"], true);
    assert!(data["resolved"].is_null() && data["actual"].is_null());
    assert_eq!(call(&["plan"], 2)["data"]["reason"], "no_verified_encoder");
    assert_eq!(
        call(&["plan", "Manual", "bad"], 2)["data"]["reason"],
        "unsupported_encoder"
    );
    assert_eq!(
        call(&["capabilities"], 0)["data"]["engines"][0]["engineState"],
        "Unavailable"
    );
    assert_eq!(call(&["start"], 2)["error"]["code"], "engine_unavailable");
    for command in ["stop", "result"] {
        assert_eq!(
            call(&[command, "missing"], 2)["error"]["code"],
            "job_not_found"
        );
    }
    assert_eq!(
        call(&["set-output", "../escape"], 2)["error"]["code"],
        "invalid_output_folder"
    );
    assert_eq!(call(&["config"], 0)["revision"], 1);
    let updated = call(&["set-output", "ทดสอบ"], 0);
    let event = rx.recv_timeout(Duration::from_secs(5)).unwrap();
    assert_eq!(event["type"], "SnapshotChanged");
    assert_eq!(event["revision"], 2);
    assert_eq!(
        updated["data"]["configRevision"],
        event["snapshot"]["configRevision"]
    );
    drop(subscriber);
    assert_eq!(call(&["config"], 0)["data"]["outputFolder"], "ทดสอบ");
    assert_eq!(call(&["status"], 0)["runtimeId"], initial["runtimeId"]);
    assert!(owner.0.try_wait().unwrap().is_none());
    assert_eq!(
        fs::read_dir(t.data(&initial).join("Journal"))
            .unwrap()
            .count(),
        0
    );
}

struct Sandbox {
    dir: TempDir,
    exe: PathBuf,
    _serial: MutexGuard<'static, ()>,
}

impl Sandbox {
    fn new() -> Self {
        // Every client in this Windows session shares the same TEST instance.
        let guard = TEST_CHANNEL.lock().unwrap_or_else(|e| e.into_inner());
        let dir = tempfile::tempdir().unwrap();
        let app = dir.path().join("Capture-TEST").join("NEXT Capture");
        fs::create_dir_all(&app).unwrap();
        let exe = app.join("NEXT Capture.exe");
        fs::copy(env!("CARGO_BIN_EXE_NEXT-Capture"), &exe).unwrap();
        Self {
            dir,
            exe,
            _serial: guard,
        }
    }

    fn run(&self, sandbox: &Path) -> Output {
        Command::new(&self.exe)
            .arg("--check")
            .env("SHADOWPLAY_NEXT_DATA", sandbox)
            .output()
            .unwrap()
    }

    fn check(&self, exit: i32) -> Value {
        let o = self.run(self.dir.path());
        assert_eq!(o.status.code(), Some(exit), "{o:?}");
        let v: Value = serde_json::from_slice(&o.stdout).unwrap();
        assert_eq!(v["channel"], "TEST");
        assert_eq!(v["canStart"], false);
        v
    }

    fn data(&self, status: &Value) -> PathBuf {
        self.dir
            .path()
            .join("Local/ShadowPlay NEXT TEST/NEXT Capture/Sessions")
            .join(status["windowsSessionId"].as_u64().unwrap().to_string())
    }
}

#[test]
fn r01_r03_boot_shutdown_restart_without_engine() {
    let t = Sandbox::new();
    let a = t.check(0);
    assert_eq!(a["runtimeState"], "Ready");
    assert_eq!(a["engineState"], "Unavailable");
    assert_eq!(a["recordingState"], "Idle");
    assert_eq!(a["revision"], 1);
    assert!(a["activeJob"].is_null() && a["lastResultJobId"].is_null());
    assert!(a["observedAt"].as_str().unwrap().ends_with('Z'));
    assert_eq!(a["reason"], "engine_unavailable");
    let root = t.data(&a);
    let file = root.join("config.json");
    let first = fs::read(&file).unwrap();
    assert_eq!(
        serde_json::from_slice::<Config>(&first).unwrap(),
        Config::default()
    );
    let b = t.check(0);
    assert_ne!(a["runtimeId"], b["runtimeId"]);
    assert_eq!(fs::read(&file).unwrap(), first);
    for folder in ["Journal", "Output/Synthetic"] {
        assert_eq!(fs::read_dir(root.join(folder)).unwrap().count(), 0);
    }
    let log = fs::read_to_string(root.join("Logs/capture.log")).unwrap();
    assert_eq!(log.matches("shutdown").count(), 2);
    assert!(!log.contains(&t.dir.path().display().to_string()));
    assert_eq!(fs::read_dir(t.exe.parent().unwrap()).unwrap().count(), 1);
}

#[test]
fn r02_instance_lease_and_settings_transaction() {
    // Run this test as a child in the TEST layout. Its Runtime is the first
    // owner and the real executable is the contender, with a different data root.
    if env::current_exe().unwrap().file_name().unwrap() != "owner-test.exe" {
        let t = Sandbox::new();
        let helper = t.exe.with_file_name("owner-test.exe");
        fs::copy(env::current_exe().unwrap(), &helper).unwrap();
        let child = Command::new(helper)
            .args([
                "--exact",
                "r02_instance_lease_and_settings_transaction",
                "--nocapture",
            ])
            .env("SHADOWPLAY_NEXT_DATA", t.dir.path())
            .output()
            .unwrap();
        assert!(child.status.success(), "{child:?}");
        assert_eq!(t.check(0)["configRevision"], 2);
        return;
    }
    let exe = env::current_exe()
        .unwrap()
        .with_file_name("NEXT Capture.exe");
    let root = PathBuf::from(env::var_os("SHADOWPLAY_NEXT_DATA").unwrap());
    let mut owner = Runtime::start().unwrap();
    let (large, _) = next_capture::ipc::process_request(&mut owner, &vec![0; 65537]);
    assert_eq!(large["error"]["code"], "message_too_large");
    for (wire, code) in [
        (
            r#"{"version":2,"requestId":"bad","command":"Start","body":{}}"#,
            "unsupported_version",
        ),
        (
            r#"{"version":1,"requestId":"bad","command":"Status","body":{"extra":true}}"#,
            "invalid_request",
        ),
        (
            r#"{"version":1,"requestId":"bad","command":"Stop","body":{"jobId":"a","jobId":"b"}}"#,
            "invalid_request",
        ),
        ("{", "invalid_request"),
    ] {
        let (reply, sub) = next_capture::ipc::process_request(&mut owner, wire.as_bytes());
        assert_eq!(reply["error"]["code"], code);
        assert!(!sub);
        assert_eq!(owner.status().revision, 1);
    }
    assert_eq!(owner.status().channel, "TEST");
    let before_revision = owner.status().revision;
    let untouched = root.join("contender");
    let child = Command::new(exe)
        .arg("--check")
        .env("SHADOWPLAY_NEXT_DATA", &untouched)
        .output()
        .unwrap();
    assert_eq!(child.status.code(), Some(3));
    assert!(String::from_utf8_lossy(&child.stderr).contains("already_running"));
    assert!(!untouched.exists());
    let old = owner.config().unwrap().clone();
    let mut next = old.clone();
    next.output_folder = "ทดสอบ".into();
    owner.update_config(next.clone()).unwrap();
    assert_eq!(owner.update_config(old), Err("config_conflict"));
    assert_eq!(owner.config().unwrap().config_revision, 2);
    assert_eq!(owner.status().revision, before_revision + 1);
    assert_eq!(owner.config().unwrap().output_folder, "ทดสอบ");
    let file = root
        .join("Local/ShadowPlay NEXT TEST/NEXT Capture/Sessions")
        .join(owner.status().windows_session_id.to_string())
        .join("config.json");
    let before = fs::read(&file).unwrap();
    let lock = fs::OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ)
        .open(&file)
        .unwrap();
    next.config_revision = 2;
    next.output_folder = "changed".into();
    assert_eq!(owner.update_config(next), Err("config_unwritable"));
    assert_eq!(fs::read(&file).unwrap(), before);
    assert_eq!(owner.status().config_revision, Some(2));
    drop(lock);
    owner.shutdown().unwrap();
    assert_eq!(
        owner.status().runtime_state,
        next_capture::State::ShuttingDown
    );
    assert_eq!(owner.update_config(Config::default()), Err("shutting_down"));
    let mut reopened = Runtime::start().unwrap();
    assert_ne!(reopened.status().runtime_id, owner.status().runtime_id);
    reopened.shutdown().unwrap();
}

#[test]
fn r04_corrupt_future_and_unsafe_settings_are_preserved() {
    let t = Sandbox::new();
    let root = t.data(&t.check(0));
    let file = root.join("config.json");
    let text = fs::read_to_string(&file).unwrap();
    let cases = [
        ("{secret_PRIVATE_MARKER".into(), "config_invalid"),
        (
            r#"{"schemaVersion":2,"token":"PRIVATE_MARKER"}"#.into(),
            "unsupported_config_version",
        ),
        (
            text.replace("\"systemAudio\": false", "\"systemAudio\": true"),
            "unsupported_plan",
        ),
        (
            text.replace("\"microphone\": false", "\"microphone\": true"),
            "unsupported_plan",
        ),
        (
            text.replace("\"configRevision\": 1", "\"configRevision\": 0"),
            "invalid_config_revision",
        ),
        (
            text.replace(
                "\"outputFolder\": \"Synthetic\"",
                "\"outputFolder\": \"../PRIVATE_MARKER\"",
            ),
            "invalid_output_folder",
        ),
        (
            text.replace("\"profile\":", "\"profile\":\"x\",\"profile\":"),
            "config_invalid",
        ),
        ("x".repeat(65537), "config_too_large"),
    ];
    for (bytes, code) in cases {
        fs::write(&file, &bytes).unwrap();
        let status = t.check(2);
        assert_eq!(status["runtimeState"], "Degraded");
        assert_eq!(status["reason"], code);
        assert_eq!(fs::read_to_string(&file).unwrap(), bytes);
    }
    assert!(!fs::read_to_string(root.join("Logs/capture.log"))
        .unwrap()
        .contains("PRIVATE_MARKER"));
}

#[test]
fn r04_journal_is_preserved_and_blocks_start() {
    let t = Sandbox::new();
    let root = t.data(&t.check(0));
    let old = root.join("Journal/incomplete.json");
    fs::write(&old, b"unfinished").unwrap();
    let status = t.check(2);
    assert_eq!(status["reason"], "journal_pending");
    assert_eq!(status["recordingState"], "Unknown");
    assert_eq!(status["engineState"], "Disconnected");
    assert_eq!(fs::read(old).unwrap(), b"unfinished");
}

#[test]
fn r05_reject_relative_paths_and_junctions_before_writes() {
    let t = Sandbox::new();
    for path in ["", "relative", r"C:relative", r"..\other", r"\\host\share"] {
        let o = t.run(Path::new(path));
        assert_eq!(o.status.code(), Some(1));
        assert!(String::from_utf8_lossy(&o.stderr).contains("invalid_data_root"));
    }
    let outside = tempfile::tempdir().unwrap();
    let link = t.dir.path().join("redirect");
    junction::create(outside.path(), &link).unwrap();
    let o = t.run(&link.join("child"));
    assert_eq!(o.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&o.stderr).contains("unsafe_path"));
    assert!(!t.dir.path().join("Local").exists());
    let root = t.data(&t.check(0));
    let logs = root.join("Logs");
    fs::rename(&logs, root.join("old")).unwrap();
    junction::create(outside.path(), &logs).unwrap();
    assert_eq!(t.run(t.dir.path()).status.code(), Some(1));
    assert_eq!(fs::read_dir(outside.path()).unwrap().count(), 0);
}

#[test]
fn r05_no_appends_through_hard_links() {
    let t = Sandbox::new();
    let root = t.data(&t.check(0));
    let log = root.join("Logs/capture.log");
    let contents = fs::read(&log).unwrap();
    fs::hard_link(&log, t.dir.path().join("other.log")).unwrap();
    let o = t.run(t.dir.path());
    assert!(!o.status.success());
    assert!(String::from_utf8_lossy(&o.stderr).contains("log_unavailable"));
    assert_eq!(fs::read(log).unwrap(), contents);
}

#[test]
fn r06_log_limit_and_unknown_arguments_are_private() {
    let t = Sandbox::new();
    let root = t.data(&t.check(0));
    let log = root.join("Logs/capture.log");
    let limit = 4 * 1024 * 1024;
    fs::OpenOptions::new()
        .write(true)
        .open(&log)
        .unwrap()
        .set_len(limit)
        .unwrap();
    t.check(0);
    assert_eq!(
        fs::metadata(root.join("Logs/capture.1.log")).unwrap().len(),
        limit
    );
    let before = fs::read(&log).unwrap();
    assert!((before.len() as u64) < limit);
    let output = Command::new(&t.exe)
        .arg("--PRIVATE_MARKER")
        .env("SHADOWPLAY_NEXT_DATA", t.dir.path())
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    assert_eq!(
        String::from_utf8_lossy(&output.stderr).trim(),
        "next_capture: invalid_arguments"
    );
    assert_eq!(fs::read(log).unwrap(), before);
}

#[test]
fn p6_legacy_config_changes_only_on_explicit_selection() {
    use std::io::{BufRead, BufReader};
    use std::process::Stdio;
    let t = Sandbox::new();
    let initial = t.check(0);
    assert_eq!(initial["engineId"], "duluka");
    assert_eq!(initial["encoder"], "nvenc");
    let root = t.data(&initial);
    let file = root.join("config.json");
    let old = Config {
        config_revision: 7,
        engine_id: "ffmpeg".into(),
        encoder: None,
        profile: "marker-30".into(),
        output_folder: "Old".into(),
        ..Config::default()
    };
    let bytes = serde_json::to_vec(&old).unwrap();
    fs::write(&file, &bytes).unwrap();
    let cli = t.exe.with_file_name("NEXT-Capture-CLI.exe");
    fs::copy(env!("CARGO_BIN_EXE_NEXT-Capture-CLI"), &cli).unwrap();
    let mut owner = OwnedChild(
        Command::new(&t.exe)
            .env("SHADOWPLAY_NEXT_DATA", t.dir.path())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap(),
    );
    let mut line = String::new();
    BufReader::new(owner.0.stdout.take().unwrap())
        .read_line(&mut line)
        .unwrap();
    let call = |args: &[&str], code: i32| {
        let output = Command::new(&cli).args(args).output().unwrap();
        assert_eq!(output.status.code(), Some(code), "{output:?}");
        serde_json::from_slice::<Value>(&output.stdout).unwrap()
    };
    assert_eq!(call(&["config"], 0)["data"]["engineId"], "ffmpeg");
    assert_eq!(
        call(&["plan"], 2)["data"]["requested"]["policy"]["encoders"][0],
        "libx264"
    );
    assert_eq!(fs::read(&file).unwrap(), bytes);
    let changed = call(&["select", "duluka", "nvenc"], 0);
    assert_eq!(changed["data"]["configRevision"], 8);
    assert_eq!(changed["data"]["outputFolder"], "Old");
    assert_eq!(changed["data"]["profile"], "h264");
    assert_eq!(
        call(&["plan"], 2)["data"]["requested"]["policy"]["encoders"][0],
        "nvenc"
    );
    assert_eq!(
        call(&["capabilities"], 0)["data"]["selectedEncoder"],
        "nvenc"
    );
    let s = call(&["status"], 0);
    assert_eq!(s["data"]["engineId"], "duluka");
    assert_eq!(s["data"]["canStart"], false);
    assert_eq!(call(&["start"], 2)["error"]["code"], "engine_unavailable");
    assert_eq!(fs::read_dir(root.join("Journal")).unwrap().count(), 0);
    drop(owner);
    assert_eq!(t.check(0)["configRevision"], 8);
}

#[test]
#[ignore = "Real NVENC synthetic video only; requires P12 worker path"]
fn p12_owned_worker_start_status_stop_result() {
    use std::{
        io::{BufRead, BufReader},
        process::Stdio,
        thread,
        time::{Duration, Instant},
    };
    let worker = PathBuf::from(env::var_os("NEXT_P12_WORKER").expect("NEXT_P12_WORKER"));
    let t = Sandbox::new();
    fs::copy(worker, t.exe.with_file_name("Duluka-Capture-Worker.exe")).unwrap();
    let cli = t.exe.with_file_name("NEXT-Capture-CLI.exe");
    fs::copy(env!("CARGO_BIN_EXE_NEXT-Capture-CLI"), &cli).unwrap();
    let mut owner = OwnedChild(
        Command::new(&t.exe)
            .arg("--synthetic-engine")
            .env("SHADOWPLAY_NEXT_DATA", t.dir.path())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap(),
    );
    let mut line = String::new();
    BufReader::new(owner.0.stdout.take().unwrap())
        .read_line(&mut line)
        .unwrap();
    let initial: Value = serde_json::from_str(&line).unwrap();
    assert_eq!(initial["canStart"], true);
    assert_eq!(initial["engineState"], "Ready");
    let call = |args: &[&str]| {
        let output = Command::new(&cli).args(args).output().unwrap();
        assert!(output.status.success(), "{args:?} {output:?}");
        serde_json::from_slice::<Value>(&output.stdout).unwrap()
    };
    let mut previous: Option<(String, String)> = None;
    for stop in [false, true] {
        let started = call(&["start"]);
        assert_eq!(started["status"], "Accepted");
        let job = started["data"]["jobId"].as_str().unwrap().to_owned();
        let deadline = Instant::now() + Duration::from_secs(18);
        let mut saw_recording = false;
        let mut session = String::new();
        let mut asked = false;
        let result = loop {
            assert!(Instant::now() < deadline, "P12 timeout {job}");
            let state = call(&["status"]);
            if state["data"]["recordingState"] == "Recording" {
                saw_recording = true;
                let active = &state["data"]["activeJob"];
                assert_eq!(active["jobId"], job);
                assert_eq!(active["source"], "Synthetic");
                let first_status = session.is_empty();
                session = active["sessionId"].as_str().unwrap().to_owned();
                if first_status {
                    let duplicate = Command::new(&cli).arg("start").output().unwrap();
                    assert_eq!(duplicate.status.code(), Some(2));
                    let rejection: Value = serde_json::from_slice(&duplicate.stdout).unwrap();
                    assert_eq!(rejection["error"]["code"], "busy");
                }
                if stop && !asked {
                    // A brief synthetic run, then explicit job-scoped Stop.
                    thread::sleep(Duration::from_millis(350));
                    let reply = call(&["stop", &job]);
                    assert_eq!(reply["status"], "Accepted");
                    asked = true;
                }
            }
            let value = call(&["result", &job]);
            if value["status"] == "Ok" {
                break value["data"].clone();
            }
            assert_eq!(value["status"], "Pending");
            thread::sleep(Duration::from_millis(50));
        };
        assert!(saw_recording);
        assert_eq!(result["jobId"], job);
        assert_eq!(result["sessionId"], session);
        assert_eq!(result["source"], "Synthetic");
        let repeated_stop = call(&["stop", &job]);
        assert_eq!(repeated_stop["status"], "Ok");
        assert_eq!(repeated_stop["data"]["sessionId"], session);
        assert_eq!(result["outcome"], "Saved", "{result}");
        assert_eq!(result["verification"]["level"], "FullDecode");
        assert_eq!(result["verification"]["passed"], true);
        let frames = result["verification"]["expectedFrames"].as_u64().unwrap();
        assert_eq!(result["verification"]["decodedFrames"], frames);
        assert_eq!(result["verification"]["audioTracks"], 0);
        if stop {
            assert!(asked && frames > 0 && frames < 60, "stop frames {frames}");
        } else {
            assert_eq!(frames, 60);
        }
        if let Some((j, s)) = &previous {
            assert_ne!(j, &job);
            assert_ne!(s, &session);
        }
        previous = Some((job.clone(), session.clone()));
        let file = t
            .data(&initial)
            .join("Output/Synthetic")
            .join(&job)
            .join("recording.mp4");
        assert!(file.metadata().unwrap().len() > 0);
        let runtime = initial["runtimeId"].as_str().unwrap();
        let receipt = call(&["gallery-receipt", runtime, &job, &session]);
        assert_eq!(receipt["status"], "Ok");
        let receipt = &receipt["data"];
        assert_eq!(receipt["runtimeId"], runtime);
        assert_eq!(receipt["jobId"], job);
        assert_eq!(receipt["sessionId"], session);
        assert_eq!(receipt["result"], result);
        assert_eq!(PathBuf::from(receipt["path"].as_str().unwrap()), file);
        assert_eq!(receipt["mediaIdentity"]["sizeBytes"], file.metadata().unwrap().len());
        let bad = Command::new(&cli).args(["gallery-receipt", runtime, &job, "foreign"]).output().unwrap();
        assert_eq!(bad.status.code(), Some(2));
        assert_eq!(serde_json::from_slice::<Value>(&bad.stdout).unwrap()["error"]["code"], "gallery_receipt_identity_mismatch");
        assert_eq!(
            result["outputs"][0]["relativePath"],
            format!("{job}/recording.mp4")
        );
        if let Some(dir) = env::var_os("NEXT_P12_PROOF_DIR") {
            let dst = PathBuf::from(dir);
            fs::create_dir_all(&dst).unwrap();
            let name = if stop { "stopped" } else { "complete" };
            fs::copy(&file, dst.join(format!("{name}.mp4"))).unwrap();
            fs::write(
                dst.join(format!("{name}.json")),
                serde_json::to_vec_pretty(&result).unwrap(),
            )
            .unwrap();
        }
        println!(
            "P12 {} job={} frames={} decoded={} bytes={}",
            if stop { "stop" } else { "complete" },
            job,
            frames,
            result["verification"]["decodedFrames"],
            file.metadata().unwrap().len()
        );
    }
    // Completed-journal recovery must not reopen the previous worker or record.
    owner.0.kill().unwrap();
    owner.0.wait().unwrap();
    let mut restarted = OwnedChild(
        Command::new(&t.exe)
            .env("SHADOWPLAY_NEXT_DATA", t.dir.path())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap(),
    );
    let mut line = String::new();
    BufReader::new(restarted.0.stdout.take().unwrap())
        .read_line(&mut line)
        .unwrap();
    let restored: Value = serde_json::from_str(&line).unwrap();
    assert_eq!(restored["recordingState"], "Idle");
    assert_eq!(restored["runtimeState"], "Ready");
    assert_ne!(restored["runtimeId"], initial["runtimeId"]);
    let (job, session) = previous.unwrap();
    let result = call(&["result", &job]);
    assert_eq!(result["data"]["sessionId"], session);
    assert_eq!(result["data"]["outcome"], "Saved");
    assert_eq!(call(&["status"])["data"]["activeJob"], Value::Null);
    let runtime = initial["runtimeId"].as_str().unwrap();
    let receipt = call(&["gallery-receipt", runtime, &job, &session]);
    assert_eq!(receipt["data"]["jobId"], job);
    let path = PathBuf::from(receipt["data"]["path"].as_str().unwrap());
    // This is only the fixture-generated synthetic file; change its length
    // after durable verification and confirm the old identity is rejected.
    use std::io::Write;
    fs::OpenOptions::new().append(true).open(&path).unwrap().write_all(b"changed").unwrap();
    let changed = Command::new(&cli).args(["gallery-receipt", runtime, &job, &session]).output().unwrap();
    assert_eq!(changed.status.code(), Some(2));
    assert_eq!(serde_json::from_slice::<Value>(&changed.stdout).unwrap()["error"]["code"], "gallery_media_changed");
    println!("P16 receipt: exact file verified; original runtime survives restart; changed file rejected");
    println!("P13 restart: completed result restored without worker launch");
}

#[test]
#[ignore = "Synthetic NVENC controller crash recovery"]
fn p12_controller_crash_recheck() {
    use std::{
        io::{BufRead, BufReader},
        process::Stdio,
        thread,
        time::{Duration, Instant},
    };
    let worker = PathBuf::from(env::var_os("NEXT_P12_WORKER").expect("NEXT_P12_WORKER"));
    let t = Sandbox::new();
    fs::copy(worker, t.exe.with_file_name("Duluka-Capture-Worker.exe")).unwrap();
    let cli = t.exe.with_file_name("NEXT-Capture-CLI.exe");
    fs::copy(env!("CARGO_BIN_EXE_NEXT-Capture-CLI"), &cli).unwrap();
    let boot = || {
        let mut owner = OwnedChild(
            Command::new(&t.exe)
                .arg("--synthetic-engine")
                .env("SHADOWPLAY_NEXT_DATA", t.dir.path())
                .stdout(Stdio::piped())
                .spawn()
                .unwrap(),
        );
        let mut line = String::new();
        BufReader::new(owner.0.stdout.take().unwrap())
            .read_line(&mut line)
            .unwrap();
        let initial: Value = serde_json::from_str(&line).unwrap();
        (owner, initial)
    };
    let (owner, initial) = boot();
    assert_eq!(initial["canStart"], true);
    assert_eq!(initial["engineState"], "Ready");
    let call = |args: &[&str]| {
        let output = Command::new(&cli).args(args).output().unwrap();
        assert!(output.status.success(), "{args:?} {output:?}");
        serde_json::from_slice::<Value>(&output.stdout).unwrap()
    };

    let started = call(&["start"]);
    let job = started["data"]["jobId"].as_str().unwrap();
    let dir = t.data(&initial).join("Output/Synthetic").join(job);
    let until = Instant::now() + Duration::from_secs(15);
    let session = loop {
        assert!(Instant::now() < until);
        let state = call(&["status"]);
        if state["data"]["recordingState"] == "Recording" {
            break state["data"]["activeJob"]["sessionId"].clone();
        }
        thread::sleep(Duration::from_millis(30));
    };
    thread::sleep(Duration::from_millis(350));
    drop(owner);
    while !dir.join("verified.bin").exists() {
        assert!(Instant::now() < until);
        thread::sleep(Duration::from_millis(50));
    }
    let path = dir.join("recording.mp4");
    let good = fs::read(&path).unwrap();
    fs::write(&path, b"bad").unwrap();
    let (blocked, status) = boot();
    assert_eq!(status["recordingState"], "Unknown", "{status}");
    assert_eq!(status["canStart"], false);
    drop(blocked);
    fs::write(&path, good).unwrap();
    for _ in 0..2 {
        let (controller, status) = boot();
        assert_eq!(status["canStart"], true, "{status}");
        let result = call(&["result", job]);
        assert_eq!(result["data"]["outcome"], "Partial", "{result}");
        assert_eq!(result["data"]["sessionId"], session);
        assert_eq!(result["data"]["verification"]["passed"], true);
        drop(controller);
    }
}

/// Simultaneous real Controller + synthetic-worker crash. The Windows Job
/// Object is created solely for the disposable owner and its future children.
#[test]
#[ignore = "Synthetic NVENC; kill only the isolated test job object"]
fn p12_both_processes_lost_without_receipt_never_restart(){
    use std::{io::{BufRead,BufReader},os::windows::io::{AsRawHandle,FromRawHandle,OwnedHandle},process::Stdio,thread,time::{Duration,Instant}};
    use windows_sys::Win32::System::JobObjects::{CreateJobObjectW,AssignProcessToJobObject,QueryInformationJobObject,TerminateJobObject,SetInformationJobObject,JobObjectExtendedLimitInformation,JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,JOBOBJECT_EXTENDED_LIMIT_INFORMATION,JobObjectBasicProcessIdList,JobObjectBasicAccountingInformation,JOBOBJECT_BASIC_ACCOUNTING_INFORMATION};
    let worker=PathBuf::from(env::var_os("NEXT_P12_WORKER").expect("NEXT_P12_WORKER"));
    let t=Sandbox::new();
    fs::copy(worker,t.exe.with_file_name("Duluka-Capture-Worker.exe")).unwrap();
    let cli=t.exe.with_file_name("NEXT-Capture-CLI.exe");
    fs::copy(env!("CARGO_BIN_EXE_NEXT-Capture-CLI"),&cli).unwrap();
    let boot=||{
        let mut child=OwnedChild(Command::new(&t.exe).arg("--synthetic-engine").env("SHADOWPLAY_NEXT_DATA",t.dir.path()).stdout(Stdio::piped()).spawn().unwrap());
        let mut line=String::new();BufReader::new(child.0.stdout.take().unwrap()).read_line(&mut line).unwrap();
        let initial:Value=serde_json::from_str(&line).unwrap();(child,initial)
    };
    let call=|args:&[&str],code:i32|{
        let o=Command::new(&cli).args(args).output().unwrap();assert_eq!(o.status.code(),Some(code),"{args:?} {o:?}");
        serde_json::from_slice::<Value>(&o.stdout).unwrap()
    };
    let (mut owner,initial)=boot();assert_eq!(initial["canStart"],true);
    let raw=unsafe{CreateJobObjectW(std::ptr::null(),std::ptr::null())};assert!(!raw.is_null());
    let group=unsafe{OwnedHandle::from_raw_handle(raw)};
    let mut limits=JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
    limits.BasicLimitInformation.LimitFlags=JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
    assert_ne!(unsafe{SetInformationJobObject(group.as_raw_handle(),JobObjectExtendedLimitInformation,(&limits as *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast(),std::mem::size_of_val(&limits) as u32)},0);
    assert_ne!(unsafe{AssignProcessToJobObject(group.as_raw_handle(),owner.0.as_raw_handle())},0,"only owned child may be assigned");
    let started=call(&["start"],0);let job=started["data"]["jobId"].as_str().unwrap();
    let dir=t.data(&initial).join("Output/Synthetic").join(job);
    let journal=t.data(&initial).join("Journal").join(format!("{job}.json"));
    let end=Instant::now()+Duration::from_secs(10);
    loop{assert!(Instant::now()<end,"synthetic recording not reached");let s=call(&["status"],0);
        if s["data"]["recordingState"]=="Recording"{break}
        thread::sleep(Duration::from_millis(15));
    }
    let mut accounting=JOBOBJECT_BASIC_ACCOUNTING_INFORMATION::default();
    let query=|stats:&mut JOBOBJECT_BASIC_ACCOUNTING_INFORMATION|unsafe{
        QueryInformationJobObject(group.as_raw_handle(),JobObjectBasicAccountingInformation,(stats as *mut JOBOBJECT_BASIC_ACCOUNTING_INFORMATION).cast(),std::mem::size_of::<JOBOBJECT_BASIC_ACCOUNTING_INFORMATION>() as u32,std::ptr::null_mut())
    };
    assert_ne!(query(&mut accounting),0);
    assert!(accounting.ActiveProcesses>=2 && accounting.ActiveProcesses<=4,"unexpected owned process-group size");
    // List all current job members; Windows may add a job-owned console host.
    // Validate the owner and worker by executable path before terminating only this job.
    let mut list=[0usize;32];
    assert_ne!(unsafe{QueryInformationJobObject(group.as_raw_handle(),JobObjectBasicProcessIdList,list.as_mut_ptr().cast(),std::mem::size_of_val(&list) as u32,std::ptr::null_mut())},0);
    let count=unsafe{*(list.as_ptr().cast::<u32>().add(1))} as usize;
    assert!(count>=2&&count<=4);
    let ids=&list[1..1+count];
    let owner_id=owner.0.id() as usize;assert!(ids.contains(&owner_id));
    use windows_sys::Win32::System::Threading::{OpenProcess,QueryFullProcessImageNameW,PROCESS_QUERY_LIMITED_INFORMATION};
    let mut verified_worker=false;
    for &pid in ids{
        let raw=unsafe{OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION,0,pid as u32)};
        assert!(!raw.is_null(),"job member disappeared");let process=unsafe{OwnedHandle::from_raw_handle(raw)};
        let mut buf=[0u16;32768];let mut len=buf.len() as u32;
        assert_ne!(unsafe{QueryFullProcessImageNameW(process.as_raw_handle(),0,buf.as_mut_ptr(),&mut len)},0);
        let real=PathBuf::from(String::from_utf16_lossy(&buf[..len as usize]));
        let name=real.file_name().unwrap().to_string_lossy();
        if pid==owner_id{assert_eq!(real,t.exe);}
        else if real==t.exe.with_file_name("Duluka-Capture-Worker.exe"){verified_worker=true;}
        else {
            let windows=PathBuf::from(env::var_os("SystemRoot").unwrap());
            assert!(name.eq_ignore_ascii_case("conhost.exe")&&real.parent().is_some_and(|p|p.to_string_lossy().eq_ignore_ascii_case(&windows.join("System32").to_string_lossy())),"unexpected private job member: {real:?}");
        }
        println!("owned process group member {name} {pid}");
    }
    assert!(verified_worker);
    assert_ne!(unsafe{TerminateJobObject(group.as_raw_handle(),99)},0);
    owner.0.wait().unwrap();drop(owner);
    loop{assert_ne!(query(&mut accounting),0);if accounting.ActiveProcesses==0{break} assert!(Instant::now()<end);thread::sleep(Duration::from_millis(25));}
    assert!(dir.join("pending.mp4").exists(),"must have actual pending synthetic output");
    assert!(!dir.join("verified.bin").exists());assert!(!dir.join("recording.mp4").exists());
    let original=fs::read(&journal).unwrap();
    for _ in 0..2{
        let (blocked,s)=boot();assert_eq!(s["recordingState"],"Unknown","{s}");assert_eq!(s["canStart"],false);
        let rejected=call(&["start"],2);assert_eq!(rejected["status"],"Rejected");
        assert_eq!(fs::read(&journal).unwrap(),original,"no rewrite/replay of original intent");
        assert_eq!(fs::read_dir(dir.parent().unwrap()).unwrap().count(),1,"no duplicate job");
        assert!(!dir.join("recording.mp4").exists());assert!(!dir.join("verified.bin").exists());
        drop(blocked);
    }
    println!("P12 both owned processes terminated; two restarts Unknown, Start rejected, original journal unchanged, zero Saved files");
}

#[test]
fn product_override_rejected_before_creating_data(){
    let t=tempfile::tempdir().unwrap();
    let root=t.path().join("ShadowPlay NEXT").join("NEXT Capture");fs::create_dir_all(&root).unwrap();
    let exe=root.join("NEXT Capture.exe");fs::copy(env!("CARGO_BIN_EXE_NEXT-Capture"),&exe).unwrap();
    let sandbox=t.path().join("Override");fs::create_dir(&sandbox).unwrap();
    let result=Command::new(&exe).arg("--check").env("SHADOWPLAY_NEXT_DATA",&sandbox).output().unwrap();
    assert!(!result.status.success());assert!(String::from_utf8_lossy(&result.stderr).contains("production_settings_override"));
    assert_eq!(fs::read_dir(&sandbox).unwrap().count(),0,"must reject before any writes");
}

#[test]
fn lifecycle_070_idle_shutdown(){
    use std::io::{BufRead,BufReader};
    use std::process::Stdio;
    use std::time::{Duration,Instant};
    use serde_json::json;
    if env::var_os("NEXT_CAPTURE_LIFECYCLE_HELPER").is_some(){
        let root=env::current_exe().unwrap().parent().unwrap().parent().unwrap().to_path_buf();
        let capture=root.join("NEXT Capture").join("NEXT Capture.exe");
        let gw=next_capture::ipc::GatewayClient::new(capture).unwrap();
        let s=gw.call("lifecycle-status","Status",json!({})).unwrap();assert_eq!(s["data"]["channel"],"TEST");
        assert_eq!(s["data"]["recordingState"],"Idle");assert!(s["data"]["activeJob"].is_null());
        let revision=s["data"]["revision"].as_u64().unwrap();
        let bad=gw.call("lifecycle-stale","ShutdownIdle",json!({"runtimeId":s["data"]["runtimeId"],"expectedRevision":revision+1})).unwrap();
        assert_eq!(bad["status"],"Rejected");assert_eq!(bad["error"]["code"],"stale_runtime_or_revision");
        let ok=gw.call("lifecycle-idle","ShutdownIdle",json!({"runtimeId":s["data"]["runtimeId"],"expectedRevision":revision})).unwrap();
        assert_eq!(ok["status"],"Ok");assert_eq!(ok["data"]["runtimeState"],"ShuttingDown");assert_eq!(ok["data"]["canStart"],false);return
    }
    let t=Sandbox::new();let root=t.exe.parent().unwrap().parent().unwrap();
    let owner_dir=root.join("NEXT Container");fs::create_dir(&owner_dir).unwrap();
    let helper=owner_dir.join("NEXT Container User.exe");fs::copy(env::current_exe().unwrap(),&helper).unwrap();
    let mut owner=OwnedChild(Command::new(&t.exe).env("SHADOWPLAY_NEXT_DATA",t.dir.path()).stdout(Stdio::piped()).spawn().unwrap());
    let mut line=String::new();BufReader::new(owner.0.stdout.take().unwrap()).read_line(&mut line).unwrap();
    let initial:Value=serde_json::from_str(&line).unwrap();assert_eq!(initial["channel"],"TEST");assert_eq!(initial["recordingState"],"Idle");
    let gw=next_capture::ipc::GatewayClient::new(t.exe.clone()).unwrap();
    let illegal=gw.call("unauthorized-shutdown","ShutdownIdle",json!({"runtimeId":initial["runtimeId"],"expectedRevision":initial["revision"]}));
    assert!(illegal.is_err()||illegal.unwrap()["status"]!="Ok");
    assert!(owner.0.try_wait().unwrap().is_none());
    let output=Command::new(helper).args(["--exact","lifecycle_070_idle_shutdown","--nocapture"]).env("NEXT_CAPTURE_LIFECYCLE_HELPER","1").output().unwrap();
    assert!(output.status.success(),"{output:?}");
    let end=Instant::now()+Duration::from_secs(5);
    loop {if let Some(code)=owner.0.try_wait().unwrap(){assert!(code.success());break}assert!(Instant::now()<end,"owner did not shut down");std::thread::sleep(Duration::from_millis(30));}
    let log=fs::read_to_string(t.data(&initial).join("Logs/capture.log")).unwrap();assert!(log.contains("shutdown"));
    assert_eq!(fs::read_dir(t.data(&initial).join("Journal")).unwrap().count(),0);
    println!("Authorized Container User requested idle close; unauthorized caller denied; clean process exit and no job.");
}
