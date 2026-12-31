use super::*;
use serde_json::Value;
use std::{
    fs,
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc,
    },
};
use tempfile::TempDir;
use time::OffsetDateTime;
mod engine;

#[derive(Clone, Default)]
struct FakeClock(Arc<AtomicU64>);
impl Clock for FakeClock {
    fn now(&self) -> Stamp {
        let ms = self.0.load(Ordering::Relaxed);
        let utc = OffsetDateTime::UNIX_EPOCH + time::Duration::milliseconds(ms as i64);
        Stamp {
            ms,
            utc: utc
                .format(&time::format_description::well_known::Rfc3339)
                .unwrap(),
        }
    }
}

struct Fixture {
    manager: SessionManager,
    dir: TempDir,
    clock: FakeClock,
}

fn start(id: &str, revision: u64) -> Request {
    Request {
        request_id: id.into(),
        command: Command::Start(Start {
            runtime_id: "R1".into(),
            expected_revision: revision,
            expected_config_revision: 1,
            kind: JobKind::ManualRecording,
        }),
    }
}

fn stop(id: &str, job: &str) -> Request {
    Request {
        request_id: id.into(),
        command: Command::Stop { job_id: job.into() },
    }
}

impl Fixture {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let mut manager = SessionManager::new(
            "R1".into(),
            "TEST",
            1,
            Some(Config::default()),
            None,
            dir.path().into(),
        );
        // Only this private fixture enables the effect port. No adapter, process,
        // device or media is created. All callbacks are delivered explicitly.
        manager.nvenc_state = EngineState::Ready;
        let clock = FakeClock::default();
        manager.clock = Box::new(clock.clone());
        Self {
            manager,
            dir,
            clock,
        }
    }

    fn tick(&self, delta: u64) {
        self.clock.0.fetch_add(delta, Ordering::Relaxed);
    }
    fn read(&self, id: &str, ext: &str) -> Value {
        let file = self.dir.path().join(format!("{id}.{ext}"));
        serde_json::from_slice(&fs::read(file).unwrap()).unwrap()
    }
    fn begin(&mut self, id: &str) -> String {
        let request = start(id, self.manager.revision);
        let Reply::Accepted { job_id } = self.manager.dispatch(request).unwrap() else {
            panic!()
        };
        job_id
    }
    fn launch(&mut self, id: &str) -> Binding {
        let job = self.begin(id);
        let Some(Action::Launch(binding, config)) = self.manager.poll().unwrap() else {
            panic!()
        };
        assert_eq!(job, binding.job_id);
        assert_eq!(config, Config::default());
        self.manager
            .bind_session(&job, &format!("engine-{job}"))
            .unwrap()
    }
}

#[cfg(feature = "dev-synthetic-smoke")]
#[test]
fn dev_smoke_expires_without_a_start_and_never_accepts_modified_settings() {
    let mut f = Fixture::new();
    let m = &mut f.manager;
    assert!(m.arm_dev_smoke().is_err());
    m.owner.channel = "Product".into();
    assert!(m.arm_dev_smoke().is_err());
    m.owner.channel = "DEV".into();
    m.nvenc_state = EngineState::Unavailable;
    m.config.as_mut().unwrap().microphone = true;
    assert!(m.arm_dev_smoke().is_err());
    m.config = Some(Config::default());
    m.arm_dev_smoke().unwrap();
    assert!(m.status().can_start);
    f.tick(60_000);
    let m = &mut f.manager;
    assert!(!m.status().can_start);
    assert_eq!(m.dispatch(start("late", m.revision)), Err("engine_unavailable"));
    let revision = m.revision;
    m.expire_dev_smoke();
    assert!(m.revision > revision);
    assert!(m.arm_dev_smoke().is_err());
}

#[cfg(feature = "dev-synthetic-smoke")]
#[test]
fn dev_smoke_consumes_one_acceptance_and_preserves_receipts() {
    let mut f = Fixture::new();
    let m = &mut f.manager;
    m.owner.channel = "DEV".into();
    m.nvenc_state = EngineState::Unavailable;
    m.arm_dev_smoke().unwrap();
    let request = start("first", m.revision);
    let reply = m.dispatch(request.clone()).unwrap();
    let Reply::Accepted { ref job_id } = reply else { panic!() };
    assert_eq!(m.dispatch(request), Ok(reply.clone()));
    m.dispatch(stop("cancel", job_id)).unwrap();
    assert!(!m.status().can_start);
    assert_eq!(m.dispatch(start("second", m.revision)), Err("engine_unavailable"));
    assert!(m.arm_dev_smoke().is_err());
}

#[test]
fn s01_retries_conflicts_and_stale_preconditions() {
    let mut f = Fixture::new();
    let m = &mut f.manager;
    let mut old = start("old-runtime", 1);
    if let Command::Start(s) = &mut old.command {
        s.runtime_id = "old".into();
    }
    assert_eq!(m.dispatch(old), Err("stale_runtime"));
    assert_eq!(m.dispatch(start("old-runtime", 1)), Err("request_conflict"));
    assert_eq!(m.dispatch(start("old-snapshot", 0)), Err("stale_revision"));
    let mut stale = start("old-config", 1);
    if let Command::Start(s) = &mut stale.command {
        s.expected_config_revision = 5;
    }
    assert_eq!(m.dispatch(stale), Err("config_conflict"));
    assert_eq!(m.dispatch(start("../bad", 1)), Err("invalid_request"));
    assert_eq!(m.dispatch(stop("B", "missing")), Err("job_not_found"));
    assert_eq!(m.status().revision, 1);
    let reply = m.dispatch(start("A", 1)).unwrap();
    assert_eq!(m.dispatch(start("A", 1)), Ok(reply));
    assert_eq!(m.dispatch(start("A", 2)), Err("request_conflict"));
    assert_eq!(m.dispatch(stop("A", "job")), Err("request_conflict"));
    assert_eq!(m.dispatch(start("C", 1)), Err("busy"));
    assert_eq!(m.dispatch(start("C", 2)), Err("request_conflict"));
    assert_eq!(m.revision, 2);
    assert_eq!(fs::read_dir(f.dir.path()).unwrap().count(), 1);
    assert!(matches!(m.poll(), Ok(Some(Action::Launch(..)))));
    assert_eq!(m.poll(), Ok(None));
}

#[test]
fn s01_single_writer_serializes_two_clients() {
    let f = Fixture::new();
    let shared = std::sync::Mutex::new(f.manager);
    let barrier = std::sync::Barrier::new(2);
    let replies = std::thread::scope(|scope| {
        let clients = ["A", "B"].map(|id| {
            scope.spawn({
                let shared = &shared;
                let barrier = &barrier;
                move || {
                    barrier.wait();
                    shared.lock().unwrap().dispatch(start(id, 1))
                }
            })
        });
        clients.map(|c| c.join().unwrap())
    });
    assert_eq!(replies.iter().filter(|r| r.is_ok()).count(), 1);
    assert_eq!(replies.iter().filter(|r| **r == Err("busy")).count(), 1);
    assert_eq!(fs::read_dir(f.dir.path()).unwrap().count(), 1);
}

#[test]
fn s02_cancel_before_launch_is_terminal_without_effect() {
    let mut f = Fixture::new();
    let id = f.begin("A");
    let req = stop("B", &id);
    let ack = f.manager.dispatch(req.clone()).unwrap();
    assert_eq!(f.manager.dispatch(req), Ok(ack));
    assert_eq!(f.manager.poll(), Ok(None));
    let outcome = f.manager.get_result(&id).unwrap().unwrap();
    assert_eq!(outcome.outcome, Outcome::Cancelled);
    assert!(outcome.session_id.is_none());
    assert_eq!(f.read(&id, "json")["result"]["outcome"], "Cancelled");
    assert_eq!(f.manager.status().recording_state, R::Idle);
    assert_eq!(f.manager.dispatch(start("stale", 1)), Err("stale_revision"));
}

#[test]
fn s02_late_progress_cannot_revive_stopped_job_or_touch_next_job() {
    let mut f = Fixture::new();
    let a = f.launch("A");
    let stop_a = stop("B", &a.job_id);
    let receipt = f.manager.dispatch(stop_a.clone()).unwrap();
    assert_eq!(f.manager.observe(&a, Signal::Progress), Err("stale_event"));
    assert_eq!(f.manager.status().recording_state, R::Stopping);
    assert_eq!(f.read(&a.job_id, "json")["stopRequested"], true);
    assert_eq!(f.manager.poll().unwrap(), Some(Action::Stop(a.clone())));
    assert_eq!(f.manager.dispatch(stop_a.clone()), Ok(receipt.clone()));
    assert!(f.manager.dispatch(stop("B2", &a.job_id)).is_ok());
    assert_eq!(f.manager.poll(), Ok(None));
    f.manager.observe(&a, Signal::ConfirmedNotStarted).unwrap();
    let b = f.launch("C");
    let revision = f.manager.revision;
    assert_eq!(f.manager.dispatch(stop_a), Ok(receipt));
    assert!(
        matches!(f.manager.dispatch(stop("B3",&a.job_id)),Ok(Reply::Completed(r)) if r.outcome==Outcome::Cancelled)
    );
    for signal in [
        Signal::Progress,
        Signal::ConfirmedEnded,
        Signal::Disconnected,
        Signal::ConfirmedNotStarted,
    ] {
        assert_eq!(f.manager.observe(&a, signal), Err("stale_event"));
    }
    let wrong = Binding {
        job_id: b.job_id.clone(),
        session_id: a.session_id,
    };
    assert_eq!(
        f.manager.observe(&wrong, Signal::Progress),
        Err("stale_event")
    );
    assert_eq!(f.manager.revision, revision);
    f.manager.observe(&b, Signal::Progress).unwrap();
    assert_eq!(f.manager.status().recording_state, R::Recording);
}

#[test]
fn s02_start_timeout_bounds_probes_and_blocks_until_identity_confirmed() {
    let mut f = Fixture::new();
    let a = f.launch("A");
    f.tick(9999);
    assert_eq!(f.manager.poll(), Ok(None));
    f.tick(1);
    assert_eq!(f.manager.poll().unwrap(), Some(Action::Probe(a.clone())));
    let s = f.manager.status();
    assert_eq!(
        (
            s.runtime_state,
            s.engine_state,
            s.recording_state,
            s.can_start
        ),
        (State::Ready, EngineState::Disconnected, R::Unknown, false)
    );
    assert_eq!(
        f.manager.dispatch(start("B", s.revision)),
        Err("state_unknown")
    );
    f.manager.dispatch(stop("stop", &a.job_id)).unwrap();
    assert_eq!(f.manager.observe(&a, Signal::Progress), Err("stale_event"));
    for delay in [1000, 2000, 4000] {
        f.tick(delay - 1);
        assert_eq!(f.manager.poll(), Ok(None));
        f.tick(1);
        assert_eq!(f.manager.poll().unwrap(), Some(Action::Probe(a.clone())));
    }
    for delay in [1, 2999, 50_000] {
        f.tick(delay);
        assert_eq!(f.manager.poll(), Ok(None));
    }
    assert_eq!(f.manager.status().recording_state, R::Unknown);
    f.manager.observe(&a, Signal::ConfirmedRunning).unwrap();
    assert_eq!(f.manager.status().recording_state, R::Stopping);
    assert_eq!(f.manager.poll().unwrap(), Some(Action::Stop(a.clone())));
    f.tick(15_000);
    assert_eq!(f.manager.poll().unwrap(), Some(Action::Probe(a.clone())));
    f.manager.observe(&a, Signal::ConfirmedEnded).unwrap();
    assert_eq!(f.manager.status().recording_state, R::Verifying);
    f.tick(30_000);
    f.manager.poll().unwrap();
    assert_eq!(
        f.manager.get_result(&a.job_id).unwrap().unwrap().outcome,
        Outcome::Unverified
    );
}

#[test]
fn snapshot_freezes_config_clock_and_reports_result_only_after_commit() {
    let mut f = Fixture::new();
    let id = f.begin("A");
    let original = f.read(&id, "json");
    assert_eq!(original["stage"], "Accepted");
    assert_eq!(
        original["acceptedCommands"][0]["body"]["expectedRevision"],
        1
    );
    assert_eq!(original["sequence"], 1);
    assert_eq!(f.manager.get_result(&id), Ok(None));
    assert_eq!(f.manager.close(), Err("busy"));
    f.manager.config.as_mut().unwrap().config_revision = 2;
    let Some(Action::Launch(a, cfg)) = f.manager.poll().unwrap() else {
        panic!()
    };
    assert_eq!(cfg.config_revision, 1);
    assert_eq!(f.read(&id, "json")["stage"], "LaunchIntent");
    assert_eq!(f.read(&id, "previous"), original);
    let s = f.manager.status();
    assert_eq!(s.recording_state, R::Starting);
    assert_eq!(s.config_revision, Some(2));
    assert_eq!(s.active_job.unwrap().config_revision, 1);
    let a = f.manager.bind_session(&a.job_id, "native-1").unwrap();
    f.tick(100);
    f.manager.observe(&a, Signal::Progress).unwrap();
    f.tick(50);
    f.manager.observe(&a, Signal::SourceLost).unwrap();
    assert_eq!(f.manager.status().engine_state, EngineState::Recovering);
    f.tick(500);
    f.manager.observe(&a, Signal::Progress).unwrap();
    assert_eq!(f.manager.status().active_job.unwrap().elapsed_ms, Some(550));
    f.manager.dispatch(stop("B", &id)).unwrap();
    f.manager.poll().unwrap();
    for sig in [Signal::Draining, Signal::Finalizing] {
        f.manager.observe(&a, sig).unwrap();
    }
    assert_eq!(
        f.manager.observe(&a, Signal::ConfirmedEnded).unwrap(),
        Some(Action::Verify(a.clone()))
    );
    f.tick(100);
    assert_eq!(f.manager.status().active_job.unwrap().elapsed_ms, Some(550));
    assert!(f.manager.status().last_result_job_id.is_none());
    f.manager
        .observe(&a, Signal::VerificationUnavailable)
        .unwrap();
    let s = f.manager.status();
    assert_eq!(s.last_result_job_id.as_deref(), Some(id.as_str()));
    assert!(s.can_start);
    assert_eq!(s.recording_state, R::Idle);
    let final_row = f.read(&id, "json");
    assert_eq!(final_row["stage"], "Completed");
    assert_eq!(final_row["result"]["outcome"], "Unverified");
    assert_eq!(
        final_row["result"],
        serde_json::to_value(f.manager.get_result(&id).unwrap()).unwrap()
    );
    assert_eq!(final_row["acceptedCommands"][1]["body"]["jobId"], id);
    assert_eq!(f.read(&id, "previous")["stage"], "Verifying");
}

#[test]
fn broken_journal_blocks_acknowledgement_launch_and_result() {
    let mut f = Fixture::new();
    let job = f.begin("A");
    let path = f.dir.path().join(format!("{job}.json"));
    fs::write(&path, b"interrupted").unwrap();
    assert_eq!(f.manager.poll(), Err("journal_conflict"));
    assert_eq!(f.manager.status().runtime_state, State::Degraded);
    assert_eq!(f.manager.status().recording_state, R::Preparing);
    assert_eq!(fs::read(path).unwrap(), b"interrupted");

    let mut f = Fixture::new();
    let a = f.launch("A");
    f.manager.observe(&a, Signal::Progress).unwrap();
    f.manager.observe(&a, Signal::ConfirmedEnded).unwrap();
    fs::write(
        f.dir.path().join(format!("{}.json", a.job_id)),
        b"interrupted",
    )
    .unwrap();
    assert_eq!(
        f.manager.observe(&a, Signal::InvalidMedia),
        Err("journal_conflict")
    );
    assert!(f.manager.status().last_result_job_id.is_none());
    assert_eq!(f.manager.get_result(&a.job_id), Ok(None));
    assert!(!f.manager.status().can_start);

    let mut f = Fixture::new();
    fs::remove_dir(f.dir.path()).unwrap();
    assert_eq!(
        f.manager.dispatch(start("A", 1)),
        Err("journal_unavailable")
    );
    assert_eq!(f.manager.poll(), Ok(None));
    assert!(!f.manager.status().can_start);
}

#[test]
fn failed_journal_does_not_prevent_a_targeted_emergency_stop() {
    let mut f = Fixture::new();
    let a = f.launch("A");
    f.manager.observe(&a, Signal::Progress).unwrap();
    fs::write(f.dir.path().join(format!("{}.json", a.job_id)), b"damaged").unwrap();
    assert_eq!(
        f.manager.dispatch(stop("B", &a.job_id)),
        Err("journal_conflict")
    );
    assert_eq!(f.manager.poll(), Ok(Some(Action::Stop(a))));
    assert_eq!(f.manager.poll(), Ok(None));
    assert!(!f.manager.status().can_start);
}

#[test]
fn cache_eviction_retains_original_start_and_stop() {
    let mut f = Fixture::new();
    let id = f.begin("first");
    f.manager.dispatch(stop("stop", &id)).unwrap();
    for i in 0..CACHE_LIMIT + 1 {
        f.manager.dispatch(stop(&format!("other{i}"), &id)).unwrap();
    }
    let expected = Ok(Reply::Accepted { job_id: id.clone() });
    assert_eq!(f.manager.dispatch(start("first", 1)), expected);
    assert_eq!(f.manager.dispatch(stop("stop", &id)), expected);
    assert_eq!(f.manager.receipts.len(), CACHE_LIMIT);
    assert!(f.manager.active.is_none());
}

#[test]
fn s02_callback_cannot_beat_expired_deadline_between_polls() {
    let mut f = Fixture::new();
    let binding = f.launch("A");
    f.tick(START_MS);
    assert_eq!(
        f.manager.observe(&binding, Signal::Progress),
        Err("stale_event")
    );
    assert_eq!(f.manager.status().recording_state, R::Unknown);
    assert_eq!(
        f.manager.poll().unwrap(),
        Some(Action::Probe(binding.clone()))
    );
    f.manager
        .observe(&binding, Signal::ConfirmedNotStarted)
        .unwrap();
    let result = f.manager.get_result(&binding.job_id).unwrap().unwrap();
    assert_eq!(result.outcome, Outcome::Failed);
    assert!(result.outputs.is_empty());
}

#[test]
fn disconnect_preserves_identity_and_requires_explicit_reconciliation() {
    let mut f = Fixture::new();
    let b = f.launch("A");
    f.manager.observe(&b, Signal::Progress).unwrap();
    f.tick(600);
    let original = f.manager.status().active_job.unwrap();
    f.manager.observe(&b, Signal::Disconnected).unwrap();
    f.tick(1000);
    assert_eq!(f.manager.status().active_job.unwrap().elapsed_ms, None);
    assert_eq!(f.manager.observe(&b, Signal::Progress), Err("stale_event"));
    assert_eq!(
        f.manager.observe(&b, Signal::ConfirmedNotStarted),
        Err("stale_event")
    );
    f.manager.observe(&b, Signal::ConfirmedRunning).unwrap();
    let resumed = f.manager.status().active_job.unwrap();
    assert_eq!(original.started_at, resumed.started_at);
    assert_eq!(original.session_id, resumed.session_id);
    assert_eq!(resumed.elapsed_ms, Some(1600));
    f.manager.observe(&b, Signal::ConfirmedEnded).unwrap();
    f.manager.observe(&b, Signal::InvalidMedia).unwrap();
    assert_eq!(
        f.manager.get_result(&b.job_id).unwrap().unwrap().outcome,
        Outcome::Failed
    );
    assert_eq!(
        f.manager.observe(&b, Signal::ConfirmedEnded),
        Err("stale_event")
    );
}

#[test]
fn production_runtime_never_offers_an_unwired_engine() {
    let mut f = Fixture::new();
    f.manager.nvenc_state = EngineState::Unavailable;
    assert_eq!(f.manager.dispatch(start("A", 1)), Err("engine_unavailable"));
    assert_eq!(f.manager.poll().unwrap(), None);
    assert_eq!(fs::read_dir(f.dir.path()).unwrap().count(), 0);
}

#[test]
fn p6_adapter_owns_session_and_stop_survives_late_ack() {
    let mut f = Fixture::new();
    let id = f.begin("start");
    let Some(Action::Launch(pending, config)) = f.manager.poll().unwrap() else {
        panic!()
    };
    assert_eq!(config.encoder.as_deref(), Some("nvenc"));
    assert!(pending.session_id.is_none());
    assert_eq!(
        f.manager.observe(&pending, Signal::Progress),
        Err("stale_event")
    );
    assert_eq!(
        f.manager.bind_session("other", "native"),
        Err("stale_event")
    );
    f.manager.dispatch(stop("stop", &id)).unwrap();
    assert_eq!(
        f.manager.poll().unwrap(),
        Some(Action::Stop(pending.clone()))
    );
    let bound = f.manager.bind_session(&id, "native").unwrap();
    let revision = f.manager.status().revision;
    assert_eq!(f.manager.bind_session(&id, "native").unwrap(), bound);
    assert_eq!(
        f.manager.bind_session(&id, "other"),
        Err("session_conflict")
    );
    assert_eq!(f.manager.status().revision, revision);
    assert_eq!(
        f.manager.observe(&pending, Signal::ConfirmedNotStarted),
        Err("stale_event")
    );
    assert_eq!(f.manager.poll().unwrap(), Some(Action::Stop(bound.clone())));
    f.manager.observe(&bound, Signal::ConfirmedEnded).unwrap();
    f.manager
        .observe(&bound, Signal::VerificationUnavailable)
        .unwrap();
    let result = f.manager.get_result(&id).unwrap().unwrap();
    assert_eq!(result.session_id.as_deref(), Some("native"));
    assert_eq!(result.encoder.as_deref(), Some("nvenc"));
    assert_eq!(result.outcome, Outcome::Unverified);
}

#[test]
fn p6_ready_nvenc_cannot_start_legacy_job() {
    let mut f = Fixture::new();
    f.manager.config = Some(Config {
        engine_id: "ffmpeg".into(),
        profile: "marker-30".into(),
        encoder: None,
        ..Config::default()
    });
    assert!(!f.manager.status().can_start);
    assert_eq!(f.manager.dispatch(start("a", 1)), Err("engine_unavailable"));
    assert_eq!(f.manager.poll().unwrap(), None);
}

#[test]
fn p12_result_requires_matching_binding_and_full_decode() {
    let mut f = Fixture::new();
    let key = f.launch("p12-start");
    assert_eq!(
        f.manager.adapter_verified(&key, 60, 60, 20_000_000, 0, None),
        Err("stale_event")
    );
    f.manager.observe(&key, Signal::Progress).unwrap();
    f.manager.observe(&key, Signal::ConfirmedEnded).unwrap();
    let wrong = Binding {
        job_id: key.job_id.clone(),
        session_id: Some("foreign".into()),
    };
    assert_eq!(
        f.manager.adapter_verified(&wrong, 60, 60, 20_000_000, 0, None),
        Err("stale_event")
    );
    assert_eq!(
        f.manager.adapter_verified(&key, 60, 59, 20_000_000, 0, None),
        Err("invalid_media")
    );
    assert_eq!(
        f.manager.adapter_verified(&key, 60, 60, 20_000_000, 1, None),
        Err("invalid_media")
    );
    assert!(f.manager.get_result(&key.job_id).unwrap().is_none());
    f.manager
        .adapter_verified(&key, 60, 60, 19_999_999, 0, None)
        .unwrap();
    let result = f.manager.get_result(&key.job_id).unwrap().unwrap();
    assert_eq!(result.outcome, Outcome::Saved);
    assert_eq!(result.source, "Synthetic");
    assert_eq!(result.verification.level, VerificationLevel::FullDecode);
    assert_eq!(
        f.read(&key.job_id, "json")["result"]["verification"]["decodedFrames"],
        60
    );
}

#[test]
fn p12_failure_never_publishes_and_stale_completion_is_rejected() {
    let mut f = Fixture::new();
    let key = f.launch("p12-fail");
    f.manager
        .adapter_terminal(&key, false, "worker_disconnected")
        .unwrap();
    let result = f.manager.get_result(&key.job_id).unwrap().unwrap();
    assert_eq!(result.outcome, Outcome::Failed);
    assert!(result.outputs.is_empty());
    assert_eq!(
        f.manager.adapter_verified(&key, 60, 60, 20_000_000, 0, None),
        Err("stale_event")
    );
}

#[test]
fn p16_gallery_receipt_is_bound_to_original_job_not_active_state() {
    let mut f = Fixture::new();
    let a = f.launch("gallery-a");
    f.manager.observe(&a, Signal::Progress).unwrap();
    f.manager.observe(&a, Signal::ConfirmedEnded).unwrap();
    let identity = platform::MediaIdentity {
        volume_serial: 7, file_index: "000000000000abcd".into(),
        last_write: "0000000000001234".into(), size_bytes: 42,
    };
    f.manager.adapter_verified(&a, 60, 60, 20_000_000, 0, Some(identity.clone())).unwrap();
    let session = a.session_id.as_deref().unwrap();
    assert!(f.manager.gallery_binding("wrong", &a.job_id, session).is_err());
    assert!(f.manager.gallery_binding("R1", &a.job_id, "wrong").is_err());
    let b = f.launch("gallery-b");
    f.manager.observe(&b, Signal::Progress).unwrap();
    let (_, result, got) = f.manager.gallery_binding("R1", &a.job_id, session).unwrap();
    assert_eq!(got, identity);
    assert_eq!(result.job_id, a.job_id);
    assert_eq!(f.manager.status().active_job.unwrap().job_id, b.job_id);
    let keys = f.manager.gallery_receipt_keys();
    assert_eq!(keys.len(), 1);
    assert_eq!(keys[0]["jobId"], a.job_id);
    assert_eq!(keys[0]["runtimeId"], "R1");
    assert!(keys[0].get("path").is_none());
    assert!(f.manager.gallery_binding("R1", &b.job_id, b.session_id.as_deref().unwrap()).is_err());
    f.manager.adapter_terminal(&b, false, "worker_failed").unwrap();
    assert!(f.manager.gallery_binding("R1", &b.job_id, b.session_id.as_deref().unwrap()).is_err());
    let mut restarted = SessionManager::new("R2".into(), "TEST", 1, Some(Config::default()), None, f.dir.path().into());
    restarted.restore_completed().unwrap();
    assert_eq!(restarted.gallery_binding("R1", &a.job_id, session).unwrap().2, identity);
    assert!(restarted.gallery_binding("R2", &a.job_id, session).is_err());
}

#[test]
fn p16_old_saved_without_identity_is_not_gallery_receipt() {
    let mut f = Fixture::new();
    let a = f.launch("gallery-legacy");
    f.manager.observe(&a, Signal::Progress).unwrap();
    f.manager.observe(&a, Signal::ConfirmedEnded).unwrap();
    f.manager.adapter_verified(&a, 60, 60, 20_000_000, 0, None).unwrap();
    assert_eq!(f.manager.get_result(&a.job_id).unwrap().unwrap().outcome, Outcome::Saved);
    assert!(f.manager.gallery_binding("R1", &a.job_id, a.session_id.as_deref().unwrap()).is_err());
}

#[cfg(feature="dev-manual")]
#[test]
fn manual_clip_requires_exact_dev_target_and_decoded_video() {
    for (system,mic,separate,expected) in [(false,false,false,0),(true,false,false,1),(false,true,false,1),(true,true,false,1),(true,true,true,2)] { manual_audio_case(system,mic,separate,expected); }
}
#[cfg(feature="dev-manual")]
fn manual_audio_case(system:bool,mic:bool,separate:bool,expected:u64) {
    let mut f=Fixture::new();
    let mut p=desktop_plan();
    if mic {let mut v=duluka_control::ManualVideoSettings::default();v.capture_cursor=true;v.audio.mic_enabled=true;v.audio.mic_endpoint_id=Some("fixture-mic".into());v.audio.tracks=if separate{duluka_control::AudioTracks::Separate}else{duluka_control::AudioTracks::Single};p.video=Some(v)}
    let m=&mut f.manager;
    m.config=Some(Config{source:"Desktop".into(),desktop_test:Some(p.clone()),..Config::default()});
    m.config.as_mut().unwrap().system_audio=system;m.config.as_mut().unwrap().microphone=mic;
    assert_eq!(m.config.as_ref().unwrap().validate().is_err(),system||mic);
    assert_eq!(m.config.as_ref().unwrap().manual_audio_tracks(),expected);
    m.owner.channel="DEV".into();
    assert!(!m.status().can_start);
    m.manual_target=Some(p.clone());
    assert!(m.status().can_start);
    m.owner.channel="Product".into();
    assert!(!m.status().can_start);
    m.owner.channel="DEV".into();
    let Reply::Accepted{job_id}=m.dispatch(start("dev",m.revision)).unwrap() else{panic!()};
    let Some(Action::Launch(_, _))=m.poll().unwrap() else {panic!()};
    let b=m.bind_session(&job_id,"real-video").unwrap();
    m.observe(&b,Signal::Progress).unwrap();
    f.clock.0.store(3_600_000,Ordering::Relaxed);
    assert!(m.poll().unwrap().is_none());
    assert_eq!(m.status().recording_state,RecordingState::Recording);
    m.dispatch(stop("end",&job_id)).unwrap();
    assert!(matches!(m.poll().unwrap(),Some(Action::Stop(_))));
    m.observe(&b,Signal::ConfirmedEnded).unwrap();
    let id=platform::MediaIdentity{volume_serial:1,file_index:"0000000000001234".into(),last_write:"0000000000005678".into(),size_bytes:123};
    assert!(m.adapter_desktop_verified(&b,&p,20,19,8_000_000,0,400_000,0,[0,0],Some(id.clone())).is_err());
    f.clock.0.store(3_720_000,Ordering::Relaxed);
    m.poll().unwrap();
    assert!(m.adapter_desktop_verified(&b,&p,108_000,108_000,36_000_000_000,(expected+1)%3,40_000_000,0,[0,0],Some(id.clone())).is_err());
    m.adapter_desktop_verified(&b,&p,108_000,108_000,36_000_000_000,expected,40_000_000,0,[0,0],Some(id)).unwrap();
    assert!(m.status().can_start);
    let mut restored=SessionManager::new("R2".into(),"DEV",1,m.config.clone(),None,f.dir.path().into());
    restored.restore_completed().unwrap();
    assert!(!restored.status().can_start);
    let saved=restored.get_result(&job_id).unwrap().unwrap();
    assert_eq!(saved.reason.as_deref(),Some("verified_dev_video"));
    assert_eq!(saved.outputs[0].duration_ms,Some(3_600_000));
    assert_eq!(saved.verification.decoded_frames,Some(108_000));
    assert_eq!(saved.verification.audio_tracks,Some(expected));
}

fn desktop_plan()->duluka_control::DesktopTestPlan{
    duluka_control::DesktopTestPlan{monitor_id:"owned-test-monitor".into(),luid:"0000000000000001".into(),
        output:0,width:640,height:360,rotation:1,duration_ms:3000,recreate_after_frames:None,video:None}
}
#[test]
fn p17_desktop_arm_is_explicit_one_shot_and_does_not_survive_restart(){
    let mut f=Fixture::new();let plan=desktop_plan();
    f.manager.config=Some(Config{source:"Desktop".into(),desktop_test:Some(plan.clone()),..Config::default()});
    assert!(!f.manager.status().can_start);
    assert_eq!(f.manager.dispatch(start("not-armed",f.manager.revision)),Err("engine_unavailable"));
    let mut wrong=plan.clone();wrong.output=1;
    assert!(f.manager.arm_desktop(wrong).is_err());
    f.manager.arm_desktop(plan.clone()).unwrap();
    assert!(f.manager.status().can_start);
    let req=start("armed",f.manager.revision);
    let reply=f.manager.dispatch(req.clone()).unwrap();
    let Reply::Accepted{job_id}=reply.clone() else {panic!()};
    assert_eq!(f.manager.dispatch(req),Ok(reply));
    assert!(!f.manager.desktop_armed());
    let Some(Action::Launch(binding,config))=f.manager.poll().unwrap() else{panic!()};
    assert_eq!(binding.job_id,job_id);assert_eq!(config.desktop_test,Some(plan.clone()));
    let b=f.manager.bind_session(&job_id,"desktop-session").unwrap();
    f.manager.observe(&b,Signal::Progress).unwrap();
    f.manager.observe(&b,Signal::ConfirmedEnded).unwrap();
    let identity=platform::MediaIdentity{volume_serial:1,file_index:"0000000000001234".into(),last_write:"0000000000005678".into(),size_bytes:123};
    assert_eq!(f.manager.adapter_verified(&b,30,30,10_000_000,0,Some(identity.clone())),Err("stale_event"));
    assert_eq!(f.manager.adapter_desktop_verified(&b,&plan,20,19,8_000_000,0,400_000,0,[10,10],Some(identity.clone())),Err("invalid_media"));
    assert_eq!(f.manager.adapter_desktop_verified(&b,&plan,20,20,8_000_000,1,400_000,0,[10,10],Some(identity.clone())),Err("invalid_media"));
    assert_eq!(f.manager.adapter_desktop_verified(&b,&plan,20,20,8_000_000,0,2_500_001,0,[10,10],Some(identity.clone())),Err("invalid_media"));
    assert_eq!(f.manager.adapter_desktop_verified(&b,&plan,20,20,8_000_000,0,400_000,0,[10,10],None),Err("invalid_media"));
    assert_eq!(f.manager.adapter_desktop_verified(&b,&plan,20,20,8_000_000,0,400_000,0,[20,0],Some(identity.clone())),Err("invalid_media"));
    f.manager.adapter_desktop_verified(&b,&plan,20,20,8_000_000,0,400_000,0,[10,10],Some(identity.clone())).unwrap();
    assert_eq!(f.manager.get_result(&job_id).unwrap().unwrap().source,"Desktop");
    assert_eq!(f.manager.gallery_binding("R1",&job_id,"desktop-session").unwrap().2,identity);
    assert_eq!(f.manager.dispatch(start("again",f.manager.revision)),Err("engine_unavailable"));
    let mut restored=SessionManager::new("R2".into(),"TEST",1,f.manager.config.clone(),None,f.dir.path().into());
    restored.restore_completed().unwrap();assert!(!restored.status().can_start);
    assert_eq!(restored.gallery_binding("R1",&job_id,"desktop-session").unwrap().1.reason.as_deref(),Some("verified_desktop_test"));
}
#[test]
fn p17_production_never_arms_desktop_test(){
    let temp=tempfile::tempdir().unwrap();
    let plan=desktop_plan();
    let config=Config{source:"Desktop".into(),desktop_test:Some(plan.clone()),..Config::default()};
    let mut manager=SessionManager::new("R1".into(),"Product",1,Some(config),None,temp.path().into());
    assert_eq!(manager.arm_desktop(plan),Err("desktop_test_not_armable"));
    assert!(!manager.status().can_start);
}
#[test]
fn p17_unused_desktop_clearance_expires_without_launch(){
    let mut f=Fixture::new();let plan=desktop_plan();
    f.manager.config=Some(Config{source:"Desktop".into(),desktop_test:Some(plan.clone()),..Config::default()});
    f.manager.arm_desktop(plan).unwrap();
    assert!(f.manager.status().can_start);
    f.tick(60_000);
    assert!(!f.manager.status().can_start);
    assert!(f.manager.poll().unwrap().is_none());
    assert_eq!(f.manager.dispatch(start("expired",f.manager.revision)),Err("engine_unavailable"));
}

#[test]
fn p13_recovery_test_requires_exact_generation_proof(){
    let mut f=Fixture::new();let mut plan=desktop_plan();plan.recreate_after_frames=Some(5);
    assert!(plan.valid());let mut invalid=plan.clone();invalid.recreate_after_frames=Some(100);assert!(!invalid.valid());
    f.manager.config=Some(Config{source:"Desktop".into(),desktop_test:Some(plan.clone()),..Config::default()});
    f.manager.arm_desktop(plan.clone()).unwrap();
    let Reply::Accepted{job_id}=f.manager.dispatch(start("recovery",f.manager.revision)).unwrap() else{panic!()};
    let _=f.manager.poll().unwrap();
    let b=f.manager.bind_session(&job_id,"desktop-recovery").unwrap();
    f.manager.observe(&b,Signal::Progress).unwrap();
    f.manager.observe(&b,Signal::ConfirmedEnded).unwrap();
    let identity=platform::MediaIdentity{volume_serial:1,file_index:"0000000000001234".into(),last_write:"0000000000005678".into(),size_bytes:123};
    assert_eq!(f.manager.adapter_desktop_verified(&b,&plan,20,20,8_000_000,0,400_000,0,[10,10],Some(identity.clone())),Err("invalid_media"));
    f.manager.adapter_desktop_verified(&b,&plan,20,20,8_000_000,0,400_000,1,[10,10],Some(identity)).unwrap();
    assert_eq!(f.manager.get_result(&job_id).unwrap().unwrap().verification.source_recreations,Some(1));
}

#[cfg(feature="product-manual")]
#[test]
fn product_session_needs_explicit_config_and_full_decode_distinct_from_dev() {
    let mut f=Fixture::new();
    let mut p=desktop_plan();
    p.video=Some(duluka_control::ManualVideoSettings::default());
    let m=&mut f.manager;
    m.owner.channel="Product".into();
    let output=crate::OutputBinding{gallery_root:std::path::PathBuf::from(r"V:\OwnedProductFixture"),volume_serial:1,file_index:"0000000000001234".into(),storage_revision:4};
    let cfg=Config{source:"Desktop".into(),output_folder:"Desktop".into(),desktop_test:Some(p.clone()),production_output:Some(output.clone()),..Config::default()};
    assert!(crate::product_lane::configured(&cfg));
    let mut unbound=cfg.clone();unbound.production_output=None;
    assert!(!crate::product_lane::configured(&unbound));
    let mut audio=cfg.clone();audio.system_audio=true;
    assert!(!crate::product_lane::configured(&audio));
    m.config=Some(cfg.clone());m.manual_target=None;
    assert!(!m.status().can_start);
    m.manual_target=Some(p.clone());m.set_nvenc_ready(true);
    assert!(m.status().can_start);
    let Reply::Accepted{job_id}=m.dispatch(start("product",m.revision)).unwrap() else{panic!()};
    assert!(matches!(m.poll().unwrap(),Some(Action::Launch(_, _))));
    let b=m.bind_session(&job_id,"fixture-video").unwrap();
    m.observe(&b,Signal::Progress).unwrap();
    m.dispatch(stop("end-product",&job_id)).unwrap();
    assert!(matches!(m.poll().unwrap(),Some(Action::Stop(_))));
    m.observe(&b,Signal::ConfirmedEnded).unwrap();
    let id=platform::MediaIdentity{volume_serial:1,file_index:"0000000000001234".into(),last_write:"0000000000005678".into(),size_bytes:123};
    assert!(m.adapter_desktop_verified(&b,&p,20,19,8_000_000,0,400_000,0,[0,0],Some(id.clone())).is_err());
    assert!(m.adapter_desktop_verified(&b,&p,20,20,8_000_000,1,400_000,0,[0,0],Some(id.clone())).is_err());
    m.adapter_desktop_verified(&b,&p,20,20,8_000_000,0,400_000,0,[0,0],Some(id)).unwrap();
    let mut restored=SessionManager::new("R2".into(),"Product",1,m.config.clone(),None,f.dir.path().into());
    restored.restore_completed().unwrap();
    assert!(!restored.status().can_start);
    let saved=restored.get_result(&job_id).unwrap().unwrap();
    assert_eq!(saved.reason.as_deref(),Some("verified_product_video"));
    assert_eq!(saved.verification.decoded_frames,Some(20));
    assert_eq!(saved.verification.audio_tracks,Some(0));
}
