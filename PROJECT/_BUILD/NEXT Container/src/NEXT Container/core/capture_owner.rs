//! Independent per-user Capture owner startup. Never starts a recording,
//! never kills/replays an owner, and does not join the Overlay kill-on-close job.
use next_capture::ipc::GatewayClient;
use serde_json::json;
use std::{io,path::{Path,PathBuf},process::{Child,Command,Stdio},os::windows::process::CommandExt,sync::{Arc,atomic::{AtomicBool,Ordering}},thread,time::Duration};

/// Shared proof between the Capture owner and the install coordinator.
/// An ambiguous Stop stays pending even across cancellation or a new generation.
#[derive(Default)]struct DrainState{generation:u64,seen_owner:bool,pending:Option<(String,String)>,idle_confirmed:bool}
#[derive(Default)]pub(super) struct DrainGate{state:std::sync::Mutex<DrainState>}
impl DrainGate{
 pub(super) fn set_generation(&self,generation:u64){if let Ok(mut s)=self.state.lock(){if s.generation!=generation{s.generation=generation;s.seen_owner=false;s.idle_confirmed=false;}}}
 pub(super) fn generation(&self)->u64{self.state.lock().map(|s|s.generation).unwrap_or(0)}
 pub(super) fn confirmed(&self,generation:u64)->bool{generation!=0&&self.state.lock().is_ok_and(|s|s.generation==generation&&s.pending.is_none()&&s.idle_confirmed)}
 fn pending(&self,generation:u64)->Option<String>{let s=self.state.lock().ok()?;(s.generation==generation&&generation!=0).then(||s.pending.as_ref().map(|x|x.0.clone())).flatten()}
 fn owner_present(&self,generation:u64){if generation!=0{if let Ok(mut s)=self.state.lock(){if s.generation==generation{if !s.seen_owner{s.idle_confirmed=false;}s.seen_owner=true;}}}}
 fn busy(&self,generation:u64){if generation!=0{if let Ok(mut s)=self.state.lock(){if s.generation==generation{s.idle_confirmed=false;}}}}
 fn owner_absent(&self,generation:u64){if generation!=0{if let Ok(mut s)=self.state.lock(){if s.generation==generation&&!s.seen_owner&&s.pending.is_none(){s.idle_confirmed=true;}}}}
 fn bind_job(&self,generation:u64,job:&str,runtime:&str)->bool{
  if generation==0{return false}
  let Ok(mut s)=self.state.lock()else{return false};if s.generation!=generation||s.pending.as_ref().is_some_and(|x|x.0!=job||x.1!=runtime){return false}
  s.pending=Some((job.to_owned(),runtime.to_owned()));s.idle_confirmed=false;true
 }
 fn saved(&self,generation:u64,job:&str,runtime:&str)->bool{
  let Ok(mut s)=self.state.lock()else{return false};if s.generation!=generation||!s.pending.as_ref().is_some_and(|x|x.0==job&&x.1==runtime){return false}
  s.pending=None;true
 }
 fn idle(&self,generation:u64){if generation!=0{if let Ok(mut s)=self.state.lock(){if s.generation==generation&&s.pending.is_none(){s.idle_confirmed=true;}}}}
}
#[cfg(test)]mod drain_gate_tests{
 use super::*;
 #[test]fn no_saved_proof_never_releases_disappearing_owner(){
  let g=DrainGate::default();g.set_generation(11);g.owner_present(11);assert!(g.bind_job(11,"A","R1"));
  g.owner_absent(11);g.idle(11);assert!(!g.confirmed(11));g.set_generation(12);g.owner_absent(12);assert!(!g.confirmed(12));assert_eq!(g.pending(12).as_deref(),Some("A"));assert!(!g.saved(11,"A","R1"));assert!(!g.saved(12,"B","R1"));assert!(g.saved(12,"A","R1"));g.idle(12);assert!(g.confirmed(12));
 }
 #[test]fn owner_absence_needs_current_generation(){
  let g=DrainGate::default();g.set_generation(20);g.owner_absent(20);assert!(g.confirmed(20));g.set_generation(21);g.owner_absent(20);assert!(!g.confirmed(21));g.owner_present(21);g.owner_absent(21);assert!(!g.confirmed(21));g.idle(21);assert!(g.confirmed(21));
 }
}
fn error(code:&'static str)->io::Error{io::Error::other(code)}
fn expected(root:&Path)->PathBuf{root.join("NEXT Capture").join("NEXT Capture.exe")}
fn check_exe(path:&Path)->io::Result<()>{
    if !path.is_absolute() || !path.is_file(){return Err(io::Error::new(io::ErrorKind::NotFound,"Capture owner unavailable"))}
    for part in path.ancestors(){super::paths::reject_link(part)?;}
    Ok(())
}

fn capture_program(name:&str)->bool{["NEXT Capture.exe","Duluka-Capture-Manual.exe","Duluka-Capture-Worker.exe"].iter().any(|x|name.eq_ignore_ascii_case(x))}
type ProcHandle=isize;
#[repr(C)]struct ProcessEntry{size:u32,usage:u32,pid:u32,heap:usize,module:u32,threads:u32,parent:u32,priority:i32,flags:u32,exe:[u16;260]}
#[link(name="kernel32")]unsafe extern "system"{
 fn CreateToolhelp32Snapshot(flags:u32,pid:u32)->ProcHandle;
 fn Process32FirstW(snapshot:ProcHandle,entry:*mut ProcessEntry)->i32;
 fn Process32NextW(snapshot:ProcHandle,entry:*mut ProcessEntry)->i32;
 fn OpenProcess(access:u32,inherit:i32,pid:u32)->ProcHandle;
 fn QueryFullProcessImageNameW(process:ProcHandle,flags:u32,name:*mut u16,size:*mut u32)->i32;
 fn CloseHandle(handle:ProcHandle)->i32;
 fn GetLastError()->u32;
}
struct Handle(ProcHandle);impl Drop for Handle{fn drop(&mut self){unsafe{CloseHandle(self.0);}}}
fn name_utf16(data:&[u16])->String{String::from_utf16_lossy(&data[..data.iter().position(|c|*c==0).unwrap_or(data.len())])}
fn same_path(a:&Path,b:&Path)->bool{a.to_string_lossy().eq_ignore_ascii_case(&b.to_string_lossy())}
#[derive(Debug,PartialEq)]enum CapturePresence{SameController,SameEngine,OtherBuild,Unknown}
fn presence(root:&Path,path:Option<&Path>)->CapturePresence{
 let Some(p)=path else{return CapturePresence::Unknown};
 let folder=root.join("NEXT Capture");
 if same_path(p,&folder.join("NEXT Capture.exe")){CapturePresence::SameController}
 else if same_path(p,&folder.join("Duluka-Capture-Manual.exe"))||same_path(p,&folder.join("Duluka-Capture-Worker.exe")){CapturePresence::SameEngine}
 else{CapturePresence::OtherBuild}
}
pub(super) fn ensure_no_other_capture(root:&Path)->io::Result<()>{unsafe{
 let snapshot=CreateToolhelp32Snapshot(2,0);if snapshot==-1{return Err(io::Error::last_os_error())}let snapshot=Handle(snapshot);
 let mut row:ProcessEntry=std::mem::zeroed();row.size=std::mem::size_of::<ProcessEntry>() as u32;
 let mut has=Process32FirstW(snapshot.0,&mut row);
 if has==0{return Err(io::Error::last_os_error())}
 while has!=0{
  let image=name_utf16(&row.exe);if capture_program(&image){
   let process=OpenProcess(0x1000,0,row.pid);
   let actual=if process!=0{let process=Handle(process);let mut path=vec![0u16;32768];let mut n=path.len() as u32;if QueryFullProcessImageNameW(process.0,0,path.as_mut_ptr(),&mut n)!=0{Some(PathBuf::from(String::from_utf16_lossy(&path[..n as usize])))}else{None}}else{None};
   match presence(root,actual.as_deref()){
    CapturePresence::SameController=>return Err(error("Capture controller still starting or exiting")),
    CapturePresence::SameEngine=>return Err(error("Capture engine awaits its controller or safe exit")),
    CapturePresence::OtherBuild=>return Err(error("Another build has a Capture process; close it before starting this owner")),
    CapturePresence::Unknown=>return Err(error("Existing Capture process identity cannot be verified")),
   }
  }
  has=Process32NextW(snapshot.0,&mut row);
 }
 if GetLastError()!=18{return Err(io::Error::last_os_error())}Ok(())
}}

/// A responsive owner or held lease must be left alone, including Unknown.
/// No broad process search, no caller-supplied command line, no test arm.
#[cfg(test)]pub(super) fn spawn_if_absent(root:&Path)->io::Result<Option<Child>>{spawn_if_authorized(root,||true)}
fn spawn_if_authorized(root:&Path,allowed:impl Fn()->bool)->io::Result<Option<Child>>{
    if !allowed(){return Err(error("Build access denied"))}
    let path=expected(root);check_exe(&path)?;
    let sandbox=std::env::var_os("SHADOWPLAY_NEXT_DATA").is_some();
    let _transition=if sandbox{None}else{Some(super::install::capture_transition_lease(250)?)};
    if !sandbox&&!super::install::capture_service_owns(root)?{return Err(error("Capture startup not authorized by active Container service"))}
    let gateway=GatewayClient::new(path.clone()).map_err(error)?;
    if gateway.owner_present().map_err(error)? {return Ok(None)}
    match gateway.call("owner-check","Health",json!({})){
        Ok(_)=>return Ok(None),
        Err("pipe_unavailable")=>{},
        Err(other)=>return Err(error(other)),
    }
    // Check again after the bounded Health request; the Capture mutex also
    // atomically prevents duplicates if another owner wins the remaining race.
    if gateway.owner_present().map_err(error)? {return Ok(None)}
    if !sandbox{ensure_no_other_capture(root)?;if !super::install::capture_service_owns(root)?{return Err(error("Active Container changed before Capture startup"))}}
    if !allowed(){return Err(error("Build access expired before Capture startup"))}
    let child=Command::new(&path).current_dir(path.parent().ok_or_else(||error("owner_path"))?)
        .creation_flags(0x08000000).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null())
        .env_remove("DULUKA_DESKTOP_TEST_SCOPE").env_remove("NEXT_CAPTURE_GALLERY_TEST")
        .spawn()?;
    Ok(Some(child))
}
/// Only the exact owner of the active service may request idle retirement.
fn request_idle_exit(root:&Path,enabled:&AtomicBool,install_stop:&AtomicBool,stopped_job:&mut Option<String>,drain:&DrainGate)->io::Result<bool>{
    let generation=drain.generation(); if let Some(job)=drain.pending(generation){*stopped_job=Some(job);}
    if enabled.load(Ordering::Acquire){return Ok(false)}
    let gateway=GatewayClient::new(expected(root)).map_err(error)?;
    if !gateway.owner_present().map_err(error)?{drain.owner_absent(generation);return Ok(false)} drain.owner_present(generation); drain.busy(generation);
    let _transition=super::install::capture_transition_lease(250)?;
    if enabled.load(Ordering::Acquire)||!super::install::capture_service_owns(root)?{return Ok(false)}
    let response=gateway.call("owner-close-check","Status",json!({})).map_err(error)?;
    let s=&response["data"]; let runtime=s["runtimeId"].as_str().filter(|x|!x.is_empty()&&x.len()<=64).ok_or_else(||error("Capture runtime identity unavailable"))?;
    if response["status"]!="Ok"{return Ok(false)}
    if s["recordingState"]!="Idle"||!s["activeJob"].is_null(){
        drain.busy(generation);
        // Install is explicit authorization for a graceful Stop of the exact
        // currently active job, never a terminate/kill. Unknown states abort.
        if install_stop.load(Ordering::Acquire)&&!enabled.load(Ordering::Acquire)
            && matches!(s["recordingState"].as_str(),Some("Preparing"|"Starting"|"Recording"|"Paused"|"Recovering"|"Stopping"|"Draining"|"Finalizing"|"Verifying")) {
            if let Some(job)=s["activeJob"]["jobId"].as_str().filter(|j|!j.is_empty()&&j.len()<=64&&j.bytes().all(|b|b.is_ascii_alphanumeric()||matches!(b,b'-'|b'_'))) {
                if stopped_job.as_deref().is_some_and(|old|old!=job){return Err(error("Capture job changed during install"))}
                if stopped_job.is_none(){
                    if !drain.bind_job(generation,job,runtime){return Err(error("Installation drain generation changed"))}
                    if s["activeJob"]["stopRequested"]==true || matches!(s["recordingState"].as_str(),Some("Stopping"|"Draining"|"Finalizing"|"Verifying")){
                        *stopped_job=Some(job.to_owned());
                    }else{
                        use sha2::{Sha256,Digest};
                        let id=format!("install-stop-{:x}",Sha256::digest(job.as_bytes()));
                        // A lost Stop response is ambiguous. Keep the job pending until Saved.
                        *stopped_job=Some(job.to_owned());
                        let reply=gateway.call(&id[..60],"Stop",json!({"jobId":job})).map_err(error)?;
                        if !matches!(reply["status"].as_str(),Some("Accepted"|"Ok"))||reply["runtimeId"]!=runtime||reply["data"]["jobId"].as_str()!=Some(job){return Err(error("Capture Stop reply identity unverified"))}
                    }
                }
            }
        }
        return Ok(false)
    }
    if let Some(job)=stopped_job.as_ref(){
        let result=gateway.call("install-saved-result","GetResult",json!({"jobId":job})).map_err(error)?;
        if result["status"]!="Ok"||result["runtimeId"]!=runtime||result["data"]["jobId"].as_str()!=Some(job.as_str())||result["data"]["outcome"]!="Saved"{return Err(error("Capture final save not verified; installation not started"))}
        if !drain.saved(generation,job,runtime){return Err(error("Capture Saved proof generation changed"))} *stopped_job=None;
    }
    if enabled.load(Ordering::Acquire){return Ok(false)}
    drain.idle(generation); let reply=gateway.call("owner-close-idle","ShutdownIdle",json!({"runtimeId":s["runtimeId"],"expectedRevision":s["revision"]})).map_err(error)?;
    Ok(reply["status"]=="Ok")
}
pub(super) fn watch(root:PathBuf,enabled:Arc<AtomicBool>,install_stop:Arc<AtomicBool>,drain:Arc<DrainGate>,permit:super::build_gate::Permit,log:impl Fn(String)+Send+'static){
    thread::spawn(move||{
        let mut child:Option<Child>=None;let mut previous_error=None;let mut stopped_job=None;
        loop{
            if !permit.allowed(){enabled.store(false,Ordering::Release);} if enabled.load(Ordering::Acquire)&&!install_stop.load(Ordering::Acquire){stopped_job=None;}
            if let Some(c)=child.as_mut(){match c.try_wait(){
                Ok(Some(code))=>{log(format!("Capture owner exited: {code}"));child=None;},
                Ok(None)=>{if !enabled.load(Ordering::Acquire){match request_idle_exit(&root,&enabled,&install_stop,&mut stopped_job,&drain){Ok(true)=>{log("Capture owner accepted idle shutdown".to_owned());previous_error=None},Ok(false)=>{},Err(e)=>{let msg=e.to_string();if previous_error.as_ref()!=Some(&msg){log(format!("Capture idle shutdown unavailable: {msg}"));previous_error=Some(msg)}}}thread::sleep(Duration::from_secs(1));}else{thread::sleep(Duration::from_secs(1));}continue},
                Err(e)=>{log(format!("Capture owner status unavailable: {e}"));thread::sleep(Duration::from_secs(5));continue},
            }}
            if !permit.allowed(){enabled.store(false,Ordering::Release);} if enabled.load(Ordering::Acquire)&&!install_stop.load(Ordering::Acquire){stopped_job=None;}
            if enabled.load(Ordering::Acquire)&&permit.allowed(){
                match spawn_if_authorized(&root,||enabled.load(Ordering::Acquire)&&permit.allowed()){
                    Ok(Some(c))=>{log(format!("started independent Capture owner pid={} (no Start)",c.id()));child=Some(c);previous_error=None;},
                    Ok(None)=>previous_error=None,
                    Err(e)=>{let msg=e.to_string();if previous_error.as_ref()!=Some(&msg){log(format!("Capture owner startup unavailable: {msg}"));previous_error=Some(msg)}}
                }
            }
            if !enabled.load(Ordering::Acquire) {
                match request_idle_exit(&root,&enabled,&install_stop,&mut stopped_job,&drain){Ok(true)=>{log("Reattached Capture owner accepted idle shutdown".to_owned());previous_error=None},Ok(false)=>{},Err(e)=>{let msg=e.to_string();if previous_error.as_ref()!=Some(&msg){log(format!("Capture idle shutdown unavailable: {msg}"));previous_error=Some(msg)}}}
                thread::sleep(Duration::from_secs(1));
            }else{thread::sleep(Duration::from_secs(5));}
        }
    });
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test] fn scoped_capture_presence(){
        let root=Path::new(r"C:\Build-DEV");
        assert_eq!(presence(root,Some(&root.join("NEXT Capture").join("NEXT Capture.exe"))),CapturePresence::SameController);
        assert_eq!(presence(root,Some(&root.join("NEXT Capture").join("Duluka-Capture-Manual.exe"))),CapturePresence::SameEngine);
        assert_eq!(presence(root,Some(Path::new(r"C:\Product\NEXT Capture\NEXT Capture.exe"))),CapturePresence::OtherBuild);
        assert_eq!(presence(root,None),CapturePresence::Unknown);assert!(!capture_program("unrelated.exe"));
    }
    #[test]
    #[ignore="Explicit isolated installed-like TEST package, no capture"]
    fn actual_owner_startup_dedup_and_reattach(){
        let root=PathBuf::from(std::env::var_os("NEXT_P14_PACKAGE").expect("absolute TEST package"));
        assert!(root.is_absolute()&&root.file_name().unwrap().to_string_lossy().ends_with("-TEST"));
        let data=root.parent().unwrap().join(format!("owner-startup-{}",std::process::id()));
        std::fs::create_dir(&data).unwrap();
        unsafe{std::env::set_var("SHADOWPLAY_NEXT_DATA",&data)}
        struct Guard(Child);impl Drop for Guard{fn drop(&mut self){let _=self.0.kill();let _=self.0.wait();}}
        let spawned=spawn_if_absent(&root).unwrap().expect("fresh owner");let mut child=Guard(spawned);
        let gw=GatewayClient::new(expected(&root)).unwrap();
        let deadline=std::time::Instant::now()+Duration::from_secs(10);
        let get=||gw.call("owner-test","Status",json!({}));
        let initial=loop{assert!(std::time::Instant::now()<deadline);if let Ok(v)=get(){break v}thread::sleep(Duration::from_millis(50));};
        assert_eq!(initial["data"]["recordingState"],"Idle");assert_eq!(initial["data"]["canStart"],false);
        assert_eq!(initial["data"]["channel"],"TEST");assert!(gw.owner_present().unwrap());
        for _ in 0..3{assert!(spawn_if_absent(&root).unwrap().is_none());let s=get().unwrap();
            assert_eq!(s["runtimeId"],initial["runtimeId"]);assert_eq!(s["data"]["canStart"],false);}
        assert!(child.0.try_wait().unwrap().is_none());assert!(!data.join("Local/ShadowPlay NEXT TEST/NEXT Capture").join("recording.mp4").exists());
        println!("independent runtime stays {:} after repeated attach, Idle, no Start",initial["runtimeId"]);
        let _=child.0.kill();let _=child.0.wait();
        assert!(!gw.owner_present().unwrap());
        unsafe{std::env::remove_var("SHADOWPLAY_NEXT_DATA")}
    }
}