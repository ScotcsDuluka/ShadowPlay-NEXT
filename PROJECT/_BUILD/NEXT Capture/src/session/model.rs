use crate::{Config, State};
use serde::{Deserialize, Serialize};
use std::time::Instant;
use time::{format_description::well_known::Rfc3339, OffsetDateTime};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
pub enum EngineState {
    Unavailable,
    Initializing,
    Ready,
    Busy,
    Recovering,
    Faulted,
    Disconnected,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum RecordingState {
    Idle,
    Preparing,
    Starting,
    Recording,
    Paused,
    Recovering,
    Stopping,
    Draining,
    Finalizing,
    Verifying,
    Unknown,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum Outcome {
    Saved,
    Partial,
    Failed,
    Cancelled,
    Unverified,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum JobKind {
    ManualRecording,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Start {
    pub runtime_id: String,
    pub expected_revision: u64,
    pub expected_config_revision: u64,
    pub kind: JobKind,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(
    tag = "command",
    content = "body",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum Command {
    Start(Start),
    Stop { job_id: String },
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Request {
    pub request_id: String,
    #[serde(flatten)]
    pub command: Command,
}

impl Request {
    pub(super) fn valid(&self) -> bool {
        fn id(s: &str) -> bool {
            (1..=64).contains(&s.len())
                && s.bytes()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
        }
        const MAX: u64 = (1 << 53) - 1;
        id(&self.request_id)
            && match &self.command {
                Command::Start(s) => {
                    id(&s.runtime_id)
                        && s.expected_revision <= MAX
                        && (1..=MAX).contains(&s.expected_config_revision)
                }
                Command::Stop { job_id } => id(job_id),
            }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Reply {
    Accepted { job_id: String },
    Completed(RecordingResult),
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub runtime_id: String,
    pub revision: u64,
    pub runtime_state: State,
    pub channel: String,
    pub windows_session_id: u32,
    pub engine_id: String,
    pub encoder: Option<String>,
    pub engine_state: EngineState,
    pub config_revision: Option<u64>,
    pub can_start: bool,
    pub reason: Option<&'static str>,
    pub recording_state: RecordingState,
    pub active_job: Option<JobSnapshot>,
    pub last_result_job_id: Option<String>,
    pub observed_at: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Profile {
    pub encoder: Option<String>,
    pub profile: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Plan {
    pub requested: Profile,
    pub resolved: Option<Profile>,
    pub actual: Option<Profile>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct JobSnapshot {
    pub job_id: String,
    pub session_id: Option<String>,
    pub engine_id: String,
    pub encoder: Option<String>,
    pub source: String,
    pub config_revision: u64,
    pub started_at: Option<String>,
    pub elapsed_ms: Option<u64>,
    pub stop_requested: bool,
    pub plan: Plan,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Output {
    pub file_id: String,
    pub relative_path: String,
    pub duration_ms: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum VerificationLevel {
    None,
    Structural,
    FullDecode,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Verification {
    pub level: VerificationLevel,
    pub passed: Option<bool>,
    pub expected_frames: Option<u64>,
    pub decoded_frames: Option<u64>,
    pub audio_tracks: Option<u64>,
    #[serde(default,skip_serializing_if="Option::is_none")]
    pub scene_hits: Option<[u64;2]>,
    #[serde(default,skip_serializing_if="Option::is_none")]
    pub source_recreations: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordingResult {
    pub job_id: String,
    pub session_id: Option<String>,
    pub engine_id: String,
    pub encoder: Option<String>,
    pub source: String,
    pub outcome: Outcome,
    pub reason: Option<String>,
    pub ended_at: String,
    pub outputs: Vec<Output>,
    pub verification: Verification,
}

/// An effect is delivered once, separately from the command acknowledgement.
/// Both identifiers must be echoed on callbacks, including reconciliation.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Binding {
    pub job_id: String,
    pub session_id: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    Launch(Binding, Config),
    Stop(Binding),
    Probe(Binding),
    Verify(Binding),
}

/// P2 deliberately exposes no "saved" signal. Only a future media verifier
/// may supply the evidence for a playable output.
#[derive(Debug, Clone, Copy)]
pub enum Signal {
    Progress,
    SourceLost,
    Disconnected,
    ConfirmedRunning,
    ConfirmedNotStarted,
    Draining,
    Finalizing,
    ConfirmedEnded,
    VerificationUnavailable,
    InvalidMedia,
}

pub(super) struct Stamp {
    pub ms: u64,
    pub utc: String,
}

pub(super) trait Clock: Send {
    fn now(&self) -> Stamp;
}

pub(super) struct SystemClock(pub Instant);

impl Clock for SystemClock {
    fn now(&self) -> Stamp {
        Stamp {
            ms: self.0.elapsed().as_millis() as u64,
            utc: OffsetDateTime::now_utc()
                .format(&Rfc3339)
                .expect("valid system UTC"),
        }
    }
}
