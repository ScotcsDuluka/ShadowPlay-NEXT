use super::*;

impl SessionManager {
    // These terminal callbacks are private to the owned P12 process adapter.
    pub(crate) fn adapter_terminal(
        &mut self,
        binding: &Binding,
        cancelled: bool,
        reason: &'static str,
    ) -> Result<()> {
        let mut next = self.active.clone().ok_or("stale_event")?;
        if next.binding()? != *binding || next.row.stage == Stage::Accepted {
            return Err("stale_event");
        }
        let outcome = if cancelled && next.row.stop_requested {
            Outcome::Cancelled
        } else {
            Outcome::Failed
        };
        let now = self.clock.now();
        next.row.finish(outcome, reason, &now);
        self.commit(next, &now)
    }
    pub(crate) fn adapter_verified(
        &mut self,
        binding: &Binding,
        frames: u64,
        decoded: u64,
        end_100ns: u64,
        audio_tracks: u64,
        identity: Option<crate::platform::MediaIdentity>,
    ) -> Result<()> {
        let mut next = self.active.clone().ok_or("stale_event")?;
        if next.binding()? != *binding
            || next.row.recording_state != R::Verifying
            || next.row.config.source != "Synthetic"
        {
            return Err("stale_event");
        }
        let expected_end = (frames.saturating_mul(10_000_000) + 15) / 30;
        // The actual inspector also validates marker identity and monotonic decode.
        if frames == 0
            || frames > duluka_control::FRAMES
            || decoded != frames
            || audio_tracks != 0
            || end_100ns.abs_diff(expected_end) > 10_000
        {
            return Err("invalid_media");
        }
        let now = self.clock.now();
        if next.deadline.is_some_and(|t| now.ms >= t) {
            return Err("verification_timeout");
        }
        next.row.finish(Outcome::Saved, "verified_synthetic", &now);
        Self::attach_proof(&mut next.row, frames, decoded, end_100ns, audio_tracks)?;
        next.row.media_identity = identity;
        self.commit(next, &now)
    }
    /// Desktop never reuses the fixed synthetic timing equation. The worker must
    /// return exact target identity, bounded real-frame timing and a decoded file.
    pub(crate) fn adapter_desktop_verified(
        &mut self,binding:&Binding,target:&duluka_control::DesktopTestPlan,
        frames:u64,decoded:u64,end_100ns:u64,audio_tracks:u64,
        max_hold:u64,recreated:u64,scene_hits:[u64;2],identity:Option<crate::platform::MediaIdentity>,
    )->Result<()> {
        let mut next=self.active.clone().ok_or("stale_event")?;
        if next.binding()?!=*binding || next.row.recording_state!=R::Verifying
            || (self.owner.channel!="TEST" && !self.manual_video()) || next.row.config.source!="Desktop"
            || next.row.config.desktop_test.as_ref()!=Some(target) {
            return Err("stale_event");
        }
        let manual = self.manual_video();
        if !target.valid() || frames < 2 || (!manual && frames > duluka_control::MAX_DESKTOP_TEST_FRAMES)
            || decoded!=frames || audio_tracks!=(if manual {next.row.config.manual_audio_tracks()} else {0}) || end_100ns==0
            || end_100ns > i64::MAX as u64 || (!manual && end_100ns>target.duration_ms.saturating_mul(10_000)+2_500_000)
            || max_hold == 0 || (!manual && max_hold>2_500_000) || recreated>2 || (target.recreate_after_frames.is_some() && recreated != 1) || identity.is_none()
            || (if self.manual_video() {scene_hits != [0,0]} else {
                !scene_hits.iter().all(|n|*n>0)||scene_hits[0].checked_add(scene_hits[1])!=Some(frames)
            }) {
            return Err("invalid_media");
        }
        let now=self.clock.now();
        if next.deadline.is_some_and(|t|now.ms>=t){return Err("verification_timeout")}
        next.row.finish(Outcome::Saved,if self.manual_video() {if self.owner.channel=="Product" {"verified_product_video"}else{"verified_dev_video"}} else {"verified_desktop_test"},&now);
        Self::attach_proof(&mut next.row,frames,decoded,end_100ns,audio_tracks)?;
        let verification=&mut next.row.result.as_mut().ok_or("invalid_result")?.verification;
        if !self.manual_video(){verification.scene_hits=Some(scene_hits);}
        if recreated>0{verification.source_recreations=Some(recreated);}
        next.row.media_identity=identity;
        self.commit(next,&now)
    }

    fn attach_proof(
        row: &mut Entry,
        frames: u64,
        decoded: u64,
        end_100ns: u64,
        audio_tracks: u64,
    ) -> Result<()> {
        let output = Output {
            file_id: row.job_id.clone(),
            relative_path: format!("{}/recording.mp4", row.job_id),
            duration_ms: Some((end_100ns + 5000) / 10000),
        };
        row.artifacts.push(output.clone());
        let result = row.result.as_mut().ok_or("invalid_result")?;
        result.outputs.push(output);
        result.verification = Verification {
            level: VerificationLevel::FullDecode,
            passed: Some(true),
            expected_frames: Some(frames),
            decoded_frames: Some(decoded),
            audio_tracks: Some(audio_tracks),
            scene_hits:None,
            source_recreations:None,
        };
        Ok(())
    }
    pub(crate) fn interrupted(&self) -> Option<(Config, String)> {
        let r = self.pending.as_ref()?;
        (self.fault == Some("journal_pending") && self.active.is_none())
            .then(|| (r.config.clone(), r.job_id.clone()))
    }
    pub(crate) fn reconcile(&mut self, event: duluka_control::Event) -> Result<()> {
        let (_, job) = self.interrupted().ok_or("journal_pending")?;
        let old = self.pending.as_ref().ok_or("journal_pending")?;
        let duluka_control::Event::Verified {
            binding,
            frames,
            decoded,
            end_100ns,
            audio_tracks,
        } = event
        else {
            return Err("invalid_media");
        };
        if binding.job_id != job
            || old.session_id.as_ref() != Some(&binding.session_id)
            || !(1..=duluka_control::FRAMES).contains(&frames)
            || decoded != frames
            || audio_tracks != 0
            || end_100ns.abs_diff((frames * 10_000_000 + 15) / 30) > 10_000
        {
            return Err("invalid_media");
        }

        let mut row = old.clone();
        let now = self.clock.now();
        row.finish(Outcome::Partial, "controller_interrupted", &now);
        Self::attach_proof(&mut row, frames, decoded, end_100ns, audio_tracks)?;
        row.sequence += 1;
        row.updated_at = now.utc;
        self.journal.write(&row, Some(old))?;
        self.restore_completed()?;
        self.fault = None;
        self.revision += 1;
        Ok(())
    }
    // A callback can arrive after its deadline but before the timer callback.
    // Apply the same deadline in both paths, after checking the job binding.
    fn expire(&mut self, now: &Stamp) -> Result<()> {
        let Some(current) = self.active.as_ref() else {
            return Ok(());
        };
        let state = current.row.recording_state;
        if current.deadline.is_some_and(|until| now.ms >= until) {
            match state {
                R::Verifying => {
                    let mut next = current.clone();
                    next.row
                        .finish(Outcome::Unverified, "verification_timeout", now);
                    self.commit(next, now)?;
                }
                R::Unknown => {}
                _ => {
                    let mut next = current.clone();
                    next.unknown(now);
                    self.commit(next, now)?;
                }
            }
        }
        Ok(())
    }

    /// Advance the single writer without waiting for an adapter. Only poll after
    /// processing earlier commands. An empty poll never launches a second job.
    pub fn poll(&mut self) -> Result<Option<Action>> {
        let now = self.clock.now();
        if self.desktop_arm.as_ref().is_some_and(|(_,until)|now.ms>=*until){
            self.desktop_arm.take();self.revision+=1;
        }
        self.expire(&now)?;
        let Some(current) = self.active.as_mut() else {
            return Ok(None);
        };
        match current.row.recording_state {
            R::Preparing => {
                if let Some(err) = self.fault {
                    return Err(err);
                }
                let mut next = current.clone();
                next.row.stage = Stage::LaunchIntent;
                next.row.recording_state = R::Starting;
                next.row.plan.resolved = Some(next.row.plan.requested.clone());
                // The engine supplies session_id after accepting this job.
                next.deadline = Some(now.ms + START_MS);
                let action = Action::Launch(next.binding()?, next.row.config.clone());
                self.commit(next, &now)?;
                Ok(Some(action))
            }
            R::Unknown => {
                // Four probes, spaced by 1, 2, and 4 seconds. No catch-up bursts.
                if current.deadline.is_some_and(|until| now.ms >= until)
                    || now.ms < current.next_probe
                    || current.probe_index >= 4
                {
                    return Ok(None);
                }
                let action = Action::Probe(current.binding()?);
                current.next_probe = now.ms + (1000 << current.probe_index);
                current.probe_index += 1;
                Ok(Some(action))
            }
            R::Starting | R::Recording | R::Recovering | R::Stopping
                if (current.row.stop_requested || self.emergency_stop) && !current.stop_sent =>
            {
                let action = Action::Stop(current.binding()?);
                current.stop_sent = true;
                Ok(Some(action))
            }
            _ => Ok(None),
        }
    }

    /// Acknowledge a launch without claiming that any frame has arrived.
    pub fn bind_session(&mut self, job_id: &str, session_id: &str) -> Result<Binding> {
        if !(1..=64).contains(&session_id.len())
            || !session_id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
        {
            return Err("invalid_session_id");
        }
        let mut next = self.active.clone().ok_or("stale_event")?;
        if next.row.job_id != job_id {
            return Err("stale_event");
        }
        if let Some(old) = &next.row.session_id {
            return if old == session_id {
                next.binding()
            } else {
                Err("session_conflict")
            };
        }
        if next.row.stage != Stage::LaunchIntent {
            return Err("stale_event");
        }
        next.row.session_id = Some(session_id.into());
        if next.row.stop_requested {
            next.stop_sent = false;
        }
        let binding = next.binding()?;
        self.commit(next, &self.clock.now())?;
        Ok(binding)
    }

    /// Only the adapter may send observations. Matching the binding is required
    /// even for a delayed error or a late completion.
    pub fn observe(&mut self, binding: &Binding, signal: Signal) -> Result<Option<Action>> {
        let current = self.active.as_ref().ok_or("stale_event")?;
        if current.row.stage == Stage::Accepted
            || current.row.job_id != binding.job_id
            || current.row.session_id != binding.session_id
            || (binding.session_id.is_none()
                && !matches!(signal, Signal::ConfirmedNotStarted | Signal::Disconnected))
        {
            return Err("stale_event");
        }
        let now = self.clock.now();
        self.expire(&now)?;
        let mut next = self.active.clone().ok_or("stale_event")?;
        let row = &mut next.row;
        let mut action = None;
        match (row.recording_state, signal) {
            (R::Starting | R::Recovering, Signal::Progress)
            | (R::Unknown, Signal::ConfirmedRunning)
                if row.stage != Stage::Finalizing =>
            {
                if row.stop_requested || self.emergency_stop {
                    // A pending stop outranks a late start confirmation.
                    row.recording_state = R::Stopping;
                    next.stop_sent = false;
                    next.deadline = Some(now.ms + STOP_MS);
                } else {
                    row.recording_state = R::Recording;
                    next.deadline = None;
                }
                row.stage = Stage::Running;
                row.plan.actual = row.plan.resolved.clone();
                row.started_at.get_or_insert_with(|| now.utc.clone());
                next.started.get_or_insert(now.ms);
            }
            (R::Recording, Signal::SourceLost) => {
                row.recording_state = R::Recovering;
                next.deadline = Some(now.ms + START_MS);
            }
            (
                R::Starting
                | R::Recording
                | R::Recovering
                | R::Stopping
                | R::Draining
                | R::Finalizing,
                Signal::Disconnected,
            ) => next.unknown(&now),
            (R::Starting | R::Stopping | R::Unknown, Signal::ConfirmedNotStarted)
                if row.stage == Stage::LaunchIntent =>
            {
                if row.stop_requested {
                    row.finish(Outcome::Cancelled, "cancelled_before_start", &now);
                } else {
                    row.finish(Outcome::Failed, "engine_not_started", &now);
                }
            }
            (R::Recording | R::Stopping | R::Recovering, Signal::Draining) => {
                row.recording_state = R::Draining;
                row.stage = Stage::Finalizing;
                if !row.stop_requested {
                    next.deadline = Some(now.ms + STOP_MS);
                }
            }
            (R::Draining | R::Stopping, Signal::Finalizing) => {
                row.recording_state = R::Finalizing;
                row.stage = Stage::Finalizing;
            }
            (
                R::Starting
                | R::Recording
                | R::Recovering
                | R::Stopping
                | R::Draining
                | R::Finalizing
                | R::Unknown,
                Signal::ConfirmedEnded,
            ) => {
                row.recording_state = R::Verifying;
                row.stage = Stage::Verifying;
                row.ended_at = Some(now.utc.clone());
                next.ended = Some(now.ms);
                // Full decode time scales with the clip. Start this timer only after finalization.
                let extra = if self.manual_video() {
                    now.ms.saturating_sub(next.started.unwrap_or(now.ms))
                } else {0};
                next.deadline = Some(now.ms.saturating_add(VERIFY_MS).saturating_add(extra));
                action = Some(Action::Verify(binding.clone()));
            }
            (R::Verifying, Signal::VerificationUnavailable) => {
                row.finish(Outcome::Unverified, "verification_unavailable", &now);
            }
            (R::Verifying, Signal::InvalidMedia) => {
                row.finish(Outcome::Failed, "invalid_media", &now);
            }
            _ => return Err("stale_event"),
        }
        self.commit(next, &now)?;
        Ok(action)
    }
}
