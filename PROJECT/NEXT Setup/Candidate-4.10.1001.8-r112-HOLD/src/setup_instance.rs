//! Per Windows user/session UI admission only. Does not authorize or lock
//! installation transactions. Elevated worker and exact verification routes do
//! not enter this guard; existing Setup transaction ownership remains unchanged.
use std::{ffi::{OsStr,c_void},io,ptr};
type H=*mut c_void;
type R<T>=Result<T,Box<dyn std::error::Error>>;
#[link(name="kernel32")]unsafe extern "system"{
 fn CreateMutexW(attributes:H,initial_owner:i32,name:*const u16)->H;
 fn CloseHandle(handle:H)->i32;
 fn OpenMutexW(access:u32,inherit:i32,name:*const u16)->H;
 fn GetLastError()->u32;
 fn SetLastError(error:u32);
 fn GetCurrentProcess()->H;
 fn LocalFree(p:H)->H;
}
#[link(name="advapi32")]unsafe extern "system"{
 fn OpenProcessToken(process:H,access:u32,token:*mut H)->i32;
 fn GetTokenInformation(token:H,class:u32,data:H,len:u32,needed:*mut u32)->i32;
 fn ConvertSidToStringSidW(sid:H,text:*mut *mut u16)->i32;
}
#[link(name="user32")]unsafe extern "system"{fn MessageBoxW(window:H,text:*const u16,caption:*const u16,flags:u32)->i32;}
fn wide(s:&str)->Vec<u16>{s.encode_utf16().chain(Some(0)).collect()}
fn fail(s:&str)->Box<dyn std::error::Error>{io::Error::other(s).into()}
pub struct Guard(H);
impl Drop for Guard{fn drop(&mut self){unsafe{CloseHandle(self.0);}}}
impl Guard {
 fn named(name:&str)->R<Option<Self>>{unsafe{
  SetLastError(0);let h=CreateMutexW(ptr::null_mut(),0,wide(name).as_ptr());
  let last=GetLastError();
  if h.is_null(){
   // A medium-integrity launch can be denied all-access on an existing elevated mutex.
   // Read-only synchronization access confirms its existence without changing ownership.
   if last==5{let old=OpenMutexW(0x00100000,0,wide(name).as_ptr());if !old.is_null(){CloseHandle(old);return Ok(None)}return Err(fail("Setup admission unavailable. Another Setup may already be running."))}
   return Err(io::Error::from_raw_os_error(last as i32).into())
  }
  let guard=Self(h);
  if last==183{return Ok(None)}
  // A named object is retained until the last handle closes. No initial owner,
  // takeover, wait, or abandoned-mutex semantics required for UI admission.
  Ok(Some(guard))
 }}
 pub fn acquire(role:Role)->R<Option<Self>>{let sid=current_sid()?;Self::named(&format!(r"Local\Duluka.ShadowPlay.Next.Setup.UI.v1.{}.{}",sid,role.suffix()))}
}
#[derive(Clone,Copy)]pub enum Role{Bootstrap,ElevatedBootstrap,Interactive,Notice}
impl Role{fn suffix(self)->&'static str{match self{Self::Bootstrap=>"Bootstrap",Self::ElevatedBootstrap=>"ElevatedBootstrap",Self::Interactive=>"Interactive",Self::Notice=>"Notice"}}}
fn current_sid()->R<String>{unsafe{
 let mut token=ptr::null_mut();
 if OpenProcessToken(GetCurrentProcess(),8,&mut token)==0{return Err(io::Error::last_os_error().into())}
 let token=Guard(token);let mut size=0;
 GetTokenInformation(token.0,1,ptr::null_mut(),0,&mut size);
 if !(8..=65536).contains(&size){return Err(fail("Windows user identity unavailable"))}
 let mut words=vec![0usize;(size as usize).div_ceil(std::mem::size_of::<usize>())];
 if GetTokenInformation(token.0,1,words.as_mut_ptr().cast(),size,&mut size)==0{return Err(io::Error::last_os_error().into())}
 let mut text=ptr::null_mut();
 if ConvertSidToStringSidW(words[0] as H,&mut text)==0{return Err(io::Error::last_os_error().into())}
 let mut n=0;while n<256&&*text.add(n)!=0{n+=1}
 let parsed=String::from_utf16(std::slice::from_raw_parts(text,n));LocalFree(text.cast());
 let sid=parsed?;if !sid.starts_with("S-1-")||!sid.bytes().all(|b|b.is_ascii_digit()||matches!(b,b'S'|b'-')){return Err(fail("Unexpected Windows SID"))}
 Ok(sid)
}}
// Exact verification routes and privileged worker already have independent
// validation in inner main. Unknown flags are interactive and remain guarded.
pub fn noninteractive(args:&[std::ffi::OsString])->bool{
 let first=args.first().map(|a|a.as_os_str());
 first==Some(OsStr::new("--install-pinned-elevated"))||
 (args.len()==1&&matches!(first.and_then(OsStr::to_str),Some("--verify-release-profile"|"--verify-launcher-payload"|"--verify-full-package")))||
 (args.len()==3&&first==Some(OsStr::new("--verify-full-package"))&&args[1]==OsStr::new("--offline-full"))
}
pub fn duplicate_notice(){
 // At most one distinct notice, never another Setup UI or Runtime prompt.
 // The ongoing Setup may be waiting for UAC or download; don't terminate it.
 if let Ok(Some(_notice))=Guard::acquire(Role::Notice){
  let body=wide("NEXT Setup is already running for this Windows account. Return to the existing Setup window or wait for it to finish.");
  let caption=wide("NEXT Setup already running");
  unsafe{MessageBoxW(ptr::null_mut(),body.as_ptr(),caption.as_ptr(),0x40);}
 }
}
#[cfg(test)]mod tests{
 use super::*;use std::{process::Command,time::{SystemTime,UNIX_EPOCH}};
 fn args(s:&[&str])->Vec<std::ffi::OsString>{s.iter().map(|v|std::ffi::OsString::from(*v)).collect()}
 fn fixture()->String{format!(r"Local\Duluka.ShadowPlay.Next.Setup.UI.Fixture.{}.{}",std::process::id(),SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos())}
 #[test]fn child_probe(){
  let Ok(name)=std::env::var("NEXT_SETUP_INSTANCE_FIXTURE")else{return};
  assert!(Guard::named(&name).unwrap().is_none());
 }
 #[test]fn actual_cross_process_collision_and_reopen(){
  let name=fixture();let a=Guard::named(&name).unwrap().unwrap();
  assert!(Guard::named(&name).unwrap().is_none());
  let test_name=format!("{}::child_probe",module_path!().split_once("::").unwrap().1);let result=Command::new(std::env::current_exe().unwrap()).args(["--exact",&test_name]).env("NEXT_SETUP_INSTANCE_FIXTURE",&name).output().unwrap();
  assert!(result.status.success());assert!(String::from_utf8_lossy(&result.stdout).contains("1 passed"));
  drop(a);assert!(Guard::named(&name).unwrap().is_some());
 }
 #[test]fn only_non_ui_routes_bypass(){
  for a in [&[][..],&["--launcher-channel","GLOBAL"],&["--verify-unknown"],&["--verify-launcher-payload","extra"],&["--inspect-package","a","b"]]{assert!(!noninteractive(&args(a)))}
  for a in [&["--verify-release-profile"][..],&["--verify-launcher-payload"],&["--verify-full-package"],&["--verify-full-package","--offline-full","a"],&["--install-pinned-elevated","a","sid","mode"]]{assert!(noninteractive(&args(a)))}
 }
 #[test]fn role_and_fixture_names_are_distinct(){
  assert_ne!(Role::Bootstrap.suffix(),Role::Interactive.suffix());assert_ne!(Role::Notice.suffix(),Role::Interactive.suffix());
  assert!(current_sid().unwrap().starts_with("S-1-"));
  let a=fixture();let b=fixture();let _x=Guard::named(&a).unwrap().unwrap();assert!(Guard::named(&b).unwrap().is_some());
 }
}

