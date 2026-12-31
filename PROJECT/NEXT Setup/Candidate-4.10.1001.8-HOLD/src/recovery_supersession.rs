// Authenticated pending replacement primitives, isolated source lane.
// Do not call publish until a verified registration adapter and recovery route
// are wired. Never substitute a pending pointer by deleting the prior marker.
use super::*;
use windows_sys::Win32::Storage::FileSystem::MoveFileExW;
use std::os::windows::ffi::OsStrExt;
const EDGE:&str="supersession.edge";
const EDGE_TMP:&str="supersession.tmp";
const PTR_TMP:&str="replacement-pointer.tmp";
const MAX_POINTER:u64=4096;
#[derive(Serialize,Deserialize,PartialEq,Eq)]
#[serde(deny_unknown_fields)]
struct Edge {
    schema:u32,
    root:String,
    owner_sid:String,
    old:Token,
    new:Token,
    old_target_sha256:String,
    new_target_sha256:String,
}
#[derive(Serialize,Deserialize,PartialEq,Eq)]
#[serde(deny_unknown_fields)]
struct Envelope {
    schema:u32,
    old:Token,
    new:Token,
    edge_sha256:String,
}
fn digest_ok(h:&str)->bool {h.len()==64&&h.bytes().all(|b|b.is_ascii_digit()||matches!(b,b'a'..=b'f'))}
fn valid_token(t:&Token)->R<()>{
    if name(Path::new(&t.transaction))?!=t.transaction||!digest_ok(&t.journal_sha256){return Err(fail("Invalid replacement journal token"))}
    Ok(())
}
fn parse_envelope(raw:&[u8])->R<Envelope>{
    let p:Envelope=canonical(raw)?;
    valid_token(&p.old)?;valid_token(&p.new)?;
    if p.schema!=1||p.old.transaction==p.new.transaction||!digest_ok(&p.edge_sha256){return Err(fail("Invalid replacement pointer binding"))}
    Ok(p)
}
fn owner(j:&Journal)->R<&str>{
    if j.snapshot["schema"]!="next-registration-v1"{return Err(fail("Invalid replacement owner snapshot"))}
    j.snapshot["registration"]["owner_sid"].as_str().filter(|v|v.starts_with("S-1-5-21-")).ok_or_else(||fail("Missing original replacement owner"))
}
fn evidence_hash(e:&Evidence)->R<String>{Ok(sha(&serde_json::to_vec(e)?))}
fn binding(active:&Active<'_>)->R<Token>{
    let t:Token=canonical(&active.token)?;valid_token(&t)?;
    if t.transaction!=name(&active.tx)?||t.journal_sha256!=sha(&serde_json::to_vec(&active.journal)?){return Err(fail("Replacement journal token mismatch"))}
    Ok(t)
}
fn exact_edge(old:&Active<'_>,new:&Active<'_>)->R<Edge>{
    if old.root!=new.root||old.parent!=new.parent||old.tx==new.tx||old.protect!=new.protect{
        return Err(fail("Replacement roots do not correspond"));
    }
    let same_owner=owner(&old.journal)?;
    if owner(&new.journal)?!=same_owner || old.journal.root!=new.journal.root ||
        old.journal.existed || old.journal.prior.is_some() || old.journal.build ||
        !old.journal.full || !old.journal.runtime || !old.journal.target.is_global_only() ||
        !new.journal.existed || !new.journal.full || new.journal.prior.is_none(){
        return Err(fail("Replacement predecessor/owner scope is not a fresh committed Global"));
    }
    let prior=new.journal.prior.as_ref().ok_or("Missing signed replacement predecessor")?;
    if serde_json::to_vec(prior)?!=serde_json::to_vec(&old.journal.target)?{
        return Err(fail("Replacement prior evidence differs from committed target"));
    }
    let old_token=binding(old)?;let new_token=binding(new)?;
    Ok(Edge{schema:1,root:old.journal.root.clone(),owner_sid:same_owner.to_owned(),old:old_token,new:new_token,
        old_target_sha256:evidence_hash(&old.journal.target)?,new_target_sha256:evidence_hash(&new.journal.target)?})
}
fn envelope(edge:&Edge)->R<Vec<u8>>{
    let old:Token=canonical(&serde_json::to_vec(&edge.old)?)?;
    let new:Token=canonical(&serde_json::to_vec(&edge.new)?)?;
    let p=Envelope{schema:1,old,new,edge_sha256:sha(&serde_json::to_vec(edge)?)};
    let raw=serde_json::to_vec(&p)?;parse_envelope(&raw)?;Ok(raw)
}
// Caller must hold BOTH transaction gates, plus protected global replacement
// lease. This helper refuses any changed old marker and checks the new temp
// before replacing the existing pointer in one same-volume operation.
fn replace_exact(parent:&Path,source:&Path,expected:&[u8],replacement:&[u8],protect:bool)->R<()>{
    let dest=parent.join(PENDING);
    if source.parent().and_then(Path::parent)!=Some(parent)||source.file_name().and_then(|s|s.to_str())!=Some(PTR_TMP){
        return Err(fail("Replacement pointer must be the exact staged marker"));
    }
    name(source.parent().ok_or("Missing replacement transaction")?)?;
    no_links(source)?;no_links(&dest)?;
    if protect {w::protected(parent,false)?;w::protected(source,true)?;w::protected(&dest,true)?}
    if read(&dest,MAX_POINTER,protect)?!=expected||read(source,MAX_POINTER,protect)?!=replacement{
        return Err(fail("Pending pointer changed before replacement"));
    }
    let wide=|p:&Path|p.as_os_str().encode_wide().chain(Some(0)).collect::<Vec<u16>>();
    let a=wide(source);let b=wide(&dest);
    // same parent volume only; no COPY_ALLOWED; WRITE_THROUGH | REPLACE_EXISTING.
    if unsafe{MoveFileExW(a.as_ptr(),b.as_ptr(),9)}==0{return Err(io::Error::last_os_error().into())}
    if present(source)?||read(&dest,MAX_POINTER,protect)?!=replacement{
        return Err(fail("Replacement pointer state not confirmed; preserve both journals"));
    }
    Ok(())
}
// Fixed exclusive replacement gate. Never an installation authority by itself.
// The old and new Active values independently retain their transaction gates.
struct ReplacementGate { _handle:fs::File }
fn replacement_gate(root:&Path,protect:bool)->R<ReplacementGate>{
    let parent=trusted_parent(root,protect)?;
    let dir=parent.join(".next-replacement-gate");
    no_links(&dir)?;
    if !present(&dir)? {fs::create_dir(&dir)?;}
    if protect{w::protected(&dir,false)?}
    let gate_path=dir.join("gate");
    if !present(&gate_path)? {
        let mut f=create(root,&dir,"gate",protect)?;
        f.write_all(b"RC107")?;f.sync_all()?;drop(f);
    }
    Ok(ReplacementGate{_handle:gate(&dir,protect)?})
}
struct PreparedReplacement<'a,'r>{
    old:&'a Active<'r>,new:&'a Active<'r>,_global:ReplacementGate,
    edge:Edge,raw:Vec<u8>,
}
// Only called after new signed stage is constructed and a verified pending
// registration snapshot has been captured. This stage writes NEW recovery
// metadata only; it does not alter the old pointer, files, task, or service.
fn prepare<'a,'r>(old:&'a Active<'r>,new:&'a Active<'r>)->R<PreparedReplacement<'a,'r>>{
    let global=replacement_gate(old.root,old.protect)?;
    let edge=exact_edge(old,new)?;
    if !old.phase()? || present(&old.parent.join(LOCK))? || present(&old.tx.join("lock.tmp"))? {
        return Err(fail("Old committed image repair is not quiescent at its durable boundary"));
    }
    old.expect(&old.tx.join("retired.lock"))?;
    let old_layout=old.journal.layout(old.root,&old.tx,old.key)?;
    old.require(&old_layout,old_layout.len())?;
    let new_layout=new.journal.layout(new.root,&new.tx,new.key)?;
    new.require(&new_layout,0)?;
    let journal=serde_json::to_vec(&new.journal)?;
    new.write("journal.tmp","replacement-journal",&journal)?;
    move_new(&new.tx.join("journal.tmp"),&new.tx.join("journal"))?;
    new.write("lock.tmp","replacement-lock",&new.token)?;
    new.write("phase.tmp","replacement-phase",&new.token)?;
    move_new(&new.tx.join("phase.tmp"),&new.tx.join("PREPARED"))?;
    let edge_bytes=serde_json::to_vec(&edge)?;
    new.write(EDGE_TMP,"supersession",&edge_bytes)?;
    move_new(&new.tx.join(EDGE_TMP),&new.tx.join(EDGE))?;
    let raw=envelope(&edge)?;
    new.write(PTR_TMP,"replacement-pointer",&raw)?;
    old.expect(&old.parent.join(PENDING))?;
    Ok(PreparedReplacement{old,new,_global:global,edge,raw})
}
impl PreparedReplacement<'_,'_>{
    // NOT wired to production: the matching recovery parser and registration
    // adapter must first support replacement/rollback/terminal receipts. A
    // source compile switch is intentionally absent; never call this from UI.
    fn publish_pointer(&self)->R<()>{
        let edge_bytes=read(&self.new.tx.join(EDGE),MAX_POINTER*2,self.new.protect)?;
        if edge_bytes!=serde_json::to_vec(&self.edge)?{return Err(fail("Replacement edge changed"))}
        self.old.expect(&self.old.parent.join(PENDING))?;
        self.old.expect(&self.old.tx.join("retired.lock"))?;
        if present(&self.old.parent.join(LOCK))? {return Err(fail("Conflicting image lock"))}
        let old_layout=self.old.journal.layout(self.old.root,&self.old.tx,self.old.key)?;
        self.old.require(&old_layout,old_layout.len())?;
        let new_layout=self.new.journal.layout(self.new.root,&self.new.tx,self.new.key)?;
        self.new.require(&new_layout,0)?;
        self.new.expect(&self.new.tx.join("PREPARED"))?;
        self.new.expect(&self.new.tx.join("lock.tmp"))?;
        fault("before-replacement-pointer")?;
        replace_exact(self.old.parent,&self.new.tx.join(PTR_TMP),&self.old.token,&self.raw,self.new.protect)?;
        fault("after-replacement-pointer")
    }
}
const ACT_RECEIPT:&str="replacement-activation-receipt";
const ROLLBACK_RECEIPT:&str="replacement-rollback-receipt";
const SUPERSEDED:&str="SUPERSEDED";
#[derive(Clone,Copy,Serialize,Deserialize,PartialEq,Eq)]
enum TerminalKind { Activated, RolledBackToPending }
#[derive(Serialize,Deserialize,PartialEq,Eq)]
#[serde(deny_unknown_fields)]
struct Terminal { schema:u32, kind:TerminalKind, edge_sha256:String, old_transaction:String,new_transaction:String,old_token_sha256:String,new_token_sha256:String }
fn terminal(edge:&Edge,kind:TerminalKind)->R<Vec<u8>> {
    Ok(serde_json::to_vec(&Terminal{schema:1,kind,edge_sha256:sha(&serde_json::to_vec(edge)?),old_transaction:edge.old.transaction.clone(),new_transaction:edge.new.transaction.clone(),old_token_sha256:sha(&serde_json::to_vec(&edge.old)?),new_token_sha256:sha(&serde_json::to_vec(&edge.new)? )})?)
}
fn record_once(active:&Active<'_>,tmp:&str,leaf:&str,bytes:&[u8])->R<()>{
    let final_path=active.tx.join(leaf);
    if present(&final_path)?{
        if read(&final_path,8192,active.protect)?!=bytes{return Err(fail("Conflicting replacement terminal proof"))}
        return Ok(())
    }
    let temp_path=active.tx.join(tmp);
    if present(&temp_path)?{
        // Only an authenticated, prepublication temp with exact bytes may
        // resume; a damaged temp is not an activation receipt.
        if read(&temp_path,8192,active.protect)?!=bytes{return Err(fail("Incomplete replacement receipt; preserve proof"))}
    } else {active.write(tmp,leaf,bytes)?;}
    move_new(&temp_path,&final_path)?;
    if read(&final_path,8192,active.protect)?!=bytes{return Err(fail("Terminal proof readback mismatch"))}
    Ok(())
}
struct ReplacementActive<'r>{
    old:Active<'r>,new:Active<'r>,_global:ReplacementGate,edge:Edge
}
// Load both journals in a fixed old/new sequence only after the protected
// global gate is held. Each token binds its own immutable journal.
fn load_bound<'r>(root:&'r Path,token:&Token,pending:&[u8],key:&'r str,protect:bool)->R<Active<'r>>{
    valid_token(token)?;
    let parent=trusted_parent(root,protect)?;
    let tx=parent.join(&token.transaction);no_links(&tx)?;
    if protect{w::protected(&tx,false)?}
    let g=gate(&tx,protect)?;
    let raw=read(&tx.join("journal"),JOURNAL_LIMIT,protect)?;
    if sha(&raw)!=token.journal_sha256{return Err(fail("Replacement journal authentication mismatch"))}
    let journal:Journal=canonical(&raw)?;
    let token=serde_json::to_vec(token)?;
    Ok(Active{root,parent,tx,protect,key,journal,token,pending:pending.to_vec(),_gate:g})
}
fn load_replacement<'r>(root:&'r Path,key:&'r str,protect:bool)->R<ReplacementActive<'r>> {
    // A linked pointer is published only after the replacement gate is durable.
    // Never create state while probing a malformed normal transaction pointer.
    let parent=trusted_parent(root,protect)?;
    let dir=parent.join(".next-replacement-gate");
    no_links(&dir)?;
    if protect{w::protected(&dir,false)?}
    let global=ReplacementGate{_handle:gate(&dir,protect)?};
    let raw=read(&parent.join(PENDING),MAX_POINTER,protect)?;
    let envelope=parse_envelope(&raw)?;
    let old=load_bound(root,&envelope.old,&raw,key,protect)?;
    let new=load_bound(root,&envelope.new,&raw,key,protect)?;
    let edge_bytes=read(&new.tx.join(EDGE),8192,protect)?;
    if sha(&edge_bytes)!=envelope.edge_sha256{return Err(fail("Replacement edge authentication mismatch"))}
    let edge:Edge=canonical(&edge_bytes)?;
    if edge!=exact_edge(&old,&new)? || envelope.old!=edge.old || envelope.new!=edge.new {
        return Err(fail("Replacement edge does not bind both original journals"));
    }
    old.expect(&old.tx.join("COMMITTED"))?;old.expect(&old.tx.join("retired.lock"))?;
    if present(&old.tx.join("PREPARED"))?{return Err(fail("Old transaction phase conflict"))}
    new.expect_pending()?;
    // Validate signed inventories. Old image may already have moved under the
    // selected replacement; only the new signed Layout controls that prefix.
    old.journal.layout(root,&old.tx,key)?;
    new.journal.layout(root,&new.tx,key)?;
    Ok(ReplacementActive{old,new,_global:global,edge})
}
fn finish_linked(old:&Active<'_>,new:&Active<'_>,edge:&Edge,outcome:Outcome)->R<()>{
    if outcome==Outcome::Clean{return Err(fail("Missing replacement outcome"))}
    let layout=new.journal.layout(new.root,&new.tx,new.key)?;
    let committed=present(&new.tx.join("COMMITTED"))?;
    new.require(&layout,if committed{layout.len()}else{0})?;
    new.expect_pending()?;
    if present(&new.parent.join(LOCK))? {return Err(fail("Replacement image lock remains"))}
    match outcome {
        Outcome::Activated if committed=>{
            let receipt=terminal(edge,TerminalKind::Activated)?;
            record_once(new,"replacement-activation.tmp",ACT_RECEIPT,&receipt)?;
            record_once(old,"superseded.tmp",SUPERSEDED,&receipt)?;
            record_once(old,"terminal-done.tmp","DONE",&old.token)?;
            new.done()
        },
        Outcome::RolledBack if !committed=>{
            let receipt=terminal(edge,TerminalKind::RolledBackToPending)?;
            record_once(new,"replacement-rollback.tmp",ROLLBACK_RECEIPT,&receipt)?;
            record_once(new,"terminal-done.tmp","DONE",&new.token)?;
            if !present(&new.tx.join(PTR_TMP))?{new.write(PTR_TMP,"return-pointer",&old.token)?;}
            replace_exact(new.parent,&new.tx.join(PTR_TMP),&new.pending,&old.token,new.protect)
        },
        _=>Err(fail("Replacement outcome contradicts committed phase"))
    }
}
impl ReplacementActive<'_>{
    fn finish(&self,outcome:Outcome)->R<()>{
        finish_linked(&self.old,&self.new,&self.edge,outcome)
    }
}
// Terminal scanner verification: durable linked evidence, not the current
// active root (which may have been legitimately changed after this repair).
fn terminal_journal(parent:&Path,t:&Token)->R<Journal>{
    valid_token(t)?;
    let tx=parent.join(&t.transaction);
    w::protected(&tx,false)?;
    let raw=read(&tx.join("journal"),JOURNAL_LIMIT,true)?;
    if sha(&raw)!=t.journal_sha256{return Err(fail("Terminal journal hash mismatch"))}
    canonical(&raw)
}
pub(super) fn terminal_clean(parent:&Path,tx:&Path)->R<bool>{
    let candidates=[SUPERSEDED,ACT_RECEIPT,ROLLBACK_RECEIPT];
    let marks=candidates.into_iter().filter_map(|n|match present(&tx.join(n)){Ok(true)=>Some(Ok(n)),Ok(false)=>None,Err(e)=>Some(Err(e))}).collect::<R<Vec<_>>>()?;
    if marks.is_empty(){return Ok(false)}
    if marks.len()!=1{return Err(fail("Conflicting replacement terminal links"))}
    let mark=marks[0];
    let raw=read(&tx.join(mark),8192,true)?;
    let receipt:Terminal=canonical(&raw)?;
    if receipt.schema!=1 || name(Path::new(&receipt.old_transaction))?!=receipt.old_transaction
        || name(Path::new(&receipt.new_transaction))?!=receipt.new_transaction
        || receipt.old_transaction==receipt.new_transaction{return Err(fail("Invalid terminal transaction locator"))}
    let old_dir=parent.join(&receipt.old_transaction);let new_dir=parent.join(&receipt.new_transaction);
    let edge_raw=read(&new_dir.join(EDGE),8192,true)?;
    let edge:Edge=canonical(&edge_raw)?;
    if edge.schema!=1 || edge.old.transaction!=receipt.old_transaction||edge.new.transaction!=receipt.new_transaction||sha(&edge_raw)!=receipt.edge_sha256
        || terminal(&edge,receipt.kind)?!=raw{return Err(fail("Terminal receipt does not bind the exact edge"))}
    let old=terminal_journal(parent,&edge.old)?;let new=terminal_journal(parent,&edge.new)?;
    let old_bytes=serde_json::to_vec(&edge.old)?;let new_bytes=serde_json::to_vec(&edge.new)?;
    if old.root!=edge.root||new.root!=edge.root||owner(&old)?!=edge.owner_sid||owner(&new)?!=edge.owner_sid
       || evidence_hash(&old.target)?!=edge.old_target_sha256 || evidence_hash(&new.target)?!=edge.new_target_sha256
       || !old.target.is_global_only()||new.prior.as_ref().map(evidence_hash).transpose()?.as_deref()!=Some(edge.old_target_sha256.as_str()){
        return Err(fail("Terminal linked journals disagree"));
    }
    if read(&old_dir.join("COMMITTED"),MARKER_LIMIT,true)?!=old_bytes ||read(&old_dir.join("retired.lock"),MARKER_LIMIT,true)?!=old_bytes
        ||read(&old_dir.join("DONE"),MAX_POINTER,true)?!=old_bytes {
        return Err(fail("Old replacement terminal marker not complete"));
    }
    match receipt.kind{
        TerminalKind::Activated=>{
            if (mark==SUPERSEDED&&tx!=old_dir)||(mark==ACT_RECEIPT&&tx!=new_dir)||mark==ROLLBACK_RECEIPT{
                return Err(fail("Unexpected activated terminal location"))
            }
            if read(&old_dir.join(SUPERSEDED),8192,true)?!=raw||read(&new_dir.join(ACT_RECEIPT),8192,true)?!=raw
               ||read(&new_dir.join("COMMITTED"),MARKER_LIMIT,true)?!=new_bytes
               ||read(&new_dir.join("retired.lock"),MARKER_LIMIT,true)?!=new_bytes
               ||read(&new_dir.join("DONE"),MAX_POINTER,true)?!=envelope(&edge)?{
                return Err(fail("Incomplete activated replacement terminal chain"));
            }
        }
        TerminalKind::RolledBackToPending=>{
            if mark!=ROLLBACK_RECEIPT||tx!=new_dir||present(&new_dir.join("COMMITTED"))?
               ||read(&new_dir.join("PREPARED"),MARKER_LIMIT,true)?!=new_bytes
               ||read(&new_dir.join("DONE"),MAX_POINTER,true)?!=new_bytes{
                return Err(fail("Incomplete returned-to-prior replacement terminal chain"));
            }
        }
    }
    Ok(true)
}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum ReplacementPhase{Retire,MovingPrior,ReplacementCommitted,RollbackRestored}
/// Borrowed opaque authorization. Its private origin keeps both protected
/// journal guards alive; no SID, arbitrary bool, command or hash can mint it.
pub struct ReplacementAuthorization<'a,'r>{
    old:&'a Active<'r>,new:&'a Active<'r>,edge:&'a Edge,
}
impl ReplacementAuthorization<'_,'_>{
    pub fn verify(&self,root:&Path,registration:&Value,phase:ReplacementPhase)->R<()>{
        if root!=self.new.root||registration!=&self.new.journal.snapshot["registration"] {
            return Err(fail("Replacement registration snapshot or root changed"));
        }
        let raw=read(&self.new.tx.join(EDGE),8192,self.new.protect)?;
        if raw!=serde_json::to_vec(self.edge)?||*self.edge!=exact_edge(self.old,self.new)?{
            return Err(fail("Replacement authorization edge changed"));
        }
        self.new.expect_pending()?;
        self.old.expect(&self.old.tx.join("COMMITTED"))?;
        self.old.expect(&self.old.tx.join("retired.lock"))?;
        let committed=self.new.phase()?;
        let layout=self.new.journal.layout(root,&self.new.tx,self.new.key)?;
        let position=self.new.position(&layout)?;
        let lock=self.new.parent.join(LOCK);
        match phase{
            ReplacementPhase::Retire if !committed&&position==0=>self.new.expect(&lock),
            ReplacementPhase::MovingPrior if !committed=>self.new.expect(&lock),
            ReplacementPhase::ReplacementCommitted if committed&&position==layout.len()&&!present(&lock)?=>self.new.expect(&self.new.tx.join("retired.lock")),
            ReplacementPhase::RollbackRestored if !committed&&position==0&&!present(&lock)?=>self.new.expect(&self.new.tx.join("retired.lock")),
            _=>Err(fail("Replacement phase is not authorized for that operation")),
        }
    }
}
struct ScopedRegistration<'a,'r,T:Registration>{
    inner:&'a mut T,auth:ReplacementAuthorization<'a,'r>,
}
impl<T:Registration> Registration for ScopedRegistration<'_,'_,T>{
    fn snapshot(&mut self,_:&Path,_:bool)->R<Value>{Err(fail("Replacement snapshot must be captured before publication"))}
    fn begin(&mut self,r:&Path,s:&Value)->R<()>{self.inner.replacement_begin(r,s,&self.auth)}
    fn check(&mut self,r:&Path,s:&Value)->R<()>{self.inner.replacement_check(r,s,&self.auth)}
    fn reacquire(&mut self,r:&Path,t:&Path,s:&Value,c:bool,m:bool)->R<()>{self.inner.replacement_reacquire(r,t,s,c,m,&self.auth)}
    fn rollback(&mut self,r:&Path,s:&Value)->R<()>{self.inner.replacement_rollback(r,s,&self.auth)}
    fn activate(&mut self,r:&Path,t:&Path,s:&Value,v:&str)->R<()>{self.inner.replacement_activate(r,t,s,v,&self.auth)}
}
// Dedicated recovery dispatch for an authenticated envelope. A legacy token
// remains on the original recovery path and never invokes replacement hooks.
pub(super) fn recover_linked(root:&Path,key:&str,protect:bool,ops:&mut impl Registration)->R<Outcome>{
    let linked=load_replacement(root,key,protect)?;
    let act=linked.new.tx.join(ACT_RECEIPT);
    let rollback=linked.new.tx.join(ROLLBACK_RECEIPT);
    let outcome=match (present(&act)?,present(&rollback)?) {
        (true,true)=>return Err(fail("Conflicting replacement terminal proofs")),
        (true,false)=>{
            if read(&act,8192,protect)?!=terminal(&linked.edge,TerminalKind::Activated)? {return Err(fail("Invalid persisted activation receipt"))}
            Outcome::Activated
        },
        (false,true)=>{
            if read(&rollback,8192,protect)?!=terminal(&linked.edge,TerminalKind::RolledBackToPending)? {return Err(fail("Invalid persisted rollback receipt"))}
            Outcome::RolledBack
        },
        (false,false)=>{
            let auth=ReplacementAuthorization{old:&linked.old,new:&linked.new,edge:&linked.edge};
            let mut scoped=ScopedRegistration{inner:ops,auth};
            linked.new.settle_core(&mut scoped,true)?
        }
    };
    linked.finish(outcome)?;
    Ok(outcome)
}
// Do not expose this through UI until the specialized registration adapter
// supplies exact pending-prior snapshots and verified safe retirement.
pub(super) fn install_linked(root:&Path,tx:PathBuf,key:&str,protect:bool,journal:Journal,ops:&mut impl Registration,post:impl FnOnce(&Path)->R<()>)->R<PathBuf>{
    let parent=trusted_parent(root,protect)?;
    let old_pending=read(&parent.join(PENDING),MARKER_LIMIT,protect)?;
    let old_token:Token=canonical(&old_pending)?;
    let old=load_bound(root,&old_token,&old_pending,key,protect)?;
    let raw=serde_json::to_vec(&journal)?;
    if raw.len() as u64>JOURNAL_LIMIT{return Err(fail("Replacement journal exceeds cap"))}
    let token=serde_json::to_vec(&Token{transaction:name(&tx)?,journal_sha256:sha(&raw)})?;
    let mut f=create(root,&tx,"gate",protect)?;f.write_all(b"RC107")?;f.sync_all()?;drop(f);
    let mut new=Active{root,parent,_gate:gate(&tx,protect)?,tx,protect,key,journal,token,pending:vec![]};
    let edge=exact_edge(&old,&new)?;
    new.pending=envelope(&edge)?;
    let prepared=prepare(&old,&new)?;
    prepared.publish_pointer()?;
    // Once pointer was atomically transferred, all further operations are
    // authorized by and recoverable from the NEW exact journal.
    move_new(&new.tx.join("lock.tmp"),&parent.join(LOCK))?;
    let layout=new.journal.layout(root,&new.tx,key)?;
    let auth=ReplacementAuthorization{old:&old,new:&new,edge:&prepared.edge};
    let mut scoped=ScopedRegistration{inner:ops,auth};
    match new.forward(&layout,&mut scoped,post){
        Ok(())=>{
            let outcome=new.settle_core(&mut scoped,false)?;
            if outcome!=Outcome::Activated{return Err(fail("Replacement activation incomplete"))}
            finish_linked(&old,&new,&prepared.edge,outcome)?;
            Ok(new.tx.clone())
        },
        Err(cause)=>{
            if new.phase()? {return Err(fail(&format!("Replacement committed; activation pending: {cause}")))}
            let outcome=new.settle_core(&mut scoped,false)?;
            finish_linked(&old,&new,&prepared.edge,outcome)?;
            Err(cause)
        }
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    fn t(n:&str)->Token{Token{transaction:n.into(),journal_sha256:"a".repeat(64)}}
    #[test]fn exact_pointer_envelope_is_canonical_and_rejects_collision(){
        let e=Envelope{schema:1,old:t(".next-rc107-1-2-3"),new:t(".next-rc107-1-2-4"),edge_sha256:"b".repeat(64)};
        let raw=serde_json::to_vec(&e).unwrap();
        assert!(parse_envelope(&raw).is_ok());
        let bad=Envelope{schema:1,old:t(".next-rc107-1-2-3"),new:t(".next-rc107-1-2-3"),edge_sha256:"b".repeat(64)};
        assert!(parse_envelope(&serde_json::to_vec(&bad).unwrap()).is_err());
        let mut padded=raw;padded.push(b' ');assert!(parse_envelope(&padded).is_err());
    }
    #[test]fn native_pointer_replacement_only_exact_existing_bytes(){
        let parent=std::env::temp_dir().join(format!("next-automatic-repair-pointer-{}",std::process::id()));
        let tx=parent.join(".next-rc107-1-2-3");
        fs::create_dir_all(&tx).unwrap();
        let old=b"old fixture marker";let new=b"new fixture marker";
        let target=parent.join(PENDING);let stage=tx.join(PTR_TMP);
        fs::write(&target,old).unwrap();fs::write(&stage,new).unwrap();
        assert!(replace_exact(&parent,&stage,b"wrong expected marker",new,false).is_err());
        assert_eq!(fs::read(&target).unwrap(),old);assert_eq!(fs::read(&stage).unwrap(),new);
        replace_exact(&parent,&stage,old,new,false).unwrap();
        assert_eq!(fs::read(&target).unwrap(),new);assert!(!stage.exists());
        // Only disposable test-owned, exact path cleanup.
        fs::remove_file(&target).unwrap();fs::remove_dir(&tx).unwrap();fs::remove_dir(&parent).unwrap();
    }
}
