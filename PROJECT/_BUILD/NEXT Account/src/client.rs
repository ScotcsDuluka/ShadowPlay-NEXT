use serde_json::{Value,json};
#[path="feedback.rs"] mod feedback;
#[path="profile_media.rs"] mod profile_media;
#[path="cbt_status.rs"] mod cbt_status;
#[path="native_auth.rs"] mod native_auth; pub use native_auth::*;
use crate::{profile,transport::{AccountTransport,NetworkError},protect_cache,unprotect_cache,LeaseError};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD,Engine};
#[derive(Debug,PartialEq,Eq)]pub enum ClientError{Network(NetworkError),Rejected(u16),Invalid,Cache}
impl From<NetworkError> for ClientError{fn from(e:NetworkError)->Self{Self::Network(e)}}
impl From<LeaseError> for ClientError{fn from(_:LeaseError)->Self{Self::Cache}}
#[derive(Clone)]struct Pending{secret:String,code:String,url:String,device_key:String,interval:u64,until:std::time::Instant}
#[derive(Clone)]struct Session{token:String,account:String,device:String}
pub struct Client<T:AccountTransport>{transport:T,pending:Option<Pending>,provider_pending:Option<native_auth::ProviderPending>,session:Option<Session>,pub community_enabled:bool,pub profile:Option<profile::ProfileSnapshot>,media_cache:profile_media::MediaCache}
fn field(v:&Value,k:&str,max:usize)->Result<String,ClientError>{v.get(k).and_then(Value::as_str).filter(|s|!s.is_empty()&&s.len()<=max&&!s.chars().any(char::is_control)).map(str::to_owned).ok_or(ClientError::Invalid)}
fn safe_id(s:&str)->bool{s.bytes().all(|b|b.is_ascii_alphanumeric()||b==b'_'||b==b'-')}
fn response(r:crate::transport::Reply)->Result<Value,ClientError>{if r.status!=200{return Err(ClientError::Rejected(r.status))}if r.json.get("ok").and_then(Value::as_bool)!=Some(true){return Err(ClientError::Invalid)}r.json.get("resource").filter(|v|v.is_object()).cloned().ok_or(ClientError::Invalid)}
#[cfg(windows)]#[link(name="bcrypt")]extern "system"{fn BCryptGenRandom(algorithm:*mut std::ffi::c_void,buffer:*mut u8,len:u32,flags:u32)->i32;}
pub fn random_device_secret()->Result<String,ClientError>{
 #[cfg(windows)]{let mut b=[0u8;32];if unsafe{BCryptGenRandom(std::ptr::null_mut(),b.as_mut_ptr(),32,2)}!=0{return Err(ClientError::Cache)}return Ok(URL_SAFE_NO_PAD.encode(b))}
 #[cfg(not(windows))]{Err(ClientError::Cache)}
}
impl<T:AccountTransport> Client<T>{
 pub fn new(transport:T,community_enabled:bool)->Self{Self{transport,pending:None,provider_pending:None,session:None,community_enabled,profile:None,media_cache:profile_media::MediaCache::default()}}
 ///  /// The fixed Studio device authorization URL is public; polling proofs remain owner-only.
 pub fn begin(&mut self,device_name:&str,device_key:&str)->Result<Value,ClientError>{
  if self.session.is_some()||device_name.is_empty()||device_name.len()>64||!safe_id(device_key)||device_key.len()!=43{return Err(ClientError::Invalid)}
  if self.pending.is_some(){let _=self.cancel_browser();}self.cancel();
  let p=response(self.transport.request("POST","/v1/auth/desktop/start",Some(&json!({"deviceName":device_name,"deviceKey":device_key})),None)?)?;
  let secret=field(&p,"deviceCode",128)?;let code=field(&p,"userCode",8)?;
  if !secret.starts_with("desktop_")||secret.len()!=51||!safe_id(&secret)||code.len()!=8||!code.bytes().all(|b|b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789".contains(&b)){return Err(ClientError::Invalid)}
  let url=format!("https://duluka-studios.pages.dev/account/#next_desktop={code}");
  if field(&p,"verificationPath",256)?!=url{return Err(ClientError::Invalid)}
  let interval=p["interval"].as_u64().filter(|v|(3..=15).contains(v)).ok_or(ClientError::Invalid)?;
  let expires=p["expiresIn"].as_u64().filter(|v|(1..=300).contains(v)).ok_or(ClientError::Invalid)?;
  self.pending=Some(Pending{secret,code:code.clone(),url:url.clone(),device_key:device_key.to_owned(),interval,until:std::time::Instant::now()+std::time::Duration::from_secs(expires)});
  Ok(json!({"state":"waiting","userCode":code,"verificationUrl":url,"interval":interval,"expiresIn":expires}))
 }
 pub fn browser_pending(&self)->bool{self.pending.is_some()}
 pub fn browser_interval(&self)->u64{self.pending.as_ref().map(|p|p.interval).unwrap_or(3)}
 pub fn cancel_browser(&mut self)->Result<(),ClientError>{
   let Some(p)=self.pending.take() else{return Ok(())};
   let r=self.transport.request("POST","/v1/auth/desktop/cancel",Some(&json!({"deviceCode":p.secret,"deviceKey":p.device_key})),None)?;response(r)?;Ok(())
 }
 pub fn poll(&mut self)->Result<bool,ClientError>{
   let pending=self.pending.as_mut().ok_or(ClientError::Invalid)?;
   if std::time::Instant::now()>=pending.until{let _=self.cancel_browser();return Err(ClientError::Invalid)}
   let r=self.transport.request("POST","/v1/auth/desktop/poll",Some(&json!({"deviceCode":pending.secret,"deviceKey":pending.device_key})),None)?;
   if r.status==202{let v=r.json.pointer("/resource/interval").and_then(Value::as_u64).filter(|v|(3..=15).contains(v)).ok_or(ClientError::Invalid)?;pending.interval=v;return Ok(false)}
   if r.status==429{pending.interval=r.json.pointer("/conflict/interval").and_then(Value::as_u64).filter(|v|(3..=15).contains(v)).unwrap_or((pending.interval+2).min(15));return Ok(false)}
   self.pending=None;
   let v=response(r)?;self.establish_native_session(&v)?;Ok(true)
 }
pub fn cancel(&mut self){self.pending=None;self.provider_pending=None}
 pub fn refresh(&mut self)->Result<(),ClientError>{
   let s=self.session.as_ref().ok_or(ClientError::Invalid)?;
   let r=self.transport.request("GET",profile::ACCOUNT_ROUTE,None,Some(&s.token))?;
   let account=match profile::read_account(r.status,&r.json){
    Ok(a)=>a,Err(profile::ProfileError::SessionRejected)=>{self.session=None;self.profile=None;self.media_cache.clear();return Err(ClientError::Rejected(r.status))},Err(_)=>return Err(ClientError::Rejected(r.status))
   };
   if account.id!=s.account{self.session=None;self.profile=None;self.media_cache.clear();return Err(ClientError::Invalid)}
   // Account device is authoritative. Do not trust an identity mismatch.
   let device=r.json.pointer("/resource/currentDevice/deviceId").and_then(Value::as_str);
   if device!=Some(s.device.as_str()){self.session=None;self.profile=None;self.media_cache.clear();return Err(ClientError::Invalid)}
   let community=if let Some(route)=profile::community_route(&account.id,self.community_enabled){
     match self.transport.request("GET",&route,None,Some(&s.token)){
       Ok(r)=>Some(r),Err(NetworkError::Unavailable)=>None,Err(e)=>return Err(e.into())
     }
   }else{None};
   match profile::resolve_profile(&account,self.community_enabled,community.as_ref().map(|r|(r.status,&r.json))){
     Ok(p)=>{if self.profile.as_ref().is_none_or(|old|old.account.id!=p.account.id||old.account.avatar!=p.account.avatar||old.presentation["avatarMedia"]!=p.presentation["avatarMedia"]||old.presentation["bannerMedia"]!=p.presentation["bannerMedia"]||old.presentation["bannerMotionMedia"]!=p.presentation["bannerMotionMedia"]||old.presentation["bannerMotion"]!=p.presentation["bannerMotion"]){self.media_cache.clear();}self.profile=Some(p);Ok(())},
     Err(profile::ProfileError::SessionRejected)=>{self.session=None;self.profile=None;self.media_cache.clear();Err(ClientError::Rejected(401))},
     Err(_)=>Err(ClientError::Invalid)
   }
 }
 pub fn set_community_enabled(&mut self,on:bool){self.media_cache.clear();self.community_enabled=on;if !on{if let Some(p)=&self.profile{self.profile=profile::resolve_profile(&p.account,false,None).ok();}}}
 pub fn cached_account_id(&self)->Option<String>{self.session.as_ref().map(|s|s.account.clone())}
 pub fn snapshot(&self)->Value{json!({"state":if self.session.is_some(){"signed_in"}else if self.pending.is_some()||self.provider_pending.is_some(){"waiting"}else{"signed_out"},"communityEnabled":self.community_enabled&&cfg!(feature="community"),"profile":self.profile.as_ref().map(|p|p.public_view()),"login":self.pending.as_ref().map(|p|json!({"userCode":p.code,"verificationUrl":p.url}))})}
 pub fn seal_session(&self)->Result<Vec<u8>,ClientError>{let s=self.session.as_ref().ok_or(ClientError::Invalid)?;Ok(protect_cache(&serde_json::to_vec(&json!({"token":s.token,"account":s.account,"device":s.device})).map_err(|_|ClientError::Cache)?)?)}
 pub fn restore_session(&mut self,data:&[u8])->Result<(),ClientError>{self.media_cache.clear();
  let v:Value=serde_json::from_slice(&unprotect_cache(data)?).map_err(|_|ClientError::Cache)?;
  let token=field(&v,"token",1024)?;let account=field(&v,"account",128)?;let device=field(&v,"device",128)?;
  if !token.starts_with("duluka_st_")||!safe_id(&token)||!safe_id(&account)||!safe_id(&device){return Err(ClientError::Cache)}
  self.session=Some(Session{token,account,device});self.profile=None;Ok(())
 }
 /// Always clear local state, even if the remote revoke cannot be reached.
 pub fn sign_out(&mut self)->Result<(),ClientError>{self.media_cache.clear();let _=self.cancel_browser();self.cancel();self.profile=None;if let Some(s)=self.session.take(){let r=self.transport.request("POST","/v1/auth/session/revoke",Some(&json!({})),Some(&s.token))?;if r.status!=200{return Err(ClientError::Rejected(r.status))}}Ok(())}
}
#[cfg(test)]mod tests{
 use super::*;use crate::transport::Reply;use std::sync::Mutex;
 struct Mock(Mutex<Vec<(String,Reply)>>);
 impl AccountTransport for Mock{fn request(&self,_:&str,path:&str,body:Option<&Value>,_:Option<&str>)->Result<Reply,NetworkError>{if path=="/v1/auth/desktop/start"||path=="/v1/auth/desktop/poll"||path=="/v1/auth/desktop/cancel"{assert_eq!(body.unwrap()["deviceKey"],"A".repeat(43));}if path.ends_with("/desktop/poll")||path.ends_with("/desktop/cancel"){assert_eq!(body.unwrap()["deviceCode"],format!("desktop_{}","A".repeat(43)));}let mut q=self.0.lock().unwrap();let (want,r)=q.remove(0);assert_eq!(want,path);Ok(r)}}
 fn mock(path:&str,status:u16,resource:Value)->(String,Reply){(path.into(),Reply{status,json:json!({"ok":true,"resource":resource})})}
 #[test]fn browser_login_profile_and_logout_never_expose_secret(){
  let code=json!({"deviceCode":format!("desktop_{}","A".repeat(43)),"userCode":"ABCD2345","verificationPath":"https://duluka-studios.pages.dev/account/#next_desktop=ABCD2345","interval":3,"expiresIn":300});
  let login=json!({"sessionToken":"duluka_st_secret","accountId":"duluka_acc_test","deviceId":"duluka_dev_test"});
  let me=json!({"accountId":"duluka_acc_test","displayName":"Base","currentDevice":{"deviceId":"duluka_dev_test"}});
  let mut q=vec![mock("/v1/auth/desktop/start",200,code),mock("/v1/auth/desktop/poll",202,json!({"interval":3})),mock("/v1/auth/desktop/poll",200,login),mock(profile::ACCOUNT_ROUTE,200,me)];
  if cfg!(feature="community"){q.push(mock("/v1/community/profiles/duluka_acc_test?media=1",200,json!({"owner":"duluka_acc_test","published":true,"author":"Community","cosmetics":{"badge":"maker"}})))}
  q.push(mock("/v1/auth/session/revoke",200,json!({})));
  let mut c=Client::new(Mock(Mutex::new(q)),true);
  assert!(!c.begin("Test",&"A".repeat(43)).unwrap().to_string().contains("desktop_"));assert!(!c.poll().unwrap());assert!(c.poll().unwrap());
  let snapshot=c.snapshot().to_string();assert!(!snapshot.contains("secret"));if cfg!(feature="community"){assert!(snapshot.contains("maker"));}else{assert!(snapshot.contains("Base"));}
  c.set_community_enabled(false);assert!(!c.snapshot().to_string().contains("maker"));c.sign_out().unwrap();assert_eq!(c.snapshot()["state"],"signed_out");
 }
 #[test]fn desktop_browser_contract_rejects_wrong_url_and_honors_server_interval_cancel(){
  let mut v=json!({"deviceCode":format!("desktop_{}","A".repeat(43)),"userCode":"ABCD2345","verificationPath":"https://evil.example/account/#next_desktop=ABCD2345","interval":3,"expiresIn":300});
  let mut c=Client::new(Mock(Mutex::new(vec![mock("/v1/auth/desktop/start",200,v.clone())])),false);
  assert_eq!(c.begin("Test",&"A".repeat(43)),Err(ClientError::Invalid));assert!(!c.browser_pending());
  v["verificationPath"]=json!("https://duluka-studios.pages.dev/account/#next_desktop=ABCD2345");
  let mut c=Client::new(Mock(Mutex::new(vec![mock("/v1/auth/desktop/start",200,v),mock("/v1/auth/desktop/poll",202,json!({"interval":5})),("/v1/auth/desktop/poll".into(),Reply{status:429,json:json!({"ok":false,"conflict":{"interval":7}})}),mock("/v1/auth/desktop/cancel",200,json!({"cancelled":true}))])),false);
  c.begin("Test",&"A".repeat(43)).unwrap();assert_eq!(c.browser_interval(),3);assert!(!c.poll().unwrap());assert_eq!(c.browser_interval(),5);assert!(!c.poll().unwrap());assert_eq!(c.browser_interval(),7);c.cancel_browser().unwrap();assert_eq!(c.snapshot()["state"],"signed_out");
 }
}

