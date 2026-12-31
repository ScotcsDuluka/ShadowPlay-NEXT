//! Authenticated, short-lived one-shot recording admission from the active SCM
//! Container. No credentials or keys in the Capture process.
use std::{ffi::c_void,io,path::{Path,PathBuf},ptr,env,fs,os::windows::fs::MetadataExt};
use serde_json::{json,Value};
type H=isize;
const SERVICE:&str="NEXT Container";
const PIPE:&str=r"\\.\pipe\Duluka.ShadowPlay.Next.Control.v1";
fn wide(s:&str)->Vec<u16>{s.encode_utf16().chain([0]).collect()}
fn deny()->io::Error{io::Error::new(io::ErrorKind::PermissionDenied,"product release permit unavailable")}
#[repr(C)]struct ServiceConfig{kind:u32,start:u32,error:u32,binary:*const u16,group:*const u16,tag:u32,deps:*const u16,account:*const u16,display:*const u16}
#[repr(C)]struct Overlapped{internal:usize,high:usize,offset:u32,high_offset:u32,event:H}
#[link(name="shell32")]unsafe extern "system"{fn SHGetFolderPathW(hwnd:H,folder:i32,token:H,flags:u32,path:*mut u16)->i32;}
#[link(name="advapi32")]unsafe extern "system"{
 fn OpenSCManagerW(machine:*const u16,database:*const u16,access:u32)->H;
 fn OpenServiceW(h:H,name:*const u16,access:u32)->H;
 fn QueryServiceConfigW(h:H,config:*mut ServiceConfig,size:u32,needed:*mut u32)->i32;
 fn QueryServiceStatusEx(h:H,level:u32,buf:*mut u8,size:u32,needed:*mut u32)->i32;
 fn CloseServiceHandle(h:H)->i32;
}
#[link(name="kernel32")]unsafe extern "system"{
 fn WaitNamedPipeW(name:*const u16,timeout:u32)->i32;
 fn CreateFileW(path:*const u16,access:u32,share:u32,security:*const c_void,creation:u32,flags:u32,template:H)->H;
 fn GetNamedPipeServerProcessId(pipe:H,pid:*mut u32)->i32;
 fn CreateEventW(sec:*const c_void,manual:i32,initial:i32,name:*const u16)->H;
 fn WaitForSingleObject(h:H,ms:u32)->u32;
 fn GetOverlappedResult(h:H,ov:*mut Overlapped,done:*mut u32,wait:i32)->i32;
 fn CancelIoEx(h:H,ov:*mut Overlapped)->i32;
 fn ReadFile(h:H,buf:*mut u8,len:u32,done:*mut u32,ov:*mut Overlapped)->i32;
 fn WriteFile(h:H,buf:*const u8,len:u32,done:*mut u32,ov:*mut Overlapped)->i32;
 fn CloseHandle(h:H)->i32;
 fn GetLastError()->u32;
}
struct Handle(H);impl Drop for Handle{fn drop(&mut self){unsafe{CloseHandle(self.0);}}}
struct Service(H);impl Drop for Service{fn drop(&mut self){unsafe{CloseServiceHandle(self.0);}}}
pub fn product_root()->io::Result<PathBuf>{
    let mut b=[0u16;260];if unsafe{SHGetFolderPathW(0,0x26,0,0,b.as_mut_ptr())}<0{return Err(deny())}
    let n=b.iter().position(|x|*x==0).ok_or_else(deny)?;
    Ok(PathBuf::from(String::from_utf16_lossy(&b[..n])).join("Duluka Studios\u{2122}").join("ShadowPlay NEXT"))
}
fn same(a:&Path,b:&Path)->bool{a.as_os_str().eq_ignore_ascii_case(b.as_os_str())}
fn expected_exe(root:&Path,controller:bool)->PathBuf{root.join("NEXT Capture").join(if controller{"NEXT Capture.exe"}else{"Duluka-Capture-Manual.exe"})}
fn exact_product(controller:bool)->io::Result<PathBuf>{
    let root=product_root()?;let exe=env::current_exe()?;
    if !same(&exe,&expected_exe(&root,controller))||env::var_os("SHADOWPLAY_NEXT_DATA").is_some()||env::var_os("NEXT_OVERLAY_DATA_FILE").is_some(){return Err(deny())}
    for p in exe.ancestors(){let m=fs::symlink_metadata(p)?;if m.file_attributes()&0x400!=0{return Err(deny())}}
    Ok(root)
}
unsafe fn bounded_wide(ptr:*const u16,start:usize,len:usize)->Option<String>{
    let p=ptr as usize;
    if p<start||p>=start.checked_add(len)?||p%2!=0{return None}
    let n=(start+len-p)/2;let s=unsafe{std::slice::from_raw_parts(ptr,n)};
    String::from_utf16(&s[..s.iter().position(|c|*c==0)?]).ok()
}
fn exact_service(root:&Path,bin:&str,account:&str)->bool{
    let Some(s)=bin.trim().strip_suffix(" --service")else{return false};
    let s=s.trim();let s=s.strip_prefix('"').and_then(|v|v.strip_suffix('"')).unwrap_or(s);
    account.eq_ignore_ascii_case("NT AUTHORITY\\LocalService")&&same(Path::new(s),&root.join("NEXT Container").join("NEXT Container.exe"))
}
fn service_pid(root:&Path)->io::Result<u32>{unsafe{
    let h=OpenSCManagerW(ptr::null(),ptr::null(),1);if h==0{return Err(deny())}let h=Service(h);
    let s=OpenServiceW(h.0,wide(SERVICE).as_ptr(),0x5);if s==0{return Err(deny())}let s=Service(s);
    let mut n=0;QueryServiceConfigW(s.0,ptr::null_mut(),0,&mut n);if !(std::mem::size_of::<ServiceConfig>()as u32..=131072).contains(&n){return Err(deny())}
    let len=n as usize;let mut b=vec![0usize;len.div_ceil(std::mem::size_of::<usize>())];let c=b.as_mut_ptr().cast::<ServiceConfig>();
    if QueryServiceConfigW(s.0,c,n,&mut n)==0||(*c).kind!=16{return Err(deny())}
    let bin=bounded_wide((*c).binary,b.as_ptr()as usize,len).ok_or_else(deny)?;
    let a=bounded_wide((*c).account,b.as_ptr()as usize,len).ok_or_else(deny)?;
    if !exact_service(root,&bin,&a){return Err(deny())}
    let mut info=[0u32;9];
    if QueryServiceStatusEx(s.0,0,info.as_mut_ptr().cast(),36,&mut n)==0||info[0]!=16||info[1]!=4||info[7]==0{return Err(deny())}
    Ok(info[7])
}}
fn op(pipe:H,call:impl FnOnce(*mut Overlapped,*mut u32)->i32)->io::Result<u32>{
    let h=unsafe{CreateEventW(ptr::null(),1,0,ptr::null())};if h==0{return Err(deny())}let h=Handle(h);
    let mut o=Overlapped{internal:0,high:0,offset:0,high_offset:0,event:h.0};let mut n=0;
    if call(&mut o,&mut n)!=0{return Ok(n)}
    if unsafe{GetLastError()}!=997{return Err(deny())}
    if unsafe{WaitForSingleObject(h.0,1000)}!=0{unsafe{CancelIoEx(pipe,&mut o);GetOverlappedResult(pipe,&mut o,&mut n,1);}return Err(deny())}
    if unsafe{GetOverlappedResult(pipe,&mut o,&mut n,0)}==0{return Err(deny())}Ok(n)
}
fn request(controller:bool,value:Value)->io::Result<Value>{
    let root=exact_product(controller)?;let expected=service_pid(&root)?;
    let name=wide(PIPE);if unsafe{WaitNamedPipeW(name.as_ptr(),250)}==0{return Err(deny())}
    let raw=unsafe{CreateFileW(name.as_ptr(),0x12019B,0,ptr::null(),3,0x40120000,0)};if raw==-1{return Err(deny())}let pipe=Handle(raw);
    let mut pid=0;if unsafe{GetNamedPipeServerProcessId(pipe.0,&mut pid)}==0||pid!=expected||service_pid(&root)?!=pid{return Err(deny())}
    let bytes=serde_json::to_vec(&value).map_err(io::Error::other)?;
    if bytes.is_empty()||bytes.len()>=4096||op(pipe.0,|ov,n|unsafe{WriteFile(pipe.0,bytes.as_ptr(),bytes.len()as u32,n,ov)})?as usize!=bytes.len(){return Err(deny())}
    let mut buf=[0u8;4096];let len=op(pipe.0,|ov,n|unsafe{ReadFile(pipe.0,buf.as_mut_ptr(),4096,n,ov)})?as usize;
    if len==0||len>=4096||service_pid(&root)?!=pid{return Err(deny())}
    let r:Value=serde_json::from_slice(&buf[..len]).map_err(io::Error::other)?;
    if r["v"]!=1||r["ok"]!=true||r["allowed"]!=true{return Err(deny())}
    Ok(r)
}
fn ticket(s:&str)->bool{s.len()==64&&s.bytes().all(|b|b.is_ascii_digit()||matches!(b,b'a'..=b'f'))}
pub fn issue(job:&str)->io::Result<String>{
    if !crate::valid_id(job){return Err(deny())}
    let r=request(true,json!({"v":1,"command":"build.capture_authorize","jobId":job}))?;
    r["ticket"].as_str().filter(|t|ticket(t)).map(str::to_owned).ok_or_else(deny)
}
pub fn worker_layout_authorized()->io::Result<()> { exact_product(false).map(|_|()) }
pub fn consume(job:&str,token:&str)->io::Result<()>{
    if !crate::valid_id(job)||!ticket(token){return Err(deny())}
    request(false,json!({"v":1,"command":"build.capture_consume","jobId":job,"ticket":token})).map(|_|())
}
#[test]fn exact_service_and_ticket_policy(){
    let r=Path::new(r"C:\Program Files\Duluka Studios\ShadowPlay NEXT");
    let service=format!("\"{}\" --service",r.join("NEXT Container").join("NEXT Container.exe").display());
    assert!(exact_service(r,&service,"NT AUTHORITY\\LocalService"));
    assert!(!exact_service(r,&service,"LocalSystem"));
    assert!(!exact_service(r,r"C:\Build-DEV\NEXT Container\NEXT Container.exe --service","NT AUTHORITY\\LocalService"));
    assert!(ticket(&"a".repeat(64)));assert!(!ticket("true"));
    assert!(consume("fixture","fake").is_err());assert!(consume("fixture",&"a".repeat(64)).is_err());
}
