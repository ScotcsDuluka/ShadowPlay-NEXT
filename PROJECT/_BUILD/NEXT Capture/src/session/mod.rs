//! P2 single writer. The caller serializes commands, timer ticks and adapter
//! observations through &mut self. No command starts a process here.
mod journal;
mod model;
#[cfg(test)]
mod tests;
mod transition;

use crate::{platform, Config, Result, State};
use journal::{Entry, Journal, Owner, Stage};
pub use model::*;
use std::{collections::VecDeque, path::PathBuf, time::Instant};
use RecordingState as R;

const CACHE_LIMIT: usize = 256;
const HISTORY_LIMIT: usize = 100;
const START_MS: u64 = 10_000;
const STOP_MS: u64 = 15_000;
const VERIFY_MS: u64 = 30_000;

#[derive(Clone)]
struct Live {
    row: Entry,
    started: Option<u64>,
    ended: Option<u64>,
    deadline: Option<u64>,
    stop_sent: bool,
    probe_index: usize,
    next_probe: u64,
}

impl Live {
    fn snapshot(&self, now: &Stamp) -> JobSnapshot {
        let r = &self.row;
        JobSnapshot {
            job_id: r.job_id.clone(),
            session_id: r.session_id.clone(),
            engine_id: r.config.engine_id.clone(),
            encoder: r.config.encoder.clone(),
            source: r.config.source.clone(),
            config_revision: r.config.config_revision,
            started_at: r.started_at.clone(),
            elapsed_ms: if r.recording_state == R::Unknown {
                None
            } else {
                self.started
                    .map(|t| self.ended.unwrap_or(now.ms).saturating_sub(t))
            },
            stop_requested: r.stop_requested,
            plan: r.plan.clone(),
        }
    }

    fn binding(&self) -> Result<Binding> {
        Ok(Binding {
            job_id: self.row.job_id.clone(),
            session_id: self.row.session_id.clone(),
        })
    }

    fn unknown(&mut self, now: &Stamp) {
        self.row.recording_state = R::Unknown;
        self.deadline = Some(now.ms + START_MS);
        self.probe_index = 0;
        self.next_probe = now.ms;
    }
}

pub struct SessionManager {
    runtime_id: String,
    owner: Owner,
    pub(crate) config: Option<Config>,
    pub(crate) fault: Option<&'static str>,
    pub(crate) revision: u64,
    nvenc_state: EngineState,
    #[cfg(feature = "dev-synthetic-smoke")]
    dev_smoke_until: Option<u64>,
    pub(crate) manual_target: Option<duluka_control::DesktopTestPlan>,
    desktop_arm: Option<(duluka_control::DesktopTestPlan,u64)>,
    active: Option<Live>,
    history: VecDeque<Entry>,
    receipts: VecDeque<(Request, Result<Reply>)>,
    pending: Option<Entry>,
    journal: Journal,
    clock: Box<dyn Clock>,
    // If the disk dies, still permit Stop on a positively identified job.
    emergency_stop: bool,
}

impl SessionManager {
    pub(crate) fn new(
        runtime_id: String,
        channel: &'static str,
        windows_session_id: u32,
        config: Option<Config>,
        fault: Option<&'static str>,
        journal: PathBuf,
    ) -> Self {
        Self {
            runtime_id,
            owner: Owner {
                channel: channel.to_owned(),
                windows_session_id,
            },
            config,
            fault,
            revision: 1,
            nvenc_state: EngineState::Unavailable,
            #[cfg(feature = "dev-synthetic-smoke")]
            dev_smoke_until: None,
            manual_target: None,
            desktop_arm: None,
            active: None,
            history: VecDeque::new(),
            receipts: VecDeque::new(),
            pending: None,
            journal: Journal(journal),
            clock: Box::new(SystemClock(Instant::now())),
            emergency_stop: false,
        }
    }

    pub(crate) fn restore_completed(&mut self) -> Result<()> {
        let mut rows = self.journal.scan(&self.owner)?;
        if let Some(i) = rows.iter().position(|r| r.stage != Stage::Completed) {
            self.pending = Some(rows.remove(i));
            return Err("journal_pending");
        }
        self.pending = None;
        // Preserve all accepted receipts on disk, retain bounded recent results in memory.
        self.history = rows
            .into_iter()
            .rev()
            .take(HISTORY_LIMIT)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect();
        Ok(())
    }
    #[cfg(feature = "dev-synthetic-smoke")]
    pub(crate) fn arm_dev_smoke(&mut self) -> Result<()> {
        if self.owner.channel != "DEV" || self.dev_smoke_until.is_some()
            || self.active.is_some() || self.fault.is_some() || self.pending.is_some()
            || !self.history.is_empty() || self.config.as_ref() != Some(&Config::default())
        {
            return Err("dev_smoke_not_armable");
        }
        self.dev_smoke_until = Some(self.clock.now().ms.saturating_add(60_000));
        self.set_nvenc_ready(true);
        Ok(())
    }

    #[cfg(feature = "dev-synthetic-smoke")]
    pub(crate) fn dev_smoke(&self) -> bool {
        self.dev_smoke_until.is_some()
    }

    #[cfg(feature = "dev-synthetic-smoke")]
    pub(crate) fn expire_dev_smoke(&mut self) {
        if self.dev_smoke_until.is_some_and(|until| until != 0 && self.clock.now().ms >= until) {
            self.dev_smoke_until = Some(0);
            self.set_nvenc_ready(false);
        }
    }

    pub(crate) fn adapter_state(&self, engine: &str, encoder: Option<&str>) -> EngineState {
        #[cfg(feature = "dev-synthetic-smoke")]
        if self.dev_smoke_until.is_some_and(|until| self.clock.now().ms >= until) {
            return EngineState::Unavailable;
        }
        match (engine, encoder) {
            ("duluka", Some("nvenc" | "qsv")) => {
                if self.config.as_ref().and_then(|c| c.encoder.as_deref()) != encoder {
                    return EngineState::Unavailable;
                }
                if self.config.as_ref().is_some_and(|c|c.source=="Desktop") {
                    if self.manual_video() {return self.nvenc_state;}
                    if self.owner.channel=="TEST" && self.desktop_arm.as_ref().is_some_and(|(p,until)|
                        self.clock.now().ms<*until && self.config.as_ref().and_then(|c|c.desktop_test.as_ref())==Some(p)) {
                        EngineState::Ready
                    } else {EngineState::Unavailable}
                } else {self.nvenc_state}
            },
            _ => EngineState::Unavailable,
        }
    }

    pub(crate) fn manual_video(&self) -> bool {
        ((cfg!(feature="dev-manual") && self.owner.channel=="DEV") ||
            (self.owner.channel=="Product" && self.config.as_ref().is_some_and(crate::product_lane::configured)))
            && self.manual_target.as_ref().is_some_and(|target| self.config.as_ref().is_some_and(|c|
                c.source=="Desktop" && c.desktop_test.as_ref()==Some(target)
                && c.microphone==target.video.as_ref().is_some_and(|v|v.audio.mic_enabled) && target.recreate_after_frames.is_none()))
    }

    pub(crate) fn desktop_armed(&self)->bool {
        self.desktop_arm.as_ref().is_some_and(|(_,until)|self.clock.now().ms<*until)
    }
    pub(crate) fn arm_desktop(&mut self,plan:duluka_control::DesktopTestPlan)->Result<()> {
        if self.owner.channel!="TEST" || self.active.is_some() || self.fault.is_some()
            || !plan.valid() || self.config.as_ref().and_then(|c|c.desktop_test.as_ref())!=Some(&plan) {
            return Err("desktop_test_not_armable");
        }
        self.desktop_arm=Some((plan,self.clock.now().ms.saturating_add(60_000)));
        self.revision+=1;Ok(())
    }
    pub(crate) fn set_nvenc_ready(&mut self, ready: bool) {
        let state = if ready {
            EngineState::Ready
        } else {
            EngineState::Unavailable
        };
        if self.nvenc_state != state {
            self.nvenc_state = state;
            self.revision += 1;
        }
    }

    pub fn status(&self) -> Status {
        let selected = self
            .active
            .as_ref()
            .map(|j| &j.row.config)
            .or(self.config.as_ref());
        let readiness = selected
            .map(|c| self.adapter_state(&c.engine_id, c.encoder.as_deref()))
            .unwrap_or(EngineState::Unavailable);
        let now = self.clock.now();
        let recording_state = self.active.as_ref().map_or_else(
            || {
                if matches!(self.fault, Some("journal_pending" | "journal_unavailable")) {
                    R::Unknown
                } else {
                    R::Idle
                }
            },
            |j| j.row.recording_state,
        );
        let engine_state = match recording_state {
            R::Idle | R::Verifying => readiness,
            R::Unknown => EngineState::Disconnected,
            R::Preparing | R::Starting => EngineState::Initializing,
            R::Recovering => EngineState::Recovering,
            _ => EngineState::Busy,
        };
        let reason = self.fault.or_else(|| match recording_state {
            R::Unknown => Some("state_unknown"),
            R::Idle if readiness == EngineState::Ready => None,
            R::Idle => Some("engine_unavailable"),
            _ => Some("busy"),
        });
        Status {
            runtime_id: self.runtime_id.clone(),
            revision: self.revision,
            runtime_state: match self.fault {
                Some("shutting_down") => State::ShuttingDown,
                Some(_) => State::Degraded,
                None => State::Ready,
            },
            channel: self.owner.channel.clone(),
            windows_session_id: self.owner.windows_session_id,
            engine_id: selected.map(|c| c.engine_id.clone()).unwrap_or_default(),
            encoder: selected.and_then(|c| c.encoder.clone()),
            engine_state,
            config_revision: self.config.as_ref().map(|c| c.config_revision),
            can_start: reason.is_none(),
            reason,
            recording_state,
            active_job: self.active.as_ref().map(|job| job.snapshot(&now)),
            last_result_job_id: self.history.back().map(|r| r.job_id.clone()),
            observed_at: now.utc,
        }
    }

    pub fn get_result(&self, id: &str) -> Result<Option<&RecordingResult>> {
        if self.active.as_ref().is_some_and(|j| j.row.job_id == id) {
            return Ok(None);
        }
        self.history
            .iter()
            .find(|j| j.job_id == id)
            .map(|j| j.result.as_ref())
            .ok_or("job_not_found")
    }

    /// Bounded discovery returns only identities, never filesystem paths.
    /// Ordering follows the completed journal, independently of active state.
    pub(crate) fn gallery_receipt_keys(&self) -> Vec<serde_json::Value> {
        self.history.iter().filter_map(|row| {
            if row.media_identity.is_none() || row.result.as_ref()?.outcome != Outcome::Saved {
                return None;
            }
            let Request { command: Command::Start(start), .. } = row.accepted_commands.first()? else { return None };
            Some(serde_json::json!({
                "runtimeId":start.runtime_id, "jobId":row.job_id, "sessionId":row.session_id.as_ref()?
            }))
        }).collect()
    }

    /// An immutable historical receipt is independent of the active recording.
    /// The accepted Start binds the original runtime, even after a restart.
    pub(crate) fn gallery_binding(
        &self, runtime: &str, job: &str, session: &str,
    ) -> Result<(Config, RecordingResult, platform::MediaIdentity)> {
        let row = self.history.iter().find(|r| r.job_id == job)
            .ok_or("gallery_receipt_unavailable")?;
        let Some(Request { command: Command::Start(start), .. }) = row.accepted_commands.first() else {
            return Err("gallery_receipt_unavailable");
        };
        if start.runtime_id != runtime || row.session_id.as_deref() != Some(session) {
            return Err("gallery_receipt_identity_mismatch");
        }
        let result = row.result.as_ref().filter(|r| r.outcome == Outcome::Saved)
            .ok_or("gallery_receipt_unavailable")?;
        let identity = row.media_identity.clone().ok_or("gallery_receipt_unavailable")?;
        let output = result.outputs.first().filter(|f| {
            result.outputs.len() == 1 && f.file_id == job
                && f.relative_path == format!("{job}/recording.mp4")
                && f.duration_ms.is_some_and(|v| v > 0)
        }).ok_or("gallery_receipt_unavailable")?;
        let p = &result.verification;
        if p.level != VerificationLevel::FullDecode || p.passed != Some(true)
            || p.expected_frames != p.decoded_frames
            || !p.decoded_frames.is_some_and(|v| v > 0)
            || output.file_id != row.job_id
        {
            return Err("gallery_receipt_unavailable");
        }
        Ok((row.config.clone(), result.clone(), identity))
    }

    pub(crate) fn close(&mut self) -> Result<()> {
        if self.active.is_some() {
            return Err("busy");
        }
        if self.fault != Some("shutting_down") {
            self.fault = Some("shutting_down");
            self.revision += 1;
        }
        Ok(())
    }

    /// Commit before exposing a new snapshot, an action, or a terminal result.
    fn commit(&mut self, mut job: Live, now: &Stamp) -> Result<()> {
        job.row.sequence += 1;
        job.row.updated_at = now.utc.clone();
        let previous = self.active.as_ref().map(|j| &j.row);
        if let Err(err) = self.journal.write(&job.row, previous) {
            self.fault = Some(err);
            self.revision += 1;
            return Err(err);
        }
        self.revision += 1;
        if job.row.result.is_some() {
            self.active = None;
            self.emergency_stop = false;
            if self.history.len() == HISTORY_LIMIT {
                self.history.pop_front();
            }
            self.history.push_back(job.row);
        } else {
            self.active = Some(job);
        }
        Ok(())
    }

    fn replay(&self, request: &Request) -> Result<Option<Reply>> {
        for (old, reply) in self.receipts.iter().rev() {
            if old.request_id == request.request_id {
                return if old == request {
                    reply.clone().map(Some)
                } else {
                    Err("request_conflict")
                };
            }
        }
        // First Start and Stop survive eviction of the per-runtime receipt cache.
        for row in self
            .active
            .iter()
            .map(|j| &j.row)
            .chain(self.history.iter().rev())
        {
            if let Some(old) = row
                .accepted_commands
                .iter()
                .find(|r| r.request_id == request.request_id)
            {
                if old != request {
                    return Err("request_conflict");
                }
                return Ok(Some(Reply::Accepted {
                    job_id: row.job_id.clone(),
                }));
            }
        }
        Ok(None)
    }

    pub fn dispatch(&mut self, request: Request) -> Result<Reply> {
        if !request.valid() {
            return Err("invalid_request");
        }
        if let Some(reply) = self.replay(&request)? {
            return Ok(reply);
        }
        let now = self.clock.now();
        let reply = match &request.command {
            Command::Start(start) => self.accept_start(&request, start, &now),
            Command::Stop { job_id } => self.accept_stop(&request, job_id, &now),
        };
        if self.receipts.len() == CACHE_LIMIT {
            self.receipts.pop_front();
        }
        self.receipts.push_back((request, reply.clone()));
        reply
    }

    fn accept_start(&mut self, req: &Request, start: &Start, now: &Stamp) -> Result<Reply> {
        if let Some(job) = &self.active {
            return Err(if job.row.recording_state == R::Unknown {
                "state_unknown"
            } else {
                "busy"
            });
        }
        if start.runtime_id != self.runtime_id {
            return Err("stale_runtime");
        }
        if start.expected_revision != self.revision {
            return Err("stale_revision");
        }
        if let Some(err) = self.fault {
            return Err(err);
        }
        let config = self.config.as_ref().ok_or("config_invalid")?;
        if start.expected_config_revision != config.config_revision {
            return Err("config_conflict");
        }
        config.validate_for_session(self.manual_video())?;
        if self.adapter_state(&config.engine_id, config.encoder.as_deref()) != EngineState::Ready {
            return Err("engine_unavailable");
        }
        let job_id = platform::runtime_id()?;
        let row = Entry::accepted(
            self.owner.clone(),
            req.clone(),
            config.clone(),
            job_id.clone(),
        );
        let job = Live {
            row,
            started: None,
            ended: None,
            deadline: None,
            stop_sent: false,
            probe_index: 0,
            next_probe: 0,
        };
        let desktop=config.source=="Desktop";
        self.commit(job, now)?;
        // Each explicit privacy clearance is consumed by exactly one accepted job.
        // Replayed request receipts never arm another live acquisition.
        if desktop { self.desktop_arm.take(); }
        #[cfg(feature = "dev-synthetic-smoke")]
        if self.dev_smoke() {
            self.dev_smoke_until = Some(0);
        }
        Ok(Reply::Accepted { job_id })
    }

    fn accept_stop(&mut self, req: &Request, id: &str, now: &Stamp) -> Result<Reply> {
        if let Some(result) = self.get_result(id)? {
            return Ok(Reply::Completed(result.clone()));
        }
        let mut job = self.active.clone().ok_or("job_not_found")?;
        if !job.row.stop_requested {
            job.row.stop_requested = true;
            job.row.accepted_commands.push(req.clone());
            match job.row.recording_state {
                R::Preparing => job
                    .row
                    .finish(Outcome::Cancelled, "cancelled_before_launch", now),
                R::Starting | R::Recording | R::Recovering | R::Paused => {
                    job.row.recording_state = R::Stopping;
                    job.deadline = Some(now.ms + STOP_MS);
                }
                _ => {}
            }
            if let Err(err) = self.commit(job, now) {
                self.emergency_stop = true;
                return Err(err);
            }
            self.emergency_stop = false;
        }
        Ok(Reply::Accepted { job_id: id.into() })
    }
}
