// A deliberately narrow, interactive-user-only restart action. No caller-provided
// PIDs, arguments, commands, elevation, shell execution, or force termination.
use serde_json::{json,Value};
use std::{ffi::{c_void,OsStr},fs::{self,OpenOptions},mem::{size_of,zeroed},os::windows::{ffi::OsStrExt,fs::{MetadataExt,OpenOptionsExt}},path::{Path,PathBuf},ptr::{null,null_mut},sync::Mutex};
type Reply=(u16,Value);
type Handle=isize;
const QUERY:u32=0x1000;
const SYNCHRONIZE:u32=0x00100000;
const WAIT_OBJECT_0:u32=0;
const WAIT_TIMEOUT:u32=258;
static RESTART:Mutex<()>=Mutex::new(());
#[repr(C)] struct ProcessEntry {size:u32,usage:u32,pid:u32,heap:usize,module:u32,threads:u32,parent:u32,priority:i32,flags:u32,exe:[u16;260]}
#[repr(C)] struct SidAttributes {sid:*mut c_void,attributes:u32}
#[repr(C)] struct UnicodeString {length:u16,maximum:u16,buffer:*const u16}
#[repr(C)] struct StartupInfo {cb:u32,reserved:*mut u16,desktop:*mut u16,title:*mut u16,x:u32,y:u32,xsize:u32,ysize:u32,xcount:u32,ycount:u32,fill:u32,flags:u32,show:u16,reserved2:u16,reserved_ptr:*mut u8,stdin:Handle,stdout:Handle,stderr:Handle}
#[repr(C)] struct ProcessInfo {process:Handle,thread:Handle,pid:u32,tid:u32}
#[link(name="kernel32")] extern "system" {
    fn CreateToolhelp32Snapshot(flags:u32,pid:u32)->Handle;
    fn Process32FirstW(snapshot:Handle,entry:*mut ProcessEntry)->i32;
    fn Process32NextW(snapshot:Handle,entry:*mut ProcessEntry)->i32;
    fn GetLastError()->u32;
    fn GetCurrentProcess()->Handle;
    fn GetCurrentProcessId()->u32;
    fn CloseHandle(h:*mut c_void)->i32;
    fn OpenProcess(access:u32,inherit:i32,pid:u32)->Handle;
    fn QueryFullProcessImageNameW(h:Handle,flags:u32,buf:*mut u16,len:*mut u32)->i32;
    fn ProcessIdToSessionId(pid:u32,session:*mut u32)->i32;
    fn WaitForSingleObject(h:*mut c_void,ms:u32)->u32;
    fn CreateProcessW(application:*const u16,command:*mut u16,process_attributes:*const c_void,thread_attributes:*const c_void,inherit:i32,flags:u32,environment:*const c_void,current_dir:*const u16,startup:*mut StartupInfo,info:*mut ProcessInfo)->i32;
}
#[link(name="advapi32")] extern "system" {
    fn OpenProcessToken(process:Handle,access:u32,token:*mut Handle)->i32;
    fn GetTokenInformation(token:Handle,kind:u32,data:*mut c_void,length:u32,needed:*mut u32)->i32;
    fn EqualSid(a:*const c_void,b:*const c_void)->i32;
    fn IsTokenRestricted(token:Handle)->i32;
    fn GetSidSubAuthorityCount(sid:*const c_void)->*const u8;
    fn GetSidSubAuthority(sid:*const c_void,index:u32)->*const u32;
}
#[link(name="user32")] extern "system" {
    fn EnumWindows(cb:extern "system" fn(isize,isize)->i32,data:isize)->i32;
    fn GetWindowThreadProcessId(w:isize,pid:*mut u32)->u32;
    fn IsWindowVisible(w:isize)->i32;
    fn GetWindow(w:isize,cmd:u32)->isize;
    fn PostMessageW(w:isize,msg:u32,wparam:usize,lparam:isize)->i32;
}
#[link(name="ntdll")] extern "system" {
    fn NtQueryInformationProcess(process:Handle,class:u32,data:*mut c_void,length:u32,needed:*mut u32)->i32;
}
struct Owned(Handle);
impl Drop for Owned {fn drop(&mut self){unsafe{CloseHandle(self.0 as *mut c_void);}}}
fn fail(status:u16,code:&str,message:&str)->Reply {(status,json!({"error":message,"code":code,"restarted":false}))}
fn parse(body:&[u8])->Option<String>{
    if body.len()>8192{return None}
    let v:Value=serde_json::from_slice(body).ok()?;let obj=v.as_object()?;
    if obj.len()!=2||obj.get("confirmed")?.as_bool()!=Some(true){return None}
    let s=obj.get("exePath")?.as_str()?;
    let b=s.as_bytes();
    if !(7..=512).contains(&b.len())||!b[0].is_ascii_alphabetic()||b[1]!=b':'||!matches!(b[2],b'\\'|b'/')||!s.to_ascii_lowercase().ends_with(".exe")||s.chars().any(char::is_control)||s[2..].contains(':') {return None}
    // Refuse relative segments, ADS and DOS device-style inputs before touching any process.
    if Path::new(s).components().any(|c|matches!(c,std::path::Component::ParentDir|std::path::Component::CurDir)){return None}
    Some(s.to_owned())
}
fn canonical(path:&Path)->Option<PathBuf> {
    let meta=fs::symlink_metadata(path).ok()?;
    if !meta.is_file() || meta.file_attributes()&0x400!=0{return None}
    let resolved=fs::canonicalize(path).ok()?;
    // Reject UNC/mapped-network or non-drive paths; exact local file only.
    let display=resolved.to_str()?.as_bytes();
    if display.len()<7||!display.starts_with(br"\\?\")||!display[4].is_ascii_alphabetic()||display[5]!=b':'||display[6]!=b'\\'{return None}
    Some(resolved)
}
fn equal_path(a:&Path,b:&Path)->bool {a.to_string_lossy().eq_ignore_ascii_case(&b.to_string_lossy())}
fn session(pid:u32)->Option<u32>{let mut s=0;unsafe{(ProcessIdToSessionId(pid,&mut s)!=0).then_some(s)}}
fn image(process:Handle)->Option<PathBuf>{
    let mut buf=vec![0u16;32768];let mut size=buf.len() as u32;
    if unsafe{QueryFullProcessImageNameW(process,0,buf.as_mut_ptr(),&mut size)}==0{return None}
    Some(PathBuf::from(String::from_utf16(buf.get(..size as usize)?).ok()?))
}
fn token(process:Handle)->Option<Owned>{let mut t=0;unsafe{(OpenProcessToken(process,8,&mut t)!=0 && t!=0).then_some(Owned(t))}}
fn token_info(t:Handle,kind:u32)->Option<Vec<usize>> {
    let mut needed=0;
    unsafe {GetTokenInformation(t,kind,null_mut(),0,&mut needed);}
    if needed==0||needed>65536{return None}
    let mut data=vec![0usize;(needed as usize+size_of::<usize>()-1)/size_of::<usize>()];
    if unsafe{GetTokenInformation(t,kind,data.as_mut_ptr().cast(),(data.len()*size_of::<usize>()) as u32,&mut needed)}==0{return None}
    Some(data)
}
fn sid(data:&[usize])->Option<*const c_void>{if data.len()*size_of::<usize>()<size_of::<SidAttributes>(){return None}let s=unsafe{(*(data.as_ptr() as *const SidAttributes)).sid};(!s.is_null()).then_some(s.cast_const())}
fn medium_token(t:Handle)->bool {
    // Only an ordinary non-elevated interactive medium-integrity desktop process.
    if unsafe{IsTokenRestricted(t)}!=0{return false}
    let Some(app_container)=token_info(t,29) else{return false};if app_container.first().copied()!=Some(0){return false}
    let Some(elevation)=token_info(t,20) else{return false};
    if elevation.first().copied()!=Some(0){return false}
    let Some(label)=token_info(t,25) else{return false};let Some(s)=sid(&label) else{return false};
    unsafe {let count=GetSidSubAuthorityCount(s);if count.is_null()||*count==0{return false}let rid=GetSidSubAuthority(s,(*count-1) as u32);!rid.is_null()&&*rid==0x2000}
}
pub(super) fn ordinary_interactive_user()->bool {
    let pid=unsafe{GetCurrentProcessId()};
    session(pid).is_some_and(|id|id!=0)&&token(unsafe{GetCurrentProcess()}).is_some_and(|t|medium_token(t.0))
}
fn same_identity(process:Handle,ours:Handle)->bool {
    let Some(target)=token(process) else{return false};
    if !medium_token(target.0)||!medium_token(ours){return false}
    if token_info(target.0,18).and_then(|v|v.first().copied())!=token_info(ours,18).and_then(|v|v.first().copied()){return false}
    let (Some(a),Some(b))=(token_info(ours,1),token_info(target.0,1)) else{return false};
    let (Some(a),Some(b))=(sid(&a),sid(&b)) else{return false};
    unsafe{EqualSid(a,b)!=0}
}
fn candidates(path:&Path,session_id:u32)->Option<Vec<(u32,Owned)>>{
    let snapshot=unsafe{CreateToolhelp32Snapshot(2,0)};
    if snapshot== -1||snapshot==0{return None}
    let snap=Owned(snapshot);let mut entry:ProcessEntry=unsafe{zeroed()};entry.size=size_of::<ProcessEntry>() as u32;
    if unsafe{Process32FirstW(snap.0,&mut entry)}==0{return None}
    let name=path.file_name()?.to_str()?;let mut matches=Vec::new();
    loop {
        let n=entry.exe.iter().position(|c|*c==0).unwrap_or(entry.exe.len());
        if String::from_utf16_lossy(&entry.exe[..n]).eq_ignore_ascii_case(name) {
            // An inaccessible same-name process in the desktop session makes identity ambiguous.
            let target_session=session(entry.pid)?;
            if target_session==session_id {
                let h=unsafe{OpenProcess(QUERY|SYNCHRONIZE,0,entry.pid)};
                if h==0{return None}
                let process=Owned(h);let exe=image(h)?;
                if equal_path(&canonical(&exe)?,path){matches.push((entry.pid,process))}
            }
        }
        if unsafe{Process32NextW(snap.0,&mut entry)}==0 {
            if unsafe{GetLastError()}!=18{return None}break
        }
    }
    Some(matches)
}
extern "system" fn collect_window(w:isize,data:isize)->i32 {
    let pair=unsafe{&mut *(data as *mut (u32,Vec<isize>))};
    let mut pid=0;unsafe{GetWindowThreadProcessId(w,&mut pid);}
    if pid==pair.0 && unsafe{IsWindowVisible(w)!=0 && GetWindow(w,4)==0}{pair.1.push(w)}
    1
}
fn main_window(pid:u32)->Option<isize>{
    let mut data=(pid,Vec::new());if unsafe{EnumWindows(collect_window,(&mut data as *mut _) as isize)}==0{return None}
    if data.1.len()==1{Some(data.1[0])}else{None}
}
fn original_command(process:Handle)->Option<Vec<u16>>{
    // ProcessCommandLineInformation (class 60): OS returns a copied UNICODE_STRING.
    // Strict bounds and pointer validation; no WMI, powershell, or remote memory writes.
    let mut required=0u32;unsafe{NtQueryInformationProcess(process,60,null_mut(),0,&mut required);}
    if !(size_of::<UnicodeString>() as u32..=131072).contains(&required){return None}
    let mut storage=vec![0usize;(required as usize+size_of::<usize>()-1)/size_of::<usize>()];
    if unsafe{NtQueryInformationProcess(process,60,storage.as_mut_ptr().cast(),(storage.len()*size_of::<usize>()) as u32,&mut required)}<0{return None}
    let raw=unsafe{&*(storage.as_ptr() as *const UnicodeString)};
    let start=storage.as_ptr() as usize;let end=start.checked_add(storage.len()*size_of::<usize>())?;let address=raw.buffer as usize;let len=raw.length as usize;
    if len==0||len%2!=0||len>65532||raw.maximum<raw.length||address%2!=0||address<start+size_of::<UnicodeString>()||address.checked_add(len)?>end{return None}
    let mut command=unsafe{std::slice::from_raw_parts(raw.buffer,len/2)}.to_vec();
    if command.contains(&0){return None}command.push(0);Some(command)
}
fn wide(s:&OsStr)->Vec<u16>{s.encode_wide().chain(std::iter::once(0)).collect()}
pub(super) fn restart(body:&[u8],profile_exists:impl Fn(&str)->Option<bool>)->Reply {
    let Some(saved_path)=parse(body) else{return fail(400,"confirmation_required","A confirmed restart and an exact executable path are required.")};
    let _guard=match RESTART.try_lock(){Ok(lock)=>lock,Err(_)=>return fail(409,"restart_busy","Another restart is already in progress.")};
    match profile_exists(&saved_path){Some(true)=>{},Some(false)=>return fail(404,"profile_not_found","The saved game profile no longer exists."),None=>return fail(503,"profile_unavailable","Could not verify the saved profile.")}
    let Some(path)=canonical(Path::new(&saved_path)) else{return fail(409,"executable_unavailable","The saved executable is unavailable.")};
    // Keep a read handle with no write/delete sharing through launch; refuse files that cannot be pinned.
    let _pinned=match OpenOptions::new().read(true).share_mode(1).open(&path){Ok(f)=>f,Err(_)=>return fail(409,"executable_unavailable","Could not safely pin the executable. No process was closed.")};
    let own=unsafe{GetCurrentProcessId()};
    let Some(desktop)=session(own).filter(|id|*id!=0) else{return fail(403,"interactive_user_required","Restart is only allowed in the interactive user session.")};
    let Some(ours)=token(unsafe{GetCurrentProcess()}) else{return fail(403,"interactive_user_required","Could not verify the interactive user.")};
    if !medium_token(ours.0){return fail(403,"ordinary_user_required","Restart is unavailable for elevated or restricted user contexts.")}
    let Some(mut found)=candidates(&path,desktop) else{return fail(409,"ambiguous_process","Could not safely verify the running executable.")};
    if found.len()!=1{return fail(409,"ambiguous_process","Exactly one matching process must be running. No process was closed.")}
    let (pid,process)=found.pop().unwrap();
    if pid==own||!same_identity(process.0,ours.0){return fail(403,"process_identity_mismatch","The game is not running as the same ordinary interactive user.")}
    let Some(window)=main_window(pid) else{return fail(409,"ambiguous_window","Exactly one visible game window is required. No process was closed.")};
    let Some(mut command)=original_command(process.0) else{return fail(409,"arguments_unavailable","Could not recover the original launch arguments. No process was closed.")};
    let Some(parent)=path.parent() else{return fail(409,"executable_unavailable","Could not establish the executable directory.")};
    let application=wide(path.as_os_str());let cwd=wide(parent.as_os_str());
    // Recheck pinned process/window immediately before WM_CLOSE; never kill.
    if unsafe{WaitForSingleObject(process.0 as *mut c_void,0)}!=WAIT_TIMEOUT||main_window(pid)!=Some(window)||!same_identity(process.0,ours.0){return fail(409,"process_changed","The process changed; no restart was attempted.")}
    if unsafe{PostMessageW(window,0x0010,0,0)}==0{return fail(409,"graceful_close_failed","The game did not accept a graceful close. It was not force-terminated.")}
    if unsafe{WaitForSingleObject(process.0 as *mut c_void,15000)}!=WAIT_OBJECT_0{return fail(409,"close_timeout","The game did not exit within 15 seconds. It was not force-terminated.")}
    // Refuse auto-respawn/duplicate and a changed file/profile. No fallback launch path.
    if !matches!(candidates(&path,desktop),Some(ref matches) if matches.is_empty()) || !canonical(Path::new(&saved_path)).is_some_and(|p|equal_path(&p,&path)) || profile_exists(&saved_path)!=Some(true){
        return fail(409,"relaunch_blocked","The original game closed, but a safe relaunch could not be established. Open it manually.")
    }
    let mut startup:StartupInfo=unsafe{zeroed()};startup.cb=size_of::<StartupInfo>() as u32;
    let mut info:ProcessInfo=unsafe{zeroed()};
    // lpApplicationName is fixed and the original raw UTF-16 command line is
    // preserved verbatim; CreateProcessW does not invoke a command shell.
    if unsafe{CreateProcessW(application.as_ptr(),command.as_mut_ptr(),null(),null(),0,0,null(),cwd.as_ptr(),&mut startup,&mut info)}==0{
        return fail(500,"relaunch_failed","The original game closed, but relaunch failed. Open it manually.")
    }
    let new_pid=info.pid;drop(Owned(info.process));drop(Owned(info.thread));
    (200,json!({"restarted":true,"oldPid":pid,"newPid":new_pid}))
}
#[cfg(test)]mod tests{
    use super::*;
    #[test]fn confirmed_exact_path_only(){
        assert_eq!(parse(br#"{"exePath":"C:/Games/Game.exe","confirmed":true}"#).as_deref(),Some("C:/Games/Game.exe"));
        for b in [br#"{"exePath":"C:/Games/Game.exe"}"#.as_slice(),br#"{"exePath":"C:/Games/Game.exe","confirmed":false}"#,br#"{"exePath":"C:/Games/Game.exe","confirmed":true,"args":[]}"#,br#"{"exePath":"C:/Games/../Game.exe","confirmed":true}"#,br#"{"exePath":"//server/Game.exe","confirmed":true}"#,br#"{"exePath":"C:/Games/Game.exe:other.exe","confirmed":true}"#]{assert!(parse(b).is_none());}
    }
    #[test]fn malformed_restart_has_no_process_side_effects(){assert_eq!(restart(b"{}",|_|panic!("malformed must never reach profile resolver")).0,400);}
    #[test]fn missing_profile_never_reaches_process_control(){assert_eq!(restart(br#"{"exePath":"C:/Games/Game.exe","confirmed":true}"#,|_|Some(false)).0,404);}
    #[test]fn native_command_line_is_readable_without_touching_other_processes(){let p=unsafe{GetCurrentProcess()};let command=original_command(p).expect("own command line");assert_eq!(command.last(),Some(&0));assert!(command.len()>1);}
}
