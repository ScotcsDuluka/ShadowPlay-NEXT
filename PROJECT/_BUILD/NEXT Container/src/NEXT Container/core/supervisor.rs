//! Supervise only children launched by this instance, never processes found by name.
//! Kept unwired until the matching DEV worker and its health contract are available.

use std::{
    io,
    process::{Child, Command, ExitStatus},
    time::{Duration, Instant},
};

const STARTUP_GRACE: Duration = Duration::from_secs(60);
pub(crate) const RETRY_DELAY: Duration = Duration::from_secs(30);
const MAX_UNHEALTHY: u8 = 3;

#[derive(Clone, Copy, Debug)]
pub(crate) enum Health {
    Unknown,
    Ready,
    Failed,
}

struct Watchdog {
    started: Instant,
    failures: u8,
}

impl Watchdog {
    fn new(now: Instant) -> Self {
        Self {
            started: now,
            failures: 0,
        }
    }

    fn restart_requested(&mut self, now: Instant, health: Health) -> bool {
        if now.saturating_duration_since(self.started) < STARTUP_GRACE {
            return false;
        }
        match health {
            Health::Ready | Health::Unknown => self.failures = 0,
            Health::Failed => self.failures = self.failures.saturating_add(1),
        }
        self.failures >= MAX_UNHEALTHY
    }
}

struct OwnedChild {
    handle: Child,
    watchdog: Watchdog,
}

pub(crate) struct Supervisor {
    child: Option<OwnedChild>,
    retry_at: Option<Instant>,
}

#[derive(Debug)]
pub(crate) enum Tick {
    Started(u32),
    HealthyOrWaiting,
    Exited(ExitStatus),
    RestartDeferred,
}

impl Supervisor {
    pub(crate) fn new() -> Self {
        Self {
            child: None,
            retry_at: None,
        }
    }

    // A worker integration supplies its project-owned, reviewed launch command.
    // Never pass untrusted CLI, IPC, config paths or arguments into this method.
    pub(crate) fn tick(
        &mut self,
        now: Instant,
        health: Health,
        command: &mut Command,
    ) -> io::Result<Tick> {
        if let Some(owned) = &mut self.child {
            if let Some(status) = owned.handle.try_wait()? {
                self.child = None;
                self.retry_at = Some(now + RETRY_DELAY);
                return Ok(Tick::Exited(status));
            }
            if owned.watchdog.restart_requested(now, health) {
                self.stop()?;
                self.retry_at = Some(now + RETRY_DELAY);
                return Ok(Tick::RestartDeferred);
            }
            return Ok(Tick::HealthyOrWaiting);
        }
        if self.retry_at.is_some_and(|earliest| now < earliest) {
            return Ok(Tick::HealthyOrWaiting);
        }
        self.retry_at = Some(now + RETRY_DELAY);
        let handle = command.spawn()?;
        let pid = handle.id();
        self.child = Some(OwnedChild {
            handle,
            watchdog: Watchdog::new(now),
        });
        Ok(Tick::Started(pid))
    }

    // Only explicit user power OFF cancels pending retry. Crash/watchdog and
    // unavailable-config shutdown retain their existing backoff.
    pub(crate) fn stop_for_power_off(&mut self) -> io::Result<()> {
        self.stop()?;
        self.retry_at = None;
        Ok(())
    }

    pub(crate) fn stop(&mut self) -> io::Result<()> {
        if let Some(owned) = &mut self.child {
            if owned.handle.try_wait()?.is_none() {
                if let Err(e) = owned.handle.kill() {
                    if owned.handle.try_wait()?.is_none() {
                        return Err(e);
                    }
                }
                owned.handle.wait()?;
            }
            self.child = None;
        }
        Ok(())
    }
}

impl Drop for Supervisor {
    fn drop(&mut self) {
        let _ = self.stop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grace_then_three_consecutive_failures() {
        let now = Instant::now();
        let mut w = Watchdog::new(now);
        for i in [1, 5, 55, 59] {
            assert!(!w.restart_requested(now + Duration::from_secs(i), Health::Failed));
        }
        assert!(!w.restart_requested(now + STARTUP_GRACE, Health::Failed));
        assert!(!w.restart_requested(now + Duration::from_secs(65), Health::Failed));
        assert!(!w.restart_requested(now + Duration::from_secs(70), Health::Ready));
        assert!(!w.restart_requested(now + Duration::from_secs(75), Health::Failed));
        assert!(!w.restart_requested(now + Duration::from_secs(80), Health::Failed));
        assert!(w.restart_requested(now + Duration::from_secs(85), Health::Failed));
    }

    #[test]
    fn a_missing_probe_never_counts_as_failure() {
        let now = Instant::now();
        let mut w = Watchdog::new(now);
        for i in 0..10 {
            assert!(
                !w.restart_requested(now + STARTUP_GRACE + Duration::from_secs(i), Health::Failed)
            );
            assert!(!w.restart_requested(
                now + STARTUP_GRACE + Duration::from_secs(i),
                Health::Unknown
            ));
        }
    }

    #[cfg(windows)]
    fn fixture() -> Command {
        use std::os::windows::process::CommandExt;
        let mut p = Command::new(
            std::path::PathBuf::from(std::env::var_os("SystemRoot").unwrap())
                .join("System32")
                .join("ping.exe"),
        );
        p.args(["-n", "60", "127.0.0.1"])
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .creation_flags(0x08000000);
        p
    }

    #[test]
    #[cfg(windows)]
    fn only_owned_child_is_stopped_and_its_restart_waits() {
        struct Fixture(Child);
        impl Drop for Fixture {
            fn drop(&mut self) {
                let _ = self.0.kill();
                let _ = self.0.wait();
            }
        }
        let mut unrelated = Fixture(fixture().spawn().unwrap());
        let now = Instant::now();
        let mut s = Supervisor::new();
        let mut command = fixture();
        let pid = match s.tick(now, Health::Unknown, &mut command).unwrap() {
            Tick::Started(pid) => pid,
            other => panic!("expected owned process: {other:?}"),
        };
        assert_ne!(pid, unrelated.0.id());
        let start = now + STARTUP_GRACE;
        for offset in [0, 5] {
            assert!(matches!(
                s.tick(
                    start + Duration::from_secs(offset),
                    Health::Failed,
                    &mut command
                )
                .unwrap(),
                Tick::HealthyOrWaiting
            ));
        }
        let restart_at = start + Duration::from_secs(10);
        assert!(matches!(
            s.tick(restart_at, Health::Failed, &mut command).unwrap(),
            Tick::RestartDeferred
        ));
        assert!(unrelated.0.try_wait().unwrap().is_none());
        assert!(matches!(
            s.tick(
                restart_at + RETRY_DELAY - Duration::from_secs(1),
                Health::Unknown,
                &mut command
            )
            .unwrap(),
            Tick::HealthyOrWaiting
        ));
        assert!(matches!(
            s.tick(restart_at + RETRY_DELAY, Health::Unknown, &mut command)
                .unwrap(),
            Tick::Started(_)
        ));
        s.stop().unwrap();
        assert!(unrelated.0.try_wait().unwrap().is_none());
    }

    #[test]
    #[cfg(windows)]
    fn observed_exit_reports_status_and_throttles_relaunch() {
        let system =
            std::path::PathBuf::from(std::env::var_os("SystemRoot").unwrap()).join("System32");
        let mut command = Command::new(system.join("cmd.exe"));
        use std::os::windows::process::CommandExt;
        command
            .args(["/D", "/C", "exit", "7"])
            .creation_flags(0x08000000);
        let now = Instant::now();
        let mut s = Supervisor::new();
        assert!(matches!(
            s.tick(now, Health::Unknown, &mut command).unwrap(),
            Tick::Started(_)
        ));
        let until = Instant::now() + Duration::from_secs(5);
        loop {
            let tick_at = Instant::now();
            match s.tick(tick_at, Health::Unknown, &mut command).unwrap() {
                Tick::Exited(status) => {
                    assert_eq!(status.code(), Some(7));
                    assert!(matches!(
                        s.tick(
                            tick_at + Duration::from_secs(1),
                            Health::Unknown,
                            &mut command
                        )
                        .unwrap(),
                        Tick::HealthyOrWaiting
                    ));
                    break;
                }
                Tick::HealthyOrWaiting if tick_at < until => {
                    std::thread::sleep(Duration::from_millis(20))
                }
                other => panic!("exit was not observed: {other:?}"),
            }
        }
    }
}

#[cfg(all(test, windows))]
#[path = "supervisor_worker_smoke.rs"]
mod worker_smoke;
