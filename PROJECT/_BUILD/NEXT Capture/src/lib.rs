//! NEXT Capture standalone runtime and session control. No capture providers.
pub mod adapter;
mod config;
mod diagnostics;
pub mod ipc;
mod paths;
mod platform;
mod product_output;
pub mod product_lane;
pub use product_output::OutputBinding;
pub mod session;

pub use config::Config;
use diagnostics::Diagnostics;
use paths::DataDirs;
use serde::Serialize;
pub use session::{SessionManager, Status};
use std::{env, os::windows::io::OwnedHandle};

pub type Result<T> = std::result::Result<T, &'static str>;

#[derive(Debug, Serialize, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Ready,
    Degraded,
    ShuttingDown,
}

pub struct Runtime {
    sessions: SessionManager,
    resources: Option<Resources>,
}

struct Resources {
    log: Diagnostics,
    dirs: DataDirs,
    // Fields drop in declaration order. Release the lease after files and directories.
    _owner: OwnedHandle,
}

impl Runtime {
    pub fn isolated_test_layout()->bool {
        env::current_exe().ok().is_some_and(|exe|paths::channel(&exe)=="TEST")
            && env::var_os("SHADOWPLAY_NEXT_DATA").is_some()
    }

    pub fn start() -> Result<Self> {
        let exe = env::current_exe().map_err(|_| "identity_unavailable")?;
        let channel = paths::channel(&exe);
        if channel=="Product"&&(env::var_os("SHADOWPLAY_NEXT_DATA").is_some()||env::var_os("NEXT_OVERLAY_DATA_FILE").is_some()){
            return Err("production_settings_override");
        }
        let session_id = platform::session_id()?;
        let owner = platform::acquire(channel, session_id)?;
        let runtime_id = platform::runtime_id()?;
        let mut dirs = DataDirs::open(channel, session_id)?;
        // Preflight the configured output before opening a log or creating a config.
        let loaded=Config::load(&dirs.root).and_then(|v|{
            if v.as_ref().is_some_and(|c|(channel!="Product"&&c.production_output.is_some())||(channel=="Product"&&c.desktop_test.is_some()&&!product_lane::configured(c))){
                return Err("config_channel_mismatch")
            }
            Ok(v)
        });
        if matches!(loaded, Err("unsafe_path")) {
            return Err("unsafe_path");
        }
        let defaults = Config::default();
        let settings = loaded
            .as_ref()
            .ok()
            .map(|v| v.as_ref().unwrap_or(&defaults));
        dirs.prepare(if channel == "Product" { None } else { settings.map(|s| s.output_folder.as_str()) })?;
        let log = Diagnostics::new(dirs.root.join("Logs"));
        let log_ok = log.record(&runtime_id, "initializing", "startup");
        let config = match loaded {
            Ok(None) => defaults.save(&dirs.root, None).map(|()| defaults),
            Ok(Some(existing)) => Ok(existing),
            Err(code) => Err(code),
        };
        let issue = config
            .as_ref()
            .err()
            .copied()
            .or((!log_ok).then_some("log_unavailable"));
        let mut sessions = SessionManager::new(
            runtime_id,
            channel,
            session_id,
            config.ok(),
            issue,
            dirs.root.join("Journal"),
        );
        if let Err(reason) = sessions.restore_completed() {
            sessions.fault = issue.or(Some(reason));
        }
        let status = sessions.status();
        if !log.record(
            &status.runtime_id,
            "initialized",
            status.reason.unwrap_or("ok"),
        ) && issue.is_none()
        {
            sessions.fault = Some("log_unavailable");
        }
        Ok(Self {
            sessions,
            resources: Some(Resources {
                log,
                dirs,
                _owner: owner,
            }),
        })
    }

    /// Readiness metadata only, not a recording authorization or path disclosure.
    pub(crate) fn production_output_status(&self) -> serde_json::Value {
        if self.status().channel != "Product" {return serde_json::Value::Null;}
        match product_output::resolve() {
            Ok(root) => serde_json::json!({"available":true,"configured":true,
                "bound":self.config().and_then(|c|c.production_output.as_ref()).is_some_and(|b|b.same_root(&root.binding))}),
            Err(reason) => serde_json::json!({"available":false,"configured":false,"reason":reason}),
        }
    }

    pub fn status(&self) -> Status {
        self.sessions.status()
    }
    pub fn sessions(&mut self) -> &mut SessionManager {
        &mut self.sessions
    }
    pub fn config(&self) -> Option<&Config> {
        self.sessions.config.as_ref()
    }

    /// In-process settings transaction. The future IPC layer must also verify runtimeId.
    pub fn update_config(&mut self, mut next: Config) -> Result<()> {
        #[cfg(feature = "dev-synthetic-smoke")]
        if self.sessions.dev_smoke() {
            return Err("dev_smoke_config_locked");
        }
        let resources = self.resources.as_mut().ok_or("shutting_down")?;
        if let Some(err) = self.sessions.fault {
            return Err(err);
        }
        if self.sessions.manual_video() && self.sessions.status().channel=="DEV" {
            let status=self.sessions.status();
            if status.recording_state!=session::RecordingState::Idle || status.active_job.is_some() || !status.can_start {return Err("recording_active")}
            let current=self.sessions.config.as_ref().ok_or("config_invalid")?.clone();
            let previous=current.desktop_test.as_ref().and_then(|p|p.video.clone()).ok_or("video_config_invalid")?;
            let requested=next.desktop_test.as_ref().and_then(|p|p.video.clone()).ok_or("video_config_invalid")?;
            let mut only_video=next.clone();
            only_video.desktop_test.as_mut().ok_or("video_config_invalid")?.video=Some(previous.clone());
            only_video.microphone=current.microphone;
            if only_video!=current {return Err("dev_manual_config_locked")}
            next.validate_for_session(true)?;
            #[cfg(feature="dev-manual")]
            if requested.audio.mic_enabled && (!previous.audio.mic_enabled || requested.audio.mic_endpoint_id!=previous.audio.mic_endpoint_id) {
                let endpoints=duluka_control::capture_endpoints_json();
                if !endpoints.as_array().is_some_and(|list|list.iter().any(|d|d["id"].as_str()==requested.audio.mic_endpoint_id.as_deref())) {return Err("mic_endpoint_unavailable")}
            }
            crate::config::save_manual_video(&resources.dirs.root,&previous,&requested)?;
            self.sessions.manual_target=next.desktop_test.clone();
            self.sessions.config=Some(next);
            self.sessions.revision+=1;
            if !resources.log.record(&status.runtime_id,"manual_video_updated","ok"){self.sessions.fault=Some("log_unavailable");}
            return Ok(())
        }
        if next.source == "Desktop" && self.sessions.status().channel != "TEST" && !(cfg!(feature="product-manual")&&self.sessions.status().channel=="Product") {
            return Err("desktop_test_only");
        }
        if self.sessions.desktop_armed() || (self.sessions.status().active_job.is_some() && self.sessions.config.as_ref().is_some_and(|c|c.source=="Desktop")) {
            return Err("desktop_test_config_locked");
        }
        let current = self.sessions.config.as_ref().ok_or("config_invalid")?;
        if next.config_revision != current.config_revision {
            return Err("config_conflict");
        }
        next.config_revision += 1;
        // Product destinations are derived only from the user's explicit saved
        // Gallery choice. Never accept a path or identity supplied by IPC.
        let mut selected_guard=None;
        let guard = if self.sessions.status().channel == "Product" {
            if self.sessions.status().active_job.is_some(){ return Err("recording_active"); }
            let selected=product_output::resolve()?;
            next.production_output=Some(selected.binding.clone());
            if next.source=="Desktop"{
                if !std::env::current_exe().ok().is_some_and(|p|product_lane::installed_product(&p)){return Err("product_layout_required")}
                product_lane::validate_display(&next)?;
            }
            selected_guard=Some(selected);
            None
        } else {
            if next.production_output.is_some(){return Err("production_output_not_allowed");}
            Some(resources.dirs.pin_output(&next.output_folder)?)
        };
        next.validate()?;
        next.save(&resources.dirs.root, Some(current))?;
        drop(selected_guard);
        resources.dirs.output_guard = guard;
        self.sessions.revision += 1;
        self.sessions.config = Some(next);
        if self.sessions.status().channel=="Product" {
            self.sessions.manual_target=None;
            self.sessions.set_nvenc_ready(false);
        }
        if !resources
            .log
            .record(&self.sessions.status().runtime_id, "config_updated", "ok")
        {
            self.sessions.fault = Some("log_unavailable");
        }
        Ok(())
    }

    pub(crate) fn job_folder(
        &self,
        config: &Config,
        id: &str,
    ) -> Result<(std::path::PathBuf, Vec<std::fs::File>)> {
        if !duluka_control::valid_id(id) {
            return Err("invalid_job");
        }
        config.validate_for_session(self.sessions.manual_video() && self.config()==Some(config))?;
        let dirs = &self.resources.as_ref().ok_or("runtime_unavailable")?.dirs;
        if self.status().channel == "Product" {
            let b = config.production_output.as_ref().ok_or("gallery_not_configured")?;
            let current=product_output::resolve()?;
            if !b.same_root(&current.binding) {return Err("gallery_selection_changed");}
            let (parent, mut guards) = b.job_parent(true)?;
            guards.extend(current.handles);
            return Ok((parent.join(id), guards));
        }
        if config.production_output.is_some(){return Err("production_output_not_allowed");}
        let guard = dirs.pin_output(&config.output_folder)?;
        Ok((
            dirs.root
                .join("Output")
                .join(&config.output_folder)
                .join(id),
            vec![guard],
        ))
    }

    /// Resolve previously accepted output without creating directories or following
    /// the current Gallery preference. Read-only historical media remains readable.
    pub(crate) fn existing_job_folder(&self, config:&Config, id:&str)
        ->Result<(std::path::PathBuf,Vec<std::fs::File>)>{
        if !duluka_control::valid_id(id){return Err("invalid_job")}
        config.validate_for_session(self.sessions.manual_video() && self.config()==Some(config))?;
        let dirs=&self.resources.as_ref().ok_or("runtime_unavailable")?.dirs;
        let (folder,guards)=if self.status().channel=="Product"{
            config.production_output.as_ref().ok_or("gallery_not_configured")?.job_parent(false)?
        }else{
            if config.production_output.is_some(){return Err("production_output_not_allowed")}
            let output=dirs.root.join("Output");let guard=paths::pin_dir(&output)?;
            let folder=output.join(&config.output_folder);let inner=paths::pin_dir(&folder)?;
            (folder,vec![guard,inner])
        };
        Ok((folder.join(id),guards))
    }

    /// Only the Capture owner resolves the historic accepted job's output.
    /// No caller-supplied filesystem path or current-config substitution.
    pub(crate) fn gallery_receipt(
        &self, runtime: &str, job: &str, session: &str,
    ) -> Result<serde_json::Value> {
        let (config, result, expected) = self.sessions.gallery_binding(runtime, job, session)?;
                let (dir,_guards)=self.existing_job_folder(&config,job)?;
let _job_guard = paths::pin_dir(&dir)?;
        let file_path = dir.join("recording.mp4");
        let (_file, observed) = paths::verified_media(&file_path)?;
        if observed != expected {
            return Err("gallery_media_changed");
        }
        let mut receipt=serde_json::json!({
            "runtimeId":runtime, "jobId":job, "sessionId":session,
            "channel":self.status().channel, "windowsSessionId":self.status().windows_session_id,
            "configRevision":config.config_revision, "outputFolder":config.output_folder,
            "profile":config.profile, "desktopTest":config.desktop_test, "fileId":job, "path":file_path,
            "mediaIdentity":observed, "result":result
        });
        if let Some(b)=config.production_output { receipt["productionOutput"]=serde_json::json!(b); }
        Ok(receipt)
    }

    /// Atomically close admission only when recording is known to be idle.
    pub fn request_idle_shutdown(&mut self,runtime_id:&str,expected_revision:u64)->Result<()> {
        let status=self.status();
        if status.runtime_id!=runtime_id || status.revision!=expected_revision{return Err("stale_runtime_or_revision")}
        if status.recording_state!=session::RecordingState::Idle||status.active_job.is_some(){return Err("recording_active")}
        self.sessions.close()
    }
    pub fn shutdown(&mut self) -> Result<()> {
        self.sessions.close()?;
        let Some(resources) = self.resources.take() else {
            return Ok(());
        };
        resources
            .log
            .record(&self.status().runtime_id, "shutdown", "normal")
            .then_some(())
            .ok_or("log_unavailable")
    }
}
pub mod hardware;
mod plan;
