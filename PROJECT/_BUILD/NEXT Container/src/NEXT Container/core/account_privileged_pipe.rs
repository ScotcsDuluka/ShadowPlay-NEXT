use serde_json::Value;
use std::{
    ffi::c_void,
    io, ptr,
    sync::{
        Arc,
    },
    thread,
};

type H = isize;
#[repr(C)]
struct Security {
    len: u32,
    descriptor: *mut c_void,
    inherit: i32,
}
#[repr(C)]
struct Overlapped {
    internal: usize,
    high: usize,
    offset: u32,
    high_offset: u32,
    event: H,
}
#[link(name = "kernel32")]
extern "system" {
    fn CreateNamedPipeW(
        name: *const u16,
        open: u32,
        mode: u32,
        max: u32,
        out_size: u32,
        in_size: u32,
        timeout: u32,
        sec: *const Security,
    ) -> H;
    fn ConnectNamedPipe(pipe: H, ov: *mut Overlapped) -> i32;
    fn DisconnectNamedPipe(pipe: H) -> i32;
    fn CreateEventW(sec: *const c_void, manual: i32, initial: i32, name: *const u16) -> H;
    fn ResetEvent(event: H) -> i32;
    fn SetEvent(event: H) -> i32;
    fn WaitForMultipleObjects(count: u32, handles: *const H, all: i32, ms: u32) -> u32;
    fn CancelIoEx(handle: H, ov: *mut Overlapped) -> i32;
    fn GetOverlappedResult(handle: H, ov: *mut Overlapped, count: *mut u32, wait: i32) -> i32;
    fn ReadFile(h: H, buf: *mut u8, len: u32, count: *mut u32, ov: *mut Overlapped) -> i32;
    fn WriteFile(h: H, buf: *const u8, len: u32, count: *mut u32, ov: *mut Overlapped) -> i32;
    fn CloseHandle(h: H) -> i32;
    fn LocalFree(p: *mut c_void) -> *mut c_void;
}
#[link(name = "advapi32")]
extern "system" {
    fn ConvertStringSecurityDescriptorToSecurityDescriptorW(
        s: *const u16,
        rev: u32,
        sd: *mut *mut c_void,
        size: *mut u32,
    ) -> i32;
}
struct Handle(H);
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.0);
        }
    }
}
fn io_op(
    pipe: H,
    event: H,
    stop: H,
    ms: u32,
    connect: bool,
    f: impl FnOnce(*mut Overlapped, *mut u32) -> i32,
) -> io::Result<u32> {
    if unsafe { ResetEvent(event) } == 0 {
        return Err(io::Error::last_os_error());
    }
    let mut ov = Overlapped {
        internal: 0,
        high: 0,
        offset: 0,
        high_offset: 0,
        event,
    };
    let mut n = 0;
    if f(&mut ov, &mut n) != 0 {
        return Ok(n);
    }
    let err = io::Error::last_os_error();
    if connect && err.raw_os_error() == Some(535) {
        return Ok(0);
    }
    if err.raw_os_error() != Some(997) {
        return Err(err);
    }
    let wait = unsafe { WaitForMultipleObjects(2, [stop, event].as_ptr(), 0, ms) };
    if wait != 1 {
        // Keep the buffer and OVERLAPPED alive until cancellation completes.
        unsafe {
            CancelIoEx(pipe, &mut ov);
            GetOverlappedResult(pipe, &mut ov, &mut n, 1);
        }
        return Err(io::Error::new(
            if wait == 258 {
                io::ErrorKind::TimedOut
            } else {
                io::ErrorKind::Interrupted
            },
            "pipe wait ended",
        ));
    }
    if unsafe { GetOverlappedResult(pipe, &mut ov, &mut n, 0) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(n)
}

// Only the same interactive user and exact sibling Launcher.exe may send account secrets.
use std::{path::PathBuf,time::{Duration,Instant}};
use super::AccountRuntime;
#[link(name="kernel32")] extern "system" {
 fn OpenProcess(access:u32,inherit:i32,pid:u32)->H;
 fn GetCurrentProcess()->H;
 fn GetCurrentProcessId()->u32;
 fn GetNamedPipeClientProcessId(pipe:H,pid:*mut u32)->i32;
 fn ProcessIdToSessionId(pid:u32,session:*mut u32)->i32;
 fn QueryFullProcessImageNameW(process:H,flags:u32,path:*mut u16,size:*mut u32)->i32;
}
#[link(name="advapi32")] extern "system" {
 fn OpenProcessToken(process:H,access:u32,token:*mut H)->i32;
 fn GetTokenInformation(token:H,class:u32,buf:*mut c_void,size:u32,needed:*mut u32)->i32;
 fn ConvertSidToStringSidW(sid:*const c_void,out:*mut *mut u16)->i32;
}
fn user_sid(process:H)->io::Result<String>{
 let mut token=0;
 if unsafe{OpenProcessToken(process,8,&mut token)}==0{return Err(io::Error::last_os_error())}
 let token=Handle(token); let mut size=0;
 unsafe{GetTokenInformation(token.0,1,ptr::null_mut(),0,&mut size);}
 if !(16..=4096).contains(&size){return Err(io::Error::new(io::ErrorKind::InvalidData,"token user size"))}
 let mut data=vec![0usize; (size as usize+std::mem::size_of::<usize>()-1)/std::mem::size_of::<usize>()];
 if unsafe{GetTokenInformation(token.0,1,data.as_mut_ptr().cast(),size,&mut size)}==0{return Err(io::Error::last_os_error())}
 let mut sid=ptr::null_mut();
 if unsafe{ConvertSidToStringSidW(data[0] as *const c_void,&mut sid)}==0{return Err(io::Error::last_os_error())}
 let mut len=0;unsafe{while len<256&&*sid.add(len)!=0{len+=1;}}
 let result=unsafe{String::from_utf16_lossy(std::slice::from_raw_parts(sid,len))};unsafe{LocalFree(sid.cast());}
 if !result.starts_with("S-1-")||!result.bytes().all(|b|b==b'S'||b==b'-'||b.is_ascii_digit()){return Err(io::Error::new(io::ErrorKind::InvalidData,"invalid SID"))}Ok(result)
}
fn session(pid:u32)->io::Result<u32>{let mut s=0;if unsafe{ProcessIdToSessionId(pid,&mut s)}==0{Err(io::Error::last_os_error())}else{Ok(s)}}
fn expected_launcher()->io::Result<PathBuf>{
 let exe=std::env::current_exe()?;
 let root=exe.parent().and_then(|p|p.parent()).ok_or_else(||io::Error::new(io::ErrorKind::NotFound,"build root"))?;
 Ok(root.join("Launcher.exe"))
}
fn peer_path(pipe:H,sid:&str,own_session:u32)->Option<PathBuf>{
 let mut pid=0;if unsafe{GetNamedPipeClientProcessId(pipe,&mut pid)}==0||pid==0||session(pid).ok()!=Some(own_session){return None}
 let raw=unsafe{OpenProcess(0x1000,0,pid)};if raw==0{return None}let h=Handle(raw);
 if user_sid(h.0).ok().as_deref()!=Some(sid){return None}
 let mut path=vec![0u16;32768];let mut size=path.len() as u32;
 if unsafe{QueryFullProcessImageNameW(h.0,0,path.as_mut_ptr(),&mut size)}==0{return None}
 let path=String::from_utf16_lossy(&path[..size as usize]);
 Some(PathBuf::from(path))
}
const MAX:usize=32768;
fn wide(s:&str)->Vec<u16>{s.encode_utf16().chain(Some(0)).collect()}
fn event()->io::Result<Handle>{let h=unsafe{CreateEventW(ptr::null(),1,0,ptr::null())};if h==0{Err(io::Error::last_os_error())}else{Ok(Handle(h))}}
pub(in super::super) struct AccountPipe{stop:Arc<Handle>,worker:Option<thread::JoinHandle<()>>}
impl Drop for AccountPipe {fn drop(&mut self){unsafe{SetEvent(self.stop.0);}if let Some(w)=self.worker.take(){let _=w.join();}}}
impl AccountPipe{
 pub(in super::super) fn start(account:Arc<AccountRuntime>)->io::Result<Self>{
  let sid=user_sid(unsafe{GetCurrentProcess()})?;
  let own_session=session(unsafe{GetCurrentProcessId()})?;
  if own_session==0{return Err(io::Error::new(io::ErrorKind::PermissionDenied,"desktop user only"))}
  let expected=expected_launcher()?;
  Self::bind(account,&format!(r"\\.\pipe\Duluka.ShadowPlay.Next.Account.v1.{own_session}"),expected,sid,own_session)
 }
 fn bind(account:Arc<AccountRuntime>,pipe_name:&str,expected:PathBuf,sid:String,own_session:u32)->io::Result<Self>{
  // The client access mask excludes FILE_CREATE_PIPE_INSTANCE. One server instance,
  // reused only after disconnect; reject remote clients even if they hold a matching SID.
  let name=wide(pipe_name);
  let sddl=wide(&format!("D:P(A;;0x12019B;;;{sid})S:(ML;;NW;;;ME)"));let mut descriptor=ptr::null_mut();
  if unsafe{ConvertStringSecurityDescriptorToSecurityDescriptorW(sddl.as_ptr(),1,&mut descriptor,ptr::null_mut())}==0{return Err(io::Error::last_os_error())}
  let sa=Security{len:std::mem::size_of::<Security>()as u32,descriptor,inherit:0};
  let h=unsafe{CreateNamedPipeW(name.as_ptr(),0x40080003,0x8,1,MAX as u32,MAX as u32,0,&sa)};
  let error=io::Error::last_os_error();unsafe{LocalFree(descriptor);}if h == -1{return Err(error)} let pipe=Handle(h);
  let stop=Arc::new(event()?);let ready=event()?;let halt=stop.clone();
  let worker=thread::Builder::new().name("spn-account-private-pipe".into()).spawn(move||{ let pipe=pipe; let ready=ready;
   loop{
    if io_op(pipe.0,ready.0,halt.0,u32::MAX,true,|ov,_|unsafe{ConnectNamedPipe(pipe.0,ov)}).is_err(){break}
    if let Some(peer)=peer_path(pipe.0,&sid,own_session){let launcher=peer.to_string_lossy().eq_ignore_ascii_case(&expected.to_string_lossy());if launcher||account.setup_peer_candidate(&peer){let _=serve_one(pipe.0,ready.0,halt.0,&account,&peer,launcher,own_session);}}
    unsafe{DisconnectNamedPipe(pipe.0);}
    if unsafe{WaitForMultipleObjects(1,[halt.0].as_ptr(),0,0)}==0{break;}
   }
  })?;
  Ok(Self{stop,worker:Some(worker)})
 }
}
fn remaining(until:Instant)->io::Result<u32>{let t=until.saturating_duration_since(Instant::now()).as_millis();if t==0{Err(io::ErrorKind::TimedOut.into())}else{Ok(t.min(u32::MAX as u128)as u32)}}
fn read_exact(pipe:H,ready:H,stop:H,until:Instant,mut buf:&mut [u8])->io::Result<()>{
 while !buf.is_empty(){let n=io_op(pipe,ready,stop,remaining(until)?,false,|ov,count|unsafe{ReadFile(pipe,buf.as_mut_ptr(),buf.len()as u32,count,ov)})?as usize;if n==0||n>buf.len(){return Err(io::ErrorKind::UnexpectedEof.into())}buf=&mut buf[n..];}Ok(())
}
fn write_all(pipe:H,ready:H,stop:H,until:Instant,mut buf:&[u8])->io::Result<()>{
 while !buf.is_empty(){let n=io_op(pipe,ready,stop,remaining(until)?,false,|ov,count|unsafe{WriteFile(pipe,buf.as_ptr(),buf.len()as u32,count,ov)})?as usize;if n==0||n>buf.len(){return Err(io::ErrorKind::WriteZero.into())}buf=&buf[n..];}Ok(())
}
fn client_pipe_alive(pipe:H)->bool{
 #[link(name="kernel32")]extern "system"{fn PeekNamedPipe(pipe:H,buffer:*mut c_void,buffer_size:u32,read:*mut u32,available:*mut u32,left:*mut u32)->i32;}
 let mut available=0;
 unsafe{PeekNamedPipe(pipe,ptr::null_mut(),0,ptr::null_mut(),&mut available,ptr::null_mut())!=0}
}
fn launcher_wait_handle(pipe:H,expected:&PathBuf)->Option<std::os::windows::io::OwnedHandle>{
 use std::os::windows::io::FromRawHandle;
 let mut pid=0;if unsafe{GetNamedPipeClientProcessId(pipe,&mut pid)}==0||pid==0||session(pid).ok()!=session(unsafe{GetCurrentProcessId()}).ok(){return None}
 let raw=unsafe{OpenProcess(0x101000,0,pid)};if raw==0{return None}
 let owned=unsafe{std::os::windows::io::OwnedHandle::from_raw_handle(raw as *mut c_void)};
 let mut path=vec![0u16;32768];let mut size=path.len() as u32;
 if unsafe{QueryFullProcessImageNameW(raw,0,path.as_mut_ptr(),&mut size)}==0{return None}
 let actual=String::from_utf16_lossy(&path[..size as usize]);if !actual.eq_ignore_ascii_case(&expected.to_string_lossy()){return None}
 Some(owned)
}
fn serve_one(pipe:H,ready:H,stop:H,account:&Arc<AccountRuntime>,peer:&PathBuf,launcher:bool,session:u32)->io::Result<()>{
 let until=Instant::now()+Duration::from_secs(5);let mut header=[0;4];read_exact(pipe,ready,stop,until,&mut header)?;
 let len=u32::from_le_bytes(header)as usize;if len==0||len>MAX{return Err(io::ErrorKind::InvalidData.into())}
 let mut body=vec![0;len];let got=read_exact(pipe,ready,stop,until,&mut body);
 let parsed=got.and_then(|_|serde_json::from_slice::<Value>(&body).map_err(|_|io::ErrorKind::InvalidData.into()));body.fill(0);
 let was_install=launcher&&parsed.as_ref().is_ok_and(|v|v["command"]=="setup_install"); let was_retire=!launcher&&parsed.as_ref().is_ok_and(|v|v["command"]=="setup_retire"); let response=match parsed{Ok(v) if launcher&&v["command"]=="setup_install"=>match launcher_wait_handle(pipe,peer){Some(h)=>account.setup_install(v,session,h,||client_pipe_alive(pipe)),None=>serde_json::json!({"ok":false,"error":"launcher_identity_unverified"})},Ok(v) if launcher&&v["command"]=="setup_prepare"=>account.setup_prepare(v,session),Ok(v) if launcher&&!matches!(v["command"].as_str(),Some("setup_install"|"setup_redeem"|"setup_retire"))=>account.private_request(v),Ok(v) if !launcher&&v["command"]=="setup_redeem"=>account.setup_redeem(v,session,peer),Ok(v) if !launcher&&v["command"]=="setup_retire"=>account.setup_retire(v,session,peer),_=>serde_json::json!({"ok":false,"error":"unauthorized_request"})};
 let retiring=was_retire&&response["ok"]==true&&response["body"]["retiring"]==true; let mut bytes=serde_json::to_vec(&response).map_err(|_|io::ErrorKind::InvalidData)?;
 if bytes.len()>MAX{return Err(io::ErrorKind::InvalidData.into())}let size=(bytes.len()as u32).to_le_bytes();
 let until=Instant::now()+Duration::from_secs(5);let written=write_all(pipe,ready,stop,until,&size).and_then(|_|write_all(pipe,ready,stop,until,&bytes));bytes.fill(0);
 // Keep the connection alive until the client has consumed the response and closed.
 // DisconnectNamedPipe would otherwise discard an unread response. Never block indefinitely.
 if was_install&&response["ok"]==true&&response["body"]["accepted"]==true{
      let mut ack=[0u8;43];let token=response["body"]["receiptToken"].as_str().unwrap_or("");let received=token.len()==43&&written.is_ok()&&read_exact(pipe,ready,stop,Instant::now()+Duration::from_secs(3),&mut ack).is_ok()&&ack.as_slice()==token.as_bytes();
      if let Some(epoch)=response["body"]["generation"].as_u64(){account.setup_dispatch_receipt(epoch,received);}
  }else if retiring{
      let epoch=response["body"]["retirementEpoch"].as_u64();
      let mut ack=[0u8;43];
      let token=response["body"]["receiptToken"].as_str().unwrap_or("");let received=token.len()==43&&written.is_ok()&&read_exact(pipe,ready,stop,Instant::now()+Duration::from_secs(5),&mut ack).is_ok()&&ack.as_slice()==token.as_bytes();
      if let Some(epoch)=epoch{account.retirement_reply_received(epoch,received);}
  }else if written.is_ok(){let mut ignored=[0u8;1];let _=read_exact(pipe,ready,stop,Instant::now()+Duration::from_secs(5),&mut ignored);}
 
 written
}


#[cfg(test)]mod tests{
 use super::*;
 #[link(name="kernel32")]extern "system"{fn CreateFileW(path:*const u16,access:u32,share:u32,sec:*const c_void,creation:u32,flags:u32,template:H)->H;}
 #[test]fn isolated_pipe_framing_and_reject_wrong_image(){
  let root=std::env::temp_dir().join(format!("account-pipe-test-disabled-{}",std::process::id()));
  let owner=Arc::new(AccountRuntime::start(root));
  let sid=user_sid(unsafe{GetCurrentProcess()}).unwrap();let sess=session(unsafe{GetCurrentProcessId()}).unwrap();
  let name=format!(r"\\.\pipe\Duluka.ShadowPlay.Next.Account.fixture.{}",std::process::id());let path=std::env::current_exe().unwrap();
  let server=AccountPipe::bind(owner.clone(),&name,path,sid.clone(),sess).unwrap();
  let open=|name:&str|{let h=unsafe{CreateFileW(wide(name).as_ptr(),0x12019B,0,ptr::null(),3,0,0)};assert_ne!(h,-1,"open: {}",io::Error::last_os_error());Handle(h)};
  let h=open(&name);let body=br#"{"v":1,"command":"status","payload":{}}"#;let frame=[&(body.len()as u32).to_le_bytes()[..],body].concat();let mut n=0;
  assert_ne!(unsafe{WriteFile(h.0,frame.as_ptr(),frame.len()as u32,&mut n,ptr::null_mut())},0);assert_eq!(n as usize,frame.len());
  let mut header=[0;4];assert_ne!(unsafe{ReadFile(h.0,header.as_mut_ptr(),4,&mut n,ptr::null_mut())},0);assert_eq!(n,4);
  let len=u32::from_le_bytes(header);assert!(len<32768);let mut data=vec![0u8;len as usize];assert_ne!(unsafe{ReadFile(h.0,data.as_mut_ptr(),len,&mut n,ptr::null_mut())},0);let v:Value=serde_json::from_slice(&data[..n as usize]).unwrap();assert_eq!(v["ok"],true);assert_eq!(v["body"]["state"],"disabled");
  drop(h);drop(server);
  let wrong_name=format!("{name}.wrong");let wrong=AccountPipe::bind(owner,&wrong_name,PathBuf::from(r"C:\wrong\Launcher.exe"),sid,sess).unwrap();let h=open(&wrong_name);let _=unsafe{WriteFile(h.0,frame.as_ptr(),frame.len()as u32,&mut n,ptr::null_mut())};assert_eq!(unsafe{ReadFile(h.0,header.as_mut_ptr(),4,&mut n,ptr::null_mut())},0);drop(h);drop(wrong);
 }
}




