//! Per-desktop-user owner of Duluka Account. No browser credentials cross the local API.
use next_account::{client::{Client,ClientError,random_device_secret,Provider,ProviderCompletion,NativeRegistration},transport::{DulukaHttps,NetworkError},protect_cache,unprotect_cache};
use serde_json::{json,Value};
use std::{fs,io::{self,Read,Write},path::{Path,PathBuf},sync::{Arc,Mutex,mpsc::{self,SyncSender,Receiver,TrySendError}},thread,time::{Duration,Instant}};
#[path="account_privileged_pipe.rs"] pub(super) mod account_privileged_pipe;
#[path="account_browser_relay.rs"] mod account_browser_relay;
use account_browser_relay::{Relay,Outcome};
#[path="dynamic_plan.rs"] mod dynamic_plan;
use dynamic_plan::{Binding,Channel,Intent,Tickets,Version,Grant,SetupOperation};
#[path="setup_retirement.rs"] mod setup_retirement;
use setup_retirement::Retirement;
#[path="setup_maintenance.rs"] mod setup_maintenance;
use setup_maintenance::Maintenance;
const MAX_CACHE:usize=64*1024;
pub(super) enum BuildLeaseOutcome { Proof(Value), Unavailable, Denied }
enum Command { Begin,Cancel,Refresh,Logout,Private(Value,mpsc::Sender<Value>),BuildLease(Value,mpsc::Sender<BuildLeaseOutcome>) }
pub(super) struct AccountRuntime {
 state:Arc<Mutex<Value>>,
 tx:Option<SyncSender<Command>>,
 permit:Option<super::super::build_gate::Permit>, local_root:PathBuf, setup_tickets:Mutex<Tickets>, retire_grants:Mutex<std::collections::BTreeMap<String,Grant>>, retirement:Retirement, maintenance:Maintenance,
}
fn put(state:&Mutex<Value>,value:Value){if let Ok(mut s)=state.lock(){*s=value;}}
fn snapshot(c:&Client<DulukaHttps>,error:Option<&str>,verified:bool)->Value{
 let mut v=c.snapshot();v["enabled"]=json!(true);v["verified"]=json!(verified);v["error"]=json!(error);if error==Some("session_offline"){v["offlineAccountId"]=json!(c.cached_account_id());}v
}
fn cache_error(_:ClientError)->io::Error{io::Error::new(io::ErrorKind::InvalidData,"Account cache could not be protected")}
fn read_bounded(path:&Path)->io::Result<Vec<u8>>{
 super::super::paths::reject_link(path)?;
 let file=fs::File::open(path)?;
 if file.metadata()?.len()>MAX_CACHE as u64{return Err(io::Error::new(io::ErrorKind::InvalidData,"cache too large"))}
 let mut data=Vec::new();file.take((MAX_CACHE+1)as u64).read_to_end(&mut data)?;
 if data.len()>MAX_CACHE{return Err(io::Error::new(io::ErrorKind::InvalidData,"cache too large"))}Ok(data)
}
fn replace(from:&Path,to:&Path)->io::Result<()>{
 #[cfg(windows)]{
 use std::os::windows::ffi::OsStrExt;
 #[link(name="kernel32")]extern "system"{fn MoveFileExW(a:*const u16,b:*const u16,flags:u32)->i32;}
 let a:Vec<_>=from.as_os_str().encode_wide().chain(Some(0)).collect();
 let b:Vec<_>=to.as_os_str().encode_wide().chain(Some(0)).collect();
 if unsafe{MoveFileExW(a.as_ptr(),b.as_ptr(),0x1|0x8)}==0{return Err(io::Error::last_os_error())}Ok(())
 }
 #[cfg(not(windows))]{fs::rename(from,to)}
}
fn save(path:&Path,data:&[u8])->io::Result<()>{
 if data.len()>MAX_CACHE{return Err(io::Error::new(io::ErrorKind::InvalidData,"cache too large"))}
 let parent=path.parent().ok_or_else(||io::Error::new(io::ErrorKind::InvalidInput,"cache parent"))?;
 super::super::paths::reject_link(parent)?;
 fs::create_dir_all(parent)?;
 super::super::paths::reject_link(parent)?;
 super::super::paths::reject_link(path)?;
 // Single owner, unique temp file; never follow a preexisting reparse point.
 let temp=path.with_extension(format!("{}.tmp",random_device_secret().map_err(cache_error)?));
 super::super::paths::reject_link(&temp)?;
 let result=(||{let mut f=fs::OpenOptions::new().write(true).create_new(true).open(&temp)?;f.write_all(data)?;f.sync_all()?;drop(f);replace(&temp,path)})();
 if result.is_err(){let _=fs::remove_file(temp);}result
}
fn device_key(path:&Path)->io::Result<String>{
 match read_bounded(path){
 Ok(sealed)=>{let raw=unprotect_cache(&sealed).map_err(|_|io::Error::new(io::ErrorKind::InvalidData,"device cache invalid"))?;
 let key=String::from_utf8(raw).map_err(|_|io::Error::new(io::ErrorKind::InvalidData,"device cache invalid"))?;
 if key.len()!=43||!key.bytes().all(|b|b.is_ascii_alphanumeric()||b==b'_'||b==b'-'){return Err(io::Error::new(io::ErrorKind::InvalidData,"device cache invalid"))}Ok(key)}
 Err(e) if e.kind()==io::ErrorKind::NotFound=>{let key=random_device_secret().map_err(cache_error)?;
 let sealed=protect_cache(key.as_bytes()).map_err(|_|io::Error::new(io::ErrorKind::InvalidData,"device cache protect failed"))?;save(path,&sealed)?;Ok(key)}
 Err(e)=>Err(e)
 }
}
fn flag(v:&Value,k:&str)->bool{v.get(k).and_then(Value::as_bool)==Some(true)}
fn default_product_config(exe:&Path,program_files:&Path,local_appdata:&Path,config_root:&Path)->bool{
 let root=program_files.join("Duluka Studios\u{2122}").join("ShadowPlay NEXT");
 let expected=root.join("NEXT Container").join("NEXT Container User.exe");
 if !exe.to_string_lossy().eq_ignore_ascii_case(&expected.to_string_lossy())||
    !config_root.to_string_lossy().eq_ignore_ascii_case(&local_appdata.join("ShadowPlay NEXT").to_string_lossy()){return false}
 // Reject every existing ancestor, including directories and both product markers.
 for path in [exe,config_root,&root.join(".next-setup-owner"),&root.join(".next-image-install.json")] {
  if path.ancestors().any(|ancestor|!ancestor.as_os_str().is_empty()&&super::super::paths::reject_link(ancestor).is_err()){return false}
 }
 if read_bounded(&root.join(".next-setup-owner")).ok().as_deref()!=Some(b"Duluka Studios ShadowPlay NEXT Setup v1"){return false}
 let record_path=root.join(".next-image-install.json");
 let Ok(file)=fs::File::open(record_path)else{return false};
 let mut buf=Vec::new();if file.take(16*1024*1024+1).read_to_end(&mut buf).is_err()||buf.len()>16*1024*1024{return false}
 let Ok(record)=serde_json::from_slice::<Value>(&buf)else{return false};
 record["schema"].as_u64()==Some(1)&&record["channel"].as_str()==Some("GLOBAL")&&record["archive_sha256"].as_str().is_some_and(|h|h.len()==64&&h.bytes().all(|b|b.is_ascii_hexdigit()))&&record.pointer("/manifest/entries").and_then(Value::as_array).is_some_and(|items|items.iter().any(|e|e["path"].as_str()==Some("NEXT Container/NEXT Container User.exe")))
}
#[cfg(windows)]fn known_folder(csidl:i32)->Option<PathBuf>{
 use std::{ffi::c_void,ptr};
 #[link(name="shell32")]extern "system"{fn SHGetFolderPathW(hwnd:*mut c_void,csidl:i32,token:*mut c_void,flags:u32,path:*mut u16)->i32;}
 let mut b=[0u16;260];if unsafe{SHGetFolderPathW(ptr::null_mut(),csidl,ptr::null_mut(),0,b.as_mut_ptr())}<0{return None}
 let end=b.iter().position(|&c|c==0)?;let p=PathBuf::from(String::from_utf16(&b[..end]).ok()?);if p.is_absolute(){Some(p)}else{None}
}
fn product_default(root:&Path)->bool{
 #[cfg(windows)]{
  if std::env::var_os("SHADOWPLAY_NEXT_DATA").is_some_and(|v|!v.is_empty()){return false}
  if let (Ok(exe),Some(pf),Some(local))=(std::env::current_exe(),known_folder(0x26),known_folder(0x1c)){return default_product_config(&exe,&pf,&local,root)}
 }
 false
}
fn read_config(root:&Path,missing_default:impl FnOnce()->bool)->Value{
 match read_bounded(&root.join("NEXT Account.config.json")){
  Ok(b)=>serde_json::from_slice(&b).unwrap_or(Value::Null),
  Err(e) if e.kind()==io::ErrorKind::NotFound&&missing_default()=>json!({"Enabled":true,"CommunityEnabled":true}),
  _=>Value::Null
 }
}
fn global_maintenance_binding(installed:&Value,session:u32)->Option<Binding>{
 if session==0{return None}let channel=installed["channel"].as_str()?;let release=installed["release"].as_str()?;Version::parse(release).ok()?;
 let valid=match installed["state"].as_str(){Some("global")=>channel=="GLOBAL",Some("valid")=>matches!(channel,"CBTTEST"|"CBT1"|"STABLE"|"BETA"|"OBT"),_=>false};
 if !valid{return None}Some(Binding{account:format!("local-global:{channel}:{release}"),session})
}
#[cfg(test)]#[test]fn global_maintenance_local_session_and_existing_identity_only(){
 let x=json!({"state":"global","channel":"GLOBAL","release":"4.10.1001.2"});let b=global_maintenance_binding(&x,1).unwrap();assert!(global_maintenance_binding(&x,0).is_none());assert_ne!(global_maintenance_binding(&x,2).unwrap(),b);
 assert_ne!(global_maintenance_binding(&json!({"state":"valid","channel":"CBTTEST","release":"4.10.1001.2"}),1).unwrap(),b);
 for x in [json!({"state":"unknown","channel":null,"release":null}),json!({"state":"valid","channel":"GLOBAL","release":"4.10.1001.2"}),json!({"state":"global","channel":"CBTTEST","release":"4.10.1001.2"}),json!({"state":"global","channel":"GLOBAL","release":"bad"})]{assert!(global_maintenance_binding(&x,1).is_none());}
}
fn identity_status()->Value{
 let denied=||json!({"state":"unknown","channel":null,"release":null});
 let Ok(exe)=std::env::current_exe()else{return denied()};
 let Some(root)=exe.parent().and_then(Path::parent)else{return denied()};
  let Ok(reply)=super::super::control_pipe::build_request(root,&json!({"v":1,"command":"build.identity"}))else{return denied()};
 if reply["v"]!=1||reply["ok"]!=true{return denied()}
 let x=&reply["identity"];if x.as_object().is_none_or(|o|o.len()!=3){return denied()}
 let state=x["state"].as_str();if matches!(state,Some("unknown"|"absent"|"error"))&&x["channel"].is_null()&&x["release"].is_null(){return x.clone()}
 let version=x["release"].as_str().is_some_and(|v|v.split('.').count()==4&&v.split('.').all(|n|!n.is_empty()&&n.bytes().all(|b|b.is_ascii_digit())&&n.parse::<u32>().is_ok()));
 if version&&(state==Some("global")&&x["channel"]=="GLOBAL"||state==Some("valid")&&matches!(x["channel"].as_str(),Some("CBTTEST"|"CBT1"|"STABLE"|"BETA"|"OBT"))){x.clone()}else{denied()}
}
impl AccountRuntime {
 pub(super) fn start(root:PathBuf)->Self{
  let config=read_config(&root,||product_default(&root));
  let enabled=flag(&config,"Enabled");
  let state=Arc::new(Mutex::new(json!({"enabled":enabled,"state":if enabled{"starting"}else{"disabled"},"verified":false,"communityEnabled":false,"profile":null,"login":null})));
  let local_root=root.clone(); if !enabled{return Self{state,tx:None,permit:None,local_root,setup_tickets:Mutex::new(Tickets::default()),retire_grants:Mutex::new(std::collections::BTreeMap::new()),retirement:Retirement::default(),maintenance:Maintenance::default()}}
  let (tx,rx)=mpsc::sync_channel(8);let worker=state.clone();
  let community=flag(&config,"CommunityEnabled")&&cfg!(feature="duluka-community");
  let started=thread::Builder::new().name("spn-account-owner".into()).spawn(move||run(root,community,worker,rx)).is_ok();
  if !started{put(&state,json!({"enabled":true,"state":"unavailable","verified":false,"error":"worker_unavailable"}))}
  Self{state,tx:if started{Some(tx)}else{None},permit:None,local_root,setup_tickets:Mutex::new(Tickets::default()),retire_grants:Mutex::new(std::collections::BTreeMap::new()),retirement:Retirement::default(),maintenance:Maintenance::default()}
 }
  fn verified_binding(&self,session:u32)->Option<Binding>{
  let state=self.state.lock().ok()?;if state["state"]!="signed_in"||state["verified"]!=true||session==0{return None}
  let id=state["profile"]["accountId"].as_str()?;if id.is_empty()||id.len()>128{return None}Some(Binding{account:id.to_owned(),session})
 }
 fn setup_binding(&self,channel:Channel,session:u32)->Option<Binding>{
  if channel==Channel::Global {
   return global_maintenance_binding(&identity_status(),session)
  }
  self.verified_binding(session)
 }
 fn dynamic_entitled(&self,channel:Channel)->bool{self.dynamic_entitled_timeout(channel,Duration::from_secs(6))}
 fn dynamic_entitled_timeout(&self,channel:Channel,timeout:Duration)->bool{
  // Only currently configured live membership channels; future channels fail closed.
  if channel==Channel::Global{return matches!(identity_status()["state"].as_str(),Some("global"|"valid"))}
  let action=match channel{Channel::CbtTest=>"cbttest_status",Channel::Cbt1=>"cbt_status",_=>return false};
  let response=self.private_request_timeout(json!({"v":1,"command":action,"payload":{}}),timeout);
  response["ok"]==true&&response["body"]["accessGranted"]==true&&(channel!=Channel::CbtTest||response["body"]["channel"]=="CBTTEST")
 }
 fn unix_time()->Option<u64>{std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok().map(|v|v.as_secs())}
 pub(super) fn setup_prepare(&self,request:Value,session:u32)->Value{
  let Some(obj)=request.as_object()else{return failure("invalid_request")};let p=&request["payload"];
  if obj.len()!=3||request["v"]!=1||request["command"]!="setup_prepare"||p.as_object().is_none_or(|o|o.len()!=4&&o.len()!=5){return failure("invalid_request")}
  let Some(channel)=p["channel"].as_str().and_then(|s|Channel::parse(s).ok())else{return failure("invalid_channel")};
  let Some(version)=p["version"].as_str().and_then(|s|Version::parse(s).ok())else{return failure("invalid_version")};
  let (Some(catalog),Some(setup))=(p["catalogSha256"].as_str(),p["setupSha256"].as_str())else{return failure("invalid_request")}; if self.maintenance.active(){return failure("installation_in_progress")}
    let operation=if p.as_object().is_some_and(|o|o.len()==5){
   let Some(op)=p["operation"].as_str().and_then(SetupOperation::parse)else{return failure("invalid_setup_operation")};
   if op.marker(channel,version).is_none(){return failure("invalid_setup_operation")}
   if op==SetupOperation::Uninstall{
    let current=identity_status();
    if current["state"]!="valid"||current["channel"]!=p["channel"]||current["release"]!=p["version"]{return failure("installed_identity_unverified")}
   }
   Some(op)
  }else{None};
let Some(binding)=self.setup_binding(channel,session)else{return failure("account_access_required")};
  if !self.dynamic_entitled(channel)||self.setup_binding(channel,session).as_ref()!=Some(&binding){return failure("account_access_required")}
  let (Ok(ticket),Some(now))=(random_device_secret(),Self::unix_time())else{return failure("ticket_unavailable")};
  let intent=Intent{channel,version,catalog_sha256:catalog.to_owned()};
  let Ok(mut tickets)=self.setup_tickets.lock()else{return failure("ticket_unavailable")};
  if tickets.issue_operation(ticket.clone(),intent,binding,setup.to_owned(),now,true,operation).is_err(){return failure("ticket_unavailable")}
  success(json!({"ticket":ticket,"expiresAt":now+dynamic_plan::TICKET_TTL}))
 }
 pub(super) fn maintenance_active(&self)->bool{self.maintenance.active()}
 pub(super) fn maintenance_generation(&self)->Option<u64>{self.maintenance.generation()}
 fn setup_dispatch_receipt(&self,epoch:u64,received:bool){self.maintenance.accept_dispatch(epoch,received);}
 pub(super) fn maintenance_observe_idle(&self,generation:u64,idle:bool){self.maintenance.observe_idle(generation,idle)}
 fn finish_maintenance(&self,ticket:&str){
   self.maintenance.clear(ticket);
   if let Ok(mut tickets)=self.setup_tickets.lock(){tickets.revoke(ticket);}
   if let Ok(mut grants)=self.retire_grants.lock(){grants.remove(ticket);}
 }
 /// Only the authenticated installed Launcher asks for this job; Container owns
 /// the pause, verified cache image, Launcher-exit wait and Setup lifetime.
 pub(super) fn setup_install(self:&Arc<Self>,mut request:Value,session:u32,launcher:std::os::windows::io::OwnedHandle,client_alive:impl Fn()->bool)->Value{
   use std::os::windows::{fs::OpenOptionsExt,io::AsRawHandle,process::CommandExt};
   use std::process::{Command,Stdio};
   let deadline=Instant::now()+Duration::from_secs(20); if self.maintenance.active()||!client_alive(){return failure("installation_in_progress")}
   request["command"]=json!("setup_prepare");
   let response=self.setup_prepare(request,session);
   if response["ok"]!=true{return response}
   let Some(ticket)=response["body"]["ticket"].as_str().map(str::to_owned)else{return failure("ticket_unavailable")};
   let Some(grant)=self.setup_tickets.lock().ok().and_then(|t|t.inspect(&ticket))else{return failure("ticket_unavailable")};
   let exe=self.local_root.join("Setup").join("Dynamic").join(format!("NEXT Dynamic Setup-{}.exe",grant.setup_sha256));
   // Lock against replacement before verifying; retain handle until launch.
   let file=match fs::OpenOptions::new().read(true).share_mode(1).open(&exe){Ok(f)=>f,Err(_)=>{self.finish_maintenance(&ticket);return failure("setup_cache_unavailable")}};
   if self.exact_dynamic_peer(&exe,&grant.setup_sha256).is_none(){self.finish_maintenance(&ticket);return failure("setup_peer_unverified")}
   if Instant::now()>=deadline||!client_alive(){self.finish_maintenance(&ticket);return failure("launcher_disconnected_or_timeout")}
   let Ok(receipt_token)=random_device_secret()else{self.finish_maintenance(&ticket);return failure("install_receipt_unavailable")};
   if !self.maintenance.begin(&ticket){self.finish_maintenance(&ticket);return failure("installation_in_progress")}
   let ready=loop{
       let left=deadline.saturating_duration_since(Instant::now());
       if left.is_zero()||!client_alive(){break false}
       if self.maintenance.wait_ready(&ticket,left.min(Duration::from_millis(250))){break client_alive()}
       if !self.maintenance.owns(&ticket){break false}
   };
   if !ready{
       self.finish_maintenance(&ticket);return failure("product_shutdown_not_ready")
   }
   let Some(generation)=self.maintenance.generation()else{self.finish_maintenance(&ticket);return failure("maintenance_cancelled")};let account=self.clone();let t=ticket.clone();
   let started=thread::Builder::new().name("spn-setup-orchestrator".into()).spawn(move||{

       #[link(name="kernel32")]extern "system"{fn WaitForSingleObject(handle:isize,millis:u32)->u32;}
       let dispatched=account.maintenance.wait_dispatch(&t,Duration::from_secs(8));
       let waited=dispatched&&unsafe{WaitForSingleObject(launcher.as_raw_handle() as isize,30000)}==0;
       if waited&&account.maintenance.ready(&t)&&Self::unix_time().is_some_and(|now|now<grant.expires)
          &&account.setup_binding(grant.intent.channel,session).as_ref()==Some(&grant.binding)&&account.dynamic_entitled(grant.intent.channel)
          &&account.exact_dynamic_peer(&exe,&grant.setup_sha256).is_some(){
           // Launcher has cooperatively exited; Setup gets only the one-shot ticket.
           let child=Command::new(&exe).arg("--dynamic-ticket").arg(&t)
             .current_dir(exe.parent().expect("fixed cache parent")).creation_flags(0x08000000)
             .stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
           drop(file);
           if let Ok(mut child)=child{loop{
               match child.try_wait(){Ok(Some(_))|Err(_)=>break,Ok(None)=>{}}
               if !account.maintenance.owns(&t){break}
               let expiry=account.retire_grants.lock().ok().and_then(|m|m.get(&t).map(|g|g.expires)).unwrap_or(grant.expires);
               if Self::unix_time().is_none_or(|now|now>=expiry){break}
               thread::sleep(Duration::from_millis(200));
           }}
       }
       // Cancel/UAC denial/launch failure: resume normal preference. Successful
       // final retirement ends this owner process, so no premature resume.
       account.finish_maintenance(&t);
   });
   if started.is_err(){self.finish_maintenance(&ticket);return failure("setup_launch_unavailable")}
   success(json!({"accepted":true,"generation":generation,"receiptToken":receipt_token}))
 }
 pub(super) fn setup_peer_candidate(&self,peer:&Path)->bool{
  let expected_parent=self.local_root.join("Setup").join("Dynamic");
  if !peer.is_absolute()||peer.parent().is_none_or(|p|!p.to_string_lossy().eq_ignore_ascii_case(&expected_parent.to_string_lossy())){return false}
  let Some(name)=peer.file_name().and_then(|p|p.to_str())else{return false};
  let Some(hash)=name.strip_prefix("NEXT Dynamic Setup-").and_then(|s|s.strip_suffix(".exe"))else{return false};
  hash.len()==64&&hash.bytes().all(|b|b.is_ascii_digit()||matches!(b,b'a'..=b'f'))&&peer.ancestors().filter(|p|p.is_absolute()).all(|p|super::super::paths::reject_link(p).is_ok())
 }
 fn exact_dynamic_peer(&self,peer:&Path,expected_sha:&str)->Option<String>{
  use sha2::{Sha256,Digest};use std::os::windows::fs::{OpenOptionsExt,MetadataExt};
  if expected_sha.len()!=64||!expected_sha.bytes().all(|b|b.is_ascii_digit()||matches!(b,b'a'..=b'f')){return None}
  let expected=self.local_root.join("Setup").join("Dynamic").join(format!("NEXT Dynamic Setup-{expected_sha}.exe"));
  if !expected.is_absolute()||!peer.is_absolute()||!peer.to_string_lossy().eq_ignore_ascii_case(&expected.to_string_lossy()){return None}
  for p in expected.ancestors().filter(|p|p.is_absolute()){super::super::paths::reject_link(p).ok()?;}
  let mut file=fs::OpenOptions::new().read(true).share_mode(1).open(&expected).ok()?;let m=file.metadata().ok()?;
  if !m.is_file()||m.file_attributes()&0x400!=0||m.len()==0||m.len()>64*1024*1024{return None}
  #[repr(C)] struct Standard { allocation:i64, eof:i64, links:u32, deleting:u8, directory:u8 }
  #[link(name="kernel32")] extern "system"{fn GetFileInformationByHandleEx(h:*mut std::ffi::c_void,class:i32,info:*mut std::ffi::c_void,size:u32)->i32;}
  use std::os::windows::io::AsRawHandle;
  let mut info=std::mem::MaybeUninit::<Standard>::uninit();
  if unsafe{GetFileInformationByHandleEx(file.as_raw_handle(),1,info.as_mut_ptr().cast(),std::mem::size_of::<Standard>()as u32)}==0||unsafe{info.assume_init()}.links!=1{return None}
  let mut sha=Sha256::new();let mut n=0u64;let mut block=[0u8;65536];loop{let k=file.read(&mut block).ok()?;if k==0{break}n+=k as u64;if n>m.len(){return None}sha.update(&block[..k]);}
  let actual=format!("{:x}",sha.finalize());(n==m.len()&&actual==expected_sha).then_some(actual)
 }
 pub(super) fn setup_redeem(&self,request:Value,session:u32,peer:&Path)->Value{
  let Some(obj)=request.as_object()else{return failure("invalid_request")};let p=&request["payload"];
  if obj.len()!=3||request["v"]!=1||request["command"]!="setup_redeem"||p.as_object().is_none_or(|o|o.len()!=1){return failure("invalid_request")}
  let Some(id)=p["ticket"].as_str().filter(|s|s.len()==43&&s.bytes().all(|b|b.is_ascii_alphanumeric()||matches!(b,b'-'|b'_')))else{return failure("invalid_ticket")};
  let Some(g)=self.setup_tickets.lock().ok().and_then(|t|t.inspect(id))else{return failure("ticket_missing_or_replayed")};
  let Some(binding)=self.setup_binding(g.intent.channel,session)else{return failure("account_access_required")};
  if g.intent.channel==Channel::Global&&!self.maintenance.owns(id){return failure("global_requires_orchestration")}
  if g.binding!=binding||Self::unix_time().is_none_or(|now|now>=g.expires){return failure("ticket_expired_or_unauthorized")}
  let Some(hash)=self.exact_dynamic_peer(peer,&g.setup_sha256)else{return failure("setup_peer_unverified")};
  if !self.dynamic_entitled(g.intent.channel)||self.setup_binding(g.intent.channel,session).as_ref()!=Some(&binding){return failure("account_access_required")}
  let orchestrated=self.maintenance.owns(id); if orchestrated&&!self.maintenance.ready(id){return failure("product_shutdown_not_ready")} let Some(now)=Self::unix_time()else{return failure("ticket_unavailable")};let Ok(mut tickets)=self.setup_tickets.lock()else{return failure("ticket_unavailable")};
  let Ok(g)=tickets.consume(id,&binding,&hash,now,true)else{return failure("ticket_expired_or_unauthorized")};
  if let Ok(mut grants)=self.retire_grants.lock(){grants.retain(|_,v|v.expires>now);if grants.len()<4{let mut retirement=g.clone();retirement.expires=now.saturating_add(1800);grants.insert(id.to_owned(),retirement);}}
  let channel=match g.intent.channel{Channel::CbtTest=>"CBTTEST",Channel::Cbt1=>"CBT1",Channel::Stable=>"STABLE",Channel::Beta=>"BETA",Channel::Obt=>"OBT",Channel::Global=>"GLOBAL"};
  let [a,b,c,d]=g.intent.version.0; let mut body=json!({"channel":channel,"version":format!("{a}.{b}.{c}.{d}"),"catalogSha256":g.intent.catalog_sha256,"setupSha256":g.setup_sha256,"expiresAt":g.expires});if orchestrated{body["orchestrated"]=json!(true);}if let Some(op)=g.operation{if let Some(marker)=op.marker(g.intent.channel,g.intent.version){body["marker"]=marker;}}success(body)
 }
 pub(super) fn setup_retire(&self,request:Value,session:u32,peer:&Path)->Value{
  let p=&request["payload"];if request.as_object().is_none_or(|o|o.len()!=3)||request["v"]!=1||request["command"]!="setup_retire"||p.as_object().is_none_or(|o|o.len()!=1){return failure("invalid_request")}
  let Some(id)=p["ticket"].as_str().filter(|s|s.len()==43&&s.bytes().all(|b|b.is_ascii_alphanumeric()||matches!(b,b'-'|b'_')))else{return failure("invalid_ticket")};
  let Some(g)=self.retire_grants.lock().ok().and_then(|m|m.get(id).cloned())else{return failure("retirement_missing_or_replayed")};
  let Some(binding)=self.setup_binding(g.intent.channel,session)else{return failure("account_access_required")};
  if g.binding!=binding||Self::unix_time().is_none_or(|n|n>=g.expires)||self.exact_dynamic_peer(peer,&g.setup_sha256).is_none()||!self.dynamic_entitled(g.intent.channel)||self.setup_binding(g.intent.channel,session).as_ref()!=Some(&binding){return failure("retirement_unauthorized")}
  let Ok(receipt_token)=random_device_secret()else{return failure("retirement_receipt_unavailable")};
  let Some(epoch)=self.retirement.request_generation()else{return failure("product_not_idle")};
  if self.setup_binding(g.intent.channel,session).as_ref()!=Some(&binding){self.retirement.cancel();return failure("account_access_required")}
  if self.retire_grants.lock().ok().and_then(|mut m|m.remove(id)).is_none(){self.retirement.cancel();return failure("retirement_missing_or_replayed")}
  success(json!({"retiring":true,"retirementEpoch":epoch,"receiptToken":receipt_token}))
 }
 pub(super) fn retirement_pending(&self)->bool{self.retirement.pending()}
 pub(super) fn retirement_generation(&self)->Option<u64>{self.retirement.pending_generation()}
 pub(super) fn retirement_decide_for(&self,epoch:u64,idle:bool)->bool{self.retirement.decide_for(epoch,idle)}
 #[cfg(test)]pub(super) fn retirement_decide(&self,idle:bool)->bool{self.retirement.decide(idle)}
 pub(super) fn retirement_wait_commit_for(&self,epoch:u64)->bool{self.retirement.wait_commit_for(epoch)}
 #[cfg(test)]pub(super) fn retirement_wait_commit(&self)->bool{self.retirement.wait_commit()}
 fn retirement_reply_received(&self,epoch:u64,received:bool){self.retirement.reply_sent_for(epoch,received);}
 #[cfg(test)]fn retirement_reply_sent(&self,sent:bool){self.retirement.reply_sent(sent);}
 fn revoke_setup(&self){self.maintenance.cancel_all();if let Ok(mut t)=self.setup_tickets.lock(){t.revoke_all();}if let Ok(mut t)=self.retire_grants.lock(){t.clear();}self.retirement.cancel();}
pub(super) fn bind_permit(mut self,permit:super::super::build_gate::Permit)->Self{self.permit=Some(permit);self}
 pub(super) fn private_request(&self,request:Value)->Value{self.private_request_timeout(request,Duration::from_secs(60))}
 fn private_request_timeout(&self,mut request:Value,timeout:Duration)->Value{
  let Some(obj)=request.as_object_mut() else{return failure("invalid_request")};
  if obj.len()!=3||obj.get("v").and_then(Value::as_u64)!=Some(1){return failure("invalid_request")}
  let Some(command)=obj.remove("command") else{return failure("invalid_request")};
  let Some(payload)=obj.remove("payload").filter(|v|v.is_object()) else{return failure("invalid_request")};
  let Some(action)=command.as_str() else{return failure("invalid_request")};
  if !private_valid(action,&payload){return failure("invalid_request")}
  if matches!(action,"logout"|"login"|"provider_begin"|"browser_begin"){self.revoke_setup();}
  if action=="build_identity_status"{return success(identity_status())}
  if action=="build_identity_match"{let ok=std::env::current_exe().ok().and_then(|e|e.parent().and_then(Path::parent).map(Path::to_owned)).and_then(|root|super::super::control_pipe::build_request(&root,&json!({"v":1,"command":"build.match","channel":payload["channel"],"release":payload["release"],"packageSha256":payload["packageSha256"]})).ok()).is_some_and(|v|v["v"]==1&&v["ok"]==true&&v["matchesCurrent"]==true);return success(json!({"matchesCurrent":ok}))}
  if action=="build_runtime_status"{return success(self.permit.as_ref().map(|p|p.runtime_status(self.build_account_id().as_deref())).unwrap_or(json!({"buildAuthorized":false,"channel":null,"release":null})))}
  if action=="status" {return success(self.state.lock().map(|s|s.clone()).unwrap_or(json!({"state":"unavailable","verified":false})))}
  if action=="feedback_status" && self.tx.is_none(){return success(json!({"configured":false,"delivery":null}))}
  if action=="cbt_status" && self.tx.is_none(){return success(json!({"status":"unavailable"}))}
  if action=="cbttest_status" && self.tx.is_none(){return success(json!({"channel":"CBTTEST","accessGranted":false}))}
  if action=="profile_media" && self.tx.is_none(){return success(json!({"avatar":null,"banner":null,"avatarDataUrl":null,"bannerDataUrl":null}))}
  let (reply,rx)=mpsc::channel();
  match self.tx.as_ref().map(|tx|tx.try_send(Command::Private(json!({"command":action,"payload":payload}),reply))){
   Some(Ok(()))=>rx.recv_timeout(timeout).unwrap_or_else(|_|failure("request_timeout")),
   Some(Err(TrySendError::Full(_)))=>failure("busy"),
   _=>failure("account_disabled_or_unavailable")
  }
 }
 // Never part of renderer/HTTP/Launcher allowlists.
 pub(super) fn build_account_id(&self)->Option<String>{
  self.state.lock().ok().and_then(|v|if v["state"]=="signed_in"{
    let id=if v["verified"]==true{&v["profile"]["accountId"]}else if v["error"]=="session_offline"{&v["offlineAccountId"]}else{return None};
    id.as_str().filter(|s|!s.is_empty()&&s.len()<=128).map(str::to_owned)
  }else{None})
 }
 pub(super) fn build_signed_in(&self)->bool{self.build_account_id().is_some()}
 pub(super) fn build_should_clear(&self)->bool{
  self.state.lock().is_ok_and(|v|v["state"]=="signed_out"||v["state"]=="signed_in"&&v["verified"]!=true&&v["error"]!="session_offline")
 }
 pub(super) fn build_lease(&self,challenge:&Value)->BuildLeaseOutcome{
  let Some(before)=self.build_account_id()else{return BuildLeaseOutcome::Denied};
  let(sender,receiver)=mpsc::channel();
  if self.tx.as_ref().is_none_or(|tx|tx.try_send(Command::BuildLease(challenge.clone(),sender)).is_err()){return BuildLeaseOutcome::Denied}
  let Ok(proof)=receiver.recv_timeout(Duration::from_secs(12))else{return BuildLeaseOutcome::Denied};
  if self.build_account_id().as_ref()==Some(&before){proof}else{BuildLeaseOutcome::Denied}
 }
 pub(super) fn route(&self,method:&str,path:&str,body:&[u8])->(u16,Value){
  if method=="GET"&&path=="/v1/account/status"{return (200,self.state.lock().map(|s|s.clone()).unwrap_or(json!({"state":"unavailable","verified":false})))}
  let cmd=match (method,path){
   ("POST","/v1/account/login/begin")=>Command::Begin,
   ("POST","/v1/account/login/cancel")=>Command::Cancel,
   ("POST","/v1/account/refresh")=>Command::Refresh,
   ("POST","/v1/account/logout")=>Command::Logout,
   _=>return (404,json!({"error":"route_unavailable"}))
  };
  // The UI cannot supply a device key, password, bearer, or arbitrary destination.
  if !serde_json::from_slice::<Value>(body).ok().and_then(|v|v.as_object().map(|o|o.is_empty())).unwrap_or(false){return (400,json!({"error":"empty_object_required"}))}
  if matches!(&cmd,Command::Logout|Command::Begin){self.revoke_setup();}
  match self.tx.as_ref().map(|tx|tx.try_send(cmd)){
   Some(Ok(()))=>(202,json!({"accepted":true})),
   Some(Err(TrySendError::Full(_)))=>(429,json!({"error":"busy"})),
   _=>(503,json!({"error":"account_disabled_or_unavailable"}))
  }
 }
}
fn run(root:PathBuf,community:bool,state:Arc<Mutex<Value>>,rx:Receiver<Command>){
 let mut c=Client::new(DulukaHttps::canonical(),community);
 let keypath=root.join("NEXT Account.device.dpapi");
 let sessionpath=root.join("NEXT Account.session.dpapi");
 let mut verified=false;
 let mut deadline:Option<Instant>=None;
 let mut next_poll=Instant::now();let mut browser_completion:Option<Instant>=None;
 let mut err=None;let mut relay:Option<Relay>=None;
 if let Ok(sealed)=read_bounded(&sessionpath){
  if c.restore_session(&sealed).is_ok(){match c.refresh(){Ok(())=>verified=true,Err(ClientError::Network(NetworkError::Unavailable))=>err=Some("session_offline"),Err(_)=>err=Some("session_not_verified")}}
 }
 put(&state,snapshot(&c,err,verified));
 loop{
  if let Some(result)=relay.as_mut().and_then(Relay::poll){
   let provider=relay.take().map(|r|r.provider);
   match (provider,result){
    (Some(p),Outcome::Code(state_token,code))=>match c.complete_provider_login(p,&state_token,&code){
     Ok(ProviderCompletion::SignedIn)=>{verified=store_session(&mut c,&sessionpath);err=if verified{None}else{Some("cache_write_failed")};},
     Ok(ProviderCompletion::SetupRequired)=>{err=Some("provider_setup_required");verified=false;},
     Err(_)=>{c.cancel();err=Some("provider_login_failed");verified=false;}
    },
    (_,Outcome::Cancelled)=>{c.cancel();err=None},
    (_,Outcome::Expired)=>{c.cancel();err=Some("login_expired")},
    _=>{}
   }
   put(&state,snapshot(&c,err,verified));
  }
  let timeout=if relay.is_some(){Duration::from_millis(100)}else if deadline.is_some(){next_poll.saturating_duration_since(Instant::now())}else{Duration::from_secs(60)};
  match rx.recv_timeout(timeout){
   Ok(Command::BuildLease(challenge,reply))=>{
     let outcome=if c.snapshot()["state"]!="signed_in"{BuildLeaseOutcome::Denied}else{
      if !verified{
        match c.refresh(){Ok(())=>{verified=true;err=None;},Err(ClientError::Network(NetworkError::Unavailable))=>{err=Some("session_offline");},Err(_)=>{err=Some("session_not_verified");}}
      }
      if verified{match c.cbttest_build_lease(&DulukaHttps::cbt_website(),&challenge){
        Ok(v)=>{err=None;BuildLeaseOutcome::Proof(v)},
        Err(ClientError::Network(NetworkError::Unavailable))=>{verified=false;err=Some("session_offline");BuildLeaseOutcome::Unavailable},
        Err(_)=>BuildLeaseOutcome::Denied
      }}else if err==Some("session_offline"){BuildLeaseOutcome::Unavailable}else{BuildLeaseOutcome::Denied}
     };
     put(&state,snapshot(&c,err,verified));
     let _=reply.send(outcome);
   }
   Ok(Command::Private(request,reply))=>{
    let action=request["command"].as_str().unwrap_or("");let payload=&request["payload"];
    let result=private_action(&mut c,action,payload,&keypath,&sessionpath,&mut verified,&mut err,&mut relay,&mut deadline,&mut next_poll,&mut browser_completion);
    put(&state,snapshot(&c,err,verified));
    let _=reply.send(result);
   }
   Ok(Command::Begin)=>{
    if c.snapshot()["state"]!="signed_out"{continue}
    err=None;verified=false;put(&state,json!({"enabled":true,"state":"starting_login","verified":false,"communityEnabled":community}));
    match device_key(&keypath).ok().and_then(|key|c.begin(&std::env::var("COMPUTERNAME").ok().filter(|s|!s.is_empty()&&s.len()<=64&&!s.chars().any(char::is_control)).unwrap_or_else(||"NEXT Overlay".into()),&key).ok()){
     Some(v)=>{deadline=Some(Instant::now()+Duration::from_secs(v["expiresIn"].as_u64().unwrap_or(300)));next_poll=Instant::now()+Duration::from_secs(c.browser_interval());browser_completion=None;},
     None=>err=Some("login_start_failed")
    }
   }
   Ok(Command::Cancel)=>{if deadline.is_some()||relay.is_some(){let _=c.cancel_browser();c.cancel();deadline=None;relay=None;err=None;}}
   Ok(Command::Refresh)=>{if c.snapshot()["state"]=="signed_in"{match c.refresh(){Ok(())=>{verified=true;err=None},Err(ClientError::Network(NetworkError::Unavailable))=>{verified=false;err=Some("session_offline")},Err(_)=>{verified=false;err=Some("profile_refresh_failed")}};}}
   Ok(Command::Logout)=>{
    // Erase stored session before contacting the server. No plaintext or remote token is published.
    if super::super::paths::reject_link(&sessionpath).is_err(){err=Some("cache_remove_failed");put(&state,snapshot(&c,err,verified));continue}
    match fs::remove_file(&sessionpath){Ok(())=>{},Err(e) if e.kind()==io::ErrorKind::NotFound=>{},Err(_)=>{err=Some("cache_remove_failed");put(&state,snapshot(&c,err,verified));continue}}
    deadline=None;relay=None;browser_completion=None;verified=false;put(&state,json!({"enabled":true,"state":"signed_out","verified":false,"profile":null,"login":null,"communityEnabled":community}));
    err=if c.sign_out().is_ok(){None}else{Some("remote_revoke_unavailable")};
   }
   Err(mpsc::RecvTimeoutError::Disconnected)=>break,
   Err(mpsc::RecvTimeoutError::Timeout)=>{
    if let Some(until)=deadline{
     if Instant::now()>=until{let _=c.cancel_browser();c.cancel();deadline=None;err=Some("login_expired");}
     else {
      match c.poll(){
       Ok(false)=>next_poll=Instant::now()+Duration::from_secs(c.browser_interval()),
       Ok(true)=>{
        deadline=None;
        //         // poll() verified account/device/profile before returning; cache protected bearer only.
        verified=store_session(&mut c,&sessionpath);err=if verified{browser_completion=Some(Instant::now());None}else{Some("cache_write_failed")};
       }
Err(ClientError::Network(_))=>{next_poll=Instant::now()+Duration::from_secs(c.browser_interval());err=Some("connecting");}
       Err(_)=>{let _=c.cancel_browser();c.cancel();deadline=None;err=Some("login_ended");}
      }
     }
    }else{continue}
   }
  }
  put(&state,snapshot(&c,err,verified));
 }
}
#[cfg(test)]mod tests{
 use super::*;
 #[test]fn disabled_owner_does_not_start_worker_or_accept_login(){
  let root=std::env::temp_dir().join(format!("next-account-disabled-{}",std::process::id()));
  let rt=AccountRuntime::start(root);
  assert_eq!(rt.route("GET","/v1/account/status",b"").1["state"],"disabled");
  assert_eq!(rt.route("POST","/v1/account/login/begin",b"{}").0,503);
  assert_eq!(rt.route("POST","/v1/account/login/begin",br#"{"token":"no"}"#).0,400);
  assert_eq!(rt.route("GET","/v1/account/session",b"").0,404);
 }
}

fn success(body:Value)->Value{json!({"ok":true,"body":body})}
fn failure(error:&str)->Value{json!({"ok":false,"error":error})}
fn field<'a>(v:&'a Value,k:&str,max:usize)->Option<&'a str>{v.get(k)?.as_str().filter(|s|!s.is_empty()&&s.len()<=max&&!s.chars().any(char::is_control))}
fn exact(v:&Value,required:&[&str],optional:&[&str])->bool{v.as_object().is_some_and(|m|required.iter().all(|k|m.contains_key(*k))&&m.keys().all(|k|required.contains(&k.as_str())||optional.contains(&k.as_str())))}
fn private_valid(action:&str,v:&Value)->bool{
 match action{
  "status"|"build_identity_status"|"build_runtime_status"|"logout"|"provider_cancel"|"provider_resend"|"browser_begin"|"browser_cancel"|"browser_resend"|"feedback_status"|"cbt_status"|"cbttest_status"|"profile_media"=>exact(v,&[],&[]),
  "profile_motion"=>exact(v,&[],&["format"])&&v.get("format").is_none_or(|f|f=="webm"),
  "profile_media_chunk"=>exact(v,&["kind","hash","offset"],&[])&&matches!(v["kind"].as_str(),Some("avatar"|"banner"|"motion"|"motion_webm"))&&v["hash"].as_str().is_some_and(|h|h.len()==64&&h.bytes().all(|b|b.is_ascii_digit()||(b'a'..=b'f').contains(&b)))&&v["offset"].as_u64().is_some_and(|o|o<=(if matches!(v["kind"].as_str(),Some("motion"|"motion_webm")){16_777_248}else{2_796_236})&&o%24576==0),
  "build_identity_match"=>exact(v,&["channel","release","packageSha256"],&[])&&matches!(v["channel"].as_str(),Some("GLOBAL"|"CBTTEST"|"CBT1"|"STABLE"|"BETA"|"OBT"))&&v["release"].as_str().is_some_and(|s|s.split('.').count()==4&&s.split('.').all(|n|!n.is_empty()&&n.bytes().all(|b|b.is_ascii_digit())&&n.parse::<u32>().is_ok()))&&v["packageSha256"].as_str().is_some_and(|s|s.len()==64&&s.bytes().all(|b|b.is_ascii_digit()||matches!(b,b'a'..=b'f'))),
  "cbttest_notification_shown"=>exact(v,&["grantId"],&[])&&v["grantId"].as_str().is_some_and(|id|!id.is_empty()&&id.len()<=128&&id.bytes().all(|b|b.is_ascii_alphanumeric()||b==b'_'||b==b'-')),
  "feedback_submit"=>exact(v,&["submissionId","category","message","consent"],&[])&&v["consent"].as_bool()==Some(true)&&v["submissionId"].as_str().is_some_and(|id|id.len()==32&&id.bytes().all(|b|b.is_ascii_digit()||(b'a'..=b'f').contains(&b)))&&matches!(v["category"].as_str(),Some("general"|"bug"|"feature"))&&v["message"].as_str().is_some_and(|m|{let t=m.trim();(3..=2000).contains(&t.chars().count())&&t.len()<=8000&&!t.chars().any(|c|c.is_control()&&!matches!(c,'\t'|'\r'|'\n'))}),
  "login"=>exact(v,&["username","password"],&[])&&field(v,"username",254).is_some()&&field(v,"password",512).is_some(),
  "forgot"=>exact(v,&["usernameOrEmail","language"],&[])&&field(v,"usernameOrEmail",254).is_some()&&field(v,"language",32).is_some(),
  "register_email_send"=>exact(v,&["email","language"],&[])&&field(v,"email",254).is_some()&&field(v,"language",32).is_some(),
  "register_email_verify"=>exact(v,&["email","challengeId","code"],&[])&&field(v,"email",254).is_some()&&field(v,"challengeId",83).is_some()&&field(v,"code",6).is_some(),
  "register"=>exact(v,&["username","password","birthDate","legalVersion"],&["email","emailProof","challengeToken","turnstileToken"])&&field(v,"username",32).is_some()&&field(v,"password",512).is_some()&&field(v,"birthDate",10).is_some()&&field(v,"legalVersion",128).is_some()&&((field(v,"challengeToken",4096).is_some())!=(field(v,"turnstileToken",4096).is_some()))&&(!v.get("email").is_some_and(|x|!x.is_null())||field(v,"email",254).is_some())&&(!v.get("emailProof").is_some_and(|x|!x.is_null())||field(v,"emailProof",96).is_some()),
  "provider_begin"=>exact(v,&["provider"],&[])&&provider(v).is_some(),
  _=>false,
 }
}
fn provider(v:&Value)->Option<Provider>{match v["provider"].as_str()?{"github"=>Some(Provider::Github),"google"=>Some(Provider::Google),"discord"=>Some(Provider::Discord),_=>None}}
fn device_name()->String{std::env::var("COMPUTERNAME").ok().filter(|s|!s.is_empty()&&s.len()<=64&&!s.chars().any(char::is_control)).unwrap_or_else(||"NEXT Launcher".into())}
fn report_error(e:ClientError)->&'static str{match e{ClientError::Network(_)=>"network_unavailable",ClientError::Rejected(400)=>"invalid_input",ClientError::Rejected(401)=>"authentication_failed",ClientError::Rejected(403)=>"not_allowed",ClientError::Rejected(409)=>"conflict",ClientError::Rejected(429)=>"rate_limited",ClientError::Rejected(_)=>"account_request_rejected",ClientError::Invalid=>"invalid_response_or_input",ClientError::Cache=>"cache_unavailable"}}
fn store_session(c:&mut Client<DulukaHttps>,sessionpath:&Path)->bool{
 if c.seal_session().ok().is_some_and(|b|save(sessionpath,&b).is_ok()){true}else{let _=c.sign_out();false}
}
#[allow(clippy::too_many_arguments)]
fn private_action(c:&mut Client<DulukaHttps>,action:&str,v:&Value,keypath:&Path,sessionpath:&Path,verified:&mut bool,error:&mut Option<&'static str>,relay:&mut Option<Relay>,deadline:&mut Option<Instant>,next_poll:&mut Instant,browser_completion:&mut Option<Instant>)->Value{
 let s=|k:&str|v[k].as_str().unwrap_or("");
 let begin=|c:&mut Client<DulukaHttps>,p:Provider|->Result<Relay,&'static str>{let key=device_key(keypath).map_err(|_|"device_cache_unavailable")?;let login=c.begin_provider_login(p,&device_name(),&key).map_err(report_error)?;Relay::start(p,login)};
 if matches!(action,"login"|"register"|"provider_begin") {if c.snapshot()["state"]=="signed_in"{return failure("already_signed_in")}let _=c.cancel_browser();c.cancel();*relay=None;*deadline=None;*browser_completion=None;*verified=false;}
 match action{
  "browser_begin"|"browser_resend"=>{
   if c.snapshot()["state"]=="signed_in"{return failure("already_signed_in")}
   if action=="browser_resend"&&!c.browser_pending(){return failure("no_pending_browser")}
   *relay=None;*deadline=None;*browser_completion=None;*verified=false;let _=c.cancel_browser();c.cancel();
   let key=match device_key(keypath){Ok(k)=>k,Err(_)=>return failure("device_cache_unavailable")};
   match c.begin(&device_name(),&key){
    Ok(v)=>{let expires=v["expiresIn"].as_u64().unwrap_or(300);*deadline=Some(Instant::now()+Duration::from_secs(expires));*next_poll=Instant::now()+Duration::from_secs(c.browser_interval());*error=None;success(json!({"browserUrl":v["verificationUrl"],"userCode":v["userCode"],"expiresInSeconds":expires}))},
    Err(e)=>{let code=report_error(e);*error=Some(code);failure(code)}
   }
  }
  "browser_cancel"=>{
   // If cancellation queued during successful poll, revoke the just-issued desktop session.
   // An unrelated native/provider session is never affected by browser cancel.
   if browser_completion.take().is_some_and(|at|at.elapsed()<=Duration::from_secs(15))&&c.snapshot()["state"]=="signed_in"{
    if super::super::paths::reject_link(sessionpath).is_err(){return failure("cache_remove_failed")}
    if fs::remove_file(sessionpath).is_err_and(|e|e.kind()!=io::ErrorKind::NotFound){return failure("cache_remove_failed")}
    *verified=false;let _=c.sign_out();
   }
   *deadline=None;let result=c.cancel_browser();*error=if result.is_ok(){None}else{Some("browser_cancel_unavailable")};success(snapshot(c,*error,*verified))
  }
  "provider_begin"|"provider_resend"=>{
   let p=if action=="provider_resend"{relay.take().map(|r|r.provider)}else{provider(v)};
   let Some(p)=p else{return failure("no_pending_provider")};c.cancel();
   match begin(c,p){Ok(r)=>{let response=r.view();*relay=Some(r);*error=None;success(response)},Err(e)=>{c.cancel();*error=Some(e);failure(e)}}
  }
  "provider_cancel"=>{*relay=None;let _=c.cancel_browser();*deadline=None;c.cancel();*error=None;success(snapshot(c,None,*verified))}
  "login"|"register"=>{
   let key=match device_key(keypath){Ok(k)=>k,Err(_)=>return failure("device_cache_unavailable")};let name=device_name();
   let r=if action=="login"{c.login_native(s("username"),s("password"),&name,&key)}else{
    let registration=NativeRegistration{username:s("username"),password:s("password"),device_name:&name,device_key:&key,email:field(v,"email",254),email_proof:field(v,"emailProof",96),birth_date:s("birthDate"),legal_version:s("legalVersion"),turnstile_token:field(v,"challengeToken",4096).or_else(||field(v,"turnstileToken",4096)).unwrap_or("")};
    c.register_native(&registration)
   };
   match r {Ok(())=>{*verified=store_session(c,sessionpath);*error=if *verified{None}else{Some("cache_write_failed")};if *verified{success(snapshot(c,None,true))}else{failure("cache_write_failed")}},Err(e)=>{let e=report_error(e);*error=Some(e);failure(e)}}
  }
  "profile_media"=>{
   if !*verified||c.snapshot()["state"]!="signed_in"{return success(json!({"avatar":null,"banner":null,"avatarDataUrl":null,"bannerDataUrl":null}))}
   match c.profile_media(){Ok(v)=>success(v),Err(e)=>{if matches!(e,ClientError::Rejected(401|403)){*verified=false;*error=Some("session_not_verified");}success(json!({"avatar":null,"banner":null,"avatarDataUrl":null,"bannerDataUrl":null}))}}
  }
  "profile_motion"=>{
   if !*verified||c.snapshot()["state"]!="signed_in"{return success(json!({"motion":null}))}
   match if v["format"]=="webm"{c.profile_motion_webm()}else{c.profile_motion()}{Ok(v)=>success(v),Err(e)=>{if matches!(e,ClientError::Rejected(401|403)){*verified=false;*error=Some("session_not_verified");}success(json!({"motion":null}))}}
  }
  "profile_media_chunk"=>{
   if !*verified||c.snapshot()["state"]!="signed_in"{return failure("profile_media_unavailable")}
   match c.profile_media_chunk(s("kind"),s("hash"),v["offset"].as_u64().unwrap_or(0) as usize){Ok(v)=>success(v),Err(_)=>failure("profile_media_unavailable")}
  }
  "cbt_status"=>{
   if !*verified||c.snapshot()["state"]!="signed_in"{return success(json!({"status":"unavailable"}))}
   match c.cbt_status(&DulukaHttps::cbt_website()){Ok(v)=>success(v),Err(_)=>success(json!({"status":"unavailable"}))}
  }
  "cbttest_status"=>{
   if !*verified||c.snapshot()["state"]!="signed_in"{return success(json!({"channel":"CBTTEST","accessGranted":false}))}
   match c.cbttest_status(&DulukaHttps::cbt_website()){Ok(v)=>success(v),Err(_)=>success(json!({"channel":"CBTTEST","accessGranted":false}))}
  }
  "cbttest_notification_shown"=>{
   if !*verified||c.snapshot()["state"]!="signed_in"{return failure("account_access_required")}
   match c.cbttest_notification_shown(&DulukaHttps::cbt_website(),s("grantId")){Ok(v)=>success(v),Err(_)=>failure("notification_ack_unavailable")}
  }
  "feedback_status"=>{
   if !*verified||c.snapshot()["state"]!="signed_in"{return success(json!({"configured":false,"delivery":null}))}
   match c.feedback_status(){Ok(v)=>success(v),Err(e)=>{if matches!(e,ClientError::Rejected(401|403)){*verified=false;*error=Some("session_not_verified");}success(json!({"configured":false,"delivery":null}))}}
  }
  "feedback_submit"=>{
   if !*verified||c.snapshot()["state"]!="signed_in"{return failure("feedback_requires_verified_session")}
   match c.submit_feedback(s("submissionId"),s("category"),s("message"),v["consent"].as_bool()==Some(true)){Ok(v)=>success(v),Err(e)=>{if matches!(e,ClientError::Rejected(401|403)){*verified=false;*error=Some("session_not_verified");}failure(report_error(e))}}
  }
  "forgot"=>match c.request_password_reset(s("usernameOrEmail"),s("language")){Ok(())=>success(json!({"sent":true})),Err(e)=>failure(report_error(e))},
  "register_email_send"=>match c.send_registration_email(s("email"),s("language")){Ok(v)=>success(v),Err(e)=>failure(report_error(e))},
  "register_email_verify"=>match c.verify_registration_email(s("email"),s("challengeId"),s("code")){Ok(v)=>success(v),Err(e)=>failure(report_error(e))},
  "logout"=>{
   if super::super::paths::reject_link(sessionpath).is_err(){return failure("cache_remove_failed")}
   if fs::remove_file(sessionpath).is_err_and(|e|e.kind()!=io::ErrorKind::NotFound){return failure("cache_remove_failed")}
   *relay=None;*deadline=None;*browser_completion=None;*verified=false;*error=if c.sign_out().is_ok(){None}else{Some("remote_revoke_unavailable")};success(snapshot(c,*error,false))
  }
  _=>failure("invalid_request")
 }
}
#[cfg(test)]mod private_tests{
 use super::*;
 #[test] fn credential_commands_never_enter_existing_http(){
  let owner=AccountRuntime::start(std::env::temp_dir().join(format!("next-account-private-disabled-{}",std::process::id())));
  assert_eq!(owner.route("POST","/v1/account/login/begin",br#"{"password":"dummy"}"#).0,400);
  assert_eq!(owner.route("POST","/v1/account/login",br#"{"password":"dummy"}"#).0,404);
  assert_eq!(owner.private_request(json!({"v":1,"command":"login","payload":{"username":"dummy","password":"dummy"}}))["error"],"account_disabled_or_unavailable");
  assert_eq!(owner.private_request(json!({"v":1,"command":"status","payload":{"password":"dummy"}}))["error"],"invalid_request");
  assert_eq!(owner.private_request(json!({"v":1,"command":"build_runtime_status","payload":{}}))["body"],json!({"buildAuthorized":false,"channel":null,"release":null}));
 }
 #[test]fn rejects_arbitrary_payloads_and_registration_without_challenge(){
  assert!(!private_valid("provider_begin",&json!({"provider":"github","url":"evil"})));
  assert!(!private_valid("register",&json!({"username":"dummy","password":"dummy","birthDate":"2000-01-01","legalVersion":"v1"})));
  assert!(private_valid("build_runtime_status",&json!({})));assert!(private_valid("build_identity_status",&json!({})));assert!(!private_valid("build_identity_status",&json!({"root":"C:/other"})));assert!(private_valid("build_identity_match",&json!({"channel":"CBTTEST","release":"4.10.1001.1","packageSha256":"a".repeat(64)})));assert!(!private_valid("build_identity_match",&json!({"channel":"CBTTEST","release":"4.10.1001.1","packageSha256":"a".repeat(64),"root":"C:/other"})));assert!(!private_valid("build_runtime_status",&json!({"allow":true})));
  assert!(!private_valid("provider_callback",&json!({"code":"bogus"})));
  assert!(private_valid("feedback_status",&json!({})));assert!(private_valid("cbt_status",&json!({})));assert!(!private_valid("cbt_status",&json!({"token":"no"})));
  assert!(!private_valid("feedback_status",&json!({"token":"no"})));
  assert!(private_valid("feedback_submit",&json!({"submissionId":"0123456789abcdef0123456789abcdef","category":"bug","message":"fixture text","consent":true})));
  assert!(!private_valid("feedback_submit",&json!({"submissionId":"0123456789abcdef0123456789abcdef","category":"bug","message":"fixture text","consent":false})));assert!(private_valid("browser_begin",&json!({})));assert!(private_valid("browser_cancel",&json!({})));assert!(private_valid("browser_resend",&json!({})));assert!(!private_valid("browser_begin",&json!({"url":"evil"})));
  assert!(private_valid("register",&json!({"username":"dummy","password":"dummy","birthDate":"2000-01-01","legalVersion":"v1","challengeToken":"dummy"})));
 }
}




#[cfg(test)]#[test]fn cbttest_and_product_default_guards(){
 assert!(private_valid("cbttest_status",&json!({})));assert!(!private_valid("cbttest_status",&json!({"token":"bad"})));
 assert!(private_valid("cbttest_notification_shown",&json!({"grantId":"grant_fixture"})));
 assert!(!private_valid("cbttest_notification_shown",&json!({"grantId":"../bad"})));
 assert!(!private_valid("cbttest_notification_shown",&json!({"grantId":"ok","token":"bad"})));
 let p=std::env::temp_dir().join(format!("next-account-config-{}",std::process::id()));fs::create_dir_all(&p).unwrap();
 assert!(flag(&read_config(&p,||true),"Enabled"));
 fs::write(p.join("NEXT Account.config.json"),br#"{"Enabled":false}"#).unwrap();assert!(!flag(&read_config(&p,||true),"Enabled"));
 fs::write(p.join("NEXT Account.config.json"),b"invalid").unwrap();assert!(!flag(&read_config(&p,||true),"Enabled"));
 assert!(!default_product_config(&p.join("dev.exe"),&p,&p,&p));
 let _=fs::remove_file(p.join("NEXT Account.config.json"));let _=fs::remove_dir(p);
}
#[cfg(test)]#[test]fn product_default_requires_exact_marker_layout(){
 let lab=std::env::temp_dir().join(format!("next-global-layout-{}",std::process::id()));
 let pf=lab.join("Program Files");let app=pf.join("Duluka Studios\u{2122}").join("ShadowPlay NEXT");let exe=app.join("NEXT Container").join("NEXT Container User.exe");let local=lab.join("Local");let config=local.join("ShadowPlay NEXT");
 fs::create_dir_all(exe.parent().unwrap()).unwrap();fs::create_dir_all(&config).unwrap();
 fs::write(&exe,b"fixture").unwrap();fs::write(app.join(".next-setup-owner"),b"Duluka Studios ShadowPlay NEXT Setup v1").unwrap();
 let record=|c|json!({"schema":1,"channel":c,"archive_sha256":"a".repeat(64),"manifest":{"entries":[{"path":"NEXT Container/NEXT Container User.exe"}]}});
 fs::write(app.join(".next-image-install.json"),record("GLOBAL").to_string()).unwrap();
 assert!(default_product_config(&exe,&pf,&local,&config));assert!(!default_product_config(&exe,&pf,&local,&local.join("ShadowPlay NEXT DEV")));
 fs::write(app.join(".next-image-install.json"),record("CBTTEST").to_string()).unwrap();assert!(!default_product_config(&exe,&pf,&local,&config));
 fs::write(app.join(".next-image-install.json"),record("GLOBAL").to_string()).unwrap();
 fs::write(app.join(".next-setup-owner"),b"bad").unwrap();assert!(!default_product_config(&exe,&pf,&local,&config));
 let _=fs::remove_file(&exe);let _=fs::remove_file(app.join(".next-setup-owner"));let _=fs::remove_file(app.join(".next-image-install.json"));let _=fs::remove_dir(exe.parent().unwrap());let _=fs::remove_dir(&app);let _=fs::remove_dir(app.parent().unwrap());let _=fs::remove_dir(&pf);let _=fs::remove_dir(&config);let _=fs::remove_dir(&local);let _=fs::remove_dir(&lab);
}

#[cfg(test)]mod dynamic_setup_ipc_tests{
 use super::*;
 #[test]fn dynamic_ticket_redeem_real_cache_bytes_and_revocation_fixture(){
  use sha2::{Sha256,Digest};
  let dir=std::env::temp_dir().join(format!("next-dynamic-fixture-{}-{}",std::process::id(),random_device_secret().unwrap()));
  fs::create_dir_all(dir.join("Setup").join("Dynamic")).unwrap();
  let raw=b"test-owned dynamic executable bytes";let hash=format!("{:x}",Sha256::digest(raw));
  let peer=dir.join("Setup").join("Dynamic").join(format!("NEXT Dynamic Setup-{hash}.exe"));fs::write(&peer,raw).unwrap();
  let (tx,rx)=mpsc::sync_channel(8);
  let allowed=Arc::new(std::sync::atomic::AtomicBool::new(true));let flag=allowed.clone();
  let worker=thread::spawn(move||while let Ok(cmd)=rx.recv(){if let Command::Private(v,repl)=cmd{let access=v["command"]=="cbttest_status"&&flag.load(std::sync::atomic::Ordering::SeqCst);let _=repl.send(success(json!({"channel":"CBTTEST","accessGranted":access})));}});
  let state=Arc::new(Mutex::new(json!({"state":"signed_in","verified":true,"profile":{"accountId":"fixture-only"}})));
  let account=AccountRuntime{state:state.clone(),tx:Some(tx),permit:None,local_root:dir.clone(),setup_tickets:Mutex::new(Tickets::default()),retire_grants:Mutex::new(std::collections::BTreeMap::new()),retirement:Retirement::default(),maintenance:Maintenance::default()};
  let input=||json!({"v":1,"command":"setup_prepare","payload":{"channel":"CBTTEST","version":"4.10.1001.2","catalogSha256":"a".repeat(64),"setupSha256":hash.clone()}});
  let t=account.setup_prepare(input(),1);assert_eq!(t["ok"],true);let id=t["body"]["ticket"].as_str().unwrap().to_owned();
  let redeem=||json!({"v":1,"command":"setup_redeem","payload":{"ticket":id.clone()}});
  assert!(account.setup_peer_candidate(&peer));
  fs::write(&peer,b"tampered bytes").unwrap();assert_eq!(account.setup_redeem(redeem(),1,&peer)["error"],"setup_peer_unverified");
  fs::write(&peer,raw).unwrap();
  assert_eq!(account.setup_redeem(redeem(),2,&peer)["ok"],false);
  let alias=peer.with_extension("alias");fs::hard_link(&peer,&alias).unwrap();assert!(account.setup_peer_candidate(&peer));assert_eq!(account.setup_redeem(redeem(),1,&peer)["ok"],false);fs::remove_file(alias).unwrap();
  let redeemed=account.setup_redeem(redeem(),1,&peer);assert_eq!(redeemed["ok"],true);assert_eq!(redeemed["body"]["channel"],"CBTTEST");
  assert_eq!(account.setup_redeem(redeem(),1,&peer)["error"],"ticket_missing_or_replayed");
  let retire=||json!({"v":1,"command":"setup_retire","payload":{"ticket":id.clone()}});
  let invalid=account.setup_retire(retire(),2,&peer);assert_eq!(invalid["ok"],false);
  fs::write(&peer,b"changed").unwrap();assert_eq!(account.setup_retire(retire(),1,&peer)["ok"],false);fs::write(&peer,raw).unwrap();
  thread::scope(|scope|{
    let t=scope.spawn(||account.setup_retire(retire(),1,&peer));
    let deadline=Instant::now()+Duration::from_secs(2);while !account.retirement_pending(){assert!(Instant::now()<deadline);thread::sleep(Duration::from_millis(1));}
    assert!(!account.retirement_decide(false));assert_eq!(t.join().unwrap()["error"],"product_not_idle");
    let t=scope.spawn(||account.setup_retire(retire(),1,&peer));
    let deadline=Instant::now()+Duration::from_secs(2);while !account.retirement_pending(){assert!(Instant::now()<deadline);thread::sleep(Duration::from_millis(1));}
    assert!(account.retirement_decide(true));assert_eq!(t.join().unwrap()["body"]["retiring"],true);
    account.retirement_reply_sent(true);assert!(account.retirement_wait_commit());assert_eq!(account.setup_retire(retire(),1,&peer)["error"],"retirement_missing_or_replayed");
  });
  let t2=account.setup_prepare(input(),1);assert_eq!(t2["ok"],true);let id2=t2["body"]["ticket"].as_str().unwrap();
  allowed.store(false,std::sync::atomic::Ordering::SeqCst);
  assert_eq!(account.setup_redeem(json!({"v":1,"command":"setup_redeem","payload":{"ticket":id2}}),1,&peer)["error"],"account_access_required");
  assert_eq!(account.setup_prepare(input(),1)["ok"],false);
  drop(account);worker.join().unwrap();fs::remove_file(&peer).unwrap();fs::remove_dir(dir.join("Setup").join("Dynamic")).unwrap();fs::remove_dir(dir.join("Setup")).unwrap();fs::remove_dir(dir).unwrap();
 }
#[test]fn disabled_account_cannot_issue_or_redeem(){
  let dir=std::env::temp_dir().join(format!("next-account-dynamic-disabled-{}",std::process::id()));
  let account=AccountRuntime::start(dir);
  let raw=json!({"v":1,"command":"setup_prepare","payload":{"channel":"CBTTEST","version":"4.10.1001.2","catalogSha256":"a".repeat(64),"setupSha256":"b".repeat(64)}});
  assert_eq!(account.setup_prepare(raw,1)["ok"],false);
  assert_eq!(account.setup_redeem(json!({"v":1,"command":"setup_redeem","payload":{"ticket":"a".repeat(43)}}),1,Path::new(r"C:\wrong\setup.exe"))["ok"],false);
  assert!(!account.setup_peer_candidate(Path::new(r"C:\outside\NEXT Dynamic Setup.exe")));
 }
}