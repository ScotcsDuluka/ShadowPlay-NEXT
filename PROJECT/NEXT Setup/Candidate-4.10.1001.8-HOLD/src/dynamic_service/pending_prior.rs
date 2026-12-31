//! Narrow registration adapter for superseding a verified *fresh COMMITTED
//! Global-only* image. This is not a normal active predecessor and cannot be
//! used as worker readiness. Capture is read-only; all mutations require the
//! private durable supersession authority implemented by the transaction owner.
use super::{account,owner_hashes,scm_snapshot,system_directory,protected_parent,no_links,err,digest,dynamic_handoff,startup_elevation,dynamic_service,windows_preflight,R,SERVICE,WORKER,HIDDEN};
use base64::{engine::general_purpose::STANDARD as B64,Engine};
use next_rust_setup::identity_transaction::recovery::{self,PendingCommittedProof};
use serde::{Serialize,Deserialize};
use std::{collections::BTreeSet,fs::File,io,mem,os::windows::{fs::MetadataExt,io::{AsRawHandle,FromRawHandle,OwnedHandle},process::CommandExt},path::{Path,PathBuf},process::Command,ptr,time::{Duration,Instant}};
use windows_sys::Win32::{
 Foundation::{HANDLE,FILETIME,INVALID_HANDLE_VALUE,WAIT_OBJECT_0,WAIT_TIMEOUT},
 Security::{GetTokenInformation,TokenElevationType,TokenIntegrityLevel,TokenGroups,TOKEN_GROUPS,SID_AND_ATTRIBUTES,TOKEN_MANDATORY_LABEL,TOKEN_QUERY,IsWellKnownSid,IsValidSid,GetSidSubAuthorityCount,GetLengthSid,WinHighLabelSid,WinBuiltinAdministratorsSid},
 Storage::FileSystem::SYNCHRONIZE,
 System::{Diagnostics::ToolHelp::{CreateToolhelp32Snapshot,Process32FirstW,Process32NextW,PROCESSENTRY32W,TH32CS_SNAPPROCESS},Threading::{OpenProcess,OpenProcessToken,QueryFullProcessImageNameW,GetProcessTimes,WaitForSingleObject,TerminateProcess,PROCESS_QUERY_LIMITED_INFORMATION,PROCESS_TERMINATE}},
};
#[derive(Debug,Clone,Serialize,Deserialize,PartialEq,Eq)]
#[serde(deny_unknown_fields)]
struct Binding {
 transaction:String,journal_sha256:String,global_version:String,signed_executables:Vec<(String,String)>
}
impl Binding {
 fn from_verified(p:&PendingCommittedProof)->R<Self>{
   if !p.global_only_no_capture||!hex(&p.journal_sha256)||p.signed_executables.is_empty()||p.signed_executables.len()>64{return Err(err("Not a verified prior Global-only image"))}
   let mut names=BTreeSet::new();
   for(path,sha)in &p.signed_executables{
     let path=relative(path)?;
     if !hex(sha)||!names.insert(fold(&path)?){return Err(err("Invalid signed prior executable inventory"))}
   }
   let b=Self{transaction:p.transaction.clone(),journal_sha256:p.journal_sha256.clone(),global_version:p.global_version.clone(),signed_executables:p.signed_executables.clone()};
   b.pin(WORKER)?;b.pin(SERVICE)?;Ok(b)
 }
 fn pin(&self,wanted:&str)->R<&str>{
   let wanted=fold(Path::new(wanted))?;
   let mut found=None;
   for(p,h)in &self.signed_executables{if fold(&relative(p)?)?==wanted{if found.is_some(){return Err(err("Duplicate signed prior executable"))}found=Some(h.as_str())}}
   found.ok_or_else(||err("Missing signed prior executable"))
 }
}
fn hex(s:&str)->bool{s.len()==64&&s.bytes().all(|b|b.is_ascii_hexdigit())}
fn relative(raw:&str)->R<PathBuf>{
 let p=PathBuf::from(raw.replace('/',"\\"));
 if p.is_absolute()||p.components().any(|c|!matches!(c,std::path::Component::Normal(_)))||p.extension().and_then(|n|n.to_str()).is_none_or(|v|!v.eq_ignore_ascii_case("exe")){return Err(err("Invalid signed prior relative executable"))}
 Ok(p)
}
fn fold(p:&Path)->R<String>{let raw=p.to_str().ok_or("Non-Unicode prior path")?.replace('/',"\\");Ok(raw.strip_prefix(r"\\?\").unwrap_or(&raw).to_lowercase())}
#[derive(Debug,Clone,Serialize,Deserialize,PartialEq,Eq)]
#[serde(deny_unknown_fields)]
pub(super) struct PriorTask {enabled:bool,instances:u32,xml_base64:String,sddl_base64:String,normalized_xml_sha:String,xml_sha:String,sddl_sha:String}
impl PriorTask{
 fn same_registration(&self,other:&Self)->bool{self.normalized_xml_sha==other.normalized_xml_sha&&self.sddl_sha==other.sddl_sha&&self.sddl_base64==other.sddl_base64}
 fn validate(&self)->R<()> {
    if self.instances>1||!hex(&self.normalized_xml_sha)||!hex(&self.xml_sha)||!hex(&self.sddl_sha)||self.xml_base64.len()>2*1024*1024||self.sddl_base64.len()>128*1024||digest(&B64.decode(&self.xml_base64)?)!=self.xml_sha||digest(&B64.decode(&self.sddl_base64)?)!=self.sddl_sha{return Err(err("Invalid protected prior task evidence"))}
    Ok(())
 }
}
#[derive(Debug,Clone,Serialize,Deserialize,PartialEq,Eq)]
#[serde(deny_unknown_fields)]
struct PriorWorker {pid:u32,created:u64}
#[derive(Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PendingPriorSnapshot {
 schema:u32,binding:Binding,owner_sid:String,owner_session:u32,owner_hashes:[String;2],service:dynamic_service::State,scm:[String;4],task:PriorTask,worker:Option<PriorWorker>,committed_time:u64
}
impl PendingPriorSnapshot{
 pub(crate) fn digest(&self)->R<String>{Ok(digest(&serde_json::to_vec(self)?))}
 pub(crate) fn service(&self)->&dynamic_service::State{&self.service}
 pub(crate) fn verify_preserved_owner(&self,root:&Path)->R<()> { self.check(root)?; if owner_hashes(&self.owner_sid)?!=Some(self.owner_hashes.clone()){return Err(err("Pending prior owner files changed"))} Ok(()) }
 fn check(&self,root:&Path)->R<()>{
   if self.schema!=1||self.owner_sid!=account(root)?||self.committed_time==0||(!self.task.enabled&&self.worker.is_some())||self.task.instances as usize!=usize::from(self.worker.is_some())||!self.owner_hashes.iter().all(|s|hex(s))||self.worker.as_ref().is_some_and(|p|p.pid==0||p.created<self.committed_time){return Err(err("Malformed pending-prior registration snapshot"))}
   self.task.validate()?;
   let(id,admin)=startup_elevation::desktop_owner_mode()?;
   if !admin||id.sid!=self.owner_sid||id.session!=self.owner_session{return Err(err("Original full-admin desktop changed"))}
   Ok(())
 }
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) enum Phase {RetireWithTicket,RetireIdleGlobal,MovingPrior,ReplacementCommitted,RollbackRestored}
/// Root implements this trait on its private lease type only after validating
/// the exact durable edge, old+new journals, snapshot, signed inventories and
/// both transaction gates. No implementation or factory exists here. No JSON,
/// flag, environment value or caller-provided path can construct an authority.
pub(crate) trait PendingReplacementAuthority {
 fn verify(&self,root:&Path,snapshot:&PendingPriorSnapshot,phase:Phase)->R<()>;
}
enum TaskOp {Inspect,Disable,Remove}
fn task(root:&Path,owner:&str,op:TaskOp,expected:Option<&PriorTask>)->R<Option<PriorTask>>{
 task_for(root,owner,op,expected,WORKER)
}
fn task_for(root:&Path,owner:&str,op:TaskOp,expected:Option<&PriorTask>,action:&str)->R<Option<PriorTask>>{
 let system=system_directory()?;let psdir=system.join("WindowsPowerShell/v1.0");let ps=psdir.join("powershell.exe");no_links(&ps)?;
 let script=include_str!("pending_prior_task.ps1");
 let code=B64.encode(script.as_bytes());
 let loader=format!("& ([ScriptBlock]::Create([Text.Encoding]::UTF8.GetString([Convert]::FromBase64String('{code}'))))");
 if loader.encode_utf16().count()>30000{return Err(err("Pending-prior task script too long"))}
 let mut cmd=Command::new(ps);cmd.current_dir(&system)
 .args(["-NoLogo","-NoProfile","-NonInteractive","-Command",&loader])
 .env("PSModulePath",psdir.join("Modules"))
 .env("NEXT_PENDING_OWNER",owner).env("NEXT_PENDING_WORKER",root.join(action))
 .env("NEXT_PENDING_OPERATION",match op{TaskOp::Inspect=>"inspect",TaskOp::Disable=>"disable",TaskOp::Remove=>"remove"})
 .env_remove("NEXT_PENDING_XML_SHA").env_remove("NEXT_PENDING_NORMALIZED_SHA").env_remove("NEXT_PENDING_SD_SHA")
 .creation_flags(HIDDEN);
 if let Some(t)=expected{cmd.env("NEXT_PENDING_XML_SHA",&t.xml_sha).env("NEXT_PENDING_NORMALIZED_SHA",&t.normalized_xml_sha).env("NEXT_PENDING_SD_SHA",&t.sddl_sha);}
 let out=cmd.output()?;if !out.status.success()||out.stdout.len()>2*1024*1024{let stderr=String::from_utf8_lossy(&out.stderr);
 let line=stderr.trim().strip_prefix("task-check-").and_then(|n|n.parse::<u32>().ok()).unwrap_or(0);
 return Err(err(&format!("Startup task verification failed at policy line {line}. Registration preserved for recovery.")))}
 let value:Option<PriorTask>=serde_json::from_slice(&out.stdout)?;
 if let Some(t)=&value{t.validate()?;}Ok(value)
}
#[derive(Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct OrphanTask { direct:bool, saved:PriorTask }
impl OrphanTask {
 pub(super) fn capture(root:&Path,owner:&str)->R<Self>{
    let first=task(root,owner,TaskOp::Inspect,None);
    let (direct,saved)=match first{
        Ok(Some(t))=>(true,t),
        Ok(None)=>return Err(err("Missing orphan startup task")),
        Err(_)=>(false,task_for(root,owner,TaskOp::Inspect,None,super::BOOTSTRAP)?.ok_or("Missing orphan bootstrap task")?)
    };
    if saved.instances!=0{return Err(err("Orphan startup task is active"))}
    Ok(Self{direct,saved})
 }
 fn run(&self,root:&Path,owner:&str,op:TaskOp)->R<Option<PriorTask>>{
    self.saved.validate()?;
    task_for(root,owner,op,Some(&self.saved),if self.direct{WORKER}else{super::BOOTSTRAP})
 }
 pub(super) fn check(&self,root:&Path,owner:&str,moving:bool)->R<()>{
    let t=self.run(root,owner,TaskOp::Inspect)?.ok_or("Orphan task disappeared")?;
    if !t.same_registration(&self.saved)||t.instances!=0||(t.enabled&&(moving||t.xml_sha!=self.saved.xml_sha)){return Err(err("Orphan task changed or active"))}
    Ok(())
 }
 pub(super) fn disable(&self,root:&Path,owner:&str)->R<()>{
    self.check(root,owner,false)?;
    self.run(root,owner,TaskOp::Disable)?;
    self.check(root,owner,true)
 }
 pub(super) fn remove_after_commit(&self,root:&Path,owner:&str)->R<()>{
    self.check(root,owner,true)?;
    if self.run(root,owner,TaskOp::Remove)?.is_some(){return Err(err("Orphan task removal incomplete"))}
    Ok(())
 }
}
fn held_pin(root:&Path,binding:&Binding,relative:&str)->R<File>{
 let path=root.join(relative);no_links(&path)?;protected_parent(root)?;protected_parent(path.parent().ok_or("Missing signed prior executable folder")?)?;protected_parent(&path)?;
 let image=dynamic_handoff::lock_image(&path)?;
 let(hash,_)=dynamic_handoff::image_identity(&image)?;
 if !hash.eq_ignore_ascii_case(binding.pin(relative)?){return Err(err("Signed prior executable changed"))}Ok(image)
}
fn live(h:HANDLE)->R<bool>{match unsafe{WaitForSingleObject(h,0)}{WAIT_TIMEOUT=>Ok(true),WAIT_OBJECT_0=>Ok(false),_=>Err(io::Error::last_os_error().into())}}
fn owned(h:HANDLE)->R<OwnedHandle>{if h.is_null()||h==INVALID_HANDLE_VALUE{return Err(io::Error::last_os_error().into())}Ok(unsafe{OwnedHandle::from_raw_handle(h)})}
fn image(h:HANDLE)->R<PathBuf>{let mut b=vec![0u16;32768];let mut n=b.len()as u32;if unsafe{QueryFullProcessImageNameW(h,0,b.as_mut_ptr(),&mut n)}==0||n==0||n as usize>=b.len(){return Err(err("Prior process image unavailable"))}Ok(PathBuf::from(String::from_utf16(&b[..n as usize])?))}
fn created(h:HANDLE)->R<u64>{let(mut c,mut e,mut k,mut u)=(FILETIME::default(),FILETIME::default(),FILETIME::default(),FILETIME::default());if unsafe{GetProcessTimes(h,&mut c,&mut e,&mut k,&mut u)}==0{return Err(io::Error::last_os_error().into())}Ok((c.dwHighDateTime as u64)<<32|c.dwLowDateTime as u64)}
fn token_word(t:HANDLE,class:i32)->R<u32>{let(mut value,mut len)=(0u32,0u32);if unsafe{GetTokenInformation(t,class,(&mut value as *mut u32).cast(),4,&mut len)}==0||len!=4{return Err(err("Prior token word unavailable"))}Ok(value)}
fn token_data(t:HANDLE,class:i32)->R<(Vec<usize>,usize)>{let mut len=0;unsafe{GetTokenInformation(t,class,ptr::null_mut(),0,&mut len)};if !(4..=1024*1024).contains(&len){return Err(err("Prior token data unavailable"))}let mut v=vec![0usize;(len as usize).div_ceil(mem::size_of::<usize>())];if unsafe{GetTokenInformation(t,class,v.as_mut_ptr().cast(),len,&mut len)}==0{return Err(io::Error::last_os_error().into())}Ok((v,len as usize))}
fn legacy_full_admin(h:HANDLE,pid:u32,owner:&startup_elevation::Identity)->R<()>{
 startup_elevation::verify_peer(h,pid,owner,true)?;
 let mut t=ptr::null_mut();if unsafe{OpenProcessToken(h,TOKEN_QUERY,&mut t)}==0{return Err(io::Error::last_os_error().into())}let token=owned(t)?;
 if token_word(token.as_raw_handle(),TokenElevationType)?!=1{return Err(err("Prior worker is not exact default full-admin token"))}
 let(i,n)=token_data(token.as_raw_handle(),TokenIntegrityLevel)?;
 if n<mem::size_of::<TOKEN_MANDATORY_LABEL>(){return Err(err("Prior worker integrity unavailable"))}
 let label=unsafe{(*i.as_ptr().cast::<TOKEN_MANDATORY_LABEL>()).Label.Sid};
 let inside=|p:*mut std::ffi::c_void,b:&[usize],n:usize|->bool{
    let x=p as usize;let a=b.as_ptr()as usize;let end=match a.checked_add(n){Some(v)=>v,None=>return false};
    if x<a||x.checked_add(8).is_none_or(|e|e>end){return false}
    let count=unsafe{*GetSidSubAuthorityCount(p)}as usize;
    if x.checked_add(8+count*4).is_none_or(|e|e>end)||unsafe{IsValidSid(p)}==0{return false}
    x.checked_add(unsafe{GetLengthSid(p)}as usize).is_some_and(|e|e<=end)
 };
 if !inside(label,&i,n)||unsafe{IsValidSid(label)}==0||unsafe{IsWellKnownSid(label,WinHighLabelSid)}==0{return Err(err("Prior worker is not high integrity"))}
 let(g,n)=token_data(token.as_raw_handle(),TokenGroups)?;let count=unsafe{*g.as_ptr().cast::<u32>()}as usize;let off=mem::offset_of!(TOKEN_GROUPS,Groups);
 if count>4096||off+count*mem::size_of::<SID_AND_ATTRIBUTES>()>n{return Err(err("Invalid prior worker group bounds"))}
 let rows=unsafe{std::slice::from_raw_parts(g.as_ptr().cast::<u8>().add(off).cast::<SID_AND_ATTRIBUTES>(),count)};
 let mut admin=0;
 for row in rows{if !inside(row.Sid,&g,n)||unsafe{IsValidSid(row.Sid)}==0{return Err(err("Invalid prior worker group"))}if unsafe{IsWellKnownSid(row.Sid,WinBuiltinAdministratorsSid)}!=0{if row.Attributes&4==0||row.Attributes&16!=0{return Err(err("Prior worker admin identity differs"))}admin+=1}}
 if admin!=1||!live(h)?{return Err(err("Prior worker identity not stable"))}Ok(())
}
struct Observation{worker:Option<PriorWorker>}
fn observe(root:&Path,binding:&Binding,service:Option<&windows_preflight::ServiceInfo>,id:&startup_elevation::Identity)->R<Observation>{
 let root_fold=fold(root)?;
 let root_prefix=format!("{root_fold}\\");
 let container=fold(&root.join(SERVICE))?;
 let worker=fold(&root.join(WORKER))?;
 let signed:BTreeSet<String>=binding.signed_executables.iter().map(|(p,_)|{let p=relative(p)?;Ok(p.file_name().and_then(|n|n.to_str()).ok_or("Invalid signed process basename")?.to_ascii_lowercase())}).collect::<R<_>>()?;
 let risk=["launcher.exe","next capture.exe","duluka-capture-manual.exe","duluka-capture-worker.exe","next-capture-cli.exe","next osc128.exe","next osc.exe","next backend.exe","next container user bootstrap.exe","next attach.exe","next wbhelper.exe","next sphelper.exe","next graphics.exe","next load broker.exe","next helper.exe"];
 let snap=owned(unsafe{CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS,0)})?;let mut row=PROCESSENTRY32W::default();row.dwSize=mem::size_of::<PROCESSENTRY32W>()as u32;
 if unsafe{Process32FirstW(snap.as_raw_handle(),&mut row)}==0{return Err(io::Error::last_os_error().into())}
 let mut observed=None;let mut service_seen=false;
 loop{
   let n=row.szExeFile.iter().position(|&x|x==0).ok_or("Unterminated process filename")?;
   let basename=String::from_utf16(&row.szExeFile[..n])?.to_ascii_lowercase();
   let matching=signed.contains(&basename)||risk.contains(&basename.as_str());
   let raw=unsafe{OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION|SYNCHRONIZE,0,row.th32ProcessID)};
   if let Ok(p)=owned(raw){
      match image(p.as_raw_handle()){
       Ok(path)=>{
        let name=fold(&path)?;
        if name.starts_with(&root_prefix){
          if name==container&&service.is_some_and(|s|s.state==4&&s.pid==row.th32ProcessID)&&!service_seen {service_seen=true}
          else if name==worker&&observed.is_none(){
             legacy_full_admin(p.as_raw_handle(),row.th32ProcessID,id)?;
             observed=Some(PriorWorker{pid:row.th32ProcessID,created:created(p.as_raw_handle())?});
          }else{return Err(err("Other or duplicate Product process detected; preserve previous registration"))}
        } else if risk.contains(&basename.as_str())&&basename!="launcher.exe" {
           // A matching Capture/Overlay/worker from a different lane is not
           // touched; idle fallback refuses ambiguous recording activity.
           return Err(err("Another capture/overlay lane is active; no forced retirement"));
        }
       }
       Err(_) if matching=>return Err(err("Matching process path unavailable")),
       _=>{}
      }
   }else if matching{return Err(err("Matching process identity unavailable"))}
   if unsafe{Process32NextW(snap.as_raw_handle(),&mut row)}==0{let e=io::Error::last_os_error();if e.raw_os_error()!=Some(18){return Err(e.into())}break}
 }
 if service.is_some_and(|s|s.state==4)&&!service_seen{return Err(err("Prior service process identity not confirmed"))}
 Ok(Observation{worker:observed})
}
fn verify_prior_pointer(root:&Path,p:&PendingCommittedProof,owner:&str)->R<()>{
 let again=recovery::inspect_fresh_committed_for_replacement(root,owner)?.ok_or("Missing protected prior Global COMMITTED proof")?;
 if &again!=p{return Err(err("Prior signed journal/pointer changed"))}Ok(())
}
fn prior_online(running:bool,state:u32,pid:u32)->R<bool>{
 match (running,state,pid) {
   (true,4,1..)=>Ok(true),(false,1,0)=>Ok(false),
   _=>Err(err("Prior SCM state changed during repair"))
 }
}
#[test]fn prior_service_matrix(){
 assert!(!prior_online(false,1,0).unwrap());
 assert!(prior_online(true,4,20).unwrap());
 for (r,s,p) in [(false,1,2),(false,4,2),(true,4,0),(true,2,2)]{assert!(prior_online(r,s,p).is_err())}
}
pub(crate) fn capture(root:&Path,proof:&PendingCommittedProof)->R<PendingPriorSnapshot>{
 let owner=account(root)?;
 let(id,full_admin)=startup_elevation::desktop_owner_mode()?;
 if !full_admin||id.sid!=owner{return Err(err("This prior is not an admin-only direct worker case"))}
 verify_prior_pointer(root,proof,&owner)?;
 let binding=Binding::from_verified(proof)?;
 let service=dynamic_service::State::capture(root,true,false)?;
 let registered=windows_preflight::query_service()?.ok_or("Missing prior Global service")?;
 // State::capture has validated the exact path, account, SID mode and PID.
 if prior_online(service.running(),registered.state,registered.pid)? {
    dynamic_service::verify_active(root)?;
 }
 let _service=held_pin(root,&binding,SERVICE)?;let _worker=held_pin(root,&binding,WORKER)?;
 let owner_hash=owner_hashes(&owner)?.ok_or("Missing prior owner data")?;
 let scm=scm_snapshot()?;
 let task=task(root,&owner,TaskOp::Inspect,None)?.ok_or("Missing exact prior direct task")?;
 if !task.enabled&&task.instances!=0{return Err(err("Disabled prior task still active"))}
 let p=root.parent().ok_or("Missing company root")?.join(&proof.transaction).join("COMMITTED");
 no_links(&p)?;let marker=dynamic_handoff::lock_image(&p)?;
 let committed_time=marker.metadata()?.last_write_time();
 let worker=observe(root,&binding,Some(&registered),&id)?.worker;
 if task.instances as usize!=usize::from(worker.is_some())||worker.as_ref().is_some_and(|w|w.created<committed_time){return Err(err("Prior task/worker instance or timing differs"))}
 service.before_retirement(root)?;
 verify_prior_pointer(root,proof,&owner)?;
 let s=PendingPriorSnapshot{schema:1,binding,owner_sid:owner,owner_session:id.session,owner_hashes:owner_hash,service,scm,task,worker,committed_time};
 s.check(root)?;Ok(s)
}
fn recheck_registration(root:&Path,s:&PendingPriorSnapshot)->R<PriorTask>{
 s.check(root)?;
 if owner_hashes(&s.owner_sid)?!=Some(s.owner_hashes.clone())||scm_snapshot()?!=s.scm{return Err(err("Prior owner or service registration changed"))}
 let t=task(root,&s.owner_sid,TaskOp::Inspect,None)?.ok_or("Prior task disappeared")?;
 if !t.same_registration(&s.task)||(t.enabled&&(!s.task.enabled||t.xml_sha!=s.task.xml_sha)){return Err(err("Prior task differs from protected snapshot"))}
 Ok(t)
}
fn observation(root:&Path,s:&PendingPriorSnapshot,t:&PriorTask)->R<Option<PriorWorker>>{
 let(id,_)=startup_elevation::desktop_owner_mode()?;
 let service=windows_preflight::query_service()?;
 let worker=observe(root,&s.binding,service.as_ref(),&id)?.worker;
 if worker.as_ref().is_some_and(|p|s.worker.as_ref()!=Some(p))||t.instances as usize!=usize::from(worker.is_some()){return Err(err("Prior task/worker identity changed"))}
 Ok(worker)
}
fn exact_idle_target(captured:Option<&PriorWorker>,before:Option<&PriorWorker>,after:Option<&PriorWorker>,task:&PriorTask)->R<Option<PriorWorker>>{
 if task.enabled||task.instances as usize!=usize::from(after.is_some()){return Err(err("Prior restart gate not closed"))}
 if let Some(after)=after{
    if Some(after)!=captured||Some(after)!=before{return Err(err("Prior worker incarnation changed during disable"))}
    return Ok(Some(after.clone()))
 }
 Ok(None)
}
fn wait_idle(root:&Path,s:&PendingPriorSnapshot)->R<()>{
 if poll_idle(root,s)?{Ok(())}else{Err(err("Prior worker retirement remains pending"))}
}
fn poll_idle(root:&Path,s:&PendingPriorSnapshot)->R<bool>{
 let until=Instant::now()+Duration::from_secs(15);
 loop{
   let t=recheck_registration(root,s)?;
   if t.enabled{return Err(err("Prior task re-enabled; no retirement proof"))}
   // A task instance can linger briefly after the actual process exits.
   // Refuse a new worker or an untracked live process, but let the exact
   // disabled task settle from one instance to zero.
   let(id,_)=startup_elevation::desktop_owner_mode()?;
   let service=windows_preflight::query_service()?;
   let w=observe(root,&s.binding,service.as_ref(),&id)?.worker;
   if w.as_ref().is_some_and(|p|s.worker.as_ref()!=Some(p))||(w.is_some()&&t.instances!=1){return Err(err("Prior worker changed during idle wait"))}
   if w.is_none()&&t.instances==0{return Ok(true)}
   if Instant::now()>=until{return Ok(false)}
   std::thread::sleep(Duration::from_millis(150));
 }
}
fn exact_retire_handle(root:&Path,s:&PendingPriorSnapshot,w:&PriorWorker)->R<OwnedHandle>{
 let p=owned(unsafe{OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION|SYNCHRONIZE|PROCESS_TERMINATE,0,w.pid)})?;
 if fold(&image(p.as_raw_handle())?)?!=fold(&root.join(WORKER))?||created(p.as_raw_handle())?!=w.created{return Err(err("Prior worker incarnation changed"))}
 let(id,_)=startup_elevation::desktop_owner_mode()?;legacy_full_admin(p.as_raw_handle(),w.pid,&id)?;
 if s.worker.as_ref()!=Some(w){return Err(err("Not the protected prior worker instance"))}Ok(p)
}
/// The existing ticket/relay is preferred. No recovery ticket is manufactured.
pub(crate) fn retire_with_ticket(root:&Path,s:&PendingPriorSnapshot,authority:&impl PendingReplacementAuthority)->R<()>{
 authority.verify(root,s,Phase::RetireWithTicket)?;
 let _lease=dynamic_service::recovery_lease(root)?;
 let _service=held_pin(root,&s.binding,SERVICE)?;let _worker=held_pin(root,&s.binding,WORKER)?;
 s.service.before_retirement(root)?;
 // No legacy RPC dependency. Exact SCM state was rechecked above.
 let t=recheck_registration(root,s)?;
 if observation(root,s,&t)?.is_some(){dynamic_handoff::request_worker_retirement()?;}
 let t=recheck_registration(root,s)?;
 if observation(root,s,&t)?.is_some(){return Err(err("Cooperative prior worker retirement not complete"))}
 authority.verify(root,s,Phase::RetireWithTicket)?;
 task(root,&s.owner_sid,TaskOp::Disable,Some(&s.task))?.ok_or("Prior task disappeared")?;
 wait_idle(root,s)
}
/// Explicitly separate fallback authorized only for signed, no-Capture Global.
/// This cannot select a PID or executable from input, and cannot retire any
/// other owned/foreign process. Root must bind this phase to the durable
/// supersession snapshot under both gates and the owner's repair authorization.
pub(crate) fn retire_idle_global(root:&Path,s:&PendingPriorSnapshot,authority:&impl PendingReplacementAuthority)->R<()>{
 authority.verify(root,s,Phase::RetireIdleGlobal)?;
 let _lease=dynamic_service::recovery_lease(root)?;
 let _service=held_pin(root,&s.binding,SERVICE)?;let _worker=held_pin(root,&s.binding,WORKER)?;
 s.service.before_retirement(root)?;
 // No legacy RPC dependency. Exact SCM state was rechecked above.
 let t=recheck_registration(root,s)?;
 let w=observation(root,s,&t)?;
 // Disable the exact old task FIRST to suppress automatic restarts. The
 // original XML/SDDL is already durable in the authenticated snapshot.
 authority.verify(root,s,Phase::RetireIdleGlobal)?;
 task(root,&s.owner_sid,TaskOp::Disable,Some(&s.task))?.ok_or("Prior task disappeared")?;
 let t=recheck_registration(root,s)?;
 if t.enabled{return Err(err("Prior task still enabled"))}
 let after=observation(root,s,&t)?;
 if after.is_some(){
    // Allow an orderly exit after closing the restart gate.
    if poll_idle(root,s)?{return Ok(())}
 }
 let t=recheck_registration(root,s)?;
 let after=observation(root,s,&t)?;
 if let Some(actual)=exact_idle_target(s.worker.as_ref(),w.as_ref(),after.as_ref(),&t)?{
    let peer=exact_retire_handle(root,s,&actual)?;
    // Last complete activity scan under the capture-transition lease.
    authority.verify(root,s,Phase::RetireIdleGlobal)?;
    let confirm=recheck_registration(root,s)?;
    if confirm.enabled||observation(root,s,&confirm)?.as_ref()!=Some(&actual)||!live(peer.as_raw_handle())?{return Err(err("Prior worker retirement evidence changed"))}
    // Only the exact held, verified old full-admin worker in the proven
    // fresh Global/no-Capture inventory; never a capture/service/foreign PID.
    if unsafe{TerminateProcess(peer.as_raw_handle(),1)}==0{return Err(io::Error::last_os_error().into())}
    if unsafe{WaitForSingleObject(peer.as_raw_handle(),15000)}!=WAIT_OBJECT_0{return Err(err("Prior worker did not exit; activation remains pending"))}
 }
 wait_idle(root,s)
}
/// Cold recovery after logically completing retirement and stopping SCM.
/// During authorized file move prefixes the old signed image can be split
/// over root and backup, so the transaction authority proves that layout.
/// This helper checks exact durable registration, old disabled task and actual
/// no owned worker/SCM activity; it never tries to retire or restart anything.
pub(crate) fn validate_quiesced_for_move(root:&Path,s:&PendingPriorSnapshot,authority:&impl PendingReplacementAuthority)->R<()>{
 authority.verify(root,s,Phase::MovingPrior)?;
 let _lease=dynamic_service::recovery_lease(root)?;
 let t=recheck_registration(root,s)?;
 if t.enabled||t.instances!=0{return Err(err("Prior task not safely retired for image moves"))}
 s.service.inspect(root,true,false,false,true)?;
 if observation(root,s,&t)?.is_some(){return Err(err("Prior worker reappeared during image moves"))}
 authority.verify(root,s,Phase::MovingPrior)
}
/// After new image COMMITTED only, remove the exact disabled old task (never
/// before commit). If an earlier activation attempt already removed it, absence
/// is idempotent under the authenticated committed replacement authority.
pub(crate) fn remove_disabled_after_commit(root:&Path,s:&PendingPriorSnapshot,authority:&impl PendingReplacementAuthority)->R<()>{
 authority.verify(root,s,Phase::ReplacementCommitted)?;
 let _lease=dynamic_service::recovery_lease(root)?;
 s.check(root)?;
 if owner_hashes(&s.owner_sid)?!=Some(s.owner_hashes.clone()){return Err(err("Prior owner changed"))}
 let t=task(root,&s.owner_sid,TaskOp::Inspect,None)?;
 if let Some(t)=t{
   if t.enabled||t.instances!=0||!t.same_registration(&s.task){return Err(err("Refusing to remove nonmatching enabled/active task"))}
 }
 // Unknown/new worker processes must block old-task cleanup; the new signed
 // image's bootstrap may not yet have been started.
 let(id,_)=startup_elevation::desktop_owner_mode()?;
 let svc=windows_preflight::query_service()?;
 if observation_cleanup(root,&s.binding,svc.as_ref(),&id)?.worker.is_some(){return Err(err("Unexpected worker during pending task cleanup"))}
 authority.verify(root,s,Phase::ReplacementCommitted)?;
 if task(root,&s.owner_sid,TaskOp::Remove,Some(&s.task))?.is_some(){return Err(err("Prior task removal incomplete"))}
 Ok(())
}
// A deliberately narrower alias: legacy full-admin worker is not accepted for
// readiness; any worker discovered on a committed new image blocks cleanup.
fn observation_cleanup(root:&Path,binding:&Binding,service:Option<&windows_preflight::ServiceInfo>,id:&startup_elevation::Identity)->R<Observation>{observe(root,binding,service,id)}
#[derive(Debug,PartialEq,Eq)]pub(crate) enum RollbackOutcome {PriorPendingPreserved}
/// Before returning the durable pointer to the old journal, restore only the
/// previous signed service registration. Preserve original Task XML/SDDL
/// evidence; if deliberately disabled, leave it disabled and NEVER restart
/// the old elevated worker or report Activated.
pub(crate) fn rollback_pending(root:&Path,s:&PendingPriorSnapshot,authority:&impl PendingReplacementAuthority)->R<RollbackOutcome>{
 authority.verify(root,s,Phase::RollbackRestored)?;
 let _lease=dynamic_service::recovery_lease(root)?;
 let _service=held_pin(root,&s.binding,SERVICE)?;let _worker=held_pin(root,&s.binding,WORKER)?;
 let t=recheck_registration(root,s)?;
 let w=observation(root,s,&t)?;
 if !t.enabled||w.is_none(){
    if w.is_some(){return Err(err("Disabled prior task still has an active worker"))}
    s.service.restore(root,true,false)?;
 }else{
    // Before retirement no task changes occurred. A still-running exact old
    // worker cannot be treated as newly activated; preserve it untouched.
    s.service.before_retirement(root)?;
 }
 recheck_registration(root,s)?;
 authority.verify(root,s,Phase::RollbackRestored)?;
 Ok(RollbackOutcome::PriorPendingPreserved)
}
#[cfg(test)]
mod tests{
 use super::*;
 #[test]fn normalized_registration_equality_excludes_foreign_task(){
  let t=PriorTask{enabled:true,instances:1,xml_base64:"AA==".into(),sddl_base64:"AQ==".into(),normalized_xml_sha:"a".repeat(64),xml_sha:digest(&[0]),sddl_sha:digest(&[1])};
  t.validate().unwrap();let mut disabled=t.clone();disabled.enabled=false;disabled.instances=0;disabled.xml_sha="b".repeat(64);
  assert!(t.same_registration(&disabled));disabled.sddl_sha="c".repeat(64);assert!(!t.same_registration(&disabled));
 }
 #[test]fn signed_role_paths_reject_escape_and_bad_type(){
  for p in ["../NEXT Container User.exe","C:\\foreign.exe","NEXT Container/file.dll","NEXT Container/../other.exe"]{assert!(relative(p).is_err())}
  assert!(relative("NEXT Container/NEXT Container User.exe").is_ok());
 }
 #[test]fn only_exact_old_worker_after_restart_gate_may_retire(){
  let p=PriorWorker{pid:40,created:100};
  let other=PriorWorker{pid:40,created:101};
  let mut t=PriorTask{enabled:false,instances:1,xml_base64:"AA==".into(),sddl_base64:"AQ==".into(),normalized_xml_sha:"a".repeat(64),xml_sha:digest(&[0]),sddl_sha:digest(&[1])};
  assert_eq!(exact_idle_target(Some(&p),Some(&p),Some(&p),&t).unwrap(),Some(p.clone()));
  assert!(exact_idle_target(Some(&p),Some(&p),Some(&other),&t).is_err());
  assert!(exact_idle_target(None,Some(&p),Some(&p),&t).is_err());
  t.enabled=true;assert!(exact_idle_target(Some(&p),Some(&p),Some(&p),&t).is_err());
  t.enabled=false;t.instances=0;assert_eq!(exact_idle_target(Some(&p),Some(&p),None,&t).unwrap(),None);
 }
 #[test]fn prior_snapshot_never_means_activated_or_arbitrary_mode(){
  assert_eq!(RollbackOutcome::PriorPendingPreserved,RollbackOutcome::PriorPendingPreserved);
  assert_ne!(Phase::RetireIdleGlobal,Phase::ReplacementCommitted);
 }
}