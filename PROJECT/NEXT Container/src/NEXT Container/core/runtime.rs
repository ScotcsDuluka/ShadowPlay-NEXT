use super::{config::Config, logging, paths::Paths};
#[cfg(windows)]
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
use std::{env, io, path::Path};

#[cfg(windows)]
pub(crate) struct ServiceRuntime {
    paths: Paths,
    config: Config,
    overlay: super::overlay::OverlayPower,
    // Live OSC.Enabled verdict shared with the control pipe; off wins for every overlay command.
    power: Arc<AtomicBool>,
    gate: Arc<super::build_gate::ServiceGate>,
    _control: Option<super::control_pipe::ControlPipe>,
}

#[cfg(windows)]
impl ServiceRuntime {
    pub(crate) fn start(exe: &Path) -> io::Result<Self> {
        Self::start_with(|| Paths::for_service(exe))
    }
    fn start_with(paths: impl FnOnce() -> io::Result<Paths>) -> io::Result<Self> {
        let paths = paths()?;
        let config = Config::load(&paths)?;
        let overlay = super::overlay::OverlayPower::read(&paths);
        let gate=Arc::new(super::build_gate::ServiceGate::new(&paths.root));
        let power = Arc::new(AtomicBool::new(gate.allowed()&&matches!(
            overlay,
            super::overlay::OverlayPower::On
        )));
        // Disabled by default until the installer provisions the explicit client SID.
        let control = config
            .control_client_sid
            .as_deref()
            .map(|sid| super::control_pipe::ControlPipe::start(sid, &paths, power.clone(), gate.clone()))
            .transpose()?;
        let runtime = Self {
            paths,
            config,
            overlay,
            power,
            gate,
            _control: control,
        };
        runtime.log(&format!(
            "NEXT Container {} runtime initialized; Container User owned by interactive sign-in task",
            crate::VERSION
        ));
        runtime.log_overlay();
        if runtime._control.is_some() {
            runtime.log("Overlay Control pipe ready");
        }
        Ok(runtime)
    }

    // A failing log sink must never keep overlay control down; the user-side
    // chain follows the same rule.
    fn log(&self, message: &str) {
        let _ = logging::write(&self.paths, self.config.logging, message);
    }

    fn log_overlay(&self) {
        self.log(&format!("OSC requested power: {}", self.overlay.label()))
    }

    pub(crate) fn refresh_overlay(&mut self) {
        self.gate.refresh();
        let next = super::overlay::OverlayPower::read(&self.paths);
        self.power.store(self.gate.allowed()&&next==super::overlay::OverlayPower::On,Ordering::Release);
        if next != self.overlay {
            self.overlay = next;

            self.log_overlay();
        }
    }

    pub(crate) fn shutdown(self) {
        self.log("NEXT Container runtime stopped")
    }
}

pub fn run() -> Result<(), Box<dyn std::error::Error>> {
    #[cfg(windows)]
    if env::args().skip(1).any(|a| a == "--service") {
        return super::service::run().map_err(Into::into);
    }
    // Only SCM service mode may own a resident Container process.
    // Keep an explicit one-shot check for development; a double-click exits.
    if !env::args().skip(1).any(|a| a == "--once") {
        #[cfg(windows)]
        {
            return super::install::run().map_err(Into::into);
        }
        #[cfg(not(windows))]
        {
            return Ok(());
        }
    }
    let exe = env::current_exe()?;
    let paths = Paths::for_user(&exe)?;
    let config = Config::load(&paths)?;
    logging::write(
        &paths,
        config.logging,
        &format!(
            "Container {} one-shot config check; no services active",
            crate::VERSION
        ),
    )?;
    Ok(())
}

/// Per-user owner of the OSC chain. Only a desktop session may run window-owning
/// children; the SCM service stays in Session 0 without workers.
pub fn run_user() -> Result<(), Box<dyn std::error::Error>> {
    #[cfg(windows)]
    {
        super::user_chain::run().map_err(Into::into)
    }
    #[cfg(not(windows))]
    {
        Ok(())
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn service_lifecycle_reads_dev_config_and_logs_without_enabling_user() {
        let dir = env::temp_dir().join(format!(
            "spn-container-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        // The same relative layout SHADOWPLAY_NEXT_DATA gives a sandbox.
        let side = |user: bool| {
            Paths::with_roots(
                dir.join("App"),
                dir.join("ProgramData").join("ShadowPlay NEXT DEV"),
                user.then(|| dir.join("Local").join("ShadowPlay NEXT DEV")),
            )
        };
        let mut runtime = ServiceRuntime::start_with(|| side(false)).unwrap();
        let paths = side(false).unwrap();
        assert!(
            !paths.config().exists(),
            "missing service config uses in-memory defaults"
        );
        let launcher = paths.launcher_config();
        for (config, expected) in [
            (
                r#"{"OSC":{"Enabled":true}}"#,
                super::super::overlay::OverlayPower::On,
            ),
            (
                r#"{"OSC":{"Enabled":false}}"#,
                super::super::overlay::OverlayPower::Off,
            ),
            ("{", super::super::overlay::OverlayPower::Unavailable),
        ] {
            fs::write(&launcher, config).unwrap();
            runtime.refresh_overlay();
            assert_eq!(runtime.overlay, expected);
        }
        runtime.shutdown();
        let log = fs::read_to_string(paths.log()).unwrap();
        assert!(log.contains("runtime initialized; Container User owned by interactive sign-in task"));
        assert!(log.contains("runtime stopped"));
        fs::write(
            paths.config(),
            br#"{"Logging":{"Enabled":false},"User":{"Enabled":true}}"#,
        )
        .unwrap();
        let runtime = ServiceRuntime::start_with(|| side(false)).unwrap();
        assert!(runtime.config.user_requested);
        // Nothing in the app tree is configuration anymore.
        let legacy = dir.join("App").join("NVIDIA Config");
        fs::create_dir_all(&legacy).unwrap();
        fs::write(
            legacy.join("Container.config.json"),
            "invalid ignored legacy file",
        )
        .unwrap();
        fs::write(
            legacy.join("Launcher.config.json"),
            r#"{"OSC":{"Enabled":true}}"#,
        )
        .unwrap();
        let standalone = Config::load(&side(false).unwrap()).unwrap();
        assert!(!standalone.logging && standalone.user_requested);
        let runtime = ServiceRuntime::start_with(|| side(false)).unwrap();
        assert_eq!(
            runtime.overlay,
            super::super::overlay::OverlayPower::Unavailable,
            "only the Launcher file in ProgramData is read (it still holds the invalid text above)"
        );
        runtime.shutdown();
        assert_eq!(
            fs::read_to_string(paths.log()).unwrap(),
            log,
            "logging off must not append"
        );
        fs::write(paths.config(), "not json").unwrap();
        assert!(
            matches!(ServiceRuntime::start_with(|| side(false)), Err(e) if e.kind() == io::ErrorKind::InvalidData)
        );
        fs::remove_dir_all(dir).unwrap();
    }
}
