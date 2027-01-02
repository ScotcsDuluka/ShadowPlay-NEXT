//! Called only after authenticated preflight of the complete image. Guard lives
//! on the install thread because Windows mutex ownership is thread-affine.
use super::{
    fail, identity_service_sid as sid, identity_writer as writer,
    legacy_migration::{orphan_owned_processes, OwnedProcess},
    windows_preflight::{self as wp, ServiceInfo},
    R,
};
use std::{
    fs, io,
    path::{Path, PathBuf},
    ptr,
};
use windows_sys::Win32::{
    Foundation::{CloseHandle, HANDLE, WAIT_ABANDONED, WAIT_OBJECT_0},
    System::Threading::{CreateMutexW, ReleaseMutex, WaitForSingleObject},
};

const CONTAINER: &str = r"NEXT Container\NEXT Container.exe";
const USER: &str = r"NEXT Container\NEXT Container User.exe";
const IMAGE_LOCK: &str = ".next-image-install.lock";
const CAPTURE: &str = r"Local\Duluka.ShadowPlay.Next.CaptureTransition.v1";

#[must_use]
pub struct Lease(HANDLE);
impl Lease {
    fn acquire() -> R<Self> {
        let name: Vec<_> = CAPTURE.encode_utf16().chain(Some(0)).collect();
        // Same mutex as Container's capture_owner. Never signal or terminate a capture.
        unsafe {
            let h = CreateMutexW(ptr::null(), 0, name.as_ptr());
            if h.is_null() {
                return Err(io::Error::last_os_error().into());
            }
            match WaitForSingleObject(h, 5000) {
                WAIT_OBJECT_0 | WAIT_ABANDONED => Ok(Self(h)),
                _ => {
                    CloseHandle(h);
                    Err(fail(
                        "Capture lifecycle transition in progress. Retry when idle.",
                    ))
                }
            }
        }
    }
}
impl Drop for Lease {
    fn drop(&mut self) {
        unsafe {
            ReleaseMutex(self.0);
            CloseHandle(self.0);
        }
    }
}

fn plain(path: &Path) -> R<&str> {
    let p = path
        .to_str()
        .ok_or_else(|| fail("Non-Unicode Product path"))?;
    Ok(p.strip_prefix(r"\\?\").unwrap_or(p))
}

fn idle(
    root: &Path,
    svc: Option<&ServiceInfo>,
    processes: &[OwnedProcess],
    allow_worker: bool,
) -> R<()> {
    let container = root.join(CONTAINER);
    let worker = root.join(USER);
    let mut service_seen = false;
    for p in processes {
        let name = plain(&p.image)?;
        if name.eq_ignore_ascii_case(plain(&container)?)
            && svc.is_some_and(|s| s.pid != 0 && p.pid == s.pid && s.state == 4)
        {
            service_seen = true;
        } else if !allow_worker || !name.eq_ignore_ascii_case(plain(&worker)?) {
            return Err(fail("Product activity detected. Save recordings and close Capture, Overlay and Launcher safely. Launcher updates also require a closed Container User."));
        }
    }
    if svc.is_some_and(|s| s.state == 4) && !service_seen {
        return Err(fail(
            "Running NEXT Container process identity could not be confirmed",
        ));
    }
    Ok(())
}

// Windows preflight's ServiceInfo is read-only. Accept only its exact snapshot
// shape in the authenticated transaction, never a partial service command.
fn deserialize_service<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> Result<Option<ServiceInfo>, D::Error> {
    #[derive(serde::Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Wire {
        binary: String,
        account: String,
        state: u32,
        startup: u32,
        kind: u32,
        pid: u32,
    }
    use serde::Deserialize;
    Ok(Option::<Wire>::deserialize(d)?.map(|v| ServiceInfo {
        binary: v.binary,
        account: v.account,
        state: v.state,
        startup: v.startup,
        kind: v.kind,
        pid: v.pid,
    }))
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct State {
    #[serde(deserialize_with = "deserialize_service")]
    service: Option<ServiceInfo>,
    sid_type: Option<u32>,
}
impl State {
    fn read(root: &Path) -> R<Self> {
        let service = wp::query_service()?;
        let sid_type = service.as_ref().map(|_| sid::configuration()).transpose()?;
        let current = State { service, sid_type };
        current.validate(root)?;
        Ok(current)
    }
    fn observe(root: &Path, allow_worker: bool) -> R<Self> {
        let current = Self::read(root)?;
        idle(
            root,
            current.service.as_ref(),
            &orphan_owned_processes(root)?,
            allow_worker,
        )?;
        Ok(current)
    }
    fn validate(&self, root: &Path) -> R<()> {
        let legal = match (
            wp::classify(self.service.as_ref(), root),
            self.service.as_ref(),
            self.sid_type,
        ) {
            (wp::Guard::Fresh, None, None) => true,
            (wp::Guard::OwnedRunning, Some(s), Some(0 | 1 | 3)) => s.startup == 2 && s.pid != 0,
            (wp::Guard::OwnedStopped, Some(s), Some(0 | 1 | 3)) => s.startup == 2 && s.pid == 0,
            _ => false,
        };
        if !legal {
            return Err(fail("Expected exact local NEXT Container service. DEV, foreign and changing registrations are preserved."));
        }
        Ok(())
    }
    fn expect(&self, observed: &Self) -> R<()> {
        if self.sid_type == observed.sid_type
            && match (&self.service, &observed.service) {
                (None, None) => true,
                (Some(a), Some(b)) => {
                    a.binary == b.binary
                        && a.account == b.account
                        && a.kind == b.kind
                        && a.startup == b.startup
                        && a.pid == b.pid
                        && a.state == b.state
                }
                _ => false,
            }
        {
            Ok(())
        } else {
            Err(fail(
                "NEXT Container registration, PID or SID mode changed during installation",
            ))
        }
    }
    fn check(&self, root: &Path, allow_worker: bool) -> R<()> {
        self.expect(&Self::observe(root, allow_worker)?)
    }
    fn stopped(&self) -> Self {
        let mut next = self.clone();
        if let Some(s) = &mut next.service {
            s.state = 1;
            s.pid = 0;
        }
        next
    }
    fn require_service(&self) -> R<&ServiceInfo> {
        self.service
            .as_ref()
            .ok_or_else(|| fail("Expected registered NEXT Container"))
    }
    fn needs_stop(&self, replace_launcher: bool, fresh: bool) -> R<bool> {
        match (&self.service, replace_launcher, fresh) {
            (None, true, true) => Ok(false),
            (Some(s), true, false) => Ok(s.state == 4),
            (Some(s), false, false) if s.state == 4 && matches!(self.sid_type, Some(1 | 3)) => Ok(false),
            _ => Err(fail(
                "Service state does not match the installation. Restore the Launcher registration first."
            )),
        }
    }
}

fn unlocked(parent: &Path) -> R<()> {
    let lock = parent.join(IMAGE_LOCK);
    super::no_links(&lock)?;
    match fs::symlink_metadata(&lock) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e.into()),
        Ok(_) => Err(fail(
            "Image transaction lock retained. Resolve recovery before service activation.",
        )),
    }
}

/// A completed image with failed provisioning is not an active installation.
/// This path only queries the system, including any retained recovery lock.
pub fn verify_active(root: &Path) -> R<()> {
    writer::production_root(root)?;
    let root = Path::new(plain(root)?);
    let parent = root
        .parent()
        .ok_or_else(|| fail("Missing company folder"))?;
    let registration = || -> R<State> {
        unlocked(parent)?;
        let state = State {
            service: wp::query_service()?,
            sid_type: Some(sid::configuration()?),
        };
        state.validate(root)?;
        state.needs_stop(false, false)?;
        Ok(state)
    };
    let before = registration()?;
    sid::verify_started(root).map_err(|e|fail(&format!("Verify actual service token: {e}")))?;
    before.expect(&registration()?).map_err(|e|fail(&format!("Recheck SCM identity: {e}")))
}

// Snapshot serialization belongs to the image journal. No independent
// service backup directory can authorize repair, and Drop never restarts.
impl State {
    pub fn capture(root: &Path, quiesce: bool, fresh: bool) -> R<Self> {
        writer::production_root(root)?;
        let root = Path::new(plain(root)?);
        let parent = root.parent().ok_or("Missing company folder")?;
        writer::protected(parent, false)?;
        unlocked(parent)?;
        // The authenticated handoff still has to retire the worker. The
        // exclusive idle check happens again immediately before SCM stop.
        let state = if fresh {
            Self::observe(root, false)?
        } else {
            Self::read(root)?
        };
        state.needs_stop(quiesce, fresh)?;
        Ok(state)
    }

    pub fn running(&self) -> bool {
        self.service.as_ref().is_some_and(|s| s.state == 4)
    }

    fn resumable(&self,root:&Path)->R<()>{
        self.validate(root)?;
        if self.require_service()?.state!=1 || !matches!(self.sid_type,Some(1|3)){
            return Err(fail("Only an exact stopped service with a configured service SID can resume"))
        }
        Ok(())
    }
    // No changes to SCM configuration, registration or payload. Caller holds
    // the verified service image and has separately confirmed this operation.
    pub fn resume_installed(&self,root:&Path)->R<()>{
        let _lease=recovery_lease(root)?;
        self.resumable(root)?;
        self.expect(&Self::capture(root,true,false)?)?;
        self.check(root,false)?;
        let pid=sid::restart_stopped(root,self.require_service()?)?;
        let mut expected=self.clone();
        let svc=expected.service.as_mut().ok_or("Missing service")?;
        svc.state=4;
        svc.pid=pid;
        expected.expect(&Self::read(root)?)?;
        verify_active(root)
    }

    fn compatible(&self, now: &Self, committed: bool) -> R<()> {
        match (&self.service, &now.service) {
            (None, None) => self.expect(now),
            (None, Some(_)) if committed && matches!(now.sid_type, Some(0 | 1)) => Ok(()),
            (Some(a), Some(b))
                if a.binary == b.binary
                    && a.account == b.account
                    && a.kind == b.kind
                    && a.startup == b.startup
                    && (self.sid_type == now.sid_type
                        || committed && self.sid_type == Some(0) && now.sid_type == Some(1))
                    && (committed || self.running() || !now.running()) =>
            {
                Ok(())
            }
            _ => Err(fail(
                "Unexpected service, registration, start policy or SID change",
            )),
        }
    }

    // Compare registration on a cold launch independent of a possible
    // reboot/PID change. A running service is never stopped for cold rollback.
    pub fn inspect(
        &self,
        root: &Path,
        quiesce: bool,
        fresh: bool,
        committed: bool,
        moving: bool,
    ) -> R<bool> {
        writer::production_root(root)?;
        let root = Path::new(plain(root)?);
        self.validate(root)?;
        self.needs_stop(quiesce, fresh)?;
        let now = if moving {
            Self::observe(root, !quiesce)?
        } else {
            Self::read(root)?
        };
        self.compatible(&now, committed)?;
        if moving && quiesce {
            self.stopped().expect(&now)?;
        } else if !quiesce {
            now.needs_stop(false, false)?;
            sid::verify_started(root)?;
        }
        Ok(now.service.is_some())
    }

    pub fn require_provision_idle(&self, root: &Path) -> R<()> {
        writer::production_root(root)?;
        let root = Path::new(plain(root)?);
        unlocked(root.parent().ok_or("Missing company folder")?)?;
        self.compatible(&Self::observe(root, false)?, true)
    }

    pub fn before_retirement(&self, root: &Path) -> R<()> {
        writer::production_root(root)?;
        self.expect(&Self::read(Path::new(plain(root)?))?)
    }

    pub fn restore(&self, root: &Path, quiesce: bool, fresh: bool) -> R<()> {
        let _lease = recovery_lease(root)?;
        let root = Path::new(plain(root)?);
        unlocked(root.parent().ok_or("Missing company folder")?)?;
        self.inspect(root, quiesce, fresh, false, false)?;
        let now = Self::read(root)?;
        self.compatible(&now, false)?;
        if quiesce && self.running() && !now.running() {
            self.stopped().check(root, false)?;
            let pid = sid::restart_stopped(root, self.require_service()?)?;
            let mut resumed = self.clone();
            resumed.service.as_mut().ok_or("Missing service")?.pid = pid;
            resumed.expect(&Self::read(root)?)?;
        }
        let after = Self::read(root)?;
        self.compatible(&after, false)?;
        if self.running() != after.running() {
            return Err(fail("Prior service state was not restored"));
        }
        if self.running() && matches!(self.sid_type, Some(1 | 3)) {
            sid::verify_started(root)?;
        }
        Ok(())
    }
}

pub fn recovery_lease(root: &Path) -> R<Lease> {
    writer::production_root(root)?;
    writer::protected(root.parent().ok_or("Missing company folder")?, false)?;
    Lease::acquire()
}

#[must_use]
pub struct Guard {
    root: PathBuf,
    expected: State,
    allow_worker: bool,
    _lease: Lease,
}
impl Guard {
    pub fn check(&self) -> R<()> {
        self.expected.check(&self.root, self.allow_worker)?;
        if self.allow_worker {
            sid::verify_started(&self.root)?;
        }
        Ok(())
    }
}

/// Only after the caller has durably published the pre-stop snapshot and
/// exclusively owns the image lock. On errors the journal owner verifies
/// the complete restored predecessor before calling State::restore.
pub fn begin(root: &Path, original: &State, quiesce: bool, fresh: bool) -> R<Guard> {
    let lease = recovery_lease(root)?;
    let root = PathBuf::from(plain(root)?);
    original.validate(&root)?;
    let stop = original.needs_stop(quiesce, fresh)?;
    original.check(&root, !quiesce)?;
    if stop {
        wp::stop_owned_idle_service(&root, original.require_service()?.pid)?;
    }
    let guard = Guard {
        root,
        expected: if stop {
            original.stopped()
        } else {
            original.clone()
        },
        allow_worker: !quiesce,
        _lease: lease,
    };
    guard.check()?;
    Ok(guard)
}

// The post-provision path never moves files back under a potentially active
// service. A failed SID activation retains the signed image and recovery data.
trait Activation {
    fn journal(&mut self) -> R<()>;
    fn stop_idle(&mut self) -> R<()>;
    fn configure(&mut self, previous: u32) -> R<()>;
    fn start(&mut self, mode: u32) -> R<()>;
    fn verify(&mut self) -> R<()>;
}
fn activate(ops: &mut impl Activation, previous: u32, token_has_sid: bool, running: bool) -> R<()> {
    let enabled = match previous {
        0 => 1,
        1 | 3 => previous,
        _ => return Err(fail("Unknown SID configuration")),
    };
    if previous == 0 || !token_has_sid || !running {
        ops.journal()?;
        if running {
            ops.stop_idle()?;
        }
        ops.configure(previous)?;
        ops.start(enabled)?;
    }
    ops.verify()
}
struct Provisioned<'a> {
    root: &'a Path,
    prior: &'a State,
    before: State,
}
impl Activation for Provisioned<'_> {
    fn journal(&mut self) -> R<()> {
        // The immutable activation intent already contains the original SID
        // mode before COMMITTED. Re-entry after SID enable must preserve it.
        self.prior.compatible(&self.before, true)?;
        self.before.expect(&State::read(self.root)?)
    }
    fn stop_idle(&mut self) -> R<()> {
        self.before.check(self.root, true)?;
        wp::stop_owned_idle_service(self.root, self.before.require_service()?.pid)
    }
    fn configure(&mut self, previous: u32) -> R<()> {
        self.before.stopped().check(self.root, true)?;
        let snapshot = sid::snapshot_stopped(self.root)?;
        if snapshot.previous != previous {
            return Err(fail(
                "Service SID changed during transition. Preserve recovery journal.",
            ));
        }
        sid::enable_stopped(self.root, snapshot)
    }
    fn start(&mut self, mode: u32) -> R<()> {
        let mut desired = self.before.stopped();
        desired.sid_type = Some(mode);
        desired.check(self.root, true)?;
        let pid = sid::restart_stopped(self.root, self.before.require_service()?)?;
        if let Some(s) = &mut self.before.service {
            s.pid = pid;
            s.state = 4;
        }
        Ok(())
    }
    fn verify(&mut self) -> R<()> {
        let mut expected = self.before.clone();
        let now = State::read(self.root)?;
        expected.sid_type = Some(if self.before.sid_type == Some(3) {
            3
        } else {
            1
        });

        expected.expect(&now)?;
        sid::verify_started(self.root)
    }
}

/// Only after successful RC100 provisioning of an authenticated Launcher.
/// Both Global and Build use the exact same LocalService registration and SID.
pub fn after_provision(root: &Path, prior: &State, resume_stopped: bool) -> R<()> {
    writer::production_root(root)?;
    writer::protected(root, false)?;
    let root = Path::new(plain(root)?);
    let _lease = Lease::acquire()?;
    unlocked(root.parent().ok_or("Missing company folder")?)?;
    let before = State::read(root)?;
    prior.validate(root)?;
    prior.compatible(&before, true)?;
    let s = before.require_service()?;
    if s.state != 4 && !resume_stopped {
        return Err(fail("Provisioner did not start the exact service"));
    }
    let previous = before
        .sid_type
        .ok_or_else(|| fail("Service SID configuration missing"))?;
    let running = before.running();
    let has_sid = running && previous != 0 && sid::token_has_service_sid(s.pid)?;
    activate(
        &mut Provisioned {
            root,
            prior,
            before,
        },
        previous,
        has_sid,
        running,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    fn root() -> &'static Path {
        Path::new(r"V:\fixture\ShadowPlay NEXT")
    }
    fn running() -> State {
        State {
            service: Some(ServiceInfo {
                binary: format!("\"{}\" --service", root().join(CONTAINER).display()),
                account: "NT AUTHORITY\\LocalService".into(),
                kind: 16,
                startup: 2,
                state: 4,
                pid: 101,
            }),
            sid_type: Some(1),
        }
    }
    fn process(name: &str, pid: u32) -> OwnedProcess {
        OwnedProcess {
            pid,
            image: root().join(name),
        }
    }

    #[test]
    fn fresh_and_active_service_boundaries() {
        let fresh = State {
            service: None,
            sid_type: None,
        };
        fresh.validate(root()).unwrap();
        assert!(!fresh.needs_stop(true, true).unwrap());
        assert!(fresh.needs_stop(false, true).is_err());
        assert!(fresh.needs_stop(true, false).is_err());
        let before = running();
        before.validate(root()).unwrap();
        assert!(before.needs_stop(true, true).is_err());
        assert!(before.needs_stop(true, false).unwrap());
        assert!(!before.needs_stop(false, false).unwrap());
        assert!(!before.stopped().needs_stop(true, false).unwrap());
        assert!(before.stopped().needs_stop(false, false).is_err());
        let mut disabled = before.clone();
        disabled.sid_type = Some(0);
        assert!(disabled.needs_stop(false, false).is_err());
    }
    #[test]
    fn resume_is_stopped_exact_service_only(){
        let mut s=running();
        assert!(s.resumable(root()).is_err());
        s=s.stopped();
        s.resumable(root()).unwrap();
        s.sid_type=Some(0);
        assert!(s.resumable(root()).is_err());
        s.sid_type=Some(3);
        s.resumable(root()).unwrap();
        s.service.as_mut().unwrap().binary="foreign".into();
        assert!(s.resumable(root()).is_err());
    }
    #[test]
    fn orphan_registration_keeps_stopped_state_until_commit(){
        let orphan=running().stopped();
        orphan.validate(root()).unwrap();
        assert!(!orphan.needs_stop(true,false).unwrap());
        assert!(orphan.needs_stop(true,true).is_err());
        assert!(orphan.compatible(&running(),false).is_err());
        orphan.compatible(&running(),true).unwrap();
        let mut foreign=orphan.clone();
        foreign.service.as_mut().unwrap().account="LocalSystem".into();
        assert!(foreign.validate(root()).is_err());
        assert!(orphan.compatible(&foreign,true).is_err());
        assert!(idle(root(),orphan.service.as_ref(),&[process("NEXT Capture.exe",53)],false).is_err());
    }
    #[test]
    fn refuses_dev_foreign_changing_disabled_and_pid_races() {
        let first = running();
        for name in [
            r"V:\fixture\Build-DEV\NEXT Container\NEXT Container.exe",
            r"V:\different\NEXT Container.exe",
        ] {
            let mut now = running();
            now.service.as_mut().unwrap().binary = format!("\"{name}\" --service");
            assert!(now.validate(root()).is_err());
        }
        for i in 0..7 {
            let mut now = running();
            let svc = now.service.as_mut().unwrap();
            match i {
                0 => svc.startup = 4,
                1 => svc.account = "LocalSystem".into(),
                2 => svc.kind = 32,
                3 => svc.pid = 0,
                4 => svc.state = 3,
                5 => now.sid_type = Some(2),
                _ => svc.pid += 1,
            }
            if i != 6 {
                assert!(now.validate(root()).is_err())
            }
            assert!(first.expect(&now).is_err());
        }
    }
    #[test]
    fn capture_overlay_and_worker_policy_never_stops_active_product() {
        let first = running();
        let running = first.service.as_ref();
        let check = |extra, allow_worker| {
            idle(
                root(),
                running,
                &[process(CONTAINER, 101), extra],
                allow_worker,
            )
        };
        assert!(check(process(USER, 102), true).is_ok());
        assert!(check(process(USER, 102), false).is_err());
        assert!(check(process(CONTAINER, 123), true).is_err());
        assert!(idle(root(), running, &[], true).is_err());
        for p in [
            r"NEXT Capture\Duluka-Capture-Worker.exe",
            r"NEXT Capture\NEXT Capture.exe",
            r"Overlay On-Screen Control\NEXT OSC128.exe",
            r"other\NEXT Container User.exe",
            "Launcher.exe",
        ] {
            assert!(check(process(p, 401), true).is_err());
            assert!(check(process(p, 401), false).is_err());
        }
    }

    #[derive(Default)]
    struct Mock {
        actions: Vec<&'static str>,
        reject: &'static str,
        mode: u32,
        started: bool,
    }
    impl Mock {
        fn step(&mut self, action: &'static str) -> R<()> {
            self.actions.push(action);
            if self.reject == action {
                Err(fail("injected failure"))
            } else {
                Ok(())
            }
        }
    }
    impl Activation for Mock {
        fn journal(&mut self) -> R<()> {
            self.step("journal")
        }
        fn stop_idle(&mut self) -> R<()> {
            self.step("stop")?;
            self.started = false;
            Ok(())
        }
        fn configure(&mut self, previous: u32) -> R<()> {
            assert!(!self.started);
            assert_eq!(previous, self.mode);
            self.step("configure")?;
            if previous == 0 {
                self.mode = 1
            }
            Ok(())
        }
        fn start(&mut self, mode: u32) -> R<()> {
            assert_eq!(mode, self.mode);
            self.step("start")?;
            self.started = true;
            Ok(())
        }
        fn verify(&mut self) -> R<()> {
            assert!(self.started);
            self.step("verify")
        }
    }
    #[test]
    fn service_sid_enable_restart_or_preserve_restricted_mode() {
        for (mode, token) in [(0, false), (1, false), (1, true), (3, false), (3, true)] {
            let mut ops = Mock {
                mode,
                started: true,
                ..Default::default()
            };
            activate(&mut ops, mode, token, true).unwrap();
            if token {
                assert_eq!(ops.actions, ["verify"])
            } else {
                assert_eq!(
                    ops.actions,
                    ["journal", "stop", "configure", "start", "verify"]
                )
            }
            assert_eq!(ops.mode, if mode == 3 { 3 } else { 1 });
        }
    }
    #[test]
    fn interrupted_sid_enable_resumes_without_stopping_again() {
        for mode in [0, 1, 3] {
            let mut ops = Mock {
                mode,
                started: false,
                ..Default::default()
            };
            activate(&mut ops, mode, false, false).unwrap();
            assert_eq!(ops.actions, ["journal", "configure", "start", "verify"]);
            assert_eq!(ops.mode, if mode == 3 { 3 } else { 1 });
        }
    }

    #[test]
    fn service_sid_all_failures_stop_at_boundary() {
        let phases = ["journal", "stop", "configure", "start", "verify"];
        for (i, &reject) in phases.iter().enumerate() {
            let mut ops = Mock {
                reject,
                started: true,
                ..Default::default()
            };
            assert!(activate(&mut ops, 0, false, true).is_err());
            assert_eq!(ops.actions, &phases[..=i]);
        }
        let mut invalid = Mock::default();
        assert!(activate(&mut invalid, 2, false, true).is_err());
        assert!(invalid.actions.is_empty());
    }

    #[test]
    fn rollback_refuses_changed_registration_or_sid_and_never_stops_a_new_pid() {
        let prior = running();
        let mut now = prior.stopped();
        prior.compatible(&now, false).unwrap();
        now.sid_type = Some(3);
        assert!(prior.compatible(&now, false).is_err());
        let mut restarted = running();
        restarted.service.as_mut().unwrap().pid += 1;
        // Cold observation can accept a service restarted by Windows. It
        // may neither stop it as the old PID nor move files underneath it.
        prior.compatible(&restarted, false).unwrap();
        assert!(prior.expect(&restarted).is_err());
        assert!(prior.stopped().expect(&restarted).is_err());
        assert!(prior.stopped().compatible(&restarted, false).is_err());
        restarted
            .service
            .as_mut()
            .unwrap()
            .binary
            .push_str(" --foreign");
        assert!(prior.compatible(&restarted, true).is_err());
    }

    #[test]
    fn service_snapshot_replay_requires_exact_fields_and_preserves_restricted_sid() {
        let mut prior = running();
        prior.sid_type = Some(3);
        let mut raw = serde_json::to_value(&prior).unwrap();
        let restored: State = serde_json::from_value(raw.clone()).unwrap();
        restored.expect(&prior).unwrap();
        assert!(restored.compatible(&running(), true).is_err());
        raw["service"]["unexpected"] = serde_json::json!(true);
        assert!(serde_json::from_value::<State>(raw).is_err());
        let absent = State {
            service: None,
            sid_type: None,
        };
        assert!(absent.compatible(&running(), false).is_err());
        absent.compatible(&running(), true).unwrap();
        let mut disabled = running();
        disabled.sid_type = Some(0);
        assert!(disabled.compatible(&running(), false).is_err());
        disabled.compatible(&running(), true).unwrap();
        assert!(running().compatible(&disabled, true).is_err());
    }
}
