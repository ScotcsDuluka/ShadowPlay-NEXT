//! Dynamic commands reuse only RC100's protected registration and UI helpers.
//! The window cannot pass a URL, channel, version, path or authorization.
use super::*;
use crate::{
    dynamic_handoff::{self, Context},
    package_flow, protected_stage, startup_elevation,
};
#[path="dynamic_service/bridge.rs"] mod bridge;
use next_rust_setup::{
    dynamic_catalog::drive_id,
    global_v2::{self, Snapshot},
    dynamic_plan::{Binding, Channel, Grant, Intent, Role, Version, SetupRoute,setup_route},
    dynamic_service,
    identity_transaction::{dynamic::Selection,recovery::{self,Registration,Outcome}},
};
use serde_json::{json, Value};
use std::{cell::RefCell, sync::Mutex};
pub struct Session {
    ctx: Context,
    grant: Option<Grant>,
    route: SetupRoute,
    pub installed:bool,
    pub has_build:bool,
    pub repair:bool,
    pub orphan:bool,
    preview: Mutex<Option<(Snapshot, Vec<Role>, bool)>>,
    replacement: Option<recovery::PendingCommittedProof>,
}
fn now() -> R<u64> {
    Ok(SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs())
}
fn requires_quiescence(roles: &[Role]) -> bool {
    // Runtime-only replacement must also wait for the verified idle barrier.
    !roles.is_empty()
}
fn current_result(channel: &str, version: &str, activation: impl FnOnce() -> R<()>) -> R<Value> {
    activation()?;
    Ok(json!({"kind":"install-result", "ok":true, "current":true,
        "message":format!("{channel} {version} is already current. Files, startup task and service verified.")}))
}

// Both normal install and a cold launch use the same durable image/registration owner.
struct RegistrationBridge {orphan:bool,quiesce:bool,previous:Option<String>,guard:Option<dynamic_service::Guard>,lease:Option<dynamic_service::Lease>}
impl RegistrationBridge {fn new(quiesce:bool,previous:Option<String>)->Self{Self{orphan:false,quiesce,previous,guard:None,lease:None}}}
fn registration_part(s:&Value)->R<&Value>{if s.as_object().is_none_or(|o|o.len()!=3)||s["schema"]!="next-registration-v1"||!s["registration"].is_object()||!(s["prior_version"].is_null()||s["prior_version"].is_string()){return Err(err("Invalid durable registration envelope"))}Ok(&s["registration"])}
impl Registration for RegistrationBridge {
 fn snapshot(&mut self,root:&Path,fresh:bool)->R<Value>{if fresh!=self.previous.is_none(){return Err(err("Registration predecessor mismatch"))}Ok(json!({"schema":"next-registration-v1","prior_version":self.previous,"registration":bridge::snapshot(root,self.quiesce,fresh,self.orphan)?}))}
 fn begin(&mut self,root:&Path,snapshot:&Value)->R<()>{self.guard=Some(bridge::begin(root,registration_part(snapshot)?)?);Ok(())}
 fn check(&mut self,root:&Path,snapshot:&Value)->R<()>{bridge::check(self.guard.as_ref().ok_or("Missing quiescence guard")?,root,registration_part(snapshot)?)}
 fn reacquire(&mut self,root:&Path,tx:&Path,snapshot:&Value,committed:bool,moves_pending:bool)->R<()>{self.lease=Some(bridge::reacquire(root,tx,registration_part(snapshot)?,committed,moves_pending)?);Ok(())}
 fn rollback(&mut self,root:&Path,snapshot:&Value)->R<()>{bridge::rollback(root,registration_part(snapshot)?)}
 fn activate(&mut self,root:&Path,tx:&Path,snapshot:&Value,version:&str)->R<()>{
  bridge::activate(root,tx,registration_part(snapshot)?)?;
  let old=if registration_part(snapshot)?["schema"]==2 {
      next_rust_setup::maintenance::orphan_display_version(root,version)?
  }else{snapshot["prior_version"].as_str().map(str::to_owned)};
  next_rust_setup::maintenance::activate_transition(root,version,old.as_deref(),snapshot["prior_version"].is_string())?;
  bridge::ready(root)
 }
 fn replacement_snapshot(&mut self,root:&Path,proof:&recovery::PendingCommittedProof)->R<Value>{
    if self.previous.as_deref()!=Some(proof.global_version.as_str()){return Err(err("Replacement predecessor version differs"))}
    Ok(json!({"schema":"next-pending-registration-v1","prior_version":self.previous,"registration":bridge::capture_pending(root,proof)?}))
 }
 fn replacement_begin(&mut self,root:&Path,s:&Value,a:&recovery::ReplacementAuthorization<'_,'_>)->R<()>{
    self.guard=Some(bridge::begin_pending(root,replacement_part(s)?,a)?);Ok(())
 }
 fn replacement_check(&mut self,root:&Path,s:&Value,a:&recovery::ReplacementAuthorization<'_,'_>)->R<()>{
    bridge::check_pending(root,replacement_part(s)?,a)?;
    self.guard.as_ref().ok_or("Missing pending retirement guard")?.check()
 }
 fn replacement_reacquire(&mut self,root:&Path,_tx:&Path,s:&Value,committed:bool,moving:bool,a:&recovery::ReplacementAuthorization<'_,'_>)->R<()>{
    self.lease=Some(dynamic_service::recovery_lease(root)?);
    if !committed&&moving{bridge::check_pending(root,replacement_part(s)?,a)?;}
    Ok(())
 }
 fn replacement_rollback(&mut self,root:&Path,s:&Value,a:&recovery::ReplacementAuthorization<'_,'_>)->R<()>{
    bridge::rollback_pending(root,replacement_part(s)?,a)
 }
 fn replacement_activate(&mut self,root:&Path,_tx:&Path,s:&Value,version:&str,a:&recovery::ReplacementAuthorization<'_,'_>)->R<()>{
    bridge::activate_pending(root,replacement_part(s)?,a)?;
    next_rust_setup::maintenance::activate_transition(root,version,s["prior_version"].as_str(),true)?;
    bridge::ready(root)
 }
}
/// Called only after obtaining the interactive Setup guard, before route detection.
fn replacement_part(s:&Value)->R<&Value>{
 if s.as_object().is_none_or(|o|o.len()!=3)||s["schema"]!="next-pending-registration-v1"||!s["registration"].is_object()||!s["prior_version"].is_string(){return Err(err("Invalid pending registration envelope"))}
 Ok(&s["registration"])
}
fn replacement_proof(root:&Path)->R<Option<recovery::PendingCommittedProof>>{
 if option_env!("NEXT_SETUP_ENABLE_SUPERSESSION")!=Some("1") || !startup_elevation::admin_only_compatibility_compiled(){return Ok(None)}
 let (id,full)=startup_elevation::desktop_owner_mode()?;
 if !full{return Ok(None)}
 recovery::inspect_fresh_committed_for_replacement(root,&id.sid)
}
pub fn recover_product()->R<Outcome>{
 let root=root()?;
 // A completely authenticated fresh Global image without the new worker
 // bootstrap cannot activate on a verified full-admin desktop. Offer the
 // explicit advanced repair before repeating that known failing activation.
 let probe=replacement_proof(&root);
 if let Ok(Some(proof))=&probe {
    if !proof.signed_executables.iter().any(|(p,_)|p.eq_ignore_ascii_case("NEXT Container/NEXT Container User Bootstrap.exe")) {
        return Ok(Outcome::ReplacementRequired);
    }
 }
 match recovery::before_route(&root,&mut RegistrationBridge::new(true,None)){
    Ok(Outcome::RolledBack) if replacement_proof(&root)?.is_some()=>Ok(Outcome::ReplacementRequired),
    Ok(outcome)=>Ok(outcome),
    Err(cause)=>match replacement_proof(&root){
        Ok(Some(_))=>Ok(Outcome::ReplacementRequired),
        Ok(None)=>Err(err(&format!("{cause}; Advanced Mode unavailable for this installation state"))),
        Err(proof_error)=>Err(err(&format!("{cause}; Advanced Mode safety check: {proof_error}")))
    }
 }
}

impl Session {
    pub fn new(ctx: Context, repair:bool) -> R<Self> {
        let id = startup_elevation::desktop_identity()?;
        let grant = if let Some(g) = &ctx.grant {
            // Entitlement/account checks stay in Account. Use the verified Windows
            // desktop here; no account identifier or credentials cross the pipe.
            Some(Grant {
                intent: Intent {
                    channel: Channel::parse(&g.channel)?,
                    version: Version::parse(&g.version)?,
                    catalog_sha256: g.catalog_sha256.clone(),
                },
                setup_sha256: g.setup_sha256.clone(),
                expires: g.expires_at,
                binding: Binding {
                    account: id.sid,
                    session: id.session,
                },
            })
        } else {
            None
        };
        let installed=next_rust_setup::identity_transaction::dynamic::verified_target(&root()?)?;
        if let Some(g)=&ctx.grant { g.check_operation(installed.as_ref())?; }
        let launcher=installed.is_some();
        let build=installed.is_some_and(|(c,_)|c!="GLOBAL");
        let replacement=if repair{
            if grant.is_some()||build||!launcher{return Err(err("Complete the verified Global repair before choosing a Build"))}
            Some(replacement_proof(&root()?)?.ok_or("Pending repair proof changed")?)
        }else{None};
        let route=if replacement.is_some(){SetupRoute::LauncherOnly}else{setup_route(launcher,build,grant.is_some())?};
        let orphan=!launcher && bridge::orphan_present(&root()?)?;
        let route=if ctx.grant.as_ref().and_then(|g|g.marker.as_ref()).is_some_and(|m|m.action==dynamic_handoff::Requested::Uninstall){
            if repair{return Err(err("Resolve pending repair before uninstall"))}
            SetupRoute::Uninstall
        }else{route};
        Ok(Self {
            installed:launcher,has_build:build,repair,orphan,
            route,
            ctx,
            grant,
            preview: Mutex::new(None),
            replacement,
        })
    }
    pub fn uninstall_mode(&self)->bool{self.route==SetupRoute::Uninstall}
    pub fn open_uninstall(&self)->R<()>{self.current()?;
        if !self.installed||self.repair||(self.grant.is_some()&&!self.uninstall_mode()){return Err(err("Uninstall not selected"))}
        if let Some(g)=&self.ctx.grant{
            if g.channel!="GLOBAL" && next_rust_setup::identity_transaction::dynamic::verified_target(&root()?)?!=Some((g.channel.clone(),g.version.clone())){
                return Err(err("Requested Build is not installed"))
            }
            self.current()?;
        }
        next_rust_setup::identity_transaction::dynamic::open_verified_uninstaller(&root()?) }
    pub fn standalone(&self)->bool{self.grant.is_none()&&!self.repair&&!self.orphan}
    fn current(&self) -> R<()> {
        if let Some(g) = &self.grant {
            if now()? >= g.expires {
                return Err(err(
                    "Authorization expired. Select the Build again in Launcher.",
                ));
            }
        }
        if !windows_preflight::is_elevated()? || std::env::var_os("SHADOWPLAY_NEXT_DATA").is_some()
        {
            return Err(err("Protected Product installation only"));
        }
        Ok(())
    }
    fn resolve(&self) -> R<(Selection,Snapshot)> {
        self.current()?;
        if self.uninstall_mode(){return Err(err("Use the verified maintenance component."))}
        let (catalog,snapshot)=global_v2::resolve(
            &self.ctx.setup_sha256, self.ctx.setup_size, self.grant.as_ref(), now()?,
            |id| { self.current()?; package_flow::fetch_catalog(id) },
            || { self.current()?; package_flow::fetch_feed() },
        )?;
        let s=catalog.select_bound(&root()?, self.grant.as_ref(), now()?,
            self.ctx.grant.as_ref().and_then(|g|g.build_sign.as_ref()))?;
        self.current()?;
        if let Some(proof)=&self.replacement {
            if replacement_proof(&root()?)?.as_ref()!=Some(proof) || s.channel()!="GLOBAL" ||
                !s.roles().contains(&Role::Launcher) || s.roles().contains(&Role::Build) {
                return Err(err("Replacement must be a newer verified Global Launcher package for the exact pending owner"));
            }
        }
        Ok((s,snapshot))
    }
    pub fn status(&self) -> R<Value> {
        let mut preview = self
            .preview
            .lock()
            .map_err(|_| err("Session interrupted"))?;
        *preview = None;
        let (s,snapshot) = self.resolve()?;
        if s.roles().is_empty() {
            if windows_preflight::query_service()?.is_some_and(|svc|svc.state==1){
                *preview=Some((snapshot,vec![],false));
                return Ok(json!({"kind":"package-status","mode":"Advanced Mode","installed":"Verified installation","channel":s.channel(),"version":s.version(),"state":"Repair","message":"Packages are current. Resume the verified stopped NEXT service and startup task without downloading files.","ready":true,"resume":true}))
            }
            return current_result(s.channel(), s.version(), || {
                let root = root()?;
                bridge::ready(&root)?;
                self.current()
            });
        }
        let roles = s
            .packages()
            .map(|p| format!("{} {}",p.role,p.version))
            .collect::<Vec<_>>()
            .join(" + ");
        let migrate=!s.fresh() && next_rust_setup::maintenance::preflight_transition(
            &root()?,s.global_version(),s.prior_global_version().as_deref(),true
        )?;
        let migration=if migrate {" Setup will retain the previous uninstaller and register the new one."}else{""};
        *preview = Some((snapshot, s.roles().to_vec(), migrate));
        let operation=if self.repair||self.orphan{"Repair"}else if s.fresh(){"Install"}else{next_rust_setup::dynamic_plan::operation(self.has_build,s.roles())};
        Ok(
            json!({"kind":"package-status","mode":"Online Setup","installed":if s.fresh(){"Not installed"}else{"Verified installation"},"channel":s.channel(),"version":s.version(),"state":operation,"message":format!("{operation} {roles}. Download size {:.1} MiB.{migration}",s.packages().map(|p|p.size_bytes).sum::<u64>() as f64/1048576.0),"ready":true}),
        )
    }
    pub fn resume_requested(&self)->bool{
        self.preview.lock().is_ok_and(|p|p.as_ref().is_some_and(|(_,roles,_)|roles.is_empty()))
    }
    pub fn install(
        &self,
        resume_confirmed:bool,
        control: &InstallControl,
        progress: impl FnMut(u64, u64),
        mut phase: impl FnMut(&str),
    ) -> R<(bool, Option<String>)> {
        let preview = self
            .preview
            .lock()
            .map_err(|_| err("Session interrupted"))?
            .take()
            .ok_or("Review the current release first")?;
        if control.cancelled(){return Err(cancelled())}
        let (s,snapshot) = self.resolve()?;
        if control.cancelled(){return Err(cancelled())}
        if preview.0 != snapshot || preview.1 != s.roles() || s.roles().is_empty()!=resume_confirmed {
            return Err(err("Release changed. Retry to review the new selection."));
        }
        let root = root()?;
        if resume_confirmed{
            if !control.seal(){return Err(cancelled())}
            phase("Checking the signed installation and resuming the idle NEXT service…");
            bridge::resume_idle(&root,||self.current())?;
            return Ok((false,None))
        }
        let parent = dynamic_handoff::local_appdata()?.join("Temp");
        let _dirs = protected_stage::lock_parent_chain(&parent)?;
        let dir = parent.join(format!("NEXT-Dynamic-{}", s.digest()));
        let _cache = if dir.try_exists()? {
            protected_stage::verify_locked_directory(&dir)?
        } else {
            protected_stage::create_directory(&dir)?
        };
        let progress = RefCell::new(progress);
        s.obtain(
            &dir,
            |p, dest, offset, total| {
                if control.cancelled() {
                    return Err(cancelled());
                }
                crate::log(&format!("Downloading {} ({} bytes)", p.role, p.size_bytes));
                package_download::download_7z_cancellable(
                    drive_id(&p.download_url)?,
                    p.size_bytes,
                    &p.sha256,
                    dest,
                    |n, _| progress.borrow_mut()(offset + n, total),
                    || control.cancelled(),
                )
            },
            |n, t| progress.borrow_mut()(n, t),
        )?;
        if control.cancelled() {
            return Err(cancelled());
        }
        let prepared = s.preflight(&dir)?;
        if control.cancelled(){return Err(cancelled())}
        // Downloads and full archive validation may span a release change.
        // Reject a changed selection before creating the transaction.
        let (latest,fence)=self.resolve()?;
        if snapshot!=fence || latest.roles()!=s.roles() || latest.channel()!=s.channel()
            || latest.version()!=s.version() || latest.fresh()!=s.fresh() {
            return Err(err("Release changed during download. Review the latest packages."))
        }
        self.current()?;
        if !control.seal() {
            return Err(cancelled());
        }
        phase("All payload files verified. Checking Windows registration and product activity.");
        let company = root.parent().ok_or("missing Product parent")?;
        no_links(company)?;
        protected_parent(company.parent().ok_or("missing Program Files")?)?;
        if !company.try_exists()? {
            fs::create_dir(company)?
        }
        no_links(company)?;
        protected_parent(company)?;
        
        let quiesce=requires_quiescence(s.roles());
        let previous=s.prior_global_version();
        let display=if self.orphan {next_rust_setup::maintenance::orphan_display_version(&root,s.global_version())?}else{previous.clone()};
        if next_rust_setup::maintenance::preflight_transition(&root,s.global_version(),display.as_deref(),!s.fresh())? != preview.2 {
            return Err(err("Maintenance changed. Review the installation again."))
        }
        // The immutable recovery journal is published before the bridge asks
        // Container User to retire or stops the service. It owns all rollback
        // and post-COMMITTED activation; do not duplicate those actions here.
        let mut registration=RegistrationBridge::new(quiesce,previous);
        registration.orphan=self.orphan;
        phase("Installing verified components and sealing the release identity.");
        let verify=|at:&Path| -> R<()> {
            self.current()?;
            bridge::verify_mode_candidate(at)?;
            let exe=at.join("NEXT Container").join("NEXT Setup Provisioner.exe");
            no_links(&exe)?;protected_parent(at)?;protected_parent(exe.parent().ok_or("missing Provisioner directory")?)?;protected_parent(&exe)?;
            let _image=dynamic_handoff::lock_image(&exe)?;
            let status=Command::new(&exe).current_dir(exe.parent().unwrap()).arg("--verify-package").creation_flags(0x08000000).status()?;
            if !status.success(){return Err(err("Package Provisioner verification failed"))}
            self.current()
        };
        if let Some(proof)=&self.replacement{
            prepared.commit_replacement_registered(&mut registration,proof,verify)?;
        }else{
            prepared.commit_registered(&mut registration,verify)?;
        }
        for p in s.packages() {
            let _ = fs::remove_file(p.path(&dir));
        }
        let warning = if s.fresh() {
            create_user_shortcuts(&root).err().map(|e| e.to_string())
        } else {
            None
        };
        Ok((false, warning))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_mutating_plan_requires_quiescence() {
        use Role::*;
        for roles in [vec![Launcher],vec![Runtime],vec![Build],vec![Launcher,Runtime],
                      vec![Runtime,Build],vec![Launcher,Runtime,Build]] {
            assert!(requires_quiescence(&roles));
        }
        assert!(!requires_quiescence(&[]));
    }
    #[test]
    fn current_requires_successful_activation() {
        for reason in [
            "missing owner",
            "disabled task",
            "service stopped",
            "SID unavailable",
            "recovery lock",
        ] {
            assert!(current_result("CBT1", "4.10.1001.2", || Err(err(reason))).is_err());
        }
        let result = current_result("CBT1", "4.10.1001.2", || Ok(())).unwrap();
        assert_eq!(result["ok"], true);
        assert_eq!(result["current"], true);
    }
}
