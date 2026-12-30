//! Read-only Windows install preflight. Never stops or registers a service.
//! The elevated installer must repeat these checks inside its own process.
use std::{ffi::c_void,io,path::{Path,PathBuf},ptr};
use serde::Serialize;
type R<T>=Result<T,Box<dyn std::error::Error>>;
type H=*mut c_void;
#[repr(C)] struct ScmConfig{kind:u32,start:u32,error:u32,binary:*const u16,group:*const u16,tag:u32,dependencies:*const u16,account:*const u16,display:*const u16}
#[repr(C)] #[derive(Default)] struct ScmStatus{kind:u32,state:u32,accepted:u32,win32_exit:u32,service_exit:u32,checkpoint:u32,hint:u32}
#[link(name="shell32")]unsafe extern "system"{fn SHGetFolderPathW(hwnd:H,folder:i32,token:H,flags:u32,path:*mut u16)->i32;}
#[link(name="advapi32")]unsafe extern "system"{
 fn OpenSCManagerW(machine:*const u16,db:*const u16,access:u32)->H;
 fn OpenServiceW(scm:H,name:*const u16,access:u32)->H;
 fn CloseServiceHandle(handle:H)->i32;
 fn QueryServiceConfigW(svc:H,cfg:*mut ScmConfig,size:u32,needed:*mut u32)->i32;
 fn QueryServiceStatus(svc:H,status:*mut ScmStatus)->i32;
 fn OpenProcessToken(p:H,access:u32,token:*mut H)->i32;
 fn GetTokenInformation(token:H,class:u32,info:H,size:u32,needed:*mut u32)->i32;
}
#[link(name="kernel32")]unsafe extern "system"{fn GetCurrentProcess()->H;fn CloseHandle(handle:H)->i32;}
struct Sc(H);impl Drop for Sc{fn drop(&mut self){unsafe{CloseServiceHandle(self.0);}}}
struct Token(H);impl Drop for Token{fn drop(&mut self){unsafe{CloseHandle(self.0);}}}
fn wide(s:&str)->Vec<u16>{s.encode_utf16().chain(Some(0)).collect()}
fn err(s:&str)->Box<dyn std::error::Error>{io::Error::other(s).into()}
pub fn program_files()->R<PathBuf>{
 // CSIDL_PROGRAM_FILES, requested from the system rather than trusting the
 // caller-controlled ProgramFiles environment variable. This setup is x64.
 let mut buf=[0u16;260];let hr=unsafe{SHGetFolderPathW(ptr::null_mut(),0x26,ptr::null_mut(),0,buf.as_mut_ptr())};
 if hr<0{return Err(err("Windows Program Files known folder unavailable"))}
 let i=buf.iter().position(|n|*n==0).ok_or_else(||err("invalid known folder path"))?;
 let p=PathBuf::from(String::from_utf16(&buf[..i])?);if !p.is_absolute()||!p.is_dir(){return Err(err("invalid Program Files known folder"))}Ok(p)
}
pub fn is_elevated()->R<bool>{unsafe{
 let mut handle=ptr::null_mut();if OpenProcessToken(GetCurrentProcess(),8,&mut handle)==0{return Err(io::Error::last_os_error().into())}let token=Token(handle);
 let mut v=0u32;let mut n=0u32;if GetTokenInformation(token.0,20,(&mut v as *mut u32).cast(),4,&mut n)==0{return Err(io::Error::last_os_error().into())}Ok(v!=0)
}}
#[derive(Debug,Serialize)]pub struct ServiceInfo{pub binary:String,pub account:String,pub state:u32,pub startup:u32,pub kind:u32}
unsafe fn read_wide_in(ptr:*const u16,buf:&[usize])->R<String>{
 if ptr.is_null(){return Ok(String::new())}let begin=buf.as_ptr() as usize;let end=begin+std::mem::size_of_val(buf);let at=ptr as usize;
 if at<begin||at>=end||at%2!=0{return Err(err("invalid service config string"))}
 let size=(end-at)/2;let data=unsafe{std::slice::from_raw_parts(ptr,size)};let n=data.iter().position(|x|*x==0).ok_or_else(||err("unterminated service config string"))?;
 Ok(String::from_utf16(&data[..n])?)
}
pub fn query_service()->R<Option<ServiceInfo>>{unsafe{
 let h=OpenSCManagerW(ptr::null(),ptr::null(),1);if h.is_null(){return Err(io::Error::last_os_error().into())}let scm=Sc(h);
 let h=OpenServiceW(scm.0,wide("NEXT Container").as_ptr(),0x5);if h.is_null(){let e=io::Error::last_os_error();if e.raw_os_error()==Some(1060){return Ok(None)}return Err(e.into())}let svc=Sc(h);
 let mut status=ScmStatus::default();if QueryServiceStatus(svc.0,&mut status)==0{return Err(io::Error::last_os_error().into())}
 let mut size=0u32;QueryServiceConfigW(svc.0,ptr::null_mut(),0,&mut size);
 if !(32..=131072).contains(&size){return Err(err("invalid service configuration size"))}
 let mut words=vec![0usize;(size as usize).div_ceil(std::mem::size_of::<usize>())];let cfg=words.as_mut_ptr().cast::<ScmConfig>();
 if QueryServiceConfigW(svc.0,cfg,size,&mut size)==0{return Err(io::Error::last_os_error().into())}
 Ok(Some(ServiceInfo{binary:read_wide_in((*cfg).binary,&words)?,account:read_wide_in((*cfg).account,&words)?,state:status.state,startup:(*cfg).start,kind:(*cfg).kind}))
}}
#[derive(Debug,PartialEq,Serialize)]pub enum Guard{Fresh,OwnedStopped,OwnedRunning,DevRuntime,BlockedOtherService,BlockedServicePolicy,BlockedServiceTransition}
pub fn classify(info:Option<&ServiceInfo>,target:&Path)->Guard{
 let Some(s)=info else{return Guard::Fresh};
 let expected=format!("\"{}\" --service",target.join("NEXT Container").join("NEXT Container.exe").display());
 if !s.binary.eq_ignore_ascii_case(&expected){let dev=s.binary.to_ascii_lowercase().ends_with("\\build-dev\\next container\\next container.exe\" --service");return if dev&&s.account.eq_ignore_ascii_case("NT AUTHORITY\\LocalService")&&s.kind==16&&matches!(s.state,1|4){Guard::DevRuntime}else{Guard::BlockedOtherService}}
 if !s.account.eq_ignore_ascii_case("NT AUTHORITY\\LocalService")||s.kind!=16||s.startup==4{return Guard::BlockedServicePolicy}
 match s.state{1=>Guard::OwnedStopped,4=>Guard::OwnedRunning,_=>Guard::BlockedServiceTransition}
}
#[cfg(test)]mod tests{
 use super::*;
 #[test]fn service_scope_and_policy(){let root=PathBuf::from("C:\\Program Files\\Duluka Studios\u{2122}\\ShadowPlay NEXT");assert_eq!(classify(None,&root),Guard::Fresh);let mut s=ServiceInfo{binary:"\"C:\\ShadowPlay-NEXT\\Build-DEV\\NEXT Container\\NEXT Container.exe\" --service".into(),account:"NT AUTHORITY\\LocalService".into(),state:4,startup:2,kind:16};assert_eq!(classify(Some(&s),&root),Guard::DevRuntime);s.binary=format!("\"{}\" --service",root.join("NEXT Container").join("NEXT Container.exe").display());assert_eq!(classify(Some(&s),&root),Guard::OwnedRunning);s.state=1;assert_eq!(classify(Some(&s),&root),Guard::OwnedStopped);s.account="LocalSystem".into();assert_eq!(classify(Some(&s),&root),Guard::BlockedServicePolicy)}
 #[test]#[ignore]fn real_windows_preflight(){let root=program_files().unwrap().join("Duluka Studios\u{2122}").join("ShadowPlay NEXT");let svc=query_service().unwrap();let guard=classify(svc.as_ref(),&root);println!("Root: {}; elevated: {}; service: {}; guard: {:?}",root.display(),is_elevated().unwrap(),serde_json::to_string(&svc).unwrap(),guard);assert_eq!(guard,Guard::DevRuntime)}
}
