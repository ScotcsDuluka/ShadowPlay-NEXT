//! Activation is owned by the same durable journal as the image. The caller
//! supplies a verified before-image for rollback, or the signed, complete
//! target for activation. None of these paths can choose an install route.
use super::super::{
    err, no_links, product_owner, product_owner_files_absent, protected_parent,
    root as install_root, sid, system_directory, R,
};
use crate::{dynamic_handoff, startup_elevation};
use base64::{engine::general_purpose::STANDARD as B64, Engine};
use next_rust_setup::{dynamic_service, windows_preflight};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    os::windows::process::CommandExt,
    path::Path,
    process::Command,
    thread::sleep,
    time::{Duration, Instant},
};

#[path = "readiness.rs"]
mod readiness;
#[path = "pending_prior.rs"]
pub(crate) mod pending_prior;
#[path = "worker_token.rs"]
#[allow(dead_code)]
mod worker_token;
#[path = "owner_publication.rs"]
mod owner_publication;

const WORKER: &str = r"NEXT Container\NEXT Container User.exe";
const SERVICE: &str = r"NEXT Container\NEXT Container.exe";
const HIDDEN: u32 = 0x08000000;
const BOOTSTRAP: &str = r"NEXT Container\NEXT Container User Bootstrap.exe";
const BOOTSTRAP_PIN: Option<&str> = option_env!("NEXT_SETUP_USER_BOOTSTRAP_SHA256");

#[derive(Serialize, Deserialize, PartialEq, Eq, Clone)]
#[serde(deny_unknown_fields)]
struct Task {
    xml_base64: String,
    sddl_base64: String,
    running: bool,
    #[serde(default)]
    bootstrap: bool,
}

impl Task {
    fn matches(&self, other: &Self) -> bool {
        self.xml_base64 == other.xml_base64 && self.sddl_base64 == other.sddl_base64 && self.bootstrap == other.bootstrap
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Snapshot {
    schema: u32,
    #[serde(default,skip_serializing_if="Option::is_none")]
    orphan: Option<pending_prior::OrphanTask>,
    quiesce: bool,
    fresh: bool,
    owner_sid: String,
    owner_sha256: Option<[String; 2]>,
    service: dynamic_service::State,
    scm: Option<[String; 4]>,
    task: Option<Task>,
    worker_sha256: Option<String>,
}

fn account(root: &Path) -> R<String> {
    if root != install_root()?
        || !windows_preflight::is_elevated()?
        || std::env::var_os("SHADOWPLAY_NEXT_DATA").is_some()
    {
        return Err(err("Registration recovery requires elevated Product Setup"));
    }
    no_links(root)?;
    let owner = sid()?;
    if startup_elevation::desktop_identity()?.sid != owner {
        return Err(err("Use the original Windows desktop account"));
    }
    Ok(owner)
}

fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn owner_hashes(owner: &str) -> R<Option<[String; 2]>> {
    if product_owner_files_absent()? {
        return Ok(None);
    }
    let folder = windows_preflight::program_data()?.join("ShadowPlay NEXT");
    no_links(&folder)?;
    let config = dynamic_handoff::lock_image(&folder.join("Container.config.json"))?;
    let token = dynamic_handoff::lock_image(&folder.join("OverlayControl.token"))?;
    product_owner(owner)?;
    // Preserve identity only. No control token, config or password in journal.
    Ok(Some([
        dynamic_handoff::image_identity(&config)?.0,
        dynamic_handoff::image_identity(&token)?.0,
    ]))
}

fn scm_snapshot() -> R<[String; 4]> {
    let system = system_directory()?;
    let sc = system.join("sc.exe");
    no_links(&sc)?;
    let mut saved = std::array::from_fn(|_| String::new());
    for (slot, action) in saved
        .iter_mut()
        .zip(["qc", "qfailure", "qfailureflag", "sdshow"])
    {
        let result = Command::new(&sc)
            .current_dir(&system)
            .args([action, "NEXT Container"])
            .creation_flags(HIDDEN)
            .output()?;
        if !result.status.success() || !(1..=65536).contains(&result.stdout.len()) {
            return Err(err("Cannot verify complete SCM registration"));
        }
        *slot = B64.encode(&result.stdout);
    }
    Ok(saved)
}

fn pinned_bootstrap(root:&Path)->R<Option<(std::fs::File,String)>> {
    let path=root.join(BOOTSTRAP);
    no_links(&path)?;
    if !path.try_exists()? {return Ok(None)}
    let pin=BOOTSTRAP_PIN.ok_or("Restricted worker bootstrap is not pinned in this Setup")?;
    if pin.len()!=64 || !pin.bytes().all(|b|b.is_ascii_hexdigit()) {return Err(err("Invalid restricted worker bootstrap pin"))}
    protected_parent(root)?;
    protected_parent(path.parent().ok_or("Missing bootstrap folder")?)?;
    protected_parent(&path)?;
    let image=dynamic_handoff::lock_image(&path)?;
    let hash=dynamic_handoff::image_identity(&image)?.0;
    if !hash.eq_ignore_ascii_case(pin){return Err(err("Restricted worker bootstrap SHA mismatch"))}
    Ok(Some((image,hash)))
}
fn task(root: &Path, owner: &str, start: Option<(&Task, &str)>) -> R<Option<Task>> {
    // The bootstrap is optional only until a signed package includes a pin.
    // Never accept an unpinned supervisor as a valid task action.
    let boot=pinned_bootstrap(root)?;
    let system = system_directory()?;
    let psdir = system.join("WindowsPowerShell/v1.0");
    let ps = psdir.join("powershell.exe");
    no_links(&ps)?;
    let encoded = B64.encode(
        TASK.encode_utf16()
            .flat_map(u16::to_le_bytes)
            .collect::<Vec<_>>(),
    );
    let mut cmd = Command::new(ps);
    cmd.current_dir(&system)
        .args([
            "-NoLogo",
            "-NoProfile",
            "-NonInteractive",
            "-EncodedCommand",
            &encoded,
        ])
        .env("PSModulePath", psdir.join("Modules"))
        .env("NEXT_RECOVERY_WORKER", root.join(WORKER))
        .env("NEXT_RECOVERY_BOOTSTRAP", boot.as_ref().map(|_| root.join(BOOTSTRAP)).unwrap_or_default())
        .env_remove("NEXT_RECOVERY_ACTION_SHA")
        .env("NEXT_RECOVERY_SID", owner)
        .env_remove("NEXT_RECOVERY_START")
        .env_remove("NEXT_RECOVERY_XML_SHA")
        .env_remove("NEXT_RECOVERY_SD_SHA")
        .creation_flags(HIDDEN);
    if let Some((expected, worker_hash)) = start {
        let action_hash=if expected.bootstrap {
            &boot.as_ref().ok_or("Missing verified bootstrap task action")?.1
        } else {worker_hash};
        cmd.env("NEXT_RECOVERY_ACTION_SHA", action_hash)
            .env("NEXT_RECOVERY_START", worker_hash)
            .env(
                "NEXT_RECOVERY_XML_SHA",
                digest(&B64.decode(&expected.xml_base64)?),
            )
            .env(
                "NEXT_RECOVERY_SD_SHA",
                digest(&B64.decode(&expected.sddl_base64)?),
            );
    }
    let out = cmd.output()?;
    if !out.status.success() || out.stdout.len() > 2 * 1024 * 1024 {
        return Err(err(
            "Cannot verify exact Container User task and security policy",
        ));
    }
    Ok(serde_json::from_slice(&out.stdout)?)
}

fn match_task(before: Option<&Task>, now: Option<&Task>, allow_running: bool) -> R<()> {
    match (before, now) {
        (None, None) => Ok(()),
        (Some(a), Some(b)) if a.matches(b) && (allow_running || !b.running) => Ok(()),
        _ => Err(err(
            "Startup task or security changed; preserve registration and journal",
        )),
    }
}

impl Snapshot {
    fn load(root: &Path, raw: &Value) -> R<Self> {
        let s: Self = serde_json::from_value(raw.clone())?;
        if s.schema==2 && s.orphan.is_some() && s.fresh && s.quiesce && s.owner_sid==account(root)?
            && s.owner_sha256.is_some() && s.scm.is_some() && s.worker_sha256.is_none()
            && !s.service.running() && s.task.is_none(){return Ok(s)}
        if s.schema != 1 || s.orphan.is_some()
            || s.owner_sid != account(root)?
            || s.fresh && !s.quiesce
            || [
                s.task.is_some(),
                s.scm.is_some(),
                s.owner_sha256.is_some(),
                s.worker_sha256.is_some(),
            ]
            .into_iter()
            .any(|present| present == s.fresh)
        {
            return Err(err("Missing or mismatched registration recovery snapshot"));
        }
        Ok(s)
    }

    fn validate(&self, root: &Path, committed: bool, moving: bool) -> R<Option<Task>> {
        self.validate_tx(root, committed, moving, None)
    }
    fn validate_tx(&self, root: &Path, committed: bool, moving: bool, tx: Option<&Path>) -> R<Option<Task>> {
        if account(root)? != self.owner_sid {
            return Err(err("Original Windows account required"));
        }
        let service = self
            .service
            .inspect(root, self.quiesce, self.fresh && self.orphan.is_none(), committed, moving)?;
        if let Some(old)=&self.orphan {
            if !service || owner_hashes(&self.owner_sid)?!=self.owner_sha256 || self.scm!=Some(scm_snapshot()?){
                return Err(err("Orphan registration or original owner changed"))
            }
            if !committed {old.check(root,&self.owner_sid,moving)?;return Ok(None)}
            // Before replacement provisioning the legacy task is disabled.
            if old.check(root,&self.owner_sid,true).is_ok(){return Ok(None)}
            return task(root,&self.owner_sid,None)
        }
        let now = task(root, &self.owner_sid, None)?;
        let owner = if self.fresh && committed && tx.is_some() {
            match owner_publication::inspect(tx.unwrap(), &self.owner_sid)? {
                owner_publication::State::Complete => owner_hashes(&self.owner_sid)?,
                owner_publication::State::Absent | owner_publication::State::Pending if !service && now.is_none() => None,
                _ => return Err(err("Incomplete owner publication with existing service/task")),
            }
        } else { owner_hashes(&self.owner_sid)? };
        if self.fresh && committed {
            // Provisioner publishes owner before SCM, then creates the task.
            // An unexpected task or incomplete identity cannot be adopted.
            if (service && owner.is_none()) || (now.is_some() && !service) {
                return Err(err("Incomplete or foreign activation identity"));
            }
        } else {
            match_task(self.task.as_ref(), now.as_ref(), !(self.quiesce && moving))?;
            if self.owner_sha256 != owner || self.scm != service.then(scm_snapshot).transpose()? {
                return Err(err("Product owner, service policy or security changed"));
            }
        }
        Ok(now)
    }
}

pub(super) fn orphan_present(root:&Path)->R<bool>{
    let Some(svc)=windows_preflight::query_service()? else{return Ok(false)};
    // Pre-UI creation of a missing company directory would invalidate Fresh.
    // Repeat the complete protected snapshot under the journal before mutation.
    if windows_preflight::classify(Some(&svc),root)!=windows_preflight::Guard::OwnedStopped
        || svc.pid!=0 || svc.startup!=2{return Err(err("Missing product files with foreign, active or changing registration. No service was stopped."))}
    let owner=account(root)?;
    owner_hashes(&owner)?.ok_or("Cannot prove orphan owner")?;
    pending_prior::OrphanTask::capture(root,&owner)?;
    Ok(true)
}
fn orphan_snapshot(root:&Path)->R<Snapshot>{
    let owner_sid=account(root)?;
    let service=dynamic_service::State::capture(root,true,false)?;
    if service.running(){return Err(err("Missing product files with active service. No registration changed."))}
    service.inspect(root,true,false,false,true)?;
    let owner_sha256=Some(owner_hashes(&owner_sid)?.ok_or("Cannot prove orphan owner")?);
    let orphan=Some(pending_prior::OrphanTask::capture(root,&owner_sid)?);
    let scm=Some(scm_snapshot()?);
    service.before_retirement(root)?;
    Ok(Snapshot{schema:2,orphan,fresh:true,quiesce:true,owner_sid,owner_sha256,service,scm,task:None,worker_sha256:None})
}
pub(super) fn snapshot(root: &Path, quiesce: bool, fresh: bool, orphan:bool) -> R<Value> {
    if orphan {
        if !fresh||!quiesce{return Err(err("Registration repair requires fresh Global"))}
        return Ok(serde_json::to_value(orphan_snapshot(root)?)?)
    }
    let owner_sid = account(root)?;
    let service = dynamic_service::State::capture(root, quiesce, fresh)?;
    let task = task(root, &owner_sid, None)?;
    let owner_sha256 = owner_hashes(&owner_sid)?;
    if task.is_some() == fresh || owner_sha256.is_some() == fresh {
        return Err(err(
            "Unexpected existing registration or missing owner/task",
        ));
    }
    let worker_sha256 = if fresh {
        None
    } else {
        let worker = dynamic_handoff::lock_image(&root.join(WORKER))?;
        let process = readiness::worker_process(root)?;
        if task.as_ref().is_some_and(|t| t.running) != process.is_some() {
            return Err(err("Container User task and process state disagree"));
        }
        Some(dynamic_handoff::image_identity(&worker)?.0)
    };
    let scm = (!fresh).then(scm_snapshot).transpose()?;
    service.before_retirement(root)?;
    Ok(serde_json::to_value(Snapshot {
        schema: 1, orphan:None,
        quiesce,
        fresh,
        owner_sid,
        service,
        scm,
        task,
        owner_sha256,
        worker_sha256,
    })?)
}

pub(super) fn begin(root: &Path, raw: &Value) -> R<dynamic_service::Guard> {
    let s = Snapshot::load(root, raw)?;
    let current = s.validate(root, false, false)?;
    s.service.before_retirement(root)?;
    let _transition=if s.orphan.is_some(){Some(dynamic_service::recovery_lease(root)?)}else{None};
    if let Some(old)=&s.orphan {
        s.service.inspect(root,true,false,false,true)?;
        old.disable(root,&s.owner_sid)?;
    }
    if s.quiesce && !s.fresh {
        if current != s.task {
            return Err(err("Worker state changed before retirement"));
        }
        // The existing authenticated retirement relay is mandatory. A cold
        // launch may only resume a quiescent move, never issue a new ticket.
        if current.as_ref().is_some_and(|t|t.running){dynamic_handoff::request_worker_retirement()?;}
        let until = Instant::now() + Duration::from_secs(5);
        loop {
            let now = task(root, &s.owner_sid, None)?;
            match_task(s.task.as_ref(), now.as_ref(), true)?;
            if now.is_some_and(|t| !t.running) {
                break;
            }
            if Instant::now() >= until {
                return Err(err("Container User task did not retire"));
            }
            sleep(Duration::from_millis(150));
        }
        s.validate(root, false, false)?;
    }
    let guard = dynamic_service::begin(root, &s.service, s.quiesce, s.fresh && s.orphan.is_none())?;
    check(&guard, root, raw)?;
    Ok(guard)
}

pub(super) fn check(guard: &dynamic_service::Guard, root: &Path, raw: &Value) -> R<()> {
    let s = Snapshot::load(root, raw)?;
    s.validate(root, false, true)?;
    guard.check()
}

pub(super) fn reacquire(
    root: &Path,
    tx: &Path,
    raw: &Value,
    committed: bool,
    moves_pending: bool,
) -> R<dynamic_service::Lease> {
    let s = Snapshot::load(root, raw)?;
    let lease = dynamic_service::recovery_lease(root)?;
    s.validate_tx(root, committed, moves_pending, Some(tx))?;
    Ok(lease)
}

// Probe until the verified service and target worker both respond in the
// current desktop session. A Running flag by itself is never sufficient.
fn wait_ready(root: &Path, require_worker: bool) -> R<()> {
    let until = Instant::now() + Duration::from_secs(15);
    loop {
        match readiness::probe(root, require_worker) {
            Ok(()) => return Ok(()),
            Err(e) if Instant::now() >= until => {
                return Err(err(&format!(
                    "Registration is pending. Readiness failed: {e}"
                )));
            }
            Err(_) => sleep(Duration::from_millis(250)),
        }
    }
}

pub(super) fn verify_mode_candidate(root:&Path)->R<()> {
    let (_, full_admin)=startup_elevation::desktop_owner_mode()?;
    if full_admin && (!startup_elevation::admin_only_compatibility_compiled()||pinned_bootstrap(root)?.is_none()) {
        return Err(err("This signed package lacks the verified restricted worker mode"));
    }
    Ok(())
}
pub(super) fn resume_idle(root:&Path, authorize:impl FnOnce()->R<()>)->R<()>{
    let _lease=dynamic_service::recovery_lease(root)?;
    let pinned=dynamic_handoff::lock_image(&root.join(SERVICE))?;
    if !next_rust_setup::identity_transaction::dynamic::verified_presence(root)?.0{
        return Err(err("Missing signed installation"))
    }
    let raw=snapshot(root,true,false,false)?;
    let state=Snapshot::load(root,&raw)?;
    let task=state.validate(root,false,true)?.ok_or("Missing startup task")?;
    let (_,admin)=startup_elevation::desktop_owner_mode()?;
    if task.running||task.bootstrap!=admin{return Err(err("Startup mode changed or worker active"))}
    authorize()?;
    state.service.resume_installed(root)?;
    drop(pinned);
    start_worker(root,&state,true)
}

pub(super) fn ready(root: &Path) -> R<()> {
    let owner = account(root)?;
    let hash = owner_hashes(&owner)?.ok_or("Missing Container ownership")?;
    let before = task(root, &owner, None)?.ok_or("Missing startup task")?;
    let (_,full_admin)=startup_elevation::desktop_owner_mode()?;
    if before.bootstrap!=full_admin{return Err(err("Startup task mode does not match the verified Windows desktop"))}
    wait_ready(root, true)?;
    let after = task(root, &owner, None)?.ok_or("Startup task disappeared")?;
    if !before.matches(&after) || !after.running || owner_hashes(&owner)? != Some(hash) {
        return Err(err(
            "Owner or scheduler identity changed during readiness verification",
        ));
    }
    readiness::probe(root, true)
}

fn start_worker(root: &Path, snapshot: &Snapshot, committed: bool) -> R<()> {
    let image = dynamic_handoff::lock_image(&root.join(WORKER))?;
    let hash = dynamic_handoff::image_identity(&image)?.0;
    if !committed && snapshot.worker_sha256.as_ref() != Some(&hash) {
        return Err(err("Refusing to start a different worker on rollback"));
    }
    let current = snapshot
        .validate(root, committed, false)?
        .ok_or("Missing startup task")?;
    let (_,full_admin)=startup_elevation::desktop_owner_mode()?;
    if current.bootstrap!=full_admin{return Err(err("Owned startup task migration is required before the selected worker mode can start"))}
    wait_ready(root, false)?;
    if !current.running {
        if readiness::worker_process(root)?.is_some() {
            return Err(err("Running worker without the expected task"));
        }
        let now = snapshot.validate(root, committed, false)?;
        match_task(Some(&current), now.as_ref(), false)?;
        task(root, &snapshot.owner_sid, Some((&current, &hash)))?;
    }
    ready(root)?;
    let after = snapshot.validate(root, committed, false)?;
    match_task(Some(&current), after.as_ref(), true)?;
    Ok(())
}

/// Only after a complete signed predecessor inventory has been restored and
/// the image lock has been retired under the independent transaction gate.
pub(super) fn rollback(root: &Path, raw: &Value) -> R<()> {
    let s = Snapshot::load(root, raw)?;
    let _lease = dynamic_service::recovery_lease(root)?;
    let now = s.validate(root, false, false)?;
    if s.task.as_ref().is_some_and(|t| !t.running) && now.as_ref().is_some_and(|t| t.running) {
        return Err(err("Unexpected new task activity during rollback"));
    }
    s.service.restore(root, s.quiesce, s.fresh && s.orphan.is_none())?;
    if s.service.running() {
        if s.task.as_ref().is_some_and(|t| t.running) {
            start_worker(root, &s, false)?;
        } else {
            wait_ready(root, false)?;
        }
    }
    s.validate(root, false, false)?;
    Ok(())
}

// True only for a crash between the SID transition stop and restart.
fn provision(root: &Path, s: &Snapshot) -> R<bool> {
    let exe = root.join(r"NEXT Container\NEXT Setup Provisioner.exe");
    no_links(&exe)?;
    protected_parent(root)?;
    let folder = exe.parent().ok_or("Missing provisioner parent")?;
    protected_parent(folder)?;
    protected_parent(&exe)?;
    let _image = dynamic_handoff::lock_image(&exe)?;
    let task = s.validate(root, true, false)?;
    let registered = windows_preflight::query_service()?;
    match windows_preflight::classify(registered.as_ref(), root) {
        windows_preflight::Guard::OwnedRunning if task.is_some() => return Ok(false),
        windows_preflight::Guard::Fresh if s.fresh && task.is_none() => {}
        windows_preflight::Guard::OwnedStopped if task.as_ref().is_some_and(|t| t.running) => {
            // An exact provisioned task can outlive the SID transition.
            // Never ask the Provisioner to replace or restart that worker.
            readiness::worker_process(root)?.ok_or("Missing provisioned worker")?;
            return Ok(true);
        }
        windows_preflight::Guard::OwnedStopped if s.fresh || task.is_some() => {}
        windows_preflight::Guard::OwnedRunning if s.fresh && task.is_none() => {
            // Crash after fresh service start and before task publication.
            // Do not invoke a possible repair/restart on an unresponsive SCM.
            readiness::ping(registered.as_ref().ok_or("Missing service")?.pid)?;
        }
        _ => return Err(err("Unexpected registration before signed provisioning")),
    }
    s.service.require_provision_idle(root)?;
    let status = Command::new(&exe)
        .current_dir(folder)
        .args(["--setup-elevated", &s.owner_sid, "--quiet"])
        .creation_flags(HIDDEN)
        .status()?;
    if !status.success() {
        return Err(err(
            "Signed Container provisioning failed. Activation remains pending",
        ));
    }
    Ok(false)
}

/// COMMITTED always converges forward, including a crash after SCM starts
/// and before the worker starts. Never register old task XML or copy back
/// owner data. The transaction owner retains pending until this returns Ok.
pub(super) fn activate(root: &Path, transaction: &Path, raw: &Value) -> R<()> {
    let s = Snapshot::load(root, raw)?;
    let _lease = dynamic_service::recovery_lease(root)?;
    no_links(transaction)?;
    protected_parent(transaction)?;
    s.validate_tx(root, true, false, Some(transaction))?;
    if let Some(old)=&s.orphan{
        if old.check(root,&s.owner_sid,true).is_ok(){
            s.service.require_provision_idle(root)?;
            old.remove_after_commit(root,&s.owner_sid)?;
        }
    }
    if s.fresh && owner_publication::inspect(transaction, &s.owner_sid)? != owner_publication::State::Complete {
        if windows_preflight::query_service()?.is_some() || task(root, &s.owner_sid, None)?.is_some() {
            return Err(err("Fresh owner publication requires no service or task"));
        }
        s.service.require_provision_idle(root)?;
        owner_publication::publish(transaction, &s.owner_sid)?;
        s.validate(root, true, false)?;
    }
    if s.quiesce {
        let resume_stopped = provision(root, &s)?;
        s.validate(root, true, false)?
            .ok_or("Missing provisioned task")?;
        dynamic_service::after_provision(root, &s.service, resume_stopped)?;
    }
    start_worker(root, &s, true)
}

// Dedicated repair adapter for old verified COMMITTED fresh Global. The
// authenticated lease is minted by the durable replacement engine; this
// wrapper cannot construct or extend its authority.
struct PendingAuthority<'a,'b,'r>(&'a next_rust_setup::identity_transaction::recovery::ReplacementAuthorization<'b,'r>);
impl pending_prior::PendingReplacementAuthority for PendingAuthority<'_,'_,'_>{
    fn verify(&self,root:&Path,s:&pending_prior::PendingPriorSnapshot,phase:pending_prior::Phase)->R<()>{
        use next_rust_setup::identity_transaction::recovery::ReplacementPhase as RPhase;
        let phase=match phase{
            pending_prior::Phase::RetireWithTicket|pending_prior::Phase::RetireIdleGlobal=>RPhase::Retire,
            pending_prior::Phase::MovingPrior=>RPhase::MovingPrior,
            pending_prior::Phase::ReplacementCommitted=>RPhase::ReplacementCommitted,
            pending_prior::Phase::RollbackRestored=>RPhase::RollbackRestored,
        };
        self.0.verify(root,&serde_json::to_value(s)?,phase)
    }
}
fn pending_snapshot(raw:&Value)->R<pending_prior::PendingPriorSnapshot>{Ok(serde_json::from_value(raw.clone())?)}
pub(super) fn capture_pending(root:&Path,proof:&next_rust_setup::identity_transaction::recovery::PendingCommittedProof)->R<Value>{
    Ok(serde_json::to_value(pending_prior::capture(root,proof)?)?)
}
pub(super) fn begin_pending(root:&Path,raw:&Value,lease:&next_rust_setup::identity_transaction::recovery::ReplacementAuthorization<'_,'_>)->R<dynamic_service::Guard>{
    let s=pending_snapshot(raw)?;
    // A standalone authenticated Setup has no fake Launcher retirement
    // grant. Only the exact signed, verified old Global/no-Capture path is
    // eligible for this dedicated idle retirement adapter.
    pending_prior::retire_idle_global(root,&s,&PendingAuthority(lease))?;
    dynamic_service::begin(root,s.service(),true,false)
}
pub(super) fn check_pending(root:&Path,raw:&Value,lease:&next_rust_setup::identity_transaction::recovery::ReplacementAuthorization<'_,'_>)->R<()>{
    pending_prior::validate_quiesced_for_move(root,&pending_snapshot(raw)?,&PendingAuthority(lease))
}
pub(super) fn rollback_pending(root:&Path,raw:&Value,lease:&next_rust_setup::identity_transaction::recovery::ReplacementAuthorization<'_,'_>)->R<()>{
    pending_prior::rollback_pending(root,&pending_snapshot(raw)?,&PendingAuthority(lease))?;
    Ok(())
}
pub(super) fn activate_pending(root:&Path,raw:&Value,lease:&next_rust_setup::identity_transaction::recovery::ReplacementAuthorization<'_,'_>)->R<()>{
    use next_rust_setup::identity_transaction::recovery::ReplacementPhase;
    lease.verify(root,raw,ReplacementPhase::ReplacementCommitted)?;
    let s=pending_snapshot(raw)?;
    s.verify_preserved_owner(root)?;
    let owner=account(root)?;
    // If the new exact pinned task has already been created, cold activation
    // resumes it instead of trying to remove it as an old legacy task.
    let installed=task(root,&owner,None).ok().flatten().filter(|t|t.bootstrap);
    if installed.is_none(){
        pending_prior::remove_disabled_after_commit(root,&s,&PendingAuthority(lease))?;
        s.service().require_provision_idle(root)?;
        let provisioner=root.join(r"NEXT Container\NEXT Setup Provisioner.exe");
        no_links(&provisioner)?;protected_parent(root)?;
        let dir=provisioner.parent().ok_or("Missing Provisioner folder")?;
        protected_parent(dir)?;protected_parent(&provisioner)?;
        let _pinned=dynamic_handoff::lock_image(&provisioner)?;
        let result=Command::new(&provisioner).current_dir(dir).args(["--setup-elevated",&owner,"--quiet"]).creation_flags(HIDDEN).status()?;
        if !result.success(){return Err(err("Replacement provisioning remains pending"))}
    }
    let before=task(root,&owner,None)?.ok_or("Missing new verified task")?;
    if !before.bootstrap{return Err(err("New restricted worker task was not registered"))}
    let service=windows_preflight::query_service()?.ok_or("Missing replacement service")?;
    dynamic_service::after_provision(root,s.service(),service.state==1)?;
    wait_ready(root,false)?;
    let image=dynamic_handoff::lock_image(&root.join(WORKER))?;
    let hash=dynamic_handoff::image_identity(&image)?.0;
    let current=task(root,&owner,None)?.ok_or("Missing new restricted task")?;
    match_task(Some(&before),Some(&current),true)?;
    if !current.running {
        if readiness::worker_process(root)?.is_some(){return Err(err("Unexpected running worker before verified task start"))}
        task(root,&owner,Some((&current,&hash)))?;
    }
    ready(root)?;
    s.verify_preserved_owner(root)?;
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn legacy_task_snapshot_has_direct_mode_and_new_action_must_match() {
        let legacy:Task=serde_json::from_value(serde_json::json!({"xml_base64":"AA==","sddl_base64":"AQ==","running":false})).unwrap();
        assert!(!legacy.bootstrap);
        let mut changed=legacy.clone();changed.bootstrap=true;
        assert!(!legacy.matches(&changed));
    }
    #[test]
    fn scheduler_restore_is_exact_and_excludes_running_during_moves() {
        let a = Task {
            xml_base64: "AA==".into(),
            sddl_base64: "AQ==".into(),
            running: false,
            bootstrap: false,
        };
        let mut b = a.clone();
        match_task(Some(&a), Some(&b), false).unwrap();
        assert!(match_task(None, Some(&b), true).is_err());
        assert!(match_task(Some(&a), None, true).is_err());
        b.running = true;
        assert!(match_task(Some(&a), Some(&b), false).is_err());
        match_task(Some(&a), Some(&b), true).unwrap();
        b.xml_base64.push('x');
        assert!(match_task(Some(&a), Some(&b), true).is_err());
        b = a.clone();
        b.bootstrap = true;
        assert!(match_task(Some(&a), Some(&b), true).is_err());
        b.bootstrap = false;
        b.sddl_base64.push('x');
        assert!(match_task(Some(&a), Some(&b), true).is_err());
    }
}

const TASK: &str = r#"
# Fixed command run only by elevated Setup. No task XML, action, argument
# or PowerShell text from the journal is ever executed or registered.
$ErrorActionPreference='Stop'
$ProgressPreference='SilentlyContinue'
[Console]::OutputEncoding=[Text.UTF8Encoding]::new($false)
function Resolve-AccountSid([string]$user) {
    if ([string]::IsNullOrWhiteSpace($user)) { throw 'Empty principal' }
    try { return ([Security.Principal.SecurityIdentifier]::new($user)).Value }
    catch { return ([Security.Principal.NTAccount]::new($user)).Translate([Security.Principal.SecurityIdentifier]).Value }
}
function Compute-Digest([byte[]]$data) {
    $sha=[Security.Cryptography.SHA256]::Create()
    try { return [BitConverter]::ToString($sha.ComputeHash($data)).Replace('-','').ToLowerInvariant() }
    finally { $sha.Dispose() }
}
$name='NEXT Container User'
$worker=$env:NEXT_RECOVERY_WORKER
$boot=$env:NEXT_RECOVERY_BOOTSTRAP
$sid=$env:NEXT_RECOVERY_SID
$all=@(Get-ScheduledTask -TaskPath '\' -ErrorAction Stop | Where-Object TaskName -ieq $name)
if ($all.Count -eq 0 -and !$env:NEXT_RECOVERY_START) { 'null'; exit 0 }
if ($all.Count -ne 1) { throw 'Missing or ambiguous task' }
$t=$all[0]
$a=@($t.Actions)
$trigger=@($t.Triggers)
$actual=if($a.Count -eq 1){([string]$a[0].Execute).Trim('"')}else{''}
$isBootstrap=[bool]($boot -and $actual -ieq $boot)
$action=if($isBootstrap){$boot}else{$worker}
if ($a.Count -ne 1 -or $trigger.Count -ne 1 -or [string]$t.State -notin @('Ready','Running') -or
    (Resolve-AccountSid $t.Principal.UserId) -ne $sid -or [string]$t.Principal.LogonType -ne 'Interactive' -or
    [string]$t.Principal.RunLevel -ne 'Limited' -or $actual -ine $action -or
    $a[0].WorkingDirectory -ine [IO.Path]::GetDirectoryName($action) -or ![string]::IsNullOrEmpty($a[0].Arguments) -or
    $trigger[0].CimClass.CimClassName -ne 'MSFT_TaskLogonTrigger' -or (Resolve-AccountSid $trigger[0].UserId) -ne $sid -or
    !$trigger[0].Enabled -or !$t.Settings.Enabled -or [string]$t.Settings.MultipleInstances -ne 'IgnoreNew' -or
    !$t.Settings.StartWhenAvailable -or $t.Settings.DisallowStartIfOnBatteries -or $t.Settings.StopIfGoingOnBatteries -or
    [string]$t.Settings.ExecutionTimeLimit -ne 'PT0S' -or $t.Settings.RestartCount -ne 3 -or
    [string]$t.Settings.RestartInterval -ne 'PT1M') { throw 'Unexpected task identity, privilege or startup policy' }
$scheduler=New-Object -ComObject 'Schedule.Service'
$scheduler.Connect()
$registered=$scheduler.GetFolder('\').GetTask($name)
$security=$registered.GetSecurityDescriptor(7)
$xml=Export-ScheduledTask -TaskName $name -TaskPath '\'
if ([string]::IsNullOrWhiteSpace($security) -or [string]::IsNullOrWhiteSpace($xml)) { throw 'Unverified registration' }
$xb=[Text.Encoding]::UTF8.GetBytes($xml)
$sb=[Text.Encoding]::UTF8.GetBytes($security)
if ($xb.Length -gt 1048576 -or $sb.Length -gt 65536) { throw 'Oversized task registration' }
if ($env:NEXT_RECOVERY_START) {
    if ((Compute-Digest $xb) -cne $env:NEXT_RECOVERY_XML_SHA -or
        (Compute-Digest $sb) -cne $env:NEXT_RECOVERY_SD_SHA -or
        (Get-FileHash -LiteralPath $worker -Algorithm SHA256).Hash -ine $env:NEXT_RECOVERY_START -or
        (Get-FileHash -LiteralPath $action -Algorithm SHA256).Hash -ine $env:NEXT_RECOVERY_ACTION_SHA) {
        throw 'Startup identity changed'
    }
    if ([string]$t.State -eq 'Ready') { Start-ScheduledTask -TaskPath '\' -TaskName $name -ErrorAction Stop }
}
@{running=([string]$t.State -eq 'Running');bootstrap=$isBootstrap;xml_base64=[Convert]::ToBase64String($xb);sddl_base64=[Convert]::ToBase64String($sb)} | ConvertTo-Json -Compress
"#;
