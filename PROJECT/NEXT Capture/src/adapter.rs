//! Owned P12 child. Only an explicitly opted-in TEST runtime can enable it.
//! IPC is inherited stdin/stdout, one worker per job; no network, device capture or FFmpeg.
use crate::{
    paths,
    session::{Action, Binding, RecordingState, Signal},
    Result, Runtime,
};
use duluka_control::{Binding as WireBinding, Command as Control, Event};
use std::os::windows::process::CommandExt;
use std::{
    env, fs,
    path::PathBuf,
    process::{Child, ChildStdin, Command, Stdio},
    sync::mpsc::{self, Receiver, TryRecvError},
    thread,
    time::{Duration, Instant},
};
const CREATE_NO_WINDOW: u32 = 0x08000000;
struct Active {
    child: Child,
    input: ChildStdin,
    events: Receiver<std::io::Result<Event>>,
    binding: Binding,
    dir: PathBuf,
    _folder: fs::File,
    job_guard: Option<fs::File>,
    deadline: Instant,
}
impl Drop for Active {
    fn drop(&mut self) {
        if self.child.try_wait().ok().flatten().is_none() {
            let _ = self.child.kill();
        }
        let _ = self.child.wait();
    }
}
pub struct Adapter {
    worker: PathBuf,
    active: Option<Active>,
}
fn launch(path: &PathBuf) -> Command {
    let mut cmd = Command::new(path);
    cmd.creation_flags(CREATE_NO_WINDOW).stderr(Stdio::null());
    cmd
}
fn wire(binding: &Binding) -> Option<WireBinding> {
    Some(WireBinding {
        job_id: binding.job_id.clone(),
        session_id: binding.session_id.clone()?,
    })
}
impl Adapter {
    pub fn enable(rt: &mut Runtime) -> Result<Self> {
        if rt.status().channel != "TEST" || env::var_os("SHADOWPLAY_NEXT_DATA").is_none() {
            return Err("synthetic_test_only");
        }
        let worker = env::current_exe()
            .map_err(|_| "identity_unavailable")?
            .with_file_name("Duluka-Capture-Worker.exe");
        if !paths::check_file(&worker)? {
            return Err("worker_missing");
        }
        if let Some((config, job)) = rt.sessions().interrupted() {
            // Missing, invalid or still-open evidence keeps the original journal fault.
            let _ = Self::recover(rt, &worker, &config, &job);
        }
        if rt.sessions().fault.is_none() {
            if !matches!(Self::one(launch(&worker).arg("--probe"))?, Event::Ready) {
                return Err("worker_probe_failed");
            }
            rt.sessions().set_nvenc_ready(true);
        }
        Ok(Self {
            worker,
            active: None,
        })
    }
    fn recover(
        rt: &mut Runtime,
        worker: &PathBuf,
        config: &crate::Config,
        job: &str,
    ) -> Result<()> {
        use std::os::windows::fs::OpenOptionsExt;
        let (dir, _folder) = rt.job_folder(config, job)?;
        let until = Instant::now() + Duration::from_secs(3);
        let _guard = paths::pin_dir(&dir)?;
        let receipt = dir.join("verified.bin");
        while !paths::check_file(&receipt)? && Instant::now() < until {
            thread::sleep(Duration::from_millis(40))
        }
        let mut guards = Vec::new();
        for path in [receipt, dir.join("recording.mp4")] {
            let file = fs::OpenOptions::new()
                .read(true)
                .share_mode(1)
                .custom_flags(0x00200000)
                .open(path)
                .map_err(|_| "journal_pending")?;
            paths::check_handle(&file)?;
            guards.push(file);
        }
        let event = Self::one(launch(worker).arg("--verify-synthetic").arg(dir))?;
        rt.sessions().reconcile(event)
    }
    fn one(command: &mut Command) -> Result<Event> {
        let mut child = command
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .spawn()
            .map_err(|_| "worker_unavailable")?;
        let mut output = child.stdout.take().ok_or("worker_unavailable")?;
        let (tx, rx) = mpsc::sync_channel(1);
        thread::spawn(move || {
            let _ = tx.send(duluka_control::read::<Event>(&mut output));
        });
        let event = rx.recv_timeout(Duration::from_secs(8));
        let end = Instant::now() + Duration::from_secs(2);
        let status = loop {
            if let Ok(Some(status)) = child.try_wait() {
                break Some(status);
            }
            if Instant::now() >= end {
                let _ = child.kill();
                let _ = child.wait();
                break None;
            }
            thread::sleep(Duration::from_millis(10));
        };
        if !status.is_some_and(|s| s.success()) {
            return Err("worker_probe_failed");
        }
        event.ok().and_then(|v| v.ok()).ok_or("worker_probe_failed")
    }
    fn start(&mut self, rt: &mut Runtime, binding: Binding, config: crate::Config) -> Result<()> {
        if self.active.is_some() {
            return Err("worker_busy");
        }
        if config.source != "Synthetic"
            || config.system_audio
            || config.microphone
            || config.engine_id != "duluka"
            || config.encoder.as_deref() != Some("nvenc")
        {
            return Err("unsupported_plan");
        }
        let (dir, folder) = rt.job_folder(&config, &binding.job_id)?;
        if dir.exists() {
            return Err("output_exists");
        }
        let mut child = launch(&self.worker)
            .args(["--synthetic-job", &binding.job_id])
            .arg(&dir)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .map_err(|_| "worker_start_failed")?;
        let mut output = child.stdout.take().expect("piped stdout");
        let input = child.stdin.take().expect("piped stdin");
        let (tx, events) = mpsc::sync_channel(16);
        thread::spawn(move || loop {
            let msg = duluka_control::read::<Event>(&mut output);
            let eof = msg.is_err();
            if tx.send(msg).is_err() || eof {
                break;
            }
        });
        self.active = Some(Active {
            child,
            input,
            events,
            binding,
            dir,
            _folder: folder,
            job_guard: None,
            deadline: Instant::now() + Duration::from_secs(20),
        });
        Ok(())
    }
    pub fn tick(&mut self, rt: &mut Runtime) -> Result<()> {
        // Pull worker events before dispatching Stop/preparing a new job.
        let mut terminal = false;
        if let Some(active) = self.active.as_mut() {
            // At most one callback per tick keeps the snapshot revision stream ordered.
            match active.events.try_recv() {
                Ok(Ok(event)) => {
                    terminal = match Self::event(rt, active, event) {
                        Ok(done) => done,
                        Err(_) => {
                            rt.sessions().adapter_terminal(
                                &active.binding,
                                false,
                                "worker_protocol_error",
                            )?;
                            rt.sessions().set_nvenc_ready(false);
                            true
                        }
                    };
                }
                Ok(Err(_)) | Err(TryRecvError::Disconnected) => {
                    rt.sessions().adapter_terminal(
                        &active.binding,
                        false,
                        "worker_disconnected",
                    )?;
                    rt.sessions().set_nvenc_ready(false);
                    terminal = true;
                }
                Err(TryRecvError::Empty) => {}
            }
            if !terminal && Instant::now() >= active.deadline {
                // Only terminate the owned synthetic child, preserve its staging file.
                rt.sessions()
                    .adapter_terminal(&active.binding, false, "worker_timeout")?;
                rt.sessions().set_nvenc_ready(false);
                terminal = true;
            }
        }
        if terminal {
            if let Some(active) = self.active.as_mut() {
                let deadline = Instant::now() + Duration::from_millis(100);
                while active.child.try_wait().ok().flatten().is_none() && Instant::now() < deadline
                {
                    thread::sleep(Duration::from_millis(5));
                }
            }
            self.active = None;
        }
        if let Some(action) = rt.sessions().poll()? {
            match action {
                Action::Launch(binding, config) => {
                    if let Err(reason) = self.start(rt, binding.clone(), config) {
                        rt.sessions().adapter_terminal(&binding, false, reason)?;
                        rt.sessions().set_nvenc_ready(false);
                    }
                }
                Action::Stop(binding) => {
                    if let Some(active) = self
                        .active
                        .as_mut()
                        .filter(|a| a.binding.job_id == binding.job_id)
                    {
                        // A Stop before Bound will be reissued by bind_session.
                        if let Some(key) = wire(&binding) {
                            if duluka_control::write(
                                &mut active.input,
                                Control::Stop { binding: key },
                            )
                            .is_err()
                            {
                                rt.sessions().adapter_terminal(
                                    &binding,
                                    false,
                                    "worker_stop_failed",
                                )?;
                                rt.sessions().set_nvenc_ready(false);
                                self.active = None;
                            }
                        }
                    }
                }
                Action::Probe(_) | Action::Verify(_) => {} // child owns verification; no second launch
            }
        }
        Ok(())
    }
    fn event(rt: &mut Runtime, a: &mut Active, event: Event) -> Result<bool> {
        let matches = |b: &WireBinding| wire(&a.binding).as_ref() == Some(b);
        match event {
            Event::Bound { binding }
                if binding.job_id == a.binding.job_id && a.binding.session_id.is_none() =>
            {
                a.binding = rt
                    .sessions()
                    .bind_session(&binding.job_id, &binding.session_id)?;
            }
            Event::Progress { binding, frames: 1 } if matches(&binding) => {
                a.job_guard = Some(paths::pin_dir(&a.dir)?);
                if rt.status().recording_state != RecordingState::Stopping {
                    rt.sessions().observe(&a.binding, Signal::Progress)?;
                }
            }
            Event::Draining { binding } if matches(&binding) => {
                rt.sessions().observe(&a.binding, Signal::Draining)?;
            }
            Event::Finalizing { binding } if matches(&binding) => {
                rt.sessions().observe(&a.binding, Signal::Finalizing)?;
            }
            Event::Finalized { binding } if matches(&binding) => {
                rt.sessions().observe(&a.binding, Signal::ConfirmedEnded)?;
            }
            Event::Verified {
                binding,
                frames,
                decoded,
                end_100ns,
                audio_tracks,
            } if matches(&binding) => {
                let output = a.dir.join("recording.mp4");
                let valid_file = a.job_guard.is_some()
                    && paths::check_file(&output).unwrap_or(false)
                    && fs::File::open(&output).ok().is_some_and(|file| {
                        paths::check_handle(&file).is_ok()
                            && file.metadata().is_ok_and(|m| m.len() > 0)
                    });
                if !valid_file {
                    rt.sessions()
                        .adapter_terminal(&a.binding, false, "media_missing")?;
                } else if rt
                    .sessions()
                    .adapter_verified(&a.binding, frames, decoded, end_100ns, audio_tracks)
                    .is_err()
                {
                    rt.sessions()
                        .adapter_terminal(&a.binding, false, "invalid_media")?;
                }
                return Ok(true);
            }
            Event::Cancelled { binding } if matches(&binding) => {
                rt.sessions()
                    .adapter_terminal(&a.binding, true, "cancelled_before_frame")?;
                return Ok(true);
            }
            Event::Failed { binding, reason } if binding == wire(&a.binding) => {
                eprintln!("duluka_worker: {}", reason.escape_debug());
                rt.sessions()
                    .adapter_terminal(&a.binding, false, "worker_failed")?;
                return Ok(true);
            }
            _ => {
                rt.sessions()
                    .adapter_terminal(&a.binding, false, "invalid_worker_event")?;
                rt.sessions().set_nvenc_ready(false);
                return Ok(true);
            }
        }
        Ok(false)
    }
    pub fn busy(&self) -> bool {
        self.active.is_some()
    }
}
