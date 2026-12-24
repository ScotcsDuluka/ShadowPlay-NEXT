use std::{ffi::c_void, io, ptr};
type H=isize;
#[repr(C)]
struct Ov { internal:usize, high:usize, offset:u32, high_offset:u32, event:H }
#[link(name="kernel32")]
extern "system" {
 fn CreateFileW(name:*const u16,access:u32,share:u32,sec:*const c_void,mode:u32,flags:u32,template:H)->H;
 fn CreateEventW(sec:*const c_void,manual:i32,initial:i32,name:*const u16)->H;
 fn CloseHandle(h:*mut c_void)->i32;
 fn ResetEvent(h:H)->i32;
 fn WaitForSingleObject(h:H,ms:u32)->u32;
 fn CancelIoEx(h:H,ov:*mut Ov)->i32;
 fn GetOverlappedResult(h:H,ov:*mut Ov,n:*mut u32,wait:i32)->i32;
 fn ReadFile(h:H,b:*mut u8,len:u32,n:*mut u32,ov:*mut Ov)->i32;
 fn WriteFile(h:H,b:*const u8,len:u32,n:*mut u32,ov:*mut Ov)->i32;
}
struct Handle(H);
impl Drop for Handle {fn drop(&mut self){unsafe{CloseHandle(self.0 as *mut c_void);}}}
fn transfer(h:H,e:H,timeout:u32,call:impl FnOnce(*mut u32,*mut Ov)->i32)->io::Result<u32>{
    let mut ov=Ov{internal:0,high:0,offset:0,high_offset:0,event:e};let mut n=0;
    if unsafe{ResetEvent(e)}==0{return Err(io::Error::last_os_error());}
    if call(&mut n,&mut ov)!=0{return Ok(n);}
    let err=io::Error::last_os_error();
    if err.raw_os_error()!=Some(997){return Err(err);}
    if unsafe{WaitForSingleObject(e,timeout)}!=0{
        unsafe{CancelIoEx(h,&mut ov);GetOverlappedResult(h,&mut ov,&mut n,1);}
        return Err(io::Error::new(io::ErrorKind::TimedOut,"Container response timeout"));
    }
    if unsafe{GetOverlappedResult(h,&mut ov,&mut n,0)}==0{return Err(io::Error::last_os_error());}
    Ok(n)
}
pub(super) const PIPE:&str=r"\\.\pipe\Duluka.ShadowPlay.Next.Control.v1";
fn exchange(body:&str,pipe:&str,read_timeout:u32)->io::Result<Vec<u8>>{
    let name:Vec<_>=pipe.encode_utf16().chain(Some(0)).collect();
    let h=unsafe{CreateFileW(name.as_ptr(),0x100003,0,ptr::null(),3,0x40000000,0)};
    if h == -1{return Err(io::Error::last_os_error());}
    let h=Handle(h);
    let ev=unsafe{CreateEventW(ptr::null(),1,0,ptr::null())};
    if ev==0{return Err(io::Error::last_os_error());}
    let ev=Handle(ev);

    if transfer(h.0,ev.0,350,|n,ov|unsafe{WriteFile(h.0,body.as_ptr(),body.len() as u32,n,ov)})? != body.len() as u32 {
        return Err(io::Error::new(io::ErrorKind::WriteZero,"short Container request"));
    }
    let mut buf=[0u8;4096];
    let n=transfer(h.0,ev.0,read_timeout,|n,ov|unsafe{ReadFile(h.0,buf.as_mut_ptr(),buf.len() as u32,n,ov)})? as usize;
    Ok(buf[..n as usize].to_vec())
}
pub(super) fn snapshot(after:Option<&str>)->io::Result<Vec<u8>>{
    let body=match after{
        None=>serde_json::json!({"v":1,"command":"hotkey.config"}),
        Some(cursor)=>serde_json::json!({"v":1,"command":"hotkey.config","after":cursor}),
    };
    exchange(&body.to_string(),PIPE,3600)
}
fn valid_cursor(s:&str)->bool{
    s.split_once('-').is_some_and(|(epoch,seq)|epoch.len()==16 &&
        epoch.bytes().all(|b|b.is_ascii_digit()||(b'a'..=b'f').contains(&b)) &&
        !seq.is_empty() && seq.len()<=15 && seq.bytes().all(|b|b.is_ascii_digit()))
}
pub(super) fn send_live(action:&str,cursor:&str,pipe:&str)->io::Result<()>{
    if !valid_cursor(cursor){return Err(io::Error::new(io::ErrorKind::InvalidInput,"invalid hotkey cursor"));}
    send_inner(action,Some(cursor),pipe)
}
// Used only by the restricted --check-control test pipe path.
pub(super) fn send(action:&str,pipe:&str)->io::Result<()>{
    send_inner(action,None,pipe)
}
fn send_inner(action:&str,cursor:Option<&str>,pipe:&str)->io::Result<()>{
    if !super::NAMES.contains(&action){return Err(io::Error::new(io::ErrorKind::InvalidInput,"unknown hotkey"));}
    let command=format!("overlay.hotkey.{action}");
    let body=match cursor{
        Some(cursor)=>serde_json::json!({"v":1,"command":command,"cursor":cursor}),
        None=>serde_json::json!({"v":1,"command":command}),
    };
    let received=exchange(&body.to_string(),pipe,350)?;
    let expected:&[u8]=if action=="OpenShare"{
        b"{\"v\":1,\"ok\":true,\"result\":\"received\",\"mode\":\"toggle\"}\n"
    }else{b"{\"v\":1,\"ok\":true,\"result\":\"received\"}\n"};
    if received != expected {
        return Err(io::Error::new(io::ErrorKind::InvalidData,"Container did not acknowledge hotkey"));
    }
    Ok(())
}
