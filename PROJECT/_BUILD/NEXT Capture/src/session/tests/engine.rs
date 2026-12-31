//! Compiled only by session::tests. No real adapter, input device or media.
use super::*;
use std::sync::{Barrier, Mutex};

#[derive(Clone, Copy)]
enum Scenario {
    Normal,
    Slow,
    Fail,
    LostStart,
    LostStop,
    Reordered,
}

struct TestEngine {
    f: Fixture,
    mode: Scenario,
    callbacks: VecDeque<(u64, Binding, Signal)>,
    launches: usize,
    stops: usize,
    probes: usize,
    rejected: usize,
}

impl TestEngine {
    fn new(mode: Scenario) -> Self {
        let f = Fixture::new();
        Self {
            f,
            mode,
            callbacks: VecDeque::new(),
            launches: 0,
            stops: 0,
            probes: 0,
            rejected: 0,
        }
    }

    fn schedule(&mut self, b: &Binding, delay: u64, signal: Signal) {
        let at = self.f.clock.now().ms + delay;
        let pos = self.callbacks.partition_point(|(due, _, _)| *due <= at);
        self.callbacks.insert(pos, (at, b.clone(), signal));
    }

    fn consume(&mut self, action: Action) {
        match action {
            Action::Launch(b, c) => {
                assert_eq!(c.engine_id, "duluka");
                assert_eq!(c.source, "Synthetic");
                assert_eq!(c.encoder.as_deref(), Some("nvenc"));
                assert!(b.session_id.is_none());
                let b = if matches!(self.mode, Scenario::LostStart | Scenario::Fail) {
                    b
                } else {
                    self.f
                        .manager
                        .bind_session(&b.job_id, &format!("mock-{}", b.job_id))
                        .unwrap()
                };
                assert!(!c.microphone && !c.system_audio);
                self.launches += 1;
                match self.mode {
                    Scenario::Slow => self.schedule(&b, 9_999, Signal::Progress),
                    Scenario::Fail => self.schedule(&b, 0, Signal::ConfirmedNotStarted),
                    Scenario::LostStart => {}
                    Scenario::Reordered => {
                        self.schedule(&b, 0, Signal::Finalizing);
                        self.schedule(&b, 1, Signal::Progress);
                        self.schedule(&b, 2, Signal::Progress);
                        self.schedule(&b, 100, Signal::ConfirmedEnded);
                    }
                    _ => self.schedule(&b, 0, Signal::Progress),
                }
            }
            Action::Stop(b) => {
                self.stops += 1;
                if !matches!(self.mode, Scenario::LostStop) {
                    for signal in [Signal::Draining, Signal::Finalizing, Signal::ConfirmedEnded] {
                        self.schedule(&b, 0, signal);
                    }
                }
            }
            Action::Probe(_) => self.probes += 1,
            Action::Verify(b) => self.schedule(&b, 0, Signal::VerificationUnavailable),
        }
    }

    fn step(&mut self, ms: u64) {
        self.f.tick(ms);
        if let Some(a) = self.f.manager.poll().unwrap() {
            self.consume(a);
        }
        while self
            .callbacks
            .front()
            .is_some_and(|(due, _, _)| *due <= self.f.clock.now().ms)
        {
            let (_, b, signal) = self.callbacks.pop_front().unwrap();
            match self.f.manager.observe(&b, signal) {
                Ok(Some(a)) => self.consume(a),
                Ok(None) => {}
                Err("stale_event") => self.rejected += 1,
                Err(e) => panic!("unexpected callback error: {e}"),
            }
        }
        let status = self.f.manager.status();
        assert_eq!(status.engine_id, "duluka");
        if let Some(job) = status.active_job {
            assert_eq!(job.engine_id, "duluka");
        }
    }

    fn outcome(&self, id: &str, expected: Outcome) {
        let r = self.f.manager.get_result(id).unwrap().unwrap();
        assert_eq!(r.outcome, expected);
        assert_ne!(r.outcome, Outcome::Saved);
        assert_eq!(r.engine_id, "duluka");
        assert_eq!(r.encoder.as_deref(), Some("nvenc"));
        assert!(r.outputs.is_empty());
        let saved = self.f.read(id, "json");
        assert_eq!(saved["config"]["engineId"], "duluka");
        assert_eq!(saved["result"]["engineId"], "duluka");
        assert!(saved["artifacts"].as_array().unwrap().is_empty());
    }
}

#[test]
fn s04_normal_and_delayed_start_end_without_media() {
    for (scenario, delay) in [(Scenario::Normal, 0), (Scenario::Slow, 9999)] {
        let mut e = TestEngine::new(scenario);
        let job = e.f.begin("A");
        e.step(0);
        if delay > 0 {
            e.step(delay - 1);
            assert_eq!(e.f.manager.status().recording_state, R::Starting);
            e.step(1);
        }
        assert_eq!(e.f.manager.status().recording_state, R::Recording);
        for id in ["B", "B", "C"] {
            e.f.manager.dispatch(stop(id, &job)).unwrap();
        }
        e.step(0);
        assert_eq!((e.launches, e.stops), (1, 1));
        e.outcome(&job, Outcome::Unverified);
    }
}

#[test]
fn s04_failure_and_cancel_before_first_frame() {
    let mut e = TestEngine::new(Scenario::Fail);
    let id = e.f.begin("A");
    e.step(0);
    e.outcome(&id, Outcome::Failed);
    let id = e.f.begin("B");
    e.f.manager.dispatch(stop("C", &id)).unwrap();
    e.step(0);
    e.outcome(&id, Outcome::Cancelled);
    assert_eq!((e.launches, e.stops), (1, 0));
}

#[test]
fn s04_missing_start_or_stop_ack_never_relaunches() {
    for mode in [Scenario::LostStart, Scenario::LostStop] {
        let mut e = TestEngine::new(mode);
        let job = e.f.begin("A");
        e.step(0);
        let lost_stop = matches!(mode, Scenario::LostStop);
        if lost_stop {
            e.f.manager.dispatch(stop("B", &job)).unwrap();
            e.step(0);
        }
        e.step(if lost_stop { STOP_MS } else { START_MS });
        for ms in [1000, 2000, 4000, 3000, 30000] {
            assert_eq!(
                e.f.manager.dispatch(start("A", 1)),
                Ok(Reply::Accepted {
                    job_id: job.clone()
                })
            );
            e.step(ms);
        }
        assert_eq!(
            (e.launches, e.stops, e.probes),
            (1, usize::from(lost_stop), 4)
        );
        assert_eq!(e.f.manager.status().recording_state, R::Unknown);
        assert_eq!(e.f.manager.dispatch(start("D", 1)), Err("state_unknown"));
        assert!(e.f.manager.get_result(&job).unwrap().is_none());
        assert!(e.f.read(&job, "json")["result"].is_null());
    }
}

#[test]
fn s04_duplicate_reordered_and_previous_job_callbacks() {
    let mut e = TestEngine::new(Scenario::Reordered);
    let a = e.f.begin("A");
    e.step(0);
    e.step(1);
    e.step(1);
    assert_eq!(e.rejected, 2);
    e.f.manager.dispatch(stop("B", &a)).unwrap();
    e.step(0);
    e.outcome(&a, Outcome::Unverified);
    e.mode = Scenario::Normal;
    let c = e.f.begin("C");
    e.step(0);
    e.step(100);
    assert_eq!(e.rejected, 3);
    let status = e.f.manager.status();
    assert_eq!(status.active_job.unwrap().job_id, c);
    assert_eq!(status.recording_state, R::Recording);
}

#[test]
fn s04_concurrent_clients_and_saturated_inbox_reserve_stop() {
    use std::sync::mpsc::sync_channel;
    let mut e = TestEngine::new(Scenario::Normal);
    let inbox = Mutex::new(VecDeque::with_capacity(32));
    let gate = Barrier::new(2);
    std::thread::scope(|scope| {
        for id in ["client1", "client2"] {
            let (q, g) = (&inbox, &gate);
            scope.spawn(move || {
                g.wait();
                q.lock().unwrap().push_back(start(id, 1));
            });
        }
    });
    let mut requests = inbox.into_inner().unwrap();
    let Reply::Accepted { job_id } = e.f.manager.dispatch(requests.pop_front().unwrap()).unwrap()
    else {
        panic!()
    };
    e.step(0);
    assert_eq!(
        e.f.manager.dispatch(requests.pop_front().unwrap()),
        Err("busy")
    );
    // Model the P0 admission budget independently of the Windows transport.
    let (tx, rx) = sync_channel(32);
    let (priority, urgent) = sync_channel(1);
    for n in 0..32 {
        tx.try_send(start(&format!("queued{n}"), 1)).unwrap();
    }
    assert!(tx.try_send(start("overflow", 1)).is_err());
    priority.try_send(stop("stop", &job_id)).unwrap();
    e.f.manager.dispatch(urgent.try_recv().unwrap()).unwrap();
    e.step(0);
    for req in rx.try_iter() {
        assert_eq!(e.f.manager.dispatch(req), Err("stale_revision"));
    }
    e.step(0);
    assert_eq!((e.launches, e.stops), (1, 1));
    e.outcome(&job_id, Outcome::Unverified);
}
