// Isolated recovery routing proof. Every digest/signature/identity assertion is
// an input from a real verifier in a future implementation. This model never
// opens Product, stops processes, mutates registry/SCM or publishes a pointer.
// Symbolic state transitions model atomic writes and crash reopen routing.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
struct Token { tx:&'static str, journal_digest:&'static str }
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
struct Journal {
    token:Token,
    root:&'static str,
    owner:&'static str,
    prior:&'static str,
    target:&'static str,
    rollback_snapshot:&'static str,
    exact_signed_evidence:bool,
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
struct Edge {
    old:Token,
    replacement:Token,
    old_target:&'static str,
    root:&'static str,
    owner:&'static str,
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
enum Pending {Old(Token), Replacement(Edge), None}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
enum Phase {Unpublished, PreparedNoLock, MovingPrefix, Restored, Committed, Activated}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
enum Image {ExactOldTarget, ExactMovePrefix, ExactNewTarget, Unknown}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
enum TerminalKind {RolledBackToOldPending, NewActivationVerified}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
struct TerminalProof {edge:Edge, kind:TerminalKind}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
enum Route {OldActivation, RollBackReplacement, ReturnPointerToOld, ActivateReplacement, FinishReplacement, Clean}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
enum Refusal {UntrustedEvidence, WrongOwner, WrongPredecessor, ExistingLock, CaptureOrForeignState, InvalidPointer, InvalidTerminal, InvalidPhase}
type R<T>=Result<T,Refusal>;

#[derive(Clone,Debug)]
struct State {
    // Old journal remains immutable in every transition, including after success.
    old:Journal,
    replacement:Journal,
    old_committed:bool,
    old_retired_lock:bool,
    pending:Pending,
    staged_edge:Option<Edge>,
    old_superseded:Option<TerminalProof>,
    terminal:Option<TerminalProof>,
    new_done:Option<TerminalProof>,
    phase:Phase,
    image:Image,
    capture_saved_and_stopped:bool,
    no_foreign_or_unknown_registration:bool,
    old_registration_restored_exact:bool,
    // An actual implementation must acquire one protected cross-transaction
    // exclusion lease and both transaction gates to validate and publish.
    global_gate_and_both_gates_held:bool,
    authorized_original_owner:&'static str,
    actual_new_activation_verified:bool,
}
impl State {
    fn edge(&self)->Edge{
        Edge{old:self.old.token,replacement:self.replacement.token,old_target:self.old.target,root:self.old.root,owner:self.old.owner}
    }
    fn records(&self)->R<()>{
        if !self.old.exact_signed_evidence||!self.replacement.exact_signed_evidence||
            !self.old_committed||!self.old_retired_lock||self.old.token==self.replacement.token||
            self.old.token.tx==self.replacement.token.tx||self.old.root!=self.replacement.root||
            self.old.rollback_snapshot.is_empty()||self.replacement.rollback_snapshot.is_empty(){
            return Err(Refusal::UntrustedEvidence)
        }
        if self.old.owner!=self.replacement.owner{
            return Err(Refusal::WrongOwner)
        }
        if self.replacement.prior!=self.old.target{return Err(Refusal::WrongPredecessor)}
        Ok(())
    }
    fn evidence(&self)->R<()>{
        self.records()?;
        if self.old.owner!=self.authorized_original_owner{return Err(Refusal::WrongOwner)}
        if !self.global_gate_and_both_gates_held{return Err(Refusal::ExistingLock)}
        if !self.capture_saved_and_stopped||!self.no_foreign_or_unknown_registration{
            return Err(Refusal::CaptureOrForeignState)
        }
        Ok(())
    }
    fn terminal_kind(&self)->R<Option<TerminalKind>>{
        self.terminal.map(|t|if t.edge==self.edge()&&self.staged_edge==Some(t.edge){Ok(t.kind)}else{Err(Refusal::InvalidTerminal)}).transpose()
    }
    fn stage(&mut self)->R<()>{
        self.evidence()?;
        if self.pending!=Pending::Old(self.old.token)||self.phase!=Phase::Unpublished||self.image!=Image::ExactOldTarget||self.staged_edge.is_some()||self.terminal.is_some()||self.old_superseded.is_some(){
            return Err(Refusal::InvalidPhase)
        }
        // Conceptual durable stage: complete immutable replacement journal,
        // PREPARED/lock.tmp, verified target and bound edge; sync BEFORE swap.
        self.staged_edge=Some(self.edge());
        self.phase=Phase::PreparedNoLock;
        Ok(())
    }
    fn swap_to_replacement(&mut self)->R<()>{
        self.evidence()?;
        let edge=self.edge();
        if self.pending!=Pending::Old(self.old.token)||self.staged_edge!=Some(edge)||
            self.phase!=Phase::PreparedNoLock||self.image!=Image::ExactOldTarget||self.terminal.is_some(){
            return Err(Refusal::InvalidPointer)
        }
        // Single atomic replacement of the exact observed old pointer; never
        // delete+create or leave a gap. Real code must hold a protected global
        // gate and check old bytes immediately before atomic publication.
        self.pending=Pending::Replacement(edge);
        Ok(())
    }
    fn route(&self)->R<Route>{
        if self.pending==Pending::None{self.records()?}else{self.evidence()?;if self.new_done.is_some(){return Err(Refusal::InvalidTerminal)}}
        let edge=self.edge();
        let terminal=self.terminal_kind()?;
        match self.pending {
            Pending::Old(token) if token==self.old.token=>{
                if self.old_superseded.is_some(){return Err(Refusal::InvalidTerminal)}
                match (self.phase,terminal,self.image){
                    (Phase::Unpublished,None,Image::ExactOldTarget) if self.staged_edge.is_none()=>Ok(Route::OldActivation),
                    // Candidate staged, not selected: old remains authoritative.
                    (Phase::PreparedNoLock,None,Image::ExactOldTarget) if self.staged_edge==Some(edge)=>Ok(Route::OldActivation),
                    (Phase::Restored,Some(TerminalKind::RolledBackToOldPending),Image::ExactOldTarget)
                        if self.old_registration_restored_exact=>Ok(Route::OldActivation),
                    _=>Err(Refusal::InvalidPhase)
                }
            }
            Pending::Replacement(binding) if binding==edge&&self.staged_edge==Some(edge)=>{
                if self.old_superseded.is_some()&&self.old_superseded!=self.terminal{return Err(Refusal::InvalidTerminal)}
                match (self.phase,terminal,self.image){
                    (Phase::PreparedNoLock,None,Image::ExactOldTarget) if self.old_superseded.is_none()=>Ok(Route::RollBackReplacement),
                    (Phase::MovingPrefix,None,Image::ExactMovePrefix|Image::ExactOldTarget|Image::ExactNewTarget)
                        if self.old_superseded.is_none()=>Ok(Route::RollBackReplacement),
                    (Phase::Restored,Some(TerminalKind::RolledBackToOldPending),Image::ExactOldTarget)
                        if self.old_registration_restored_exact&&self.old_superseded.is_none()=>Ok(Route::ReturnPointerToOld),
                    (Phase::Committed,None,Image::ExactNewTarget) if self.old_superseded.is_none()=>Ok(Route::ActivateReplacement),
                    (Phase::Activated,Some(TerminalKind::NewActivationVerified),Image::ExactNewTarget)
                        if self.actual_new_activation_verified=>Ok(Route::FinishReplacement),
                    _=>Err(Refusal::InvalidPhase)
                }
            }
            Pending::None if self.phase==Phase::Activated&&self.image==Image::ExactNewTarget&&
                terminal==Some(TerminalKind::NewActivationVerified)&&self.old_superseded==self.terminal&&self.new_done==self.terminal&&
                self.actual_new_activation_verified=>Ok(Route::Clean),
            _=>Err(Refusal::InvalidPointer)
        }
    }
    fn begin_moves(&mut self)->R<()>{
        if self.route()?!=Route::RollBackReplacement||self.phase!=Phase::PreparedNoLock{return Err(Refusal::InvalidPhase)}
        self.phase=Phase::MovingPrefix;
        self.image=Image::ExactMovePrefix;
        self.old_registration_restored_exact=false;
        Ok(())
    }
    fn restore_exact_before_proof(&mut self)->R<()>{
        if self.route()?!=Route::RollBackReplacement{return Err(Refusal::InvalidPhase)}
        // Simulate an exact reverse of the known signed moves and restoration
        // of the old pending registration snapshot. In production these are
        // independent verified operations; never invent a successful restore.
        self.image=Image::ExactOldTarget;
        self.old_registration_restored_exact=true;
        // If killed now, old bytes are exact but no terminal proof exists.
        // Re-run rollback/verification idempotently.
        Ok(())
    }
    fn publish_rollback_proof(&mut self)->R<()>{
        if self.route()?!=Route::RollBackReplacement||self.image!=Image::ExactOldTarget||!self.old_registration_restored_exact{return Err(Refusal::InvalidPhase)}
        self.phase=Phase::Restored; // derived from the durable proof, not a separate counter
        // A real durable proof MUST be flushed before pointer restoration.
        self.terminal=Some(TerminalProof{edge:self.edge(),kind:TerminalKind::RolledBackToOldPending});
        Ok(())
    }
    fn restore_replacement_before_commit(&mut self)->R<()>{self.restore_exact_before_proof()?;self.publish_rollback_proof()}
    fn restore_old_pointer(&mut self)->R<()>{
        if self.route()?!=Route::ReturnPointerToOld{return Err(Refusal::InvalidPhase)}
        self.pending=Pending::Old(self.old.token);
        // Replacement's rollback proof remains immutable; the old journal
        // is still COMMITTED/pending, not wrongly marked DONE.
        Ok(())
    }
    fn commit_replacement(&mut self)->R<()>{
        if self.pending!=Pending::Replacement(self.edge())||self.phase!=Phase::MovingPrefix||self.image!=Image::ExactNewTarget||
            self.terminal.is_some(){return Err(Refusal::InvalidPhase)}
        self.evidence()?;
        self.phase=Phase::Committed;
        Ok(())
    }
    fn record_verified_activation(&mut self)->R<()>{
        if self.route()?!=Route::ActivateReplacement||!self.actual_new_activation_verified{return Err(Refusal::InvalidPhase)}
        self.phase=Phase::Activated; // derived from the one durable verified-activation proof
        self.terminal=Some(TerminalProof{edge:self.edge(),kind:TerminalKind::NewActivationVerified});
        Ok(())
    }
    fn mark_old_superseded(&mut self)->R<()>{
        if self.route()?!=Route::FinishReplacement||self.terminal_kind()?!=Some(TerminalKind::NewActivationVerified){
            return Err(Refusal::InvalidPhase)
        }
        self.old_superseded=self.terminal;
        Ok(())
    }
    fn retire_pointer_after_new_done(&mut self)->R<()>{
        if self.route()?!=Route::FinishReplacement||self.old_superseded!=self.terminal{return Err(Refusal::InvalidTerminal)}
        // Model atomic move of the replacement pointer into its DONE record.
        // The scanner may skip old COMMITTED only with the authenticated link
        // to new durable activation success, never a bare SUPERSEDED marker.
        self.new_done=self.terminal; // same atomic move as pending retirement
        self.pending=Pending::None;
        Ok(())
    }
}

#[cfg(test)]mod tests {
    use super::*;
    fn fixture()->State{
        let old=Journal{token:Token{tx:"old-tx",journal_digest:"digest-old"},root:"verified-product-root",
            owner:"original-owner",prior:"original-backup",target:"signed-old-target",rollback_snapshot:"immutable-old-before",exact_signed_evidence:true};
        let replacement=Journal{token:Token{tx:"new-tx",journal_digest:"digest-new"},root:old.root,
            owner:old.owner,prior:old.target,target:"signed-replacement-target",rollback_snapshot:"exact-old-pending-registration",exact_signed_evidence:true};
        State{old,replacement,old_committed:true,old_retired_lock:true,pending:Pending::Old(old.token),
            staged_edge:None,old_superseded:None,terminal:None,new_done:None,phase:Phase::Unpublished,image:Image::ExactOldTarget,
            capture_saved_and_stopped:true,no_foreign_or_unknown_registration:true,old_registration_restored_exact:true,
            global_gate_and_both_gates_held:true,authorized_original_owner:old.owner,actual_new_activation_verified:false}
    }
    fn check_old(s:&State,old:Journal){assert_eq!(s.old,old);assert!(s.old_committed&&s.old_retired_lock);}
    #[test]fn crash_before_and_after_durable_stage_and_pointer_swap(){
        let mut s=fixture();let old=s.old;
        assert_eq!(s.route(),Ok(Route::OldActivation)); // before stage
        s.stage().unwrap();
        assert_eq!(s.route(),Ok(Route::OldActivation)); // cut after stage/before swap
        s.swap_to_replacement().unwrap();
        assert_eq!(s.route(),Ok(Route::RollBackReplacement)); // cut after swap/before lock
        check_old(&s,old);
    }
    #[test]fn crash_after_swap_without_moves_routes_back_to_old_pending(){
        let mut s=fixture();let old=s.old;s.stage().unwrap();s.swap_to_replacement().unwrap();
        s.restore_replacement_before_commit().unwrap();
        assert_eq!(s.route(),Ok(Route::ReturnPointerToOld)); // durable rollback proof, old pointer not yet selected
        s.restore_old_pointer().unwrap();
        assert_eq!(s.route(),Ok(Route::OldActivation)); // old journal still pending after swap back
        check_old(&s,old);assert!(s.old_superseded.is_none());
    }
    #[test]fn each_precommit_exact_move_prefix_requires_rollback_and_preserves_old_backup(){
        for im in [Image::ExactOldTarget,Image::ExactMovePrefix,Image::ExactNewTarget]{
            let mut s=fixture();let old=s.old;s.stage().unwrap();s.swap_to_replacement().unwrap();s.begin_moves().unwrap();
            s.image=im;assert_eq!(s.route(),Ok(Route::RollBackReplacement));
            s.restore_replacement_before_commit().unwrap();assert_eq!(s.route(),Ok(Route::ReturnPointerToOld));
            s.restore_old_pointer().unwrap();assert_eq!(s.route(),Ok(Route::OldActivation));check_old(&s,old);
        }
    }
    #[test]fn cut_after_restored_bytes_before_rollback_proof_reruns_exact_restore(){
        let mut s=fixture();let old=s.old;s.stage().unwrap();s.swap_to_replacement().unwrap();s.begin_moves().unwrap();
        s.restore_exact_before_proof().unwrap();
        assert_eq!(s.route(),Ok(Route::RollBackReplacement));
        assert!(s.restore_old_pointer().is_err()); // no durable terminal proof yet
        s.restore_exact_before_proof().unwrap();s.publish_rollback_proof().unwrap();
        assert_eq!(s.route(),Ok(Route::ReturnPointerToOld));s.restore_old_pointer().unwrap();check_old(&s,old);
    }
    #[test]fn commit_is_forward_only_even_if_activation_failed(){
        let mut s=fixture();let old=s.old;s.stage().unwrap();s.swap_to_replacement().unwrap();s.begin_moves().unwrap();
        s.image=Image::ExactNewTarget;s.commit_replacement().unwrap();
        assert_eq!(s.route(),Ok(Route::ActivateReplacement));
        assert!(s.restore_replacement_before_commit().is_err());
        assert!(s.restore_old_pointer().is_err());
        assert!(s.record_verified_activation().is_err()); // no verified activation
        assert!(s.retire_pointer_after_new_done().is_err());check_old(&s,old);
    }
    #[test]fn success_cuts_activation_proof_old_supersession_and_final_retirement(){
        let mut s=fixture();let old=s.old;s.stage().unwrap();s.swap_to_replacement().unwrap();s.begin_moves().unwrap();
        s.image=Image::ExactNewTarget;s.commit_replacement().unwrap();s.actual_new_activation_verified=true;
        assert_eq!(s.route(),Ok(Route::ActivateReplacement)); // cut after service readiness but before durable receipt
        s.record_verified_activation().unwrap();
        assert_eq!(s.route(),Ok(Route::FinishReplacement)); // cut before old superseded proof
        assert!(s.retire_pointer_after_new_done().is_err()); // cannot leave pending gap
        s.mark_old_superseded().unwrap();
        assert_eq!(s.route(),Ok(Route::FinishReplacement)); // cut after old marker before pointer retirement
        s.retire_pointer_after_new_done().unwrap();
        assert_eq!(s.route(),Ok(Route::Clean));check_old(&s,old);
    }
    #[test]fn foreign_wrong_owner_wrong_target_or_active_capture_refuse_publication(){
        for mutate in [
            |s:&mut State|s.authorized_original_owner="different-owner",
            |s:&mut State|s.replacement.prior="unverified-other-target",
            |s:&mut State|s.old.exact_signed_evidence=false,
            |s:&mut State|s.replacement.exact_signed_evidence=false,
            |s:&mut State|s.old_retired_lock=false,
            |s:&mut State|s.capture_saved_and_stopped=false,
            |s:&mut State|s.no_foreign_or_unknown_registration=false,
            |s:&mut State|s.global_gate_and_both_gates_held=false,
            |s:&mut State|s.image=Image::Unknown,
        ]{
            let mut s=fixture();mutate(&mut s);assert!(s.stage().is_err());assert_eq!(s.pending,Pending::Old(s.old.token));
        }
    }
    #[test]fn tampered_pointer_edge_wrong_digest_or_terminal_proof_refused(){
        let mut s=fixture();s.stage().unwrap();s.swap_to_replacement().unwrap();
        let mut forged=s.edge();forged.replacement.journal_digest="wrong";s.pending=Pending::Replacement(forged);
        assert_eq!(s.route(),Err(Refusal::InvalidPointer));
        let mut s=fixture();s.stage().unwrap();s.swap_to_replacement().unwrap();s.restore_replacement_before_commit().unwrap();
        let mut forged=s.edge();forged.old.journal_digest="wrong";s.terminal=Some(TerminalProof{edge:forged,kind:TerminalKind::RolledBackToOldPending});
        assert_eq!(s.route(),Err(Refusal::InvalidTerminal));
    }
    #[test]fn no_pending_pointer_is_hold_unless_both_terminal_records_agree(){
        let mut s=fixture();s.pending=Pending::None;assert_eq!(s.route(),Err(Refusal::InvalidPointer));
        let mut s=fixture();s.stage().unwrap();s.swap_to_replacement().unwrap();s.pending=Pending::None;
        assert_eq!(s.route(),Err(Refusal::InvalidPointer));
    }
    #[test]fn missing_done_after_pointer_disappears_holds_and_recording_after_done_is_not_a_blocker(){
        let mut s=fixture();s.stage().unwrap();s.swap_to_replacement().unwrap();s.begin_moves().unwrap();
        s.image=Image::ExactNewTarget;s.commit_replacement().unwrap();s.actual_new_activation_verified=true;
        s.record_verified_activation().unwrap();s.mark_old_superseded().unwrap();
        let mut lost=s.clone();lost.pending=Pending::None;assert_eq!(lost.route(),Err(Refusal::InvalidPointer));
        s.retire_pointer_after_new_done().unwrap();s.capture_saved_and_stopped=false;
        assert_eq!(s.route(),Ok(Route::Clean)); // active user capture AFTER terminal success is fine
    }
    #[test]fn restored_pointer_cannot_be_published_without_exact_registration_restore(){
        let mut s=fixture();s.stage().unwrap();s.swap_to_replacement().unwrap();s.restore_replacement_before_commit().unwrap();
        s.old_registration_restored_exact=false;assert!(s.restore_old_pointer().is_err());
        assert_ne!(s.pending,Pending::Old(s.old.token));
    }
    #[test]fn unknown_image_or_foreign_activity_after_swap_still_holds_not_cleanup(){
        let mut s=fixture();s.stage().unwrap();s.swap_to_replacement().unwrap();s.begin_moves().unwrap();s.image=Image::Unknown;
        assert_eq!(s.route(),Err(Refusal::InvalidPhase));assert!(s.restore_replacement_before_commit().is_err());
        let mut s=fixture();s.stage().unwrap();s.swap_to_replacement().unwrap();s.capture_saved_and_stopped=false;
        assert_eq!(s.route(),Err(Refusal::CaptureOrForeignState));
    }
}
