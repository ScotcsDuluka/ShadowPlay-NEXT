use serde_json::{Value,json};
use std::{ffi::c_void,io,path::{Path,PathBuf},time::{Duration,Instant}};
use windows_sys::Win32::Networking::WinHttp::*;
type R<T>=Result<T,Box<dyn std::error::Error>>;
const HOST:&str="drive.usercontent.google.com";
const FEED:&str="/download?id=1zbmz412Upo1bKZFZRszyhov5S6fP0MmM&export=download";
fn err(s:&str)->Box<dyn std::error::Error>{io::Error::other(s).into()}
fn wide(s:&str)->Vec<u16>{s.encode_utf16().chain(Some(0)).collect()}
struct H(*mut c_void);
impl H{fn new(p:*mut c_void)->R<Self>{if p.is_null(){Err(io::Error::last_os_error().into())}else{Ok(Self(p))}}}
impl Drop for H{fn drop(&mut self){unsafe{WinHttpCloseHandle(self.0)};}}
fn checked(ok:i32)->R<()>{if ok==0{Err(io::Error::last_os_error().into())}else{Ok(())}}
// Fixed owner-provided V2 endpoint only. No login, credentials, redirects or
// cookies. It is display/status data, not authority to run a payload.
pub(super) fn fetch_feed()->R<Vec<u8>>{
 let sub:Vec<u16>="SOFTWARE\\Duluka Studios\\ShadowPlay NEXT\\ReleaseTest".encode_utf16().chain(Some(0)).collect();
 let name:Vec<u16>="RC104".encode_utf16().chain(Some(0)).collect();
 let mut value=0u32;let mut size=4u32;
 let enabled=unsafe{RegGetValueW(0x80000002u32 as i32 as isize,sub.as_ptr(),name.as_ptr(),0x00000010|0x00010000,std::ptr::null_mut(),(&mut value as *mut u32).cast(),&mut size)}==0&&size==4&&value==1;
 fetch_json(if enabled{"/download?id=1p8Z_vnEha5Q6hN5WVzwY1bqGxswbdf8R&export=download"}else{FEED})
}
pub(super) fn fetch_catalog(id:&str)->R<Vec<u8>>{
 if !(10..=128).contains(&id.len())||!id.bytes().all(|b|b.is_ascii_alphanumeric()||matches!(b,b'_'|b'-')){return Err(err("invalid catalog id"))}
 fetch_json(&format!("/download?id={id}&export=download"))
}
fn fetch_json(path:&str)->R<Vec<u8>>{
 for attempt in 1..=3{match fetch_feed_once(path){Ok(body)=>return Ok(body),
  Err(e) if next_rust_setup::package_download::transient(e.as_ref())&&attempt<3=>{super::log(&format!("Version V2 connection error; retry {}/3: {}",attempt+1,e));next_rust_setup::package_download::retry_pause(||false,attempt);},
  Err(e) if next_rust_setup::package_download::transient(e.as_ref())=>return Err(err(&format!("Google Drive V2 connection timed out after 3 attempts: {e}"))),Err(e)=>return Err(e)
 }}unreachable!()
}
fn fetch_feed_once(path:&str)->R<Vec<u8>>{unsafe{
 let s=H::new(WinHttpOpen(wide("ShadowPlay NEXT Setup").as_ptr(),WINHTTP_ACCESS_TYPE_NO_PROXY,std::ptr::null(),std::ptr::null(),0))?;
 checked(WinHttpSetTimeouts(s.0,10000,15000,20000,30000))?;
 let c=H::new(WinHttpConnect(s.0,wide(HOST).as_ptr(),443,0))?;
 let r=H::new(WinHttpOpenRequest(c.0,wide("GET").as_ptr(),wide(path).as_ptr(),std::ptr::null(),std::ptr::null(),std::ptr::null(),WINHTTP_FLAG_SECURE))?;
 let disable=WINHTTP_DISABLE_COOKIES|WINHTTP_DISABLE_AUTHENTICATION|WINHTTP_DISABLE_REDIRECTS;
 let never=WINHTTP_OPTION_REDIRECT_POLICY_NEVER;
 checked(WinHttpSetOption(r.0,WINHTTP_OPTION_DISABLE_FEATURE,&disable as *const _ as *const c_void,4))?;
 checked(WinHttpSetOption(r.0,WINHTTP_OPTION_REDIRECT_POLICY,&never as *const _ as *const c_void,4))?;
 checked(WinHttpSendRequest(r.0,wide("Accept: application/json, application/octet-stream\r\nCache-Control: no-cache\r\n").as_ptr(),u32::MAX,std::ptr::null(),0,0,0))?;
 checked(WinHttpReceiveResponse(r.0,std::ptr::null_mut()))?;
 let mut code=0u32;let mut n=4u32;
 checked(WinHttpQueryHeaders(r.0,WINHTTP_QUERY_STATUS_CODE|WINHTTP_QUERY_FLAG_NUMBER,std::ptr::null(),&mut code as *mut _ as *mut c_void,&mut n,std::ptr::null_mut()))?;
 if matches!(code,408|429|500|502|503|504){return Err(io::Error::new(io::ErrorKind::TimedOut,format!("V2 HTTP {code}")).into())}if code!=200{return Err(err(&format!("Version service HTTP {code}")))}
 let start=Instant::now();let mut body=vec![];let mut block=[0u8;1024];
 loop{if start.elapsed()>Duration::from_secs(60){return Err(io::Error::new(io::ErrorKind::TimedOut,"Version service timeout").into())}
 let mut got=0u32;checked(WinHttpReadData(r.0,block.as_mut_ptr() as *mut c_void,1024,&mut got))?;
 if got==0{break}if body.len()+got as usize>65536{return Err(err("Version response exceeds limit"))}body.extend_from_slice(&block[..got as usize]);
 }Ok(body)
}}
fn valid_version(v:&str)->bool{v.split('.').count()==4&&v.split('.').all(|n|!n.is_empty()&&n.bytes().all(|b|b.is_ascii_digit())&&n.parse::<u32>().is_ok())}
fn channel(v:&str)->Option<&'static str>{match v.to_ascii_lowercase().as_str(){"global"=>Some("launcher"),"stable"=>Some("stable"),"beta"=>Some("beta"),"obt"=>Some("obt"),"cbttest"|"cbt_test"=>Some("cbt_test"),"cbt1"=>Some("cbt1"),_=>None}}

pub(super) fn drive_id(url:&str)->Option<&str>{
 let id=if let Some(t)=url.strip_prefix("https://drive.usercontent.google.com/download?id="){t.strip_suffix("&export=download")?}
 else if let Some(t)=url.strip_prefix("https://drive.google.com/file/d/"){t.strip_suffix("/view?usp=sharing").or_else(||t.strip_suffix("/view"))?}
 else{return None};
 (id.len()>=5&&id.len()<=128&&id.bytes().all(|c|c.is_ascii_alphanumeric()||c==b'_'||c==b'-')).then_some(id)
}
fn pinned_id_from(body:&[u8],ch:&str,release:&str,sha:&str,size:u64)->R<String>{
 let v:Value=serde_json::from_slice(body)?;
 if v["schema_version"]!=2{return Err(err("Unsupported V2 schema"))}
 let ch=channel(ch).ok_or_else(||err("Unsupported pinned channel"))?;
 let e=if ch=="launcher"{v.get("launcher")}else{v["channels"].get(ch)}.ok_or_else(||err("Pinned channel unavailable"))?;
 if e["server_status"]!="online"||e["maintenance"]!=false||e["version"].as_str()!=Some(release){return Err(err("Pinned version has not been published"))}
 let u=&e["update"];
 let h=u["sha256"].as_str().ok_or_else(||err("Package SHA-256 not published"))?;
 if !h.eq_ignore_ascii_case(sha)||e["package"]["size_bytes"].as_u64()!=Some(size){return Err(err("Published package identity differs from this Setup's immutable pin"))}
 let url=u["download_url"].as_str().and_then(drive_id).ok_or_else(||err("Package link has not been published"))?;
 Ok(url.to_owned())
}
pub(super) fn resolve_pinned_id(ch:&str,release:&str,sha:&str,size:u64)->R<String>{pinned_id_from(&fetch_feed()?,ch,release,sha,size)}

fn root_under(program_files:&Path)->PathBuf{program_files.join("Duluka Studios\u{2122}").join("ShadowPlay NEXT")}
fn target_root()->R<PathBuf>{Ok(root_under(&next_rust_setup::windows_preflight::program_files()?))}
fn installed(root:&Path)->String{
 let marker=root.join(".next-setup-owner");
 if !root.exists(){"Not installed".into()}else if std::fs::symlink_metadata(root).map(|m|{use std::os::windows::fs::MetadataExt;m.is_dir()&&(m.file_attributes()&0x400)==0}).unwrap_or(false)&&std::fs::read_dir(root).map(|mut d|d.next().is_none()).unwrap_or(false){"Not installed".into()}else if root.join("Launcher.exe").is_file()&&std::fs::read_to_string(marker).ok().as_deref()==Some("Duluka Studios ShadowPlay NEXT Setup v1"){"Installed".into()}else{"Existing files detected (ownership unverified)".into()}
}
fn status(mode:&str,root:&Path,installed:&str,chan:&str,version:&str,state:&str,message:&str)->Value{json!({"kind":"package-status","mode":mode,"installed":installed,"location":root.to_string_lossy(),"channel":chan,"version":version,"state":state,"message":message,"ready":false})}
fn from_feed(body:&[u8],mode:&str,root:&Path,installed:&str,ch:&str,pinned:&str)->R<Value>{
 let v:Value=serde_json::from_slice(body)?;
 if v["schema_version"]!=2{return Err(err("Unsupported release metadata schema"))}
 let e=if ch=="launcher"{v.get("launcher")}else{v["channels"].get(ch)}.ok_or_else(||err("Target channel not available"))?;
 let release=e["version"].as_str().unwrap_or("");
 if e["server_status"]!="online"||e["maintenance"]!=false||!valid_version(release){return Ok(status(mode,root,installed,ch,if pinned.is_empty(){release}else{pinned},"Unavailable","This channel is not available."))}
 if !pinned.is_empty()&&release!=pinned{return Ok(status(mode,root,installed,ch,pinned,"Unavailable","The requested build is not published in this channel."))}
 let u=&e["update"];
 let url=u["download_url"].as_str().unwrap_or("");
 let sha=u["sha256"].as_str().or_else(||u["package_sha256"].as_str()).unwrap_or("");
 if url.is_empty()||sha.len()!=64||!sha.bytes().all(|c|c.is_ascii_hexdigit()){return Ok(status(mode,root,installed,ch,release,"Connected","No downloadable package has been published for this build."))}
 // This public status manifest alone is not an authenticated release ticket.
 Ok(status(mode,root,installed,ch,release,"Connected","Package metadata found. Waiting for an authenticated release handoff."))
}
pub fn probe()->R<Value>{
 let root=target_root()?;let ins=installed(&root);
 let mode=option_env!("NEXT_SETUP_MODE").unwrap_or("updater");let embedded=option_env!("NEXT_SETUP_CHANNEL").unwrap_or("");let pinned=option_env!("NEXT_SETUP_VERSION").unwrap_or("");
 let args=std::env::args_os().skip(1).collect::<Vec<_>>();
 let argc=|i:usize|args.get(i).and_then(|a|a.to_str()).unwrap_or("");
 // Read-only local validation route for a test-owned archive with an independent digest.
 if args.len()==3&&argc(0)=="--inspect-package"{
  let meta=next_rust_setup::package7z::read_next_package(Path::new(&args[1]),argc(2),None)?;
  return Ok(status("Offline package", &root,&ins,&meta.build,&meta.version,"Verified","Package metadata verified. Installation is not enabled yet."))
 }
 let handoff=if args.len()==2&&argc(0)=="--launcher-channel"{argc(1)}else{""};
 let ch=if mode=="online"{channel(embedded)}else{channel(handoff)};
 let Some(ch)=ch else{return Ok(status("Updater",&root,&ins,"","", "Waiting","Open Setup from Launcher to provide the selected channel."))};
 let mode=if mode=="online"{"Online installer"}else{"Updater"};
 if mode=="Online installer"&&!valid_version(pinned){return Err(err("Online Setup is missing its pinned build version"))}
 let mut result=match fetch_feed(){Ok(body)=>from_feed(&body,mode,&root,&ins,ch,if mode=="Online installer"{pinned}else{""})?,Err(_)=>status(mode,&root,&ins,ch,pinned,"Connection failed","Could not reach the release service. Retry when connected.")};
 let guard=next_rust_setup::windows_preflight::query_service().map(|svc|next_rust_setup::windows_preflight::classify(svc.as_ref(),&root));
 result["installGuard"]=guard.map(|g|json!(g)).unwrap_or(json!("BlockedServiceQuery"));result["administratorApprovalRequired"]=json!(!next_rust_setup::windows_preflight::is_elevated().unwrap_or(false));Ok(result)
}
#[cfg(test)] mod tests{
 use super::*;
 fn root()->PathBuf{root_under(Path::new("C:\\Program Files"))}

 #[test]fn v2_url_resolution_is_bound_to_both_pins(){
  let sha="a".repeat(64);let v="4.10.1001.1";
  let mut data=json!({"schema_version":2,"launcher":{"version":v,"server_status":"online","maintenance":false,"package":{"size_bytes":123},"update":{"download_url":"https://drive.google.com/file/d/valid_id/view?usp=sharing","sha256":sha}}});
  assert_eq!(pinned_id_from(&serde_json::to_vec(&data).unwrap(),"GLOBAL",v,&sha,123).unwrap(),"valid_id");
  assert!(pinned_id_from(&serde_json::to_vec(&data).unwrap(),"GLOBAL",v,&sha,124).is_err());
  assert!(pinned_id_from(&serde_json::to_vec(&data).unwrap(),"GLOBAL","4.10.1002.1",&sha,123).is_err());
  assert!(pinned_id_from(&serde_json::to_vec(&data).unwrap(),"CBTTEST",v,&sha,123).is_err());
  assert!(pinned_id_from(&serde_json::to_vec(&data).unwrap(),"GLOBAL",v,&"b".repeat(64),123).is_err());
  data["launcher"]["update"]["download_url"]=json!("https://evil.example/valid_id");
  assert!(pinned_id_from(&serde_json::to_vec(&data).unwrap(),"GLOBAL",v,&sha,123).is_err());
  data["launcher"]["update"]["download_url"]=json!("https://drive.usercontent.google.com/download?id=valid_id&export=download");
  assert_eq!(pinned_id_from(&serde_json::to_vec(&data).unwrap(),"GLOBAL",v,&sha,123).unwrap(),"valid_id");
 }

 #[test]fn fixed_branded_install_path(){assert_eq!(root(),PathBuf::from("C:\\Program Files\\Duluka Studios\u{2122}\\ShadowPlay NEXT"));assert_eq!(root_under(Path::new("D:\\Program Files")),PathBuf::from("D:\\Program Files\\Duluka Studios\u{2122}\\ShadowPlay NEXT"));}
 #[test]fn empty_install_directory_not_installed(){let temp=std::env::temp_dir().join(format!("next-setup-path-test-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));std::fs::create_dir(&temp).unwrap();assert_eq!(installed(&temp),"Not installed");let foreign=temp.join("foreign.txt");std::fs::write(&foreign,"untouched").unwrap();assert_eq!(installed(&temp),"Existing files detected (ownership unverified)");std::fs::remove_file(foreign).unwrap();std::fs::remove_dir(temp).unwrap();}
 #[test]#[ignore]fn live_feed_probe(){let body=fetch_feed().expect("actual V2 request");let result=from_feed(&body,"Online installer",&root(),"Not installed","cbt_test","4.10.1001.1").unwrap();println!("{}",result);assert_eq!(result["version"],"4.10.1001.1");assert_eq!(result["ready"],false);}
 #[test]fn no_link_is_not_ready(){let v=from_feed(br#"{"schema_version":2,"channels":{"cbt_test":{"version":"4.10.1001.1","server_status":"online","maintenance":false,"update":{"download_url":""}}}}"#,"Online installer",&root(),"Not installed","cbt_test","4.10.1001.1").unwrap();assert_eq!(v["state"],"Connected");assert_eq!(v["ready"],false);assert!(v["message"].as_str().unwrap().contains("No downloadable"))}
 #[test]fn refuses_different_target(){let v=from_feed(br#"{"schema_version":2,"channels":{"cbt_test":{"version":"4.10.1001.2","server_status":"online","maintenance":false,"update":{}}}}"#,"Online installer",&root(),"Not installed","cbt_test","4.10.1001.1").unwrap();assert_eq!(v["state"],"Unavailable")}
 #[test]fn offline_channel_block(){let v=from_feed(br#"{"schema_version":2,"channels":{"cbt1":{"version":null,"server_status":"offline","maintenance":false,"update":{}}}}"#,"Updater",&root(),"Installed","cbt1","").unwrap();assert_eq!(v["state"],"Unavailable")}
}
#[link(name="advapi32")] unsafe extern "system"{fn RegGetValueW(key:isize,sub:*const u16,value:*const u16,flags:u32,kind:*mut u32,data:*mut std::ffi::c_void,size:*mut u32)->i32;}