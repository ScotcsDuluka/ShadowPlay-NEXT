//! The journal is the commit point for acknowledgements and adapter actions.
//! Recovery of an interrupted process belongs to P7.
use super::model::*;
use crate::{paths, Config, Result};
use serde::{Deserialize, Serialize};
use std::{
    fs::OpenOptions,
    io::{Read, Write},
    os::windows::fs::OpenOptionsExt,
    path::{Path, PathBuf},
};
use windows_sys::Win32::Storage::FileSystem::FILE_FLAG_OPEN_REPARSE_POINT;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub(super) enum Stage {
    Accepted,
    LaunchIntent,
    Running,
    Finalizing,
    Verifying,
    Completed,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Owner {
    pub channel: String,
    pub windows_session_id: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Entry {
    pub schema_version: u32,
    pub sequence: u64,
    pub updated_at: String,
    pub job_id: String,
    pub owner: Owner,
    pub accepted_commands: Vec<Request>,
    pub config: Config,
    pub plan: Plan,
    pub stage: Stage,
    pub recording_state: RecordingState,
    pub stop_requested: bool,
    pub session_id: Option<String>,
    pub started_at: Option<String>,
    pub ended_at: Option<String>,
    // P2 has no real process or media. Never infer an identity from a PID.
    pub engine_identity: Option<()>,
    pub artifacts: Vec<Output>,
    pub result: Option<RecordingResult>,
    // Old journals retain byte-for-byte serialization; no receipt is inferred
    // retrospectively from an existing output or a Saved state alone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub media_identity: Option<crate::platform::MediaIdentity>,
}

impl Entry {
    pub fn accepted(owner: Owner, request: Request, config: Config, job_id: String) -> Self {
        let requested = Profile {
            encoder: config.encoder.clone(),
            profile: config.profile.clone(),
        };
        Self {
            schema_version: 1,
            sequence: 0,
            updated_at: String::new(),
            job_id,
            owner,
            accepted_commands: vec![request],
            config,
            plan: Plan {
                requested,
                resolved: None,
                actual: None,
            },
            stage: Stage::Accepted,
            recording_state: RecordingState::Preparing,
            stop_requested: false,
            session_id: None,
            started_at: None,
            ended_at: None,
            engine_identity: None,
            artifacts: Vec::new(),
            result: None,
            media_identity: None,
        }
    }

    pub fn finish(&mut self, outcome: Outcome, reason: &'static str, now: &Stamp) {
        self.stage = Stage::Completed;
        self.recording_state = RecordingState::Idle;
        let ended_at = self.ended_at.get_or_insert_with(|| now.utc.clone()).clone();
        self.result = Some(RecordingResult {
            job_id: self.job_id.clone(),
            session_id: self.session_id.clone(),
            engine_id: self.config.engine_id.clone(),
            encoder: self.config.encoder.clone(),
            source: self.config.source.clone(),
            outcome,
            reason: Some(reason.into()),
            ended_at,
            outputs: vec![],
            verification: Verification {
                level: VerificationLevel::None,
                passed: None,
                expected_frames: None,
                decoded_frames: None,
                audio_tracks: None,
                scene_hits:None,
                source_recreations:None,
            },
        });
    }
}

pub(super) struct Journal(pub PathBuf);

impl Journal {
    /// Restore only validated completed records. Any incomplete, unsafe, or
    /// inconsistent journal blocks the runtime (never launch again on recovery).
    pub fn scan(&self, owner: &Owner) -> Result<Vec<Entry>> {
        let mut rows = Vec::new();
        let mut previous = std::collections::BTreeMap::new();
        let mut count = 0;
        for file in std::fs::read_dir(&self.0).map_err(|_| "journal_unavailable")? {
            let file = file.map_err(|_| "journal_unavailable")?;
            count += 1;
            if count > 4096 {
                return Err("journal_pending");
            }
            let path = file.path();
            let name = path
                .file_stem()
                .and_then(|x| x.to_str())
                .ok_or("journal_pending")?;
            if !duluka_control::valid_id(name) || !paths::check_file(&path).unwrap_or(false) {
                return Err("journal_pending");
            }
            let mut f = OpenOptions::new()
                .read(true)
                .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
                .open(&path)
                .map_err(|_| "journal_unavailable")?;
            paths::check_handle(&f).map_err(|_| "journal_pending")?;
            let mut bytes = Vec::new();
            (&mut f)
                .take(65_537)
                .read_to_end(&mut bytes)
                .map_err(|_| "journal_unavailable")?;
            if bytes.len() > 65_536 {
                return Err("journal_pending");
            }
            let entry: Entry = serde_json::from_slice(&bytes).map_err(|_| "journal_pending")?;
            if entry.schema_version != 1
                || entry.sequence == 0
                || entry.job_id != name
                || entry.owner.channel != owner.channel
                || entry.owner.windows_session_id != owner.windows_session_id
                || entry.config.validate_for_session(owner.channel=="DEV").is_err()
                || entry
                    .session_id
                    .as_deref()
                    .is_some_and(|id| !duluka_control::valid_id(id))
                || time::OffsetDateTime::parse(
                    &entry.updated_at,
                    &time::format_description::well_known::Rfc3339,
                )
                .is_err()
            {
                return Err("journal_pending");
            }
            match path.extension().and_then(|x| x.to_str()) {
                Some("json") => rows.push(entry),
                Some("previous") => {
                    if previous.insert(name.to_owned(), entry).is_some() {
                        return Err("journal_pending");
                    }
                }
                _ => return Err("journal_pending"),
            }
        }
        let mut pending = false;
        for r in &rows {
            let prior = previous.remove(&r.job_id).ok_or("journal_pending")?;
            if prior.sequence.checked_add(1) != Some(r.sequence)
                || prior.stage == Stage::Completed
                || prior.config != r.config
                || r.accepted_commands.is_empty()
                || r.accepted_commands.len() > 2
                || r.accepted_commands.iter().any(|c| !c.valid())
                || !matches!(r.accepted_commands[0].command, Command::Start(_))
                || !r
                    .accepted_commands
                    .iter()
                    .skip(1)
                    .all(|req| matches!(&req.command,Command::Stop{job_id} if job_id==&r.job_id))
                || !r.accepted_commands.starts_with(&prior.accepted_commands)
            {
                return Err("journal_pending");
            }
            if r.stage != Stage::Completed {
                if pending
                    || owner.channel != "TEST"
                    || r.sequence == u64::MAX
                    || !matches!(
                        (r.stage, r.recording_state),
                        (
                            Stage::Running,
                            RecordingState::Recording | RecordingState::Stopping
                        ) | (
                            Stage::Finalizing,
                            RecordingState::Draining | RecordingState::Finalizing
                        ) | (Stage::Verifying, RecordingState::Verifying)
                    )
                    || r.session_id.is_none()
                    || prior.session_id != r.session_id
                    || r.result.is_some()
                    || !r.artifacts.is_empty()
                    || r.started_at.is_none()
                    || r.config.source != "Synthetic"
                    || r.config.engine_id != "duluka"
                    || r.config.encoder.as_deref() != Some("nvenc")
                    || r.config.system_audio
                    || r.config.microphone
                {
                    return Err("journal_pending");
                }
                pending = true;
                continue;
            }
            if r.recording_state != RecordingState::Idle {
                return Err("journal_pending");
            }
            let result = r.result.as_ref().ok_or("journal_pending")?;
            if result.job_id != r.job_id
                || result.session_id != r.session_id
                || result.engine_id != r.config.engine_id
                || result.encoder != r.config.encoder
                || result.source != r.config.source
                || r.ended_at.as_ref() != Some(&result.ended_at)
                || result.outputs != r.artifacts
            {
                return Err("journal_pending");
            }
            if r.media_identity.is_some() && result.outcome != Outcome::Saved {
                return Err("journal_pending");
            }
            let interrupted = result.outcome == Outcome::Partial
                && result.reason.as_deref() == Some("controller_interrupted")
                && owner.channel == "TEST";
            if result.outcome == Outcome::Saved || interrupted {
                let proof = &result.verification;
                let manual = ((owner.channel=="DEV" && result.reason.as_deref()==Some("verified_dev_video")) ||
                    (owner.channel=="Product" && result.reason.as_deref()==Some("verified_product_video") && crate::product_lane::configured(&r.config)))
                    && r.config.microphone==r.config.desktop_test.as_ref().and_then(|p|p.video.as_ref()).is_some_and(|v|v.audio.mic_enabled) && proof.scene_hits.is_none()
                    && r.config.desktop_test.as_ref().is_some_and(|p|p.recreate_after_frames.is_none());
                let desktop = result.source=="Desktop" && !interrupted
                    && (manual || (owner.channel=="TEST" && result.reason.as_deref()==Some("verified_desktop_test")))
                    && r.media_identity.is_some()
                    && r.config.desktop_test.as_ref().is_some_and(|p|
                        p.valid() && result.outputs.first().and_then(|o|o.duration_ms)
                        .is_some_and(|ms|ms>0 && (manual || ms<=p.duration_ms+250)));
                let synthetic = result.source=="Synthetic"
                    && (interrupted || result.reason.as_deref()==Some("verified_synthetic"));
                if !(desktop||synthetic)
                    || result.session_id.is_none()
                    || proof.level != VerificationLevel::FullDecode
                    || proof.passed != Some(true)
                    || proof.expected_frames != proof.decoded_frames
                    || !proof
                        .expected_frames
                        .is_some_and(|n| if desktop {n>=2 && (manual || n<=duluka_control::MAX_DESKTOP_TEST_FRAMES)}else{n>0 && n<=duluka_control::FRAMES})
                    || proof.audio_tracks != Some(if manual {r.config.manual_audio_tracks()} else {0})
                    || (desktop && !manual && !proof.scene_hits.is_some_and(|hits| hits.iter().all(|n|*n>0) && hits[0].checked_add(hits[1])==proof.decoded_frames))
                    || (synthetic && proof.scene_hits.is_some())
                    || result.outputs.len() != 1
                    || result.outputs[0].relative_path != format!("{}/recording.mp4", r.job_id)
                    || result.outputs[0].file_id != r.job_id
                {
                    return Err("journal_pending");
                }
            } else if !result.outputs.is_empty() {
                return Err("journal_pending");
            }
        }
        if !previous.is_empty() {
            return Err("journal_pending");
        }
        rows.sort_by_key(|r| {
            time::OffsetDateTime::parse(
                &r.updated_at,
                &time::format_description::well_known::Rfc3339,
            )
            .ok()
        });
        Ok(rows)
    }
    pub fn write(&self, entry: &Entry, previous: Option<&Entry>) -> Result<()> {
        // job_id is generated by the runtime, never copied from a Stop request.
        let target = self.0.join(format!("{}.json", entry.job_id));
        if let Some(old) = previous {
            if old.job_id != entry.job_id || entry.sequence != old.sequence + 1 {
                return Err("journal_conflict");
            }
            let file = OpenOptions::new()
                .read(true)
                .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
                .open(&target)
                .map_err(|_| "journal_unavailable")?;
            paths::check_handle(&file)?;
            let expected = serde_json::to_vec(old).map_err(|_| "journal_unavailable")?;
            let mut found = Vec::new();
            file.take(expected.len() as u64 + 1)
                .read_to_end(&mut found)
                .map_err(|_| "journal_unavailable")?;
            if found != expected {
                return Err("journal_conflict");
            }
            let backup = target.with_extension("previous");
            paths::check_file(&backup)?;
            atomic_write(&self.0, &backup, &expected, false)?;
        }
        let bytes = serde_json::to_vec(entry).map_err(|_| "journal_unavailable")?;
        atomic_write(&self.0, &target, &bytes, previous.is_none())
    }
}

fn atomic_write(dir: &Path, destination: &Path, bytes: &[u8], first: bool) -> Result<()> {
    let mut tmp = tempfile::NamedTempFile::new_in(dir).map_err(|_| "journal_unavailable")?;
    tmp.write_all(bytes)
        .and_then(|_| tmp.as_file().sync_all())
        .map_err(|_| "journal_unavailable")?;
    if first {
        tmp.persist_noclobber(destination)
    } else {
        tmp.persist(destination)
    }
    .map_err(|_| "journal_unavailable")?;
    Ok(())
}
