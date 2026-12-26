//! Per-desktop-user owner of Duluka Account. No browser credentials cross the local API.
use next_account::{client::{Client,ClientError,random_device_secret},transport::DulukaHttps,protect_cache,unprotect_cache};
use serde_json::{json,Value};
use std::{fs,io::{self,Read,Write},path::{Path,PathBuf},sync::{Arc,Mutex,mpsc::{self,SyncSender,Receiver,TrySendError}},thread,time::{Duration,Instant}};
const MAX_CACHE:usize=64*1024;
#[derive(Clone,Copy,Debug)] enum Command { Begin,Cancel,Refresh,Logout }
pub(super) struct AccountRuntime {
 state:Arc<Mutex<Value>>,
 tx:Option<SyncSender<Command>>,
}
fn put(state:&Mutex<Value>,value:Value){if let Ok(mut s)=state.lock(){*s=value;}}
fn snapshot(c:&Client<DulukaHttps>,error:Option<&str>,verified:bool)->Value{
 let mut v=c.snapshot();v["enabled"]=json!(true);v["verified"]=json!(verified);v["error"]=json!(error);v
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
impl AccountRuntime {
 pub(super) fn start(root:PathBuf)->Self{
  let config=read_bounded(&root.join("NEXT Account.config.json")).ok().and_then(|b|serde_json::from_slice::<Value>(&b).ok()).unwrap_or(Value::Null);
  let enabled=flag(&config,"Enabled");
  let state=Arc::new(Mutex::new(json!({"enabled":enabled,"state":if enabled{"starting"}else{"disabled"},"verified":false,"communityEnabled":false,"profile":null,"login":null})));
  if !enabled{return Self{state,tx:None}}
  let (tx,rx)=mpsc::sync_channel(8);let worker=state.clone();
  let community=flag(&config,"CommunityEnabled")&&cfg!(feature="duluka-community");
  let started=thread::Builder::new().name("spn-account-owner".into()).spawn(move||run(root,community,worker,rx)).is_ok();
  if !started{put(&state,json!({"enabled":true,"state":"unavailable","verified":false,"error":"worker_unavailable"}))}
  Self{state,tx:if started{Some(tx)}else{None}}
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
 let mut next_poll=Instant::now();
 let mut err=None;
 if let Ok(sealed)=read_bounded(&sessionpath){
  if c.restore_session(&sealed).is_ok(){verified=c.refresh().is_ok();if !verified{err=Some("session_not_verified")}}
 }
 put(&state,snapshot(&c,err,verified));
 loop{
  let timeout=if deadline.is_some(){next_poll.saturating_duration_since(Instant::now())}else{Duration::from_secs(60)};
  match rx.recv_timeout(timeout){
   Ok(Command::Begin)=>{
    if c.snapshot()["state"]!="signed_out"{continue}
    err=None;verified=false;put(&state,json!({"enabled":true,"state":"starting_login","verified":false,"communityEnabled":community}));
    match device_key(&keypath).ok().and_then(|key|c.begin(&std::env::var("COMPUTERNAME").ok().filter(|s|!s.is_empty()&&s.len()<=64&&!s.chars().any(char::is_control)).unwrap_or_else(||"NEXT Overlay".into()),&key).ok()){
     Some(_)=>{deadline=Some(Instant::now()+Duration::from_secs(300));next_poll=Instant::now()+Duration::from_secs(3)},
     None=>err=Some("login_start_failed")
    }
   }
   Ok(Command::Cancel)=>{if deadline.is_some(){c.cancel();deadline=None;err=None;}}
   Ok(Command::Refresh)=>{if c.snapshot()["state"]=="signed_in"{verified=c.refresh().is_ok();err=if verified{None}else{Some("profile_refresh_failed")};}}
   Ok(Command::Logout)=>{
    // Erase stored session before contacting the server. No plaintext or remote token is published.
    if super::super::paths::reject_link(&sessionpath).is_err(){err=Some("cache_remove_failed");put(&state,snapshot(&c,err,verified));continue}
    match fs::remove_file(&sessionpath){Ok(())=>{},Err(e) if e.kind()==io::ErrorKind::NotFound=>{},Err(_)=>{err=Some("cache_remove_failed");put(&state,snapshot(&c,err,verified));continue}}
    deadline=None;verified=false;put(&state,json!({"enabled":true,"state":"signed_out","verified":false,"profile":null,"login":null,"communityEnabled":community}));
    err=if c.sign_out().is_ok(){None}else{Some("remote_revoke_unavailable")};
   }
   Err(mpsc::RecvTimeoutError::Disconnected)=>break,
   Err(mpsc::RecvTimeoutError::Timeout)=>{
    if let Some(until)=deadline{
     if Instant::now()>=until{c.cancel();deadline=None;err=Some("login_expired");}
     else {
      match c.poll(){
       Ok(false)=>next_poll=Instant::now()+Duration::from_secs(3),
       Ok(true)=>{
        deadline=None;
        // Store only a DPAPI-protected credential, then verify identity/device and profile.
        if c.seal_session().ok().is_some_and(|b|save(&sessionpath,&b).is_ok()){
         verified=c.refresh().is_ok();err=if verified{None}else{Some("profile_refresh_failed")};
        }else{let _=c.sign_out();err=Some("cache_write_failed");verified=false;}
       }
       Err(ClientError::Network(_))=>{next_poll=Instant::now()+Duration::from_secs(3);err=Some("connecting");}
       Err(_)=>{c.cancel();deadline=None;err=Some("login_ended");}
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
