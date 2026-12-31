// Source-only architectural contract. Not imported into Setup and never performs
// elevation, account changes, registry/SCM writes or IPC. Values represent
// assertions from OS-authenticated observers and existing signed verifiers;
// never construct them from command line, env, UI payload or an asserted SID.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Identity {
    sid: &'static str,
    session: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Operation {
    Inspect,
    FreshInstall,
    Update,
    Recover,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Verdict {
    ReadOnly,
    NeedConsent,
    BrokerMayProceed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Refusal {
    NoTrustedOwner,
    NonInteractiveSession,
    NoSafeOwnerUi,
    WrongProductOwner,
    WrongJournalOwner,
    StateConflict,
    RequestUnverified,
    PackageUnverified,
    AuthorizationUnverified,
    ExecutorUnverified,
    WrongExecutorSession,
    NotElevated,
}

#[derive(Clone, Debug)]
struct OwnerObservation {
    // Obtained from active session's verified shell and authenticated original
    // request source. Never trust an identity conveyed by an elevation argument.
    shell: Identity,
    original_peer: Identity,
    original_authenticated: bool,
    peer_live: bool,
    ui_capabilities_verified_limited: bool,
}

#[derive(Clone, Debug)]
struct ExecutorObservation {
    // Observed from the broker's own OS process token, not OWNER identity.
    actual: Identity,
    admin_capability_verified: bool,
    broker_image_verified: bool,
    request_bound_to_original: bool,
}

#[derive(Clone, Debug)]
enum InstalledEvidence {
    FreshNoOwnedState,
    ExistingVerified { owner: &'static str },
    PendingFreshVerified { journal_owner: &'static str, published_owner: Option<&'static str> },
    PendingExistingVerified { journal_owner: &'static str, original_owner: &'static str },
    ForeignOrAmbiguous,
}

#[derive(Clone, Debug)]
struct Evidence {
    owner: OwnerObservation,
    installed: InstalledEvidence,
    request_current_and_unique: bool,
    signed_payload_verified: bool,
    operation_authorized: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Decision {
    owner: Identity,
    verdict: Verdict,
}

// Policy proof only. Real adapters must independently establish EVERY evidence
// assertion, retain the original authenticated peer across the consent boundary,
// and provide actual one-shot consumption and signed image verification.
fn evaluate(
    op: Operation,
    evidence: &Evidence,
    executor: Option<&ExecutorObservation>,
) -> Result<Decision, Refusal> {
    let o = &evidence.owner;
    if !o.original_authenticated || !o.peer_live || o.shell != o.original_peer {
        return Err(Refusal::NoTrustedOwner);
    }
    if o.shell.session == 0 {
        return Err(Refusal::NonInteractiveSession);
    }
    if !o.ui_capabilities_verified_limited {
        return Err(Refusal::NoSafeOwnerUi);
    }

    // Inspection does not need an administrator and cannot lead to a mutation.
    if op == Operation::Inspect {
        return Ok(Decision { owner: o.shell.clone(), verdict: Verdict::ReadOnly });
    }

    // These signed/verified state variants have operation-specific meanings:
    // a fresh recovery without a published owner is ONLY permitted when the
    // trusted transaction explicitly proves a fresh state, not an unknown state.
    match (op, &evidence.installed) {
        (Operation::FreshInstall, InstalledEvidence::FreshNoOwnedState) => {}
        (Operation::Update, InstalledEvidence::ExistingVerified { owner }) => {
            if *owner != o.shell.sid {
                return Err(Refusal::WrongProductOwner);
            }
        }
        (Operation::Recover, InstalledEvidence::PendingFreshVerified { journal_owner, published_owner }) => {
            if *journal_owner != o.shell.sid { return Err(Refusal::WrongJournalOwner); }
            if published_owner.is_some_and(|owner| owner != o.shell.sid) {
                return Err(Refusal::WrongProductOwner);
            }
        }
        (Operation::Recover, InstalledEvidence::PendingExistingVerified { journal_owner, original_owner }) => {
            if *journal_owner != o.shell.sid { return Err(Refusal::WrongJournalOwner); }
            if *original_owner != o.shell.sid { return Err(Refusal::WrongProductOwner); }
        }
        _ => return Err(Refusal::StateConflict),
    }

    if !evidence.request_current_and_unique { return Err(Refusal::RequestUnverified); }
    if !evidence.signed_payload_verified { return Err(Refusal::PackageUnverified); }
    if !evidence.operation_authorized { return Err(Refusal::AuthorizationUnverified); }

    let Some(executor) = executor else {
        return Ok(Decision { owner: o.shell.clone(), verdict: Verdict::NeedConsent });
    };

    if !executor.broker_image_verified || !executor.request_bound_to_original {
        return Err(Refusal::ExecutorUnverified);
    }
    if executor.actual.session != o.shell.session {
        return Err(Refusal::WrongExecutorSession);
    }
    if !executor.admin_capability_verified {
        return Err(Refusal::NotElevated);
    }

    // The executor's SID deliberately does not become Product owner.
    // Separate administrator credentials only execute the same verified request.
    Ok(Decision { owner: o.shell.clone(), verdict: Verdict::BrokerMayProceed })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn account(sid: &'static str, session: u32) -> Identity { Identity { sid, session } }
    fn owner() -> Identity { account("fixture-owner", 1) }
    fn admin() -> Identity { account("fixture-other-admin", 1) }
    fn evidence(installed: InstalledEvidence) -> Evidence {
        Evidence {
            owner: OwnerObservation {
                shell: owner(), original_peer: owner(), original_authenticated: true,
                peer_live: true, ui_capabilities_verified_limited: true,
            },
            installed, request_current_and_unique: true,
            signed_payload_verified: true, operation_authorized: true,
        }
    }
    fn broker(actual: Identity) -> ExecutorObservation {
        ExecutorObservation { actual, admin_capability_verified: true,
            broker_image_verified: true, request_bound_to_original: true }
    }
    fn allowed(op: Operation, ev: &Evidence, ex: Option<&ExecutorObservation>, verdict: Verdict) {
        let d = evaluate(op, ev, ex).unwrap();
        assert_eq!(d.owner, owner());
        assert_eq!(d.verdict, verdict);
    }
    #[test] fn inspection_never_needs_elevation_even_if_executor_is_already_elevated() {
        let mut ev = evidence(InstalledEvidence::ForeignOrAmbiguous);
        ev.signed_payload_verified = false;
        ev.operation_authorized = false;
        allowed(Operation::Inspect, &ev, None, Verdict::ReadOnly);
        allowed(Operation::Inspect, &ev, Some(&broker(admin())), Verdict::ReadOnly);
    }
    #[test] fn normal_user_requires_consent_only_for_verified_mutation() {
        let ev = evidence(InstalledEvidence::FreshNoOwnedState);
        allowed(Operation::FreshInstall, &ev, None, Verdict::NeedConsent);
        // Consent cancellation/no authenticated broker cannot progress.
        assert_ne!(evaluate(Operation::FreshInstall, &ev, None).unwrap().verdict, Verdict::BrokerMayProceed);
    }
    #[test] fn separate_admin_executor_cannot_replace_original_product_owner() {
        let ev = evidence(InstalledEvidence::FreshNoOwnedState);
        allowed(Operation::FreshInstall, &ev, Some(&broker(admin())), Verdict::BrokerMayProceed);
        let ev = evidence(InstalledEvidence::ExistingVerified { owner: admin().sid });
        assert_eq!(evaluate(Operation::Update, &ev, Some(&broker(admin()))), Err(Refusal::WrongProductOwner));
    }
    #[test] fn split_token_same_owner_and_already_elevated_executor_do_not_prompt_again() {
        let ev = evidence(InstalledEvidence::ExistingVerified { owner: owner().sid });
        allowed(Operation::Update, &ev, Some(&broker(owner())), Verdict::BrokerMayProceed);
        allowed(Operation::Update, &ev, Some(&broker(admin())), Verdict::BrokerMayProceed);
    }
    #[test] fn recovery_accepts_original_owner_even_with_different_verified_admin() {
        let ex = broker(admin());
        for installed in [
            InstalledEvidence::PendingFreshVerified { journal_owner: owner().sid, published_owner: None },
            InstalledEvidence::PendingFreshVerified { journal_owner: owner().sid, published_owner: Some(owner().sid) },
            InstalledEvidence::PendingExistingVerified { journal_owner: owner().sid, original_owner: owner().sid },
        ] { allowed(Operation::Recover, &evidence(installed), Some(&ex), Verdict::BrokerMayProceed); }
    }
    #[test] fn cold_recovery_same_durable_owner_new_interactive_session_is_valid() {
        let mut ev = evidence(InstalledEvidence::PendingExistingVerified { journal_owner: owner().sid, original_owner: owner().sid });
        ev.owner.shell.session = 3; ev.owner.original_peer.session = 3;
        let ex = broker(account("fixture-other-admin", 3));
        let d = evaluate(Operation::Recover, &ev, Some(&ex)).unwrap();
        assert_eq!(d.owner, account("fixture-owner", 3));
        assert_eq!(d.verdict, Verdict::BrokerMayProceed);
        let stale = broker(admin());
        assert_eq!(evaluate(Operation::Recover, &ev, Some(&stale)), Err(Refusal::WrongExecutorSession));
    }
    #[test] fn recovery_rejects_conflicting_owner_or_journal_even_if_admin_executor_owns_them() {
        let ex = broker(admin());
        let ev = evidence(InstalledEvidence::PendingExistingVerified { journal_owner: admin().sid, original_owner: admin().sid });
        assert_eq!(evaluate(Operation::Recover, &ev, Some(&ex)), Err(Refusal::WrongJournalOwner));
        let ev = evidence(InstalledEvidence::PendingFreshVerified { journal_owner: owner().sid, published_owner: Some(admin().sid) });
        assert_eq!(evaluate(Operation::Recover, &ev, Some(&ex)), Err(Refusal::WrongProductOwner));
        let ev = evidence(InstalledEvidence::PendingExistingVerified { journal_owner: owner().sid, original_owner: admin().sid });
        assert_eq!(evaluate(Operation::Recover, &ev, Some(&ex)), Err(Refusal::WrongProductOwner));
    }
    #[test] fn session_zero_mismatched_peer_or_dead_original_never_authorizes() {
        let mut ev = evidence(InstalledEvidence::FreshNoOwnedState);
        ev.owner.shell.session = 0; ev.owner.original_peer.session = 0;
        assert_eq!(evaluate(Operation::FreshInstall, &ev, Some(&broker(admin()))), Err(Refusal::NonInteractiveSession));
        let mut ev = evidence(InstalledEvidence::FreshNoOwnedState); ev.owner.original_peer = admin();
        assert_eq!(evaluate(Operation::FreshInstall, &ev, Some(&broker(admin()))), Err(Refusal::NoTrustedOwner));
        let mut ev = evidence(InstalledEvidence::FreshNoOwnedState); ev.owner.peer_live = false;
        assert_eq!(evaluate(Operation::FreshInstall, &ev, Some(&broker(admin()))), Err(Refusal::NoTrustedOwner));
        let mut ev = evidence(InstalledEvidence::FreshNoOwnedState); ev.owner.original_authenticated = false;
        assert_eq!(evaluate(Operation::FreshInstall, &ev, Some(&broker(admin()))), Err(Refusal::NoTrustedOwner));
    }
    #[test] fn unknown_or_full_admin_owner_ui_does_not_become_acceptable_due_to_executor() {
        let mut ev = evidence(InstalledEvidence::FreshNoOwnedState); ev.owner.ui_capabilities_verified_limited = false;
        assert_eq!(evaluate(Operation::FreshInstall, &ev, Some(&broker(admin()))), Err(Refusal::NoSafeOwnerUi));
        assert_eq!(evaluate(Operation::Inspect, &ev, None), Err(Refusal::NoSafeOwnerUi));
    }
    #[test] fn broker_must_be_verified_bound_elevated_and_same_interactive_session() {
        let ev = evidence(InstalledEvidence::FreshNoOwnedState);
        let mut ex = broker(admin()); ex.broker_image_verified = false;
        assert_eq!(evaluate(Operation::FreshInstall, &ev, Some(&ex)), Err(Refusal::ExecutorUnverified));
        let mut ex = broker(admin()); ex.request_bound_to_original = false;
        assert_eq!(evaluate(Operation::FreshInstall, &ev, Some(&ex)), Err(Refusal::ExecutorUnverified));
        let ex = broker(account("fixture-admin", 2));
        assert_eq!(evaluate(Operation::FreshInstall, &ev, Some(&ex)), Err(Refusal::WrongExecutorSession));
        let mut ex = broker(admin()); ex.admin_capability_verified = false;
        assert_eq!(evaluate(Operation::FreshInstall, &ev, Some(&ex)), Err(Refusal::NotElevated));
    }
    #[test] fn request_replay_unsigned_package_or_unverified_entitlement_cannot_pass() {
        let mut ev = evidence(InstalledEvidence::FreshNoOwnedState);
        ev.request_current_and_unique = false;
        assert_eq!(evaluate(Operation::FreshInstall, &ev, Some(&broker(admin()))), Err(Refusal::RequestUnverified));
        let mut ev = evidence(InstalledEvidence::FreshNoOwnedState);
        ev.signed_payload_verified = false;
        assert_eq!(evaluate(Operation::FreshInstall, &ev, Some(&broker(admin()))), Err(Refusal::PackageUnverified));
        let mut ev = evidence(InstalledEvidence::FreshNoOwnedState);
        ev.operation_authorized = false;
        assert_eq!(evaluate(Operation::FreshInstall, &ev, Some(&broker(admin()))), Err(Refusal::AuthorizationUnverified));
    }
    #[test] fn foreign_and_ambiguous_installations_cannot_be_reclassified_as_fresh() {
        let ev = evidence(InstalledEvidence::ForeignOrAmbiguous);
        for op in [Operation::FreshInstall, Operation::Update, Operation::Recover] {
            assert_eq!(evaluate(op, &ev, Some(&broker(admin()))), Err(Refusal::StateConflict));
        }
        let ev = evidence(InstalledEvidence::ExistingVerified { owner: owner().sid });
        assert_eq!(evaluate(Operation::FreshInstall, &ev, Some(&broker(admin()))), Err(Refusal::StateConflict));
    }
}
