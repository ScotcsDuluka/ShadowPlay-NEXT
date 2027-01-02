// Read-only observer candidate. NOT an authorization boundary, NOT wired into
// Setup. No caller-provided SID, process ID, executable path or session input.
// No token mutation, credential access, elevation, IPC or system changes.
#![cfg(windows)]
use std::{ffi::c_void, io, mem, ptr};

type H = *mut c_void;
type R<T> = Result<T, Box<dyn std::error::Error>>;
const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
const SYNCHRONIZE: u32 = 0x0010_0000;
const TOKEN_QUERY: u32 = 8;
const WAIT_TIMEOUT: u32 = 258;
const MEDIUM_INTEGRITY: u32 = 0x2000;
const HIGH_INTEGRITY: u32 = 0x3000;
const SYSTEM_INTEGRITY: u32 = 0x4000;

#[link(name="kernel32")] unsafe extern "system" {
    fn GetCurrentProcess() -> H;
    fn GetCurrentProcessId() -> u32;
    fn ProcessIdToSessionId(pid:u32, session:*mut u32) -> i32;
    fn OpenProcess(access:u32, inherit:i32, pid:u32) -> H;
    fn QueryFullProcessImageNameW(process:H, flags:u32, path:*mut u16, length:*mut u32) -> i32;
    fn GetWindowsDirectoryW(path:*mut u16, length:u32) -> u32;
    fn WaitForSingleObject(handle:H, ms:u32) -> u32;
    fn CloseHandle(handle:H) -> i32;
    fn LocalFree(handle:H) -> H;
}
#[link(name="user32")] unsafe extern "system" {
    fn GetShellWindow() -> H;
    fn GetWindowThreadProcessId(window:H, pid:*mut u32) -> u32;
}
#[link(name="advapi32")] unsafe extern "system" {
    fn OpenProcessToken(process:H, access:u32, token:*mut H) -> i32;
    fn GetTokenInformation(token:H, class:u32, data:H, size:u32, required:*mut u32) -> i32;
    fn ConvertSidToStringSidW(sid:H, text:*mut *mut u16) -> i32;
    fn ConvertStringSidToSidW(text:*const u16, sid:*mut H) -> i32;
    fn IsValidSid(sid:H) -> i32;
    fn GetLengthSid(sid:H) -> u32;
    fn EqualSid(a:H,b:H) -> i32;
    fn GetSidSubAuthorityCount(sid:H) -> *mut u8;
    fn GetSidSubAuthority(sid:H,index:u32) -> *mut u32;
}

struct Handle(H);
impl Drop for Handle {fn drop(&mut self){unsafe{CloseHandle(self.0);}}}
struct Local(H);
impl Drop for Local {fn drop(&mut self){unsafe{LocalFree(self.0);}}}

fn fail(s:&str)->Box<dyn std::error::Error>{io::Error::other(s).into()}
fn os_error(stage:&str)->Box<dyn std::error::Error>{
    let error=io::Error::last_os_error();
    fail(&format!("{stage}: {error}"))
}
fn process_session(pid:u32)->R<u32>{
    let mut session=0;
    if unsafe{ProcessIdToSessionId(pid,&mut session)}==0{return Err(os_error("Process session"))}
    if session==0{return Err(fail("Session 0 is not an interactive desktop"))}
    Ok(session)
}
fn token(process:H)->R<Handle>{
    let mut t=ptr::null_mut();
    if unsafe{OpenProcessToken(process,TOKEN_QUERY,&mut t)}==0{return Err(os_error("Token query"))}
    Ok(Handle(t))
}
fn scalar(t:&Handle,class:u32)->R<u32>{
    let(mut v,mut required)=(0u32,0u32);
    if unsafe{GetTokenInformation(t.0,class,(&mut v as *mut u32).cast(),4,&mut required)}==0{
        return Err(os_error("Token scalar"))
    }
    if required!=4{return Err(fail("Unexpected token scalar size"))}
    Ok(v)
}

struct TokenBuffer{words:Vec<usize>,bytes:usize}
impl TokenBuffer {
    fn read(t:&Handle,class:u32)->R<Self>{
        let mut n=0u32;
        let result=unsafe{GetTokenInformation(t.0,class,ptr::null_mut(),0,&mut n)};
        if result!=0 || !(mem::size_of::<usize>() as u32..=1_048_576).contains(&n){
            return Err(fail("Invalid token information buffer size"))
        }
        let mut words=vec![0usize;(n as usize).div_ceil(mem::size_of::<usize>())];
        let cap=n;
        if unsafe{GetTokenInformation(t.0,class,words.as_mut_ptr().cast(),cap,&mut n)}==0{
            return Err(os_error("Token information"))
        }
        if n==0||n>cap{return Err(fail("Unexpected token information length"))}
        Ok(Self{words,bytes:n as usize})
    }
    fn contains(&self,address:usize,length:usize)->bool{
        address>=self.words.as_ptr() as usize
        && address.checked_add(length).is_some_and(|end|end<=self.words.as_ptr() as usize+self.bytes)
    }
    fn checked_sid(&self,s:H)->R<H>{
        if s.is_null()||!self.contains(s as usize,8){return Err(fail("Token SID is outside its buffer"))}
        let subs=unsafe{*((s as *const u8).add(1))}as usize;
        if subs>15||!self.contains(s as usize,8+4*subs)||unsafe{IsValidSid(s)}==0{
            return Err(fail("Invalid token SID"))
        }
        if unsafe{GetLengthSid(s)}as usize!=8+4*subs{return Err(fail("Invalid token SID length"))}
        Ok(s)
    }
    fn first_sid(&self)->R<H>{
        if self.bytes<mem::size_of::<SidAndAttributes>(){return Err(fail("Token SID record too short"))}
        self.checked_sid(unsafe{(*self.words.as_ptr().cast::<SidAndAttributes>()).sid})
    }
}
#[repr(C)] struct SidAndAttributes{sid:H,attributes:u32}
#[repr(C)] struct TokenGroups{count:u32,first:SidAndAttributes}

fn sid_string(s:H)->R<String>{
    let mut raw=ptr::null_mut();
    if unsafe{ConvertSidToStringSidW(s,&mut raw)}==0{return Err(os_error("Token account SID"))}
    if raw.is_null(){return Err(fail("No token SID string"))}
    let _guard=Local(raw.cast());
    let mut n=0usize;
    while n<256&&unsafe{*raw.add(n)}!=0{n+=1}
    if n==256{return Err(fail("Token SID string too long"))}
    Ok(String::from_utf16(unsafe{std::slice::from_raw_parts(raw,n)})?)
}
fn account_sid(t:&Handle)->R<String>{
    let b=TokenBuffer::read(t,1)?; // TokenUser
    let s=sid_string(b.first_sid()?)?;
    // Preserve current Product account family; other account SID families
    // remain unsupported by this candidate, not silently reclassified.
    let valid=s.strip_prefix("S-1-5-21-").is_some_and(|suffix|{
        suffix.split('-').count()==4&&suffix.split('-').all(|v|v.parse::<u32>().is_ok())
    });
    if !valid{return Err(fail("Unsupported interactive account identity"))}
    Ok(s)
}
fn integrity(t:&Handle)->R<u32>{
    let b=TokenBuffer::read(t,25)?; // TokenIntegrityLevel
    let sid=b.first_sid()?;
    let text=sid_string(sid)?;
    if !text.starts_with("S-1-16-"){return Err(fail("Invalid integrity SID family"))}
    let n=unsafe{*GetSidSubAuthorityCount(sid)};
    if n!=1{return Err(fail("Unexpected integrity SID shape"))}
    Ok(unsafe{*GetSidSubAuthority(sid,0)})
}
fn enabled_admin(t:&Handle)->R<bool>{
    let b=TokenBuffer::read(t,2)?; // TokenGroups
    if b.bytes<mem::size_of::<u32>(){return Err(fail("No token group count"))}
    let count=unsafe{*b.words.as_ptr().cast::<u32>()}as usize;
    let offset=mem::offset_of!(TokenGroups,first);
    if count>65536||offset.checked_add(count.saturating_mul(mem::size_of::<SidAndAttributes>())).is_none_or(|n|n>b.bytes){
        return Err(fail("Invalid token group count"))
    }
    let admin:Vec<u16>="S-1-5-32-544".encode_utf16().chain(Some(0)).collect();
    let mut wanted=ptr::null_mut();
    if unsafe{ConvertStringSidToSidW(admin.as_ptr(),&mut wanted)}==0{return Err(os_error("Built-in administrator SID"))}
    let _wanted=Local(wanted);
    let entries=unsafe{std::slice::from_raw_parts(b.words.as_ptr().cast::<u8>().add(offset).cast::<SidAndAttributes>(),count)};
    for entry in entries{
        let valid=b.checked_sid(entry.sid)?;
        if unsafe{EqualSid(valid,wanted)}!=0{
            const ENABLED:u32=4;const DENY_ONLY:u32=0x10;
            return Ok(entry.attributes&ENABLED!=0&&entry.attributes&DENY_ONLY==0)
        }
    }
    Ok(false)
}

#[derive(Clone,PartialEq,Eq)]
struct ObservedToken {
    // Never print actual account SID in diagnostics.
    sid:String,
    process_session:u32,
    token_session:u32,
    elevated:bool,
    enabled_admin:bool,
    integrity:u32,
}
impl ObservedToken {
    fn query(process:H,pid:u32)->R<Self>{
        let process_session=process_session(pid)?;
        let t=token(process)?;
        let token_session=scalar(&t,12)?; // TokenSessionId
        let sid=account_sid(&t)?;
        let elevated=match scalar(&t,20)?{0=>false,1=>true,_=>return Err(fail("Invalid token elevation"))};
        let integrity=integrity(&t)?;
        let enabled_admin=enabled_admin(&t)?;
        Ok(Self{sid,process_session,token_session,elevated,enabled_admin,integrity})
    }
    fn limited(&self)->bool{
        !self.enabled_admin&&!self.elevated&&self.integrity>=MEDIUM_INTEGRITY&&self.integrity<HIGH_INTEGRITY
    }
    fn admin_executor(&self)->bool{
        self.enabled_admin&&self.elevated&&self.integrity>=HIGH_INTEGRITY&&self.integrity<SYSTEM_INTEGRITY
    }
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
enum Relation { SameOwner, DifferentObservedAdminExecutor }

struct DesktopObservation {
    // Both are kernel observations, not authorizations; private fields avoid
    // making the observed executor into an owner by accidental construction.
    owner:ObservedToken,
    executor:ObservedToken,
    relation:Relation,
}
fn classify(owner:ObservedToken,executor:ObservedToken,observations_stable:bool)->R<DesktopObservation>{
    if !observations_stable||owner.process_session==0||owner.process_session!=owner.token_session||
        executor.process_session!=executor.token_session||owner.process_session!=executor.process_session{
        return Err(fail("Untrusted or unrelated interactive session observation"))
    }
    let relation=if owner.sid==executor.sid{Relation::SameOwner}
        else if owner.limited()&&executor.admin_executor(){Relation::DifferentObservedAdminExecutor}
        else{return Err(fail("Unrelated process is not a verified normal-owner/admin-executor observation"))};
    Ok(DesktopObservation{owner,executor,relation})
}

fn path(process:H)->R<String>{
    let mut buf=vec![0u16;32768];let mut n=buf.len()as u32;
    if unsafe{QueryFullProcessImageNameW(process,0,buf.as_mut_ptr(),&mut n)}==0{return Err(os_error("Shell process path"))}
    if n==0||n as usize>=buf.len(){return Err(fail("Invalid shell process path length"))}
    Ok(String::from_utf16(&buf[..n as usize])?)
}
fn expected_explorer()->R<String>{
    let mut buf=vec![0u16;32768];let n=unsafe{GetWindowsDirectoryW(buf.as_mut_ptr(),buf.len()as u32)}as usize;
    if n==0||n>=buf.len(){return Err(fail("Windows directory unavailable"))}
    let dir=String::from_utf16(&buf[..n])?;
    Ok(format!("{}\\explorer.exe",dir.trim_end_matches('\\')))
}
fn shell()->R<(H,u32)>{
    let window=unsafe{GetShellWindow()};let mut pid=0;
    if window.is_null()||unsafe{GetWindowThreadProcessId(window,&mut pid)}==0||pid==0{
        return Err(fail("Original Windows shell is unavailable"))
    }
    Ok((window,pid))
}
fn live(handle:H)->bool{(unsafe{WaitForSingleObject(handle,0)})==WAIT_TIMEOUT}

/// Observe the existing desktop only. Explorer path validation is a conservative
/// observation check, NOT cryptographic trust in a broker, UI or original request.
/// The privileged broker still needs separate authenticated origin and consent.
fn observe()->R<DesktopObservation>{
    let (window,pid)=shell()?;
    let me=unsafe{GetCurrentProcessId()};
    if pid==me{return Err(fail("Observer unexpectedly is the desktop shell"))}
    let current=unsafe{GetCurrentProcess()};
    let raw=unsafe{OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION|SYNCHRONIZE,0,pid)};
    if raw.is_null(){return Err(os_error("Open desktop shell for observation"))}
    let shell_handle=Handle(raw);
    let expected=expected_explorer()?;
    if !path(shell_handle.0)?.eq_ignore_ascii_case(&expected)||!live(shell_handle.0){
        return Err(fail("Original Windows Explorer process not verified"))
    }
    let owner=ObservedToken::query(shell_handle.0,pid)?;
    let executor=ObservedToken::query(current,me)?;
    // Hold the process object throughout and resample both token identities;
    // shell replacement/session movement or unstable observation is refused.
    let stable=shell()?==(window,pid)&&live(shell_handle.0)
        && path(shell_handle.0)?.eq_ignore_ascii_case(&expected)
        && ObservedToken::query(shell_handle.0,pid)?==owner
        && ObservedToken::query(current,me)?==executor;
    classify(owner,executor,stable)
}

fn main(){
    match observe(){
        Ok(o)=>println!("Observed relation={:?}; owner_limited={}; executor_admin={}; same_session=true; no authorization issued",o.relation,o.owner.limited(),o.executor.admin_executor()),
        Err(e)=>{eprintln!("Read-only observer refused: {e}");std::process::exit(2)}
    }
}

#[cfg(test)] mod tests{
    use super::*;
    fn fixture(sid:&str,session:u32,elevated:bool,enabled_admin:bool,integrity:u32)->ObservedToken{
        ObservedToken{sid:sid.into(),process_session:session,token_session:session,elevated,enabled_admin,integrity}
    }
    fn owner()->ObservedToken{fixture("owner",1,false,false,MEDIUM_INTEGRITY)}
    fn admin()->ObservedToken{fixture("admin",1,true,true,HIGH_INTEGRITY)}
    #[test]fn same_owner_standard_observation(){let o=classify(owner(),owner(),true).unwrap();assert_eq!(o.relation,Relation::SameOwner);assert!(o.owner.limited());}
    #[test]fn same_owner_already_admin_observation(){let o=classify(owner(),fixture("owner",1,true,true,HIGH_INTEGRITY),true).unwrap();assert_eq!(o.relation,Relation::SameOwner);assert!(o.executor.admin_executor());}
    #[test]fn different_confirmed_administrator_observation_retains_owner(){let o=classify(owner(),admin(),true).unwrap();assert_eq!(o.relation,Relation::DifferentObservedAdminExecutor);assert_eq!(o.owner.sid,"owner");assert_eq!(o.executor.sid,"admin");}
    #[test]fn other_non_admin_or_elevation_flag_alone_rejected(){for e in [fixture("other",1,false,false,MEDIUM_INTEGRITY),fixture("other",1,true,false,HIGH_INTEGRITY),fixture("other",1,true,true,MEDIUM_INTEGRITY),fixture("other",1,true,true,SYSTEM_INTEGRITY)]{assert!(classify(owner(),e,true).is_err());}}
    #[test]fn full_admin_shell_is_not_limited(){let a=fixture("owner",1,true,true,HIGH_INTEGRITY);let o=classify(a.clone(),a.clone(),true).unwrap();assert_eq!(o.relation,Relation::SameOwner);assert!(!o.owner.limited());assert!(classify(a,admin(),true).is_err());}
    #[test]fn unstable_shell_is_rejected(){assert!(classify(owner(),admin(),false).is_err());}
    #[test]fn unrelated_session_zero_and_token_session_mismatch_rejected(){let mut e=admin();e.process_session=2;e.token_session=2;assert!(classify(owner(),e,true).is_err());let mut e=admin();e.token_session=2;assert!(classify(owner(),e,true).is_err());let mut o=owner();o.process_session=0;o.token_session=0;assert!(classify(o,admin(),true).is_err());}
}
// Only read-only corroboration of the already observed interactive owner.
// The caller must separately validate the signed package and restricted worker.
pub(super) fn verified_full_admin_owner(expected_sid:&str,session:u32)->R<bool>{
    let o=observe()?;
    Ok(o.relation==Relation::SameOwner && o.owner.sid==expected_sid &&
        o.owner.process_session==session && o.owner.admin_executor() && o.executor.admin_executor())
}
