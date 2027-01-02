//! RC107 dynamic installation. Immutable write-ahead plan + an atomic phase
//! rename. No progress counter can disagree with a completed filesystem move.
//! Recovery accepts exactly one prefix of the signed, deterministic move list.
//! Every reverse move shortens that prefix, including across repeated kills.
use super::{
    dynamic::rename_transaction as move_new,
    evidence::{open_single, Evidence},
    layout::Layout,
    *,
};
use crate::dynamic_catalog::{sha, KEY};
use serde::{Deserialize, Serialize};
use std::os::windows::io::AsRawHandle;
use windows_sys::Win32::Storage::FileSystem::{
    GetFileInformationByHandle, BY_HANDLE_FILE_INFORMATION, FILE_FLAG_OPEN_REPARSE_POINT,
};

#[path="recovery_supersession.rs"]
#[allow(dead_code)]
mod supersession;
pub use supersession::{ReplacementAuthorization,ReplacementPhase};
const PENDING: &str = ".next-activation-pending";
const JOURNAL_LIMIT: u64 = 100 * 1024 * 1024;
const MARKER_LIMIT: u64 = 1024;

#[cfg(test)]
use super::recovery_tests::fault;
#[cfg(not(test))]
#[inline]
fn fault(_: &str) -> R<()> {
    Ok(())
}

/// Registration is intentionally separate from file selection. Its only
/// activation input is the verified target and the durable pre-stop snapshot.
pub trait Registration {
    fn snapshot(&mut self, root: &Path, fresh: bool) -> R<Value>;
    fn begin(&mut self, root: &Path, snapshot: &Value) -> R<()>;
    fn check(&mut self, root: &Path, snapshot: &Value) -> R<()>;
    fn reacquire(
        &mut self,
        root: &Path,
        tx: &Path,
        snapshot: &Value,
        committed: bool,
        moves_pending: bool,
    ) -> R<()>;
    fn rollback(&mut self, root: &Path, snapshot: &Value) -> R<()>;
    fn activate(&mut self, root: &Path, tx: &Path, snapshot: &Value, version: &str) -> R<()>;
    // Normal registration adapters are NOT automatically authorized to repair
    // an old pending image. The specialized adapter must implement each step.
    fn replacement_snapshot(&mut self,_root:&Path,_proof:&PendingCommittedProof)->R<Value>{Err(fail("Pending-Product replacement adapter unavailable"))}
    fn replacement_begin(&mut self,_root:&Path,_snapshot:&Value,_lease:&ReplacementAuthorization<'_,'_>)->R<()>{Err(fail("Pending retirement adapter unavailable"))}
    fn replacement_check(&mut self,_root:&Path,_snapshot:&Value,_lease:&ReplacementAuthorization<'_,'_>)->R<()>{Err(fail("Pending move verifier unavailable"))}
    fn replacement_reacquire(&mut self,_root:&Path,_tx:&Path,_snapshot:&Value,_committed:bool,_moving:bool,_lease:&ReplacementAuthorization<'_,'_>)->R<()>{Err(fail("Pending registration recovery unavailable"))}
    fn replacement_rollback(&mut self,_root:&Path,_snapshot:&Value,_lease:&ReplacementAuthorization<'_,'_>)->R<()>{Err(fail("Pending predecessor restore unavailable"))}
    fn replacement_activate(&mut self,_root:&Path,_tx:&Path,_snapshot:&Value,_version:&str,_lease:&ReplacementAuthorization<'_,'_>)->R<()>{Err(fail("Replacement activation unavailable"))}
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Clean,
    RolledBack,
    Activated,
    ReplacementRequired,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Journal {
    pub schema: u32,
    pub root: String,
    pub transaction: String,
    pub existed: bool,
    pub full: bool,
    pub runtime: bool,
    pub build: bool,
    pub prior: Option<Evidence>,
    pub target: Evidence,
    pub snapshot: Value,
}
#[derive(Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Token {
    transaction: String,
    journal_sha256: String,
}

fn canonical<T: for<'a> Deserialize<'a> + Serialize>(bytes: &[u8]) -> R<T> {
    let v: T = serde_json::from_slice(bytes)?;
    if serde_json::to_vec(&v)? != bytes {
        return Err(fail("Noncanonical recovery record"));
    }
    Ok(v)
}
fn present(p: &Path) -> R<bool> {
    no_links(p)?;
    p.try_exists().map_err(Into::into)
}
fn read(p: &Path, cap: u64, protect: bool) -> R<Vec<u8>> {
    let file = open_single(p)?;
    if protect {
        w::protected(p, true)?
    }
    let size = file.metadata()?.len();
    if size == 0 || size > cap {
        return Err(fail("Invalid recovery record length"));
    }
    let mut data = Vec::with_capacity(size as usize);
    file.take(size + 1).read_to_end(&mut data)?;
    if data.len() as u64 != size {
        return Err(fail("Recovery record changed"));
    }
    Ok(data)
}
pub(super) fn name(tx: &Path) -> R<String> {
    let s = tx
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or("Invalid transaction name")?;
    let parts = s
        .strip_prefix(".next-rc107-")
        .ok_or("Invalid transaction prefix")?
        .split('-')
        .collect::<Vec<_>>();
    if parts.len() != 3
        || parts
            .iter()
            .any(|s| s.is_empty() || s.len() > 24 || !s.bytes().all(|b| b.is_ascii_digit()))
    {
        return Err(fail("Invalid transaction ID"));
    }
    Ok(s.to_owned())
}
fn trusted_parent(root: &Path, protect: bool) -> R<&Path> {
    no_links(root)?;
    let parent = root.parent().ok_or("Missing recovery parent")?;
    if protect {
        w::production_root(root)?;
        w::protected(parent, false)?;
        w::protected(parent.parent().ok_or("Missing Program Files")?, false)?;
    }
    Ok(parent)
}
/// A missing pending pointer after lock retirement cannot turn an unfinished
/// activation into a clean launch. Unpublished stages have no retired lock.
pub(super) fn clean(parent: &Path) -> R<()> {
    if present(&parent.join(LOCK))? || present(&parent.join(PENDING))? {
        return Err(fail(
            "Pending or unknown Setup transaction. Restart verified Setup for recovery.",
        ));
    }
    for entry in fs::read_dir(parent)? {
        let tx = entry?.path();
        if name(&tx).is_ok() && supersession::terminal_clean(parent,&tx)? {continue;}
        if name(&tx).is_ok()
            && !present(&tx.join("DONE"))?
            && (present(&tx.join("retired.lock"))?
                || present(&tx.join("COMMITTED"))?
                || (present(&tx.join("PREPARED"))? && !present(&tx.join("lock.tmp"))?))
        {
            return Err(fail(
                "Missing activation pointer. Preserve transaction evidence.",
            ));
        }
    }
    Ok(())
}

impl Journal {
    fn layout(&self, root: &Path, tx: &Path, key: &str) -> R<Layout> {
        if self.schema != 107
            || self.root != w::final_root_identity(root)?
            || self.transaction != name(tx)?
            || (self.prior.is_some() && !self.existed)
            || !self.snapshot.is_object()
            || serde_json::to_vec(&self.snapshot)?.len() > 4 * 1024 * 1024
        {
            return Err(fail("Journal context or registration snapshot invalid"));
        }
        let old = self
            .prior
            .as_ref()
            .map(|p| p.verify(root, key, false))
            .transpose()?
            .unwrap_or_default();
        let target = self.target.verify(root, key, true)?;
        if self.snapshot["schema"]=="next-registration-v1"||self.snapshot["schema"]=="next-pending-registration-v1"{let previous=self.prior.as_ref().map(|p|p.global_version()).transpose()?;if self.snapshot["prior_version"]!=serde_json::json!(previous){return Err(fail("Registration predecessor version differs from signed journal"))}}
        if self.prior.is_none()
            && (!self.full || !self.runtime || self.build != target.iter().any(|e| e.path == BUILD) || (self.build && !self.target.public_stable()?))
        {
            return Err(fail(
                "Fresh install requires signed Global with optional public Stable",
            ));
        }
        Layout::new(
            old,
            target,
            self.existed,
            self.full,
            self.runtime,
            self.build,
        )
    }
}

/// Every control record is a single-link file in a protected directory.
/// The exclusive gate is process-lifetime only. Neither the image lock nor
/// the activation pointer is deleted to acquire it.
struct Active<'a> {
    root: &'a Path,
    parent: &'a Path,
    tx: PathBuf,
    protect: bool,
    key: &'a str,
    journal: Journal,
    token: Vec<u8>,
    pending: Vec<u8>, // ordinary token or authenticated replacement envelope
    _gate: fs::File,
}
fn create(root: &Path, tx: &Path, leaf: &str, protect: bool) -> R<fs::File> {
    if protect {
        return w::create_restricted(tx, root, leaf);
    }
    #[cfg(test)]
    {
        let path = tx.join(leaf);
        no_links(&path)?;
        Ok(OpenOptions::new()
            .write(true)
            .create_new(true)
            .share_mode(0)
            .open(path)?)
    }
    #[cfg(not(test))]
    Err(fail("Unprotected recovery disabled"))
}
fn gate(tx: &Path, protect: bool) -> R<fs::File> {
    let p = tx.join("gate");
    if read(&p, 16, protect)? != b"RC107" {
        return Err(fail("Invalid transaction gate"));
    }
    let f = OpenOptions::new()
        .read(true)
        .share_mode(0)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .open(p)?;
    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    if unsafe { GetFileInformationByHandle(f.as_raw_handle(), &mut info) } == 0
        || info.nNumberOfLinks != 1
        || info.dwFileAttributes & 0x410 != 0
    {
        return Err(fail("Unsafe transaction gate"));
    }
    Ok(f)
}
fn sync_record(p: &Path, kind: &str) -> R<()> {
    no_links(p)?;
    let f = OpenOptions::new()
        .write(true)
        .share_mode(0)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .open(p)?;
    fault(&format!("before-flush-{kind}"))?;
    f.sync_all()?;
    fault(&format!("after-flush-{kind}"))
}

// Owner-pair records are created only after fresh COMMITTED activation. Their
// exact names are not authority: the registration bridge separately checks
// the protected intent, exact ACL, hashes and single publication position.
fn owner_artifact_name(name:&str)->bool {
    if name=="owner-pair.intent"{return true}
    let Some(tail)=name.strip_prefix("owner-") else{return false};
    let Some((nonce,suffix))=tail.split_once('.') else{return false};
    nonce.len()==32 && nonce.bytes().all(|b|b.is_ascii_digit()||matches!(b,b'a'..=b'f')) &&
        matches!(suffix,"config"|"token"|"intent.tmp")
}
impl Active<'_> {
    fn write(&self, leaf: &str, kind: &str, data: &[u8]) -> R<()> {
        let mut f = create(self.root, &self.tx, leaf, self.protect)?;
        f.write_all(data)?;
        fault(&format!("before-flush-{kind}"))?;
        f.sync_all()?;
        fault(&format!("after-flush-{kind}"))?;
        drop(f);
        if read(&self.tx.join(leaf), data.len() as u64, self.protect)? != data {
            return Err(fail("Recovery record readback mismatch"));
        }
        Ok(())
    }
    fn expect(&self, path: &Path) -> R<()> {
        if read(path, MARKER_LIMIT, self.protect)? != self.token {
            return Err(fail("Foreign or altered transaction marker"));
        }
        Ok(())
    }
    fn expect_pending(&self) -> R<()> {
        if read(&self.parent.join(PENDING),4096,self.protect)?!=self.pending {
            return Err(fail("Foreign or altered pending transaction pointer"));
        }
        Ok(())
    }
    fn phase(&self) -> R<bool> {
        self.expect_pending()?;
        if present(&self.tx.join("DONE"))? {
            return Err(fail("Replay of completed transaction"));
        }
        evidence::reject_streams(&self.tx, true)?;
        let committed=self.tx.join("COMMITTED");
        let allow_owner=self.journal.prior.is_none() && present(&committed)?;
        if allow_owner { self.expect(&committed)?; }
        for item in fs::read_dir(&self.tx)? {
            let item=item?;
            let leaf=item.file_name();
            if allow_owner && leaf.to_str().is_some_and(owner_artifact_name) {
                let path=item.path();
                let file=evidence::open_single(&path)?;
                if file.metadata()?.len()==0||file.metadata()?.len()>4096{return Err(fail("Invalid owner publication artifact length"))}
                if self.protect {w::protected(&path,false)?;}
                // Stale pre-intent attempts are never adopted; the exact
                // owner_publication verifier controls any use of their bytes.
                continue;
            }
            if self.pending!=self.token && leaf.to_str().is_some_and(|n| matches!(n,"supersession.edge"|"replacement-activation-receipt"|"replacement-rollback-receipt")) {
                let path=item.path();
                let _=read(&path,8192,self.protect)?;
                continue;
            }
            if !matches!(
                leaf.to_str(),
                Some(
                    "gate"
                        | "journal"
                        | "PREPARED"
                        | "COMMITTED"
                        | "retired.lock"
                        | "lock.tmp"
                        | "image"
                        | "previous-image"
                )
            ) {
                return Err(fail("Foreign object in active transaction directory"));
            }
        }
        let raw = read(&self.tx.join("journal"), JOURNAL_LIMIT, self.protect)?;
        if raw != serde_json::to_vec(&self.journal)? {
            return Err(fail("Journal changed during recovery"));
        }
        let a = self.tx.join("PREPARED");
        let b = self.tx.join("COMMITTED");
        match (present(&a)?, present(&b)?) {
            (true, false) => {
                self.expect(&a)?;
                Ok(false)
            }
            (false, true) => {
                self.expect(&b)?;
                Ok(true)
            }
            _ => Err(fail("Missing or ambiguous transaction phase")),
        }
    }
    fn publish(&self, raw: &[u8]) -> R<()> {
        fault("before-journal")?;
        self.write("journal.tmp", "journal", raw)?;
        move_new(&self.tx.join("journal.tmp"), &self.tx.join("journal"))?;
        fault("after-journal")?;
        self.write("lock.tmp", "lock", &self.token)?;
        self.write("phase.tmp", "phase", &self.token)?;
        fault("before-phase")?;
        move_new(&self.tx.join("phase.tmp"), &self.tx.join("PREPARED"))?;
        fault("after-phase")?;
        self.write("pending.tmp", "pending", &self.token)?;
        fault("before-pending")?;
        move_new(&self.tx.join("pending.tmp"), &self.parent.join(PENDING))?;
        fault("after-pending")?;
        fault("before-lock")?;
        move_new(&self.tx.join("lock.tmp"), &self.parent.join(LOCK))?;
        fault("after-lock")
    }
    fn position(&self, layout: &Layout) -> R<usize> {
        layout.inspect(self.root, &self.tx, self.protect)
    }
    fn require(&self, layout: &Layout, n: usize) -> R<()> {
        if self.position(layout)? != n {
            return Err(fail("Transaction layout inconsistent with phase"));
        }
        Ok(())
    }
    fn forward(
        &self,
        layout: &Layout,
        ops: &mut impl Registration,
        post: impl FnOnce(&Path) -> R<()>,
    ) -> R<()> {
        let root = self.root;
        let snap = &self.journal.snapshot;
        let lock = self.parent.join(LOCK);
        self.expect(&lock)?;
        if self.phase()? {
            return Err(fail("Unexpected committed phase"));
        }
        self.require(layout, 0)?;
        fault("before-begin")?;
        ops.begin(root, snap)?;
        fault("after-begin")?;
        ops.check(root, snap)?;
        self.require(layout, 0)?;
        for i in 0..layout.len() {
            let (from, to, kind) = layout.step(root, &self.tx, i);
            self.expect(&lock)?;
            fault(&format!("before-{kind}-{i}"))?;
            move_new(&from, &to)?;
            fault(&format!("after-{kind}-{i}"))?;
        }
        ops.check(root, snap)?;
        self.require(layout, layout.len())?;
        post(root)?;
        ops.check(root, snap)?;
        self.require(layout, layout.len())?;
        self.expect(&lock)?;
        if self.phase()? {
            return Err(fail("Phase changed before commit"));
        }
        let phase = self.tx.join("PREPARED");
        sync_record(&phase, "commit")?;
        fault("before-commit")?;
        move_new(&phase, &self.tx.join("COMMITTED"))?;
        fault("after-commit")
    }
    fn done(&self) -> R<()> {
        let pending = self.parent.join(PENDING);
        self.expect_pending()?;
        sync_record(&pending, "done")?;
        fault("before-done")?;
        move_new(&pending, &self.tx.join("DONE"))?;
        fault("after-done")
    }
    fn settle(&self, ops: &mut impl Registration, cold: bool) -> R<Outcome> {
        if self.pending!=self.token{return Err(fail("Replacement requires its linked terminal receipt"))}
        let outcome=self.settle_core(ops,cold)?;
        self.done()?;
        Ok(outcome)
    }
    fn settle_core(&self, ops: &mut impl Registration, cold: bool) -> R<Outcome> {
        let committed = self.phase()?;
        let lock = self.parent.join(LOCK);
        let reserved = self.tx.join("lock.tmp");
        let retired = self.tx.join("retired.lock");
        let active = match (present(&reserved)?, present(&lock)?, present(&retired)?) {
            (true, false, false) if !committed => {
                self.expect(&reserved)?;
                false
            }
            (false, true, false) => {
                self.expect(&lock)?;
                true
            }
            (false, false, true) => {
                self.expect(&retired)?;
                false
            }
            _ => {
                return Err(fail(
                    "Missing, conflicting or foreign image lock. Preserve recovery records.",
                ))
            }
        };
        let layout = self.journal.layout(self.root, &self.tx, self.key)?;
        // No mutation or registration callback before BOTH signed images and
        // their exact distributed inventories have been checked.
        let count = self.position(&layout)?;
        if (committed && count != layout.len()) || (!committed && !active && count != 0) {
            return Err(fail("Image state contradicts durable transaction phase"));
        }
        if present(&reserved)? {
            // Pending was published but the install lock never was. No
            // worker retirement or SCM change is allowed before that move.
            return Ok(Outcome::RolledBack);
        }
        let snap = &self.journal.snapshot;
        if cold || !committed {
            ops.reacquire(self.root, &self.tx, snap, committed, !committed && count > 0)?;
        }
        if !committed {
            for i in (0..count).rev() {
                self.expect(&lock)?;
                let (from, to, _) = layout.step(self.root, &self.tx, i);
                fault(&format!("before-rollback-{i}"))?;
                move_new(&to, &from)?;
                fault(&format!("after-rollback-{i}"))?;
            }
        }
        let expected = if committed { layout.len() } else { 0 };
        self.require(&layout, expected)?;
        if self.phase()? != committed {
            return Err(fail("Recovery phase changed"));
        }
        if active {
            self.expect(&lock)?;
            let cleanup = (|| -> R<()> {
                fault("before-cleanup")?;
                move_new(&lock, &retired)?;
                fault("after-cleanup")
            })();
            if let Err(e) = cleanup {
                if committed {
                    return Err(CommittedImageCleanupError {
                        transaction: self.tx.clone(),
                        source: io::Error::other(e.to_string()),
                    }
                    .into());
                }
                return Err(e);
            }
        }
        self.expect(&retired)?;
        if present(&lock)? {
            return Err(fail("Image lock reappeared"));
        }
        if committed {
            fault("before-activation")?;
            ops.activate(
                self.root,
                &self.tx,
                snap,
                &self.journal.target.global_version()?,
            )?;
            fault("after-activation")?;
        } else {
            fault("before-restore")?;
            ops.rollback(self.root, snap)?;
            fault("after-restore")?;
        }
        self.require(&layout, expected)?;
        if self.phase()? != committed || present(&lock)? {
            return Err(fail("Transaction changed during activation"));
        }
        self.expect(&retired)?;
        Ok(if committed {
            Outcome::Activated
        } else {
            Outcome::RolledBack
        })
    }
}

pub(super) fn install(
    root: &Path,
    tx: PathBuf,
    key: &str,
    protect: bool,
    journal: Journal,
    ops: &mut impl Registration,
    post: impl FnOnce(&Path) -> R<()>,
) -> R<PathBuf> {
    let parent = trusted_parent(root, protect)?;
    clean(parent)?;
    let layout = journal.layout(root, &tx, key)?;
    let raw = serde_json::to_vec(&journal)?;
    if raw.len() as u64 > JOURNAL_LIMIT {
        return Err(fail("Recovery journal exceeds cap"));
    }
    let token = serde_json::to_vec(&Token {
        transaction: name(&tx)?,
        journal_sha256: sha(&raw),
    })?;
    let mut f = create(root, &tx, "gate", protect)?;
    f.write_all(b"RC107")?;
    fault("before-flush-gate")?;
    f.sync_all()?;
    fault("after-flush-gate")?;
    drop(f);
    let active = Active {
        root,
        parent,
        _gate: gate(&tx, protect)?,
        tx,
        protect,
        key,
        journal,
        pending: token.clone(),
        token,
    };
    active.require(&layout, 0)?;
    active.publish(&raw)?;
    match active.forward(&layout, ops, post) {
        Ok(()) => {
            // A committed failure, including a lost lock-cleanup reply, is
            // never fed to the pre-commit restoration path.
            if !active.phase()? {
                return Err(fail("Commit marker not durable"));
            }
            if active.settle(ops, false)? != Outcome::Activated {
                return Err(fail("Activation incomplete"));
            }
            Ok(active.tx)
        }
        Err(cause) => {
            // A rename may have succeeded even if its caller saw an error.
            // Classify only from the durable record, never the return code.
            if active.phase()? {
                return Err(fail(&format!(
                    "Image committed. Activation pending: {cause}"
                )));
            }
            if let Err(recovery) = active.settle(ops, false) {
                return Err(fail(&format!(
                    "Recovery required. Preserve journal and lock: {recovery}. Original: {cause}"
                )));
            }
            Err(cause)
        }
    }
}

pub(super) fn install_replacement(root:&Path,tx:PathBuf,key:&str,protect:bool,journal:Journal,proof:&PendingCommittedProof,ops:&mut impl Registration,post:impl FnOnce(&Path)->R<()>)->R<PathBuf>{
    let parent=trusted_parent(root,protect)?;
    let tok:Token=canonical(&read(&parent.join(PENDING),MARKER_LIMIT,protect)?)?;
    if tok.transaction!=proof.transaction||tok.journal_sha256!=proof.journal_sha256||!proof.global_only_no_capture {
        return Err(fail("Verified pending predecessor changed before replacement"));
    }
    supersession::install_linked(root,tx,key,protect,journal,ops,post)
}
fn recover(root: &Path, key: &str, protect: bool, ops: &mut impl Registration) -> R<Outcome> {
    no_links(root)?;
    let parent = root.parent().ok_or("Missing recovery parent")?;
    if !exists(parent)? {
        return Ok(Outcome::Clean);
    }
    trusted_parent(root, protect)?;
    let pending = parent.join(PENDING);
    if !present(&pending)? {
        clean(parent)?;
        return Ok(Outcome::Clean);
    }
    let token = read(&pending, 4096, protect)?;
    let binding:Token=match canonical(&token) {
        Ok(binding)=>binding,
        Err(_)=>return supersession::recover_linked(root,key,protect,ops),
    };
    // Validate a single generated leaf before touching any journal path.
    if name(Path::new(&binding.transaction))? != binding.transaction {
        return Err(fail("Invalid recovery locator"));
    }
    let tx = parent.join(&binding.transaction);
    if !exists(&tx)? {
        return Err(fail("Missing referenced recovery directory"));
    }
    if protect {
        w::protected(&tx, false)?
    }
    let guard = gate(&tx, protect)?;
    let raw = read(&tx.join("journal"), JOURNAL_LIMIT, protect)?;
    if binding.journal_sha256 != sha(&raw) {
        return Err(fail("Recovery journal digest mismatch"));
    }
    let journal: Journal = canonical(&raw)?;
    let active = Active {
        root,
        parent,
        tx,
        protect,
        key,
        journal,
        pending: token.clone(),
        token,
        _gate: guard,
    };
    active.settle(ops, true)
}

// Read-only first gate for automatic repair of a previously COMMITTED fresh
// Global installation. This is deliberately not authority to retire a service,
// clear a marker, mutate inventory, or skip the original owner/task proof.
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct PendingCommittedProof {
    pub global_only_no_capture: bool,
    pub signed_executables: Vec<(String,String)>,
    pub transaction: String,
    pub journal_sha256: String,
    pub global_version: String,
}
pub fn inspect_fresh_committed_for_replacement(root:&Path, verified_owner:&str)->R<Option<PendingCommittedProof>> {
    w::production_root(root)?;
    let parent=root.parent().ok_or("Missing repair parent")?;
    trusted_parent(root,true)?;
    let pending=parent.join(PENDING);
    if !present(&pending)? {return Ok(None)}
    let token=read(&pending,MARKER_LIMIT,true)?;
    let binding:Token=canonical(&token)?;
    if name(Path::new(&binding.transaction))?!=binding.transaction{return Err(fail("Invalid repair transaction locator"))}
    let tx=parent.join(&binding.transaction);
    w::protected(&tx,false)?;
    let guard=gate(&tx,true)?;
    let raw=read(&tx.join("journal"),JOURNAL_LIMIT,true)?;
    if sha(&raw)!=binding.journal_sha256{return Err(fail("Repair journal digest mismatch"))}
    let journal:Journal=canonical(&raw)?;
    let active=Active{root,parent,tx,protect:true,key:KEY,journal,pending:token.clone(),token,_gate:guard};
    if !active.phase()? || active.journal.prior.is_some() || active.journal.existed ||
        !active.journal.full || !active.journal.runtime || active.journal.build {
        return Err(fail("Only a verified fresh COMMITTED Global repair may use this route"));
    }
    let snapshot=&active.journal.snapshot;
    if snapshot["schema"]!="next-registration-v1" || !snapshot["prior_version"].is_null()
        || snapshot["registration"]["fresh"]!=true
        || snapshot["registration"]["owner_sid"].as_str()!=Some(verified_owner) {
        return Err(fail("Repair owner or predecessor does not match the verified original desktop"));
    }
    if present(&parent.join(LOCK))? || present(&active.tx.join("lock.tmp"))? || present(&active.tx.join("DONE"))? {
        return Err(fail("Pending repair markers conflict"));
    }
    active.expect(&active.tx.join("retired.lock"))?;
    let layout=active.journal.layout(root,&active.tx,KEY)?;
    active.require(&layout,layout.len())?;
    let version=active.journal.target.global_version()?;
    let entries=active.journal.target.verify_global_repair(root,KEY)?;
    // Evidence::verify already validates the signed Global and Build payload
    // partitions before adding the exact authenticated owner/receipt/identity
    // metadata to its returned inventory. The metadata is not a payload role.
    // The Global-only check above excludes a signed Build; repeating
    // check_layout on the augmented inventory would reject every valid image.
    let signed_executables=entries.iter().filter(|e|e.path.to_ascii_lowercase().ends_with(".exe"))
        .map(|e|(e.path.clone(),e.sha256.clone())).collect::<Vec<_>>();
    // No mutation: actual signed new payload, live registration/retirement,
    // both durable gates and an authenticated supersession must be checked again.
    Ok(Some(PendingCommittedProof{transaction:binding.transaction,journal_sha256:binding.journal_sha256,global_version:version,global_only_no_capture:true,signed_executables}))
}
pub fn before_route(root: &Path, ops: &mut impl Registration) -> R<Outcome> {
    recover(root, KEY, true, ops)
}

#[cfg(test)]
pub(super) struct Fixture<F>(pub F);
#[cfg(test)]
impl<F: FnMut() -> R<()>> Registration for Fixture<F> {
    fn snapshot(&mut self, _: &Path, fresh: bool) -> R<Value> {
        Ok(serde_json::json!({"fixture":true,"fresh":fresh}))
    }
    fn begin(&mut self, _: &Path, _: &Value) -> R<()> {
        Ok(())
    }
    fn check(&mut self, _: &Path, _: &Value) -> R<()> {
        (self.0)()
    }
    fn reacquire(&mut self, _: &Path, _: &Path, _: &Value, _: bool, _: bool) -> R<()> {
        Ok(())
    }
    fn rollback(&mut self, _: &Path, _: &Value) -> R<()> {
        Ok(())
    }
    fn activate(&mut self, _: &Path, _: &Path, _: &Value, _: &str) -> R<()> {
        Ok(())
    }
}
#[cfg(test)]
pub(super) fn fixture_recover(root: &Path, key: &str) -> R<()> {
    recover(root, key, false, &mut Fixture(|| Ok(())))?;
    Ok(())
}

#[cfg(test)]
mod owner_artifact_tests {
    use super::*;
    #[test] fn exact_owner_recovery_records_only() {
        let nonce="a".repeat(32);
        assert!(owner_artifact_name("owner-pair.intent"));
        for s in ["config","token","intent.tmp"] {assert!(owner_artifact_name(&format!("owner-{nonce}.{s}")));}
        for s in ["owner-pair.intent.bak","owner-123.token","owner-pair.exe","owner-aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa.config:bad","owner-AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA.token"] {assert!(!owner_artifact_name(s));}
    }
}
