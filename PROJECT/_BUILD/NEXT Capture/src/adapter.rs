//! One child per job on inherited stdin/stdout. Desktop acquisition requires
//! an explicit TEST arm or a configured Build-DEV manual recording.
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
    _folder: Vec<fs::File>,
    job_guard: Option<fs::File>,
    deadline: Option<Instant>,
}
impl Drop for Active {
    fn drop(&mut self) {
        if self.child.try_wait().ok().flatten().is_none() {
            let _ = self.child.kill();
        }
        let _ = self.child.wait();
    }
}
struct Standby {
    child: Child,
    ready: Receiver<(bool,std::process::ChildStdout)>,
}
impl Standby {
    fn spawn(worker:&PathBuf, plan:&duluka_control::DesktopTestPlan, system:bool)->Option<Self>{
        let mut child=launch(worker).arg("--dev-warm").arg(serde_json::to_string(plan).ok()?)
            .env("DULUKA_DEV_MANUAL",if system {"system"} else {"video-only"}).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().ok()?;
        let mut out=child.stdout.take()?;
        let (tx,rx)=mpsc::channel();
        thread::spawn(move||{
            let ready=matches!(duluka_control::read::<Event>(&mut out),Ok(Event::Ready));
            let _=tx.send((ready,out));
        });
        // Deliver the original pipe back once the worker acknowledges prewarming.
        Some(Self{child,ready:rx})
    }
    fn shutdown(mut self){let _=self.child.kill();let _=self.child.wait();}
    fn begin(mut self,job:&str,dir:&PathBuf)->Option<Child>{
        if let Ok((true,out))=self.ready.try_recv(){
            self.child.stdout=Some(out);
            if let Some(input)=self.child.stdin.as_mut(){
                if duluka_control::write(input,(job,dir)).is_ok(){return Some(self.child)}
            }
        }
        let _=self.child.kill();
        let _=self.child.wait();
        None
    }
}
pub struct Adapter {
    standby: Option<Standby>,
    worker: PathBuf,
    active: Option<Active>,
    desktop_test: Option<duluka_control::DesktopTestPlan>,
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
    /// Compile-time opt-in for one manual synthetic recording in Build-DEV.
    /// Never reuse installed settings, arm desktop capture or start recording here.
    #[cfg(feature = "dev-synthetic-smoke")]
    pub fn dev_smoke() -> Result<(Runtime, Self)> {
        let exe = env::current_exe().map_err(|_| "identity_unavailable")?;
        if !Self::dev_layout(&exe) {
            return Err("dev_smoke_layout");
        }
        let root = std::path::PathBuf::from(
            env::var_os("SHADOWPLAY_NEXT_DATA").ok_or("dev_smoke_data_required")?
        );
        paths::validate_absolute(&root)?;
        // Create, never reuse, a private session tree before opening any config.
        std::fs::create_dir(&root).map_err(|_| "dev_smoke_requires_new_directory")?;
        let _guard = paths::pin_dir(&root)?;
        let mut rt = Runtime::start()?;
        let worker = exe.with_file_name("Duluka-Capture-Worker.exe");
        if !paths::check_file(&worker)? {
            return Err("worker_missing");
        }
        if !matches!(Self::one(launch(&worker).arg("--probe"))?, Event::Ready) {
            return Err("worker_probe_failed");
        }
        rt.sessions().arm_dev_smoke()?;
        Ok((rt, Self { standby:None, worker, active: None, desktop_test: None }))
    }

    #[cfg(feature = "dev-synthetic-smoke")]
    fn dev_layout(exe: &std::path::Path) -> bool {
        exe.is_absolute() && exe.ends_with("Build-DEV/NEXT Capture/NEXT Capture.exe")
            && paths::channel(exe) == "DEV"
    }

    #[cfg(feature="dev-manual")]
    pub fn installed_manual(rt: &mut Runtime) -> Result<Option<Self>> {
        let exe = env::current_exe().map_err(|_| "identity_unavailable")?;
        if !exe.ends_with("Build-DEV/NEXT Capture/NEXT Capture.exe")
            || rt.status().channel != "DEV" || env::var_os("SHADOWPLAY_NEXT_DATA").is_some()
            || rt.sessions().fault.is_some() || rt.config()!=Some(&crate::Config::default()) {
            return Ok(None);
        }
        let target = exe.with_file_name("manual-display.json");
        if !paths::check_file(&target)? {return Ok(None);}
        use std::io::Read;
        let mut bytes=Vec::new();
        fs::File::open(target).and_then(|f|f.take(8193).read_to_end(&mut bytes)).map_err(|_|"display_unreadable")?;
        if bytes.len()>8192{return Err("invalid_display")}
        let mut plan:duluka_control::DesktopTestPlan=serde_json::from_slice(&bytes).map_err(|_|"invalid_display")?;
        if !plan.valid() || plan.recreate_after_frames.is_some(){return Err("invalid_display")}
        let owner_root=&rt.resources.as_ref().ok_or("runtime_unavailable")?.dirs.root;
        plan.video=Some(crate::config::load_manual_video(owner_root)?.unwrap_or_default());
        let worker=exe.with_file_name("Duluka-Capture-Manual.exe");
        if !paths::check_file(&worker)? {return Err("worker_missing")}
        let json=serde_json::to_string(&plan).map_err(|_|"invalid_display")?;
        if !matches!(Self::one(launch(&worker).arg("--desktop-preflight").arg(json))?,Event::Ready) {
            return Err("desktop_preflight_failed");
        }
        // Runtime-only selection. Keep persisted user settings untouched.
        let audio_path=exe.with_file_name("manual-audio.json");
        let system=if paths::check_file(&audio_path)? {
            let mut data=Vec::new();
            fs::File::open(audio_path).and_then(|f|f.take(1025).read_to_end(&mut data)).map_err(|_|"audio_unreadable")?;
            if data.len()>1024{return Err("invalid_audio")}
            #[derive(serde::Deserialize)]
            #[serde(deny_unknown_fields,rename_all="camelCase")]
            struct ManualAudio {system_audio:bool}
            serde_json::from_slice::<ManualAudio>(&data).map_err(|_|"invalid_audio")?.system_audio
        } else {false};
        let encoder=crate::hardware::desktop_encoder(&plan.luid)?;
        let config=crate::Config {config_revision:2,encoder:Some(encoder.into()),system_audio:system,microphone:plan.video.as_ref().is_some_and(|v|v.audio.mic_enabled),source:"Desktop".into(),
            desktop_test:Some(plan.clone()),output_folder:"Desktop".into(),..Default::default()};
        config.validate_for_session(true)?;
        let dirs=&mut rt.resources.as_mut().ok_or("runtime_unavailable")?.dirs;
        dirs.output_guard=Some(dirs.pin_output(&config.output_folder)?);
        let sessions=rt.sessions();
        sessions.config=Some(config);
        sessions.manual_target=Some(plan.clone());
        sessions.set_nvenc_ready(true);
        Ok(Some(Self{standby:Standby::spawn(&worker,&plan,system),worker,active:None,desktop_test:Some(plan)}))
    }

    #[cfg(feature="product-manual")]
    pub fn installed_product(rt:&mut Runtime)->Result<Option<Self>> {
        let exe=env::current_exe().map_err(|_|"identity_unavailable")?;
        if rt.status().channel!="Product" || !crate::product_lane::installed_product(&exe) || rt.sessions().fault.is_some(){return Ok(None)}
        let Some(config)=rt.config().cloned() else {return Ok(None)};
        if !crate::product_lane::configured(&config){return Ok(None)}
        crate::product_lane::validate_display(&config)?;
        let selected=crate::product_output::resolve()?;
        if !config.production_output.as_ref().is_some_and(|b|b.same_root(&selected.binding)){return Err("gallery_selection_changed")}
        let plan=config.desktop_test.clone().ok_or("product_display_required")?;
        let worker=exe.with_file_name("Duluka-Capture-Manual.exe");
        if !paths::check_file(&worker)?{return Err("worker_missing")}
        let json=serde_json::to_string(&plan).map_err(|_|"invalid_display")?;
        if !matches!(Self::one(launch(&worker).arg("--desktop-preflight").arg(json))?,Event::Ready){return Err("desktop_preflight_failed")}
        let sessions=rt.sessions();
        sessions.manual_target=Some(plan.clone());
        sessions.set_nvenc_ready(true);
        // Product does not acquire or prewarm desktop while idle.
        Ok(Some(Self{standby:None,worker,active:None,desktop_test:Some(plan)}))
    }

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
            standby:None,
            worker,
            active: None,
            desktop_test: None,
        })
    }
    /// Explicit command-line opt-in, a separate TEST sandbox, and one exact
    /// privacy-cleared target. Preflight is synthetic only; no auto Start.
    pub fn enable_desktop(rt:&mut Runtime,plan:duluka_control::DesktopTestPlan)->Result<Self>{
        if rt.status().channel!="TEST" || env::var_os("SHADOWPLAY_NEXT_DATA").is_none() || !plan.valid(){
            return Err("desktop_test_only");
        }
        if rt.sessions().fault.is_some(){return Err("journal_pending")}
        let worker=env::current_exe().map_err(|_|"identity_unavailable")?
            .with_file_name("Duluka-Capture-DesktopTest-Worker.exe");
        if !paths::check_file(&worker)?{return Err("desktop_test_worker_missing")}
        let json=serde_json::to_string(&plan).map_err(|_|"invalid_desktop_plan")?;
        if !matches!(Self::one(launch(&worker).arg("--desktop-preflight").arg(json))?,Event::Ready){
            return Err("desktop_test_preflight_failed")
        }
        let mut config=rt.config().cloned().ok_or("config_invalid")?;
        config.engine_id="duluka".into();config.encoder=Some(crate::hardware::desktop_encoder(&plan.luid)?.into());
        config.source="Desktop".into();config.profile="h264".into();
        config.system_audio=false;config.microphone=false;config.output_folder="DesktopTest".into();
        config.desktop_test=Some(plan.clone());
        rt.update_config(config)?;
        rt.sessions().arm_desktop(plan.clone())?;
        Ok(Self{standby:None,worker,active:None,desktop_test:Some(plan)})
    }

    fn recover(
        rt: &mut Runtime,
        worker: &PathBuf,
        config: &crate::Config,
        job: &str,
    ) -> Result<()> {
        use std::os::windows::fs::OpenOptionsExt;
        let (dir, _folder) = rt.existing_job_folder(config, job)?;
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
        let desktop=self.desktop_test.as_ref();
        let valid_source=match desktop {
            Some(plan)=>config.source=="Desktop" && config.desktop_test.as_ref()==Some(plan),
            None=>config.source=="Synthetic" && config.desktop_test.is_none(),
        };
        if !valid_source
            || (config.system_audio && !rt.sessions().manual_video())
            || (config.microphone && !rt.sessions().manual_video())
            || config.engine_id != "duluka"
            || config.encoder.as_deref() != Some(match desktop {
                Some(plan) => crate::hardware::desktop_encoder(&plan.luid)?,
                None => "nvenc",
            })
        {
            return Err("unsupported_plan");
        }
        let (dir, folder) = rt.job_folder(&config, &binding.job_id)?;
        if dir.exists() {
            return Err("output_exists");
        }
        let product=rt.status().channel=="Product";
        #[cfg(feature="product-manual")]
        let ticket=if product{Some(duluka_control::product_permit::issue(&binding.job_id).map_err(|_|"build_access_denied")?)}else{None};
        #[cfg(not(feature="product-manual"))]
        if product{return Err("build_access_denied")}
        let mut command=launch(&self.worker);
        if let Some(plan)=desktop {
            let json=serde_json::to_string(plan).map_err(|_|"invalid_desktop_plan")?;
                        if product {
                command.args(["--product-manual-job",&binding.job_id]).arg(&dir).arg(json)
                    .env_remove("DULUKA_DEV_MANUAL").env_remove("DULUKA_DESKTOP_TEST_SCOPE");
            } else if rt.sessions().manual_video() {     command.args(["--dev-manual-job",&binding.job_id]).arg(&dir).arg(json)
                    .env("DULUKA_DEV_MANUAL",if config.system_audio {"system"}else{"video-only"});
            } else {
                command.args(["--desktop-test-job",&binding.job_id]).arg(&dir).arg(json)
                    .env("DULUKA_DESKTOP_TEST_SCOPE","cleared-video-only");
            }
        }else{
            command.args(["--synthetic-job",&binding.job_id]).arg(&dir);
        }
        let warmed = self.standby.take().and_then(|s|s.begin(&binding.job_id,&dir));
        let mut child = match warmed {
            Some(child)=>child,
            None=>command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .map_err(|_| "worker_start_failed")?,
        };
        let mut output = child.stdout.take().expect("piped stdout");
        let mut input = child.stdin.take().expect("piped stdin");
        #[cfg(feature="product-manual")]
        if let Some(ticket)=ticket {
            if duluka_control::write(&mut input,ticket).is_err(){
                let _=child.kill();let _=child.wait();return Err("build_access_denied")
            }
        }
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
            deadline: Some(Instant::now() + Duration::from_secs(20)),
        });
        Ok(())
    }
    pub fn tick(&mut self, rt: &mut Runtime) -> Result<()> {
        #[cfg(feature = "dev-synthetic-smoke")]
        rt.sessions().expire_dev_smoke();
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
            if !terminal && active.deadline.is_some_and(|d| Instant::now() >= d) {
                // A manual recording has no wall-clock deadline while running.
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
            if rt.sessions().manual_video() && rt.status().channel=="DEV" {
                self.standby=self.desktop_test.as_ref().and_then(|p|Standby::spawn(&self.worker,p,rt.config().is_some_and(|c|c.system_audio)));
            }
        }
        // Rewarm only the owned standby, never the active recording. A setting change is
        // serialized by the owner and the frozen job plan is used for the next Start.
        if self.active.is_none() && rt.sessions().manual_video() && rt.status().channel=="DEV"{
            let next=rt.config().and_then(|c|c.desktop_test.clone());
            if next!=self.desktop_test {
                if let Some(old)=self.standby.take(){old.shutdown();}
                self.desktop_test=next;
                self.standby=self.desktop_test.as_ref().and_then(|p|Standby::spawn(&self.worker,p,rt.config().is_some_and(|c|c.system_audio)));
            }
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
                            if rt.sessions().manual_video() {
                                active.deadline = Some(Instant::now() + Duration::from_secs(20));
                            }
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
                if rt.sessions().manual_video() && rt.status().recording_state != RecordingState::Stopping {
                    a.deadline = None;
                }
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
                if rt.sessions().manual_video() {
                    let elapsed = rt.status().active_job.and_then(|j|j.elapsed_ms).unwrap_or(0);
                    a.deadline = Instant::now().checked_add(Duration::from_millis(elapsed.saturating_add(35_000)));
                }
            }
            Event::Verified {
                binding,
                frames,
                decoded,
                end_100ns,
                audio_tracks,
            } if matches(&binding) => {
                let output = a.dir.join("recording.mp4");
                let media = if a.job_guard.is_some() {
                    paths::verified_media(&output).ok()
                } else {
                    None
                };
                if media.is_none() {
                    rt.sessions()
                        .adapter_terminal(&a.binding, false, "media_missing")?;
                } else if rt
                    .sessions()
                    .adapter_verified(
                        &a.binding, frames, decoded, end_100ns, audio_tracks,
                        media.as_ref().map(|(_, identity)| identity.clone()),
                    )
                    .is_err()
                {
                    rt.sessions()
                        .adapter_terminal(&a.binding, false, "invalid_media")?;
                }
                return Ok(true);
            }
            Event::DesktopSourceLost {binding} if matches(&binding) => {
                if rt.status().recording_state==RecordingState::Recording {
                    rt.sessions().observe(&a.binding,Signal::SourceLost)?;
                }
            }
            Event::DesktopSourceRecovered {binding} if matches(&binding) => {
                if rt.status().recording_state==RecordingState::Recovering {
                    rt.sessions().observe(&a.binding,Signal::Progress)?;
                }
            }
            Event::DesktopVerified { binding,target,frames,decoded,end_100ns,audio_tracks,max_frame_hold_100ns,source_recreations,scene_hits } if matches(&binding) => {
                let output=a.dir.join("recording.mp4");
                let media=if a.job_guard.is_some(){paths::verified_media(&output).ok()}else{None};
                if media.is_none()||rt.sessions().adapter_desktop_verified(&a.binding,&target,frames,decoded,end_100ns,audio_tracks,max_frame_hold_100ns,source_recreations,scene_hits,
                    media.as_ref().map(|(_,identity)|identity.clone())).is_err(){
                    rt.sessions().adapter_terminal(&a.binding,false,"invalid_desktop_media")?;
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
    pub fn retire_idle(&mut self)->bool{
        if self.active.is_some(){return false}
        if let Some(standby)=self.standby.take(){standby.shutdown()}
        true
    }
    pub fn busy(&self) -> bool {
        self.active.is_some()
    }
}
