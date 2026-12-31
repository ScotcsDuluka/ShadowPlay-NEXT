//! Fresh user-owned WebView2 profile, separate from protected executable stage.
//! It is untrusted UI cache only: never consulted for authorization, pins, files,
//! or executable paths. Same desktop account verified by startup_elevation.
use std::{ffi::c_void,io,path::{Path,PathBuf},ptr};
use std::os::windows::{ffi::OsStrExt,fs::MetadataExt};
type H=*mut c_void;type R<T>=Result<T,Box<dyn std::error::Error>>;
#[repr(C)]struct Guid{a:u32,b:u16,c:u16,d:[u8;8]}
const LOCAL_APPDATA:Guid=Guid{a:0xf1b32785,b:0x6fba,c:0x4fcf,d:[0x9d,0x55,0x7b,0x8e,0x7f,0x15,0x70,0x91]};
#[repr(C)]struct Sa{len:u32,descriptor:H,inherit:i32}
#[link(name="shell32")]unsafe extern "system"{fn SHGetKnownFolderPath(id:*const Guid,flags:u32,token:H,path:*mut *mut u16)->i32;}
#[link(name="ole32")]unsafe extern "system"{fn CoTaskMemFree(p:H);}
#[link(name="bcrypt")]unsafe extern "system"{fn BCryptGenRandom(h:H,out:*mut u8,len:u32,flags:u32)->i32;}
#[link(name="kernel32")]unsafe extern "system"{
 fn CreateDirectoryW(path:*const u16,sa:*const Sa)->i32;
 fn CreateFileW(path:*const u16,access:u32,share:u32,sa:*const Sa,create:u32,flags:u32,template:H)->H;
 fn CloseHandle(h:H)->i32;fn LocalFree(p:H)->H;
}
#[link(name="advapi32")]unsafe extern "system"{
 fn ConvertStringSecurityDescriptorToSecurityDescriptorW(s:*const u16,revision:u32,descriptor:*mut H,size:*mut u32)->i32;
 fn GetSecurityInfo(h:H,kind:u32,info:u32,owner:*mut H,group:*mut H,dacl:*mut H,sacl:*mut H,descriptor:*mut H)->u32;
 fn GetSecurityDescriptorControl(sd:H,control:*mut u16,revision:*mut u32)->i32;
 fn GetSecurityDescriptorSacl(sd:H,present:*mut i32,sacl:*mut H,defaulted:*mut i32)->i32;fn SetSecurityInfo(h:H,kind:u32,info:u32,owner:H,group:H,dacl:H,sacl:H)->u32;
 fn GetAclInformation(acl:H,info:H,len:u32,kind:u32)->i32;fn GetAce(acl:H,index:u32,ace:*mut H)->i32;
 fn ConvertSidToStringSidW(sid:H,text:*mut *mut u16)->i32;
}
struct Local(H);impl Drop for Local{fn drop(&mut self){unsafe{LocalFree(self.0);}}}
struct Handle(H);impl Drop for Handle{fn drop(&mut self){unsafe{CloseHandle(self.0);}}}
fn fail(s:&str)->Box<dyn std::error::Error>{io::Error::other(s).into()}
fn wide(p:&Path)->Vec<u16>{p.as_os_str().encode_wide().chain(Some(0)).collect()}
fn valid_sid(s:&str)->bool{s.strip_prefix("S-1-5-21-").is_some_and(|x|x.split('-').count()==4&&x.split('-').all(|a|a.parse::<u32>().is_ok()))}
fn known_local()->R<PathBuf>{unsafe{
 let mut p=ptr::null_mut();if SHGetKnownFolderPath(&LOCAL_APPDATA,0,ptr::null_mut(),&mut p)<0||p.is_null(){return Err(fail("The current Windows account's LocalAppData is unavailable"))}
 let mut n=0;while n<32768&&*p.add(n)!=0{n+=1}let r=if n==32768{Err(fail("LocalAppData path invalid"))}else{Ok(PathBuf::from(String::from_utf16(std::slice::from_raw_parts(p,n))?))};CoTaskMemFree(p.cast());r
}}
fn random_name()->R<String>{let mut b=[0u8;16];if unsafe{BCryptGenRandom(ptr::null_mut(),b.as_mut_ptr(),16,2)}!=0{return Err(fail("Could not generate fresh WebView2 profile identity"))}Ok(format!("NEXT-Setup-WebView2-{}",b.iter().map(|v|format!("{v:02x}")).collect::<String>()))}
unsafe fn sid_text(sid:H)->R<String>{let mut p=ptr::null_mut();if sid.is_null()||ConvertSidToStringSidW(sid,&mut p)==0{return Err(fail("Invalid WebView2 profile SID"))}let _guard=Local(p.cast());let mut n=0;while n<256&&*p.add(n)!=0{n+=1}if n==256{return Err(fail("Invalid WebView2 SID length"))}Ok(String::from_utf16(std::slice::from_raw_parts(p,n))?)}
fn set_medium_label(h:H)->R<()>{unsafe{
 let text:Vec<u16>="S:(ML;OICI;NW;;;ME)".encode_utf16().chain(Some(0)).collect();let mut p=ptr::null_mut();if ConvertStringSecurityDescriptorToSecurityDescriptorW(text.as_ptr(),1,&mut p,ptr::null_mut())==0{return Err(io::Error::last_os_error().into())}
 let sd=Local(p);let(mut present,mut defaulted)=(0,0);let mut label=ptr::null_mut();if GetSecurityDescriptorSacl(sd.0,&mut present,&mut label,&mut defaulted)==0||present==0||label.is_null(){return Err(fail("Normal user profile integrity descriptor unavailable"))}
 let rc=SetSecurityInfo(h,1,0x10,ptr::null_mut(),ptr::null_mut(),ptr::null_mut(),label);if rc!=0{return Err(io::Error::from_raw_os_error(rc as i32).into())}Ok(())
}}
fn security(h:H,user:&str)->R<()>{unsafe{
 let(mut owner,mut acl,mut label,mut sd)=(ptr::null_mut(),ptr::null_mut(),ptr::null_mut(),ptr::null_mut());
 // OWNER | DACL | LABEL. Mandatory label read does not require full SACL access.
 let rc=GetSecurityInfo(h,1,0x15,&mut owner,ptr::null_mut(),&mut acl,&mut label,&mut sd);
 if rc!=0{return Err(io::Error::from_raw_os_error(rc as i32).into())}let _sd=Local(sd);
 let(mut control,mut rev)=(0u16,0u32);if acl.is_null()||label.is_null()||sid_text(owner)?!=user||GetSecurityDescriptorControl(sd,&mut control,&mut rev)==0||control&0x1000==0{return Err(fail("Fresh WebView2 profile owner/DACL unavailable"))}
 let mut info=[0u32;3];if GetAclInformation(acl,info.as_mut_ptr().cast(),12,2)==0||info[0]!=3{return Err(fail("Unexpected WebView2 profile DACL"))}
 let mut ids=std::collections::BTreeSet::new();
 for i in 0..3{let mut ace=ptr::null_mut();if GetAce(acl,i,&mut ace)==0||ace.is_null(){return Err(fail("WebView2 profile ACE missing"))}
 let a=ace.cast::<u8>();let len=u16::from_le_bytes([*a.add(2),*a.add(3)]);if len<16||*a!=0||*a.add(1)!=3||u32::from_le_bytes([*a.add(4),*a.add(5),*a.add(6),*a.add(7)])!=0x1f01ff{return Err(fail("Unexpected WebView2 profile ACE"))}
 let id=sid_text(a.add(8).cast())?;if id!=user&&!matches!(id.as_str(),"S-1-5-18"|"S-1-5-32-544"){return Err(fail("Untrusted profile ACL principal"))}if !ids.insert(id){return Err(fail("Duplicate profile ACL principal"))}
 }
 let mut li=[0u32;3];if GetAclInformation(label,li.as_mut_ptr().cast(),12,2)==0||li[0]!=1{return Err(fail("WebView2 profile integrity label unavailable"))}
 let mut ace=ptr::null_mut();if GetAce(label,0,&mut ace)==0||ace.is_null(){return Err(fail("WebView2 integrity ACE missing"))}let a=ace.cast::<u8>();let len=u16::from_le_bytes([*a.add(2),*a.add(3)]);
 if len<16||*a!=0x11||*a.add(1)!=3||u32::from_le_bytes([*a.add(4),*a.add(5),*a.add(6),*a.add(7)])!=1||sid_text(a.add(8).cast())?!="S-1-16-8192"{return Err(fail("WebView2 profile integrity is not normal medium user level"))}Ok(())
}}
pub struct Profile{path:PathBuf,_guard:Handle,_parents:Vec<super::protected_stage::Handle>}
impl Profile{pub fn path(&self)->&Path{&self.path}}
fn fresh_in(parent:&Path,user:&str)->R<Profile>{
 if !valid_sid(user){return Err(fail("Original desktop user profile unavailable"))}
 let parents=super::protected_stage::lock_parent_chain(parent)?;
 let path=parent.join(random_name()?);
 let sddl=format!("O:{user}D:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;FA;;;{user})");
 let text:Vec<u16>=sddl.encode_utf16().chain(Some(0)).collect();let mut p=ptr::null_mut();
 if unsafe{ConvertStringSecurityDescriptorToSecurityDescriptorW(text.as_ptr(),1,&mut p,ptr::null_mut())}==0{return Err(io::Error::last_os_error().into())}let sd=Local(p);let sa=Sa{len:std::mem::size_of::<Sa>()as u32,descriptor:sd.0,inherit:0};
 if unsafe{CreateDirectoryW(wide(&path).as_ptr(),&sa)}==0{return Err(io::Error::last_os_error().into())}
 let m=std::fs::symlink_metadata(&path)?;if !m.is_dir()||m.file_attributes()&0x400!=0{return Err(fail("WebView2 profile path is unsafe"))}
 let h=unsafe{CreateFileW(wide(&path).as_ptr(),0x800a0080,3,ptr::null(),3,0x02200000,ptr::null_mut())};
 if h as isize == -1{return Err(io::Error::last_os_error().into())}let h=Handle(h);set_medium_label(h.0)?;security(h.0,user)?;if std::fs::read_dir(&path)?.next().is_some(){return Err(fail("Fresh WebView2 profile unexpectedly contains files"))}
 // No recursive cleanup of browser-controlled children. This unique path is
 // never reused, and the protected Setup stage remains unchanged.
 Ok(Profile{path,_guard:h,_parents:parents})
}
pub fn check_environment()->R<()>{
 // WebView2Loader can override explicit environment options via these process
 // settings. Refuse overrides rather than run an arbitrary browser/profile.
 for name in ["WEBVIEW2_USER_DATA_FOLDER","WEBVIEW2_BROWSER_EXECUTABLE_FOLDER","WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS","WEBVIEW2_RELEASE_CHANNEL_PREFERENCE","WEBVIEW2_CHANNEL_SEARCH_KIND","WEBVIEW2_PIPE_FOR_SCRIPT_DEBUGGER","WEBVIEW2_RELEASE_CHANNELS"]{
  if std::env::var_os(name).is_some(){return Err(fail("Unexpected WebView2 runtime environment override. Close Setup and retry with normal Windows WebView2 settings."))}
 }Ok(())
}
pub fn new()->R<Profile>{check_environment()?;let id=super::startup_elevation::desktop_identity()?;let local=known_local()?;fresh_in(&local,&id.sid).map_err(|e|err_context(e))}
fn err_context(e:Box<dyn std::error::Error>)->Box<dyn std::error::Error>{io::Error::other(format!("Could not create a fresh WebView2 data directory for the original Windows account: {e}")).into()}
pub fn trusted_document(url:&str)->bool{matches!(url,"nextsetup://localhost/"|"http://nextsetup.localhost/"|"https://nextsetup.localhost/")}
#[cfg(test)]mod tests{
 use super::*;
 #[test]fn exact_document_only(){for x in ["nextsetup://localhost/","http://nextsetup.localhost/","https://nextsetup.localhost/"]{assert!(trusted_document(x))}for x in ["about:blank","file:///C:/test","https://example.com/","http://nextsetup.localhost.evil/","http://nextsetup.localhost/path","https://nextsetup.localhost/?a=b"]{assert!(!trusted_document(x))}}
 #[test]fn unique_profile_simulated_user_write(){
  let id=super::super::startup_elevation::desktop_identity().unwrap();let path=std::env::temp_dir().join("webview-profile-fixture");
  std::fs::create_dir_all(&path).unwrap();let a=fresh_in(&path,&id.sid).unwrap();let b=fresh_in(&path,&id.sid).unwrap();assert_ne!(a.path(),b.path());
  let marker=a.path().join("user-write.tmp");std::fs::write(&marker,b"fixture").unwrap();assert_eq!(std::fs::read(&marker).unwrap(),b"fixture");
  std::fs::remove_file(marker).unwrap();let (a,b)=(a.path().to_owned(),b.path().to_owned()); // no recursive cleanup
  assert!(a.exists()&&b.exists());
 }
}

