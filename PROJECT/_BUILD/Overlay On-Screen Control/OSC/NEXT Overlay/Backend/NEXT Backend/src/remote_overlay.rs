//! Read-only V2 CBT service metadata. Legacy V1 feed is intentionally separate. Network failure remains fail-open.
use serde_json::{json, Value};
use std::{io, time::Duration};
pub const POLL_INTERVAL: Duration = Duration::from_secs(30);
const MAX_DOCUMENT: usize = 16 * 1024;
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct State { pub enabled: bool, pub service_enabled: bool, pub cbt_enabled: Option<bool>, pub online: bool, pub version: Option<String>, pub channel: Option<String> }
impl Default for State { fn default()->Self{Self{enabled:true,service_enabled:true,cbt_enabled:None,online:false,version:None,channel:None}} }
impl State {
 pub fn from_result(result: io::Result<Vec<u8>>)->Self { result.ok().and_then(|b|parse(&b)).unwrap_or_default() }
 pub fn json(&self)->Value {json!({"overlayEnabled":self.enabled,"overlayServiceEnabled":self.service_enabled,"cbtEnabled":self.cbt_enabled,"remoteAvailable":self.online,"version":self.version,"versionStats":self.channel})}
}
fn parse(bytes:&[u8])->Option<State>{parse_for_stage(bytes,env!("SPN_RELEASE_STAGE"))}
fn parse_for_stage(bytes:&[u8],stage:&str)->Option<State>{
 if bytes.len()>MAX_DOCUMENT{return None}
 let bytes=bytes.strip_prefix(&[0xef,0xbb,0xbf]).unwrap_or(bytes);
 let v:Value=serde_json::from_slice(bytes).ok()?;
 if v.get("schema_version")?.as_u64()!=Some(2){return None}
 let key=match stage{"CBTTEST"=>"cbt_test","CBT1"=>"cbt1",_=>return None};
 let channel=v.get("channels")?.get(key)?;
 if channel.get("version_stats")?.as_str()!=Some(stage){return None}
 let overlay=channel.get("services")?.get("overlay")?;
 let service_enabled=overlay.get("enabled")?.as_bool()?;
 // V2 has one authoritative enabled flag. V1 enabled_cbt cannot override this separate release.
 let cbt_enabled=None;
 let enabled=service_enabled;
 let bounded=|key:&str|channel.get(key).and_then(Value::as_str).filter(|s|!s.is_empty()&&s.len()<=64&&!s.chars().any(char::is_control)).map(str::to_owned);
 Some(State{enabled,service_enabled,cbt_enabled,online:true,version:bounded("version"),channel:bounded("version_stats")})
}
#[cfg(windows)]
mod windows {
 use super::*;
 use std::{ffi::c_void, ptr};
 type Handle=*mut c_void;
 #[link(name="winhttp")]
 extern "system" {
  fn WinHttpOpen(agent:*const u16, access:u32, proxy:*const u16, bypass:*const u16, flags:u32)->Handle;
  fn WinHttpSetTimeouts(h:Handle,resolve:i32,connect:i32,send:i32,receive:i32)->i32;
  fn WinHttpConnect(h:Handle,server:*const u16,port:u16,reserved:u32)->Handle;
  fn WinHttpOpenRequest(h:Handle,verb:*const u16,path:*const u16,version:*const u16,referer:*const u16,accept:*const *const u16,flags:u32)->Handle;
  fn WinHttpSetOption(h:Handle,option:u32,data:*const c_void,len:u32)->i32;
  fn WinHttpSendRequest(h:Handle,headers:*const u16,len:u32,optional:*mut c_void,optional_len:u32,total_len:u32,context:usize)->i32;
  fn WinHttpReceiveResponse(h:Handle,reserved:*mut c_void)->i32;
  fn WinHttpQueryHeaders(h:Handle,info:u32,name:*const u16,buf:*mut c_void,len:*mut u32,index:*mut u32)->i32;
  fn WinHttpReadData(h:Handle,buf:*mut c_void,len:u32,read:*mut u32)->i32;
  fn WinHttpCloseHandle(h:Handle)->i32;
 }
 struct Http(Handle);
 impl Http {fn new(h:Handle)->io::Result<Self>{if h.is_null(){Err(io::Error::last_os_error())}else{Ok(Self(h))}}}
 impl Drop for Http{fn drop(&mut self){unsafe{WinHttpCloseHandle(self.0);}}}
 fn wide(s:&str)->Vec<u16>{s.encode_utf16().chain(Some(0)).collect()}
 fn check(ok:i32)->io::Result<()>{if ok!=0{Ok(())}else{Err(io::Error::last_os_error())}}
 pub fn fetch_from(host:&str,path:&str,max_document:usize)->io::Result<Vec<u8>> {unsafe{
  let session=Http::new(WinHttpOpen(wide("ShadowPlay NEXT CBT status").as_ptr(),4,ptr::null(),ptr::null(),0))?;
  check(WinHttpSetTimeouts(session.0,3000,3000,3000,3000))?;
  let conn=Http::new(WinHttpConnect(session.0,wide(host).as_ptr(),443,0))?;
  let req=Http::new(WinHttpOpenRequest(conn.0,wide("GET").as_ptr(),wide(path).as_ptr(),ptr::null(),ptr::null(),ptr::null(),0x00800000))?;
  // Fixed HTTPS host, standard certificate validation, no redirect or cookies.
  let disabled:u32=1|2;
  check(WinHttpSetOption(req.0,63,(&disabled as *const u32).cast(),4))?;
  let headers=wide("Accept: application/json, application/octet-stream\r\nCache-Control: no-cache\r\nPragma: no-cache\r\n");
  check(WinHttpSendRequest(req.0,headers.as_ptr(),(headers.len()-1) as u32,ptr::null_mut(),0,0,0))?;
  check(WinHttpReceiveResponse(req.0,ptr::null_mut()))?;
  let mut code:u32=0;let mut size=4u32;
  check(WinHttpQueryHeaders(req.0,19|0x20000000,ptr::null(),(&mut code as *mut u32).cast(),&mut size,ptr::null_mut()))?;
  if code!=200{return Err(io::Error::other("CBT metadata HTTP status not 200"))}
  let mut out=Vec::new();let mut buf=[0u8;4096];
  loop{let mut read=0;check(WinHttpReadData(req.0,buf.as_mut_ptr().cast(),buf.len() as u32,&mut read))?;if read==0{break}if read as usize>buf.len()||out.len()+read as usize>max_document{return Err(io::Error::other("CBT metadata exceeds limit"))}out.extend_from_slice(&buf[..read as usize]);}
  Ok(out)
 }}
}
#[cfg(windows)] pub fn fetch()->io::Result<Vec<u8>>{windows::fetch_from("drive.usercontent.google.com","/download?id=1zbmz412Upo1bKZFZRszyhov5S6fP0MmM&export=download&confirm=t",MAX_DOCUMENT)}
#[cfg(not(windows))] pub fn fetch()->io::Result<Vec<u8>>{Err(io::Error::other("Windows only"))}
#[cfg(test)]
mod tests{
 use super::*;
 fn document(enabled:Value,extra:Option<Value>)->Value{
  let mut overlay=json!({"enabled":enabled,"status":"online","message":""});
  if let Some(v)=extra{overlay["enabled_cbt"]=v;}
  json!({"schema_version":2,"channels":{"stable":{"version":null,"services":{"overlay":{"enabled":false}}},"beta":{"services":{"overlay":{"enabled":false}}},"obt":{"services":{"overlay":{"enabled":false}}},"cbt_test":{"version":"4.10.1001.1","version_stats":"CBTTEST","server_status":"online","services":{"overlay":overlay}},"cbt1":{"version":null,"version_stats":"CBT1","server_status":"offline","services":{"overlay":{"enabled":false}}}}})
 }
 #[test]fn exact_v2_remote_false_only(){for enabled in [false,true]{let s=State::from_result(Ok(serde_json::to_vec(&document(json!(enabled),None)).unwrap()));assert_eq!(s.enabled,enabled);assert_eq!(s.service_enabled,enabled);assert!(s.online);assert_eq!(s.version.as_deref(),Some("4.10.1001.1"));assert_eq!(s.channel.as_deref(),Some("CBTTEST"));assert_eq!(s.cbt_enabled,None);}}
 #[test]fn legacy_and_malformed_never_lock(){for data in [b"<html>sign in</html>".as_slice(),br#"{"schema_version":1,"services":{"overlay":{"enabled":false,"enabled_cbt":false}}}"#,br#"{"schema_version":2,"services":{"overlay":{"enabled":false}}}"#,br#"{"schema_version":2,"channels":{"stable":{"services":{"overlay":{"enabled":false}}}}}"#]{assert_eq!(State::from_result(Ok(data.to_vec())),State::default());}for val in [Value::Null,json!("false"),json!(0)]{assert_eq!(State::from_result(Ok(serde_json::to_vec(&document(val,None)).unwrap())),State::default())}assert_eq!(State::from_result(Err(io::Error::other("offline"))),State::default());assert_eq!(State::from_result(Ok(vec![0;MAX_DOCUMENT+1])),State::default());}
 #[test]fn v2_ignores_v1_flag_and_other_channels(){for service in [false,true]{for raw in [Value::Null,json!("false"),json!(false),json!(true)]{let state=State::from_result(Ok(serde_json::to_vec(&document(json!(service),Some(raw))).unwrap()));assert_eq!(state.enabled,service);assert_eq!(state.cbt_enabled,None);assert!(state.online)}}}

 #[test]fn test_and_release_are_isolated(){let mut doc=document(json!(true),None);let bytes=serde_json::to_vec(&doc).unwrap();assert!(parse_for_stage(&bytes,"CBTTEST").unwrap().enabled);assert!(!parse_for_stage(&bytes,"CBT1").unwrap().enabled);doc["channels"]["cbt_test"]["services"]["overlay"]["enabled"]=json!(false);doc["channels"]["cbt1"]["services"]["overlay"]["enabled"]=json!(true);let bytes=serde_json::to_vec(&doc).unwrap();assert!(!parse_for_stage(&bytes,"CBTTEST").unwrap().enabled);assert!(parse_for_stage(&bytes,"CBT1").unwrap().enabled);let mut wrong=doc.clone();wrong["channels"]["cbt_test"]["version_stats"]=json!("CBT1");assert!(parse_for_stage(&serde_json::to_vec(&wrong).unwrap(),"CBTTEST").is_none());}
 #[test]#[ignore]fn live_drive_read_only(){let s=State::from_result(fetch());assert!(s.online,"metadata did not parse");println!("metadata online; overlay enabled {}",s.enabled);}
}


pub fn fetch_ontology_manifest(path:&str)->io::Result<Vec<u8>> {
 if path!="/api/v1/catalog/manifest"{return Err(io::Error::other("invalid ontology path"))}
 #[cfg(windows)]{windows::fetch_from("nv-ontology.pages.dev",path,MAX_DOCUMENT)}
 #[cfg(not(windows))]{Err(io::Error::other("Windows only"))}
}
pub fn fetch_ontology_catalog(version:&str)->io::Result<Vec<u8>>{
 let parts:Vec<_>=version.split('.').collect();
 if parts.len()!=3||parts.iter().any(|s|s.is_empty()||s.len()>10||!s.bytes().all(|b|b.is_ascii_digit())){return Err(io::Error::other("invalid catalog version"))}
 #[cfg(windows)]{windows::fetch_from("nv-ontology.pages.dev",&format!("/api/v1/catalog/download/{version}"),128*1024)}
 #[cfg(not(windows))]{Err(io::Error::other("Windows only"))}
}