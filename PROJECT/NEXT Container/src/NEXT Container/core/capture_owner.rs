//! Independent per-user Capture owner startup. Never starts a recording,
//! never kills/replays an owner, and does not join the Overlay kill-on-close job.
use next_capture::ipc::GatewayClient;
use serde_json::json;
use std::{io,path::{Path,PathBuf},process::{Child,Command,Stdio},os::windows::process::CommandExt,sync::{Arc,atomic::{AtomicBool,Ordering}},thread,time::Duration};

fn error(code:&'static str)->io::Error{io::Error::other(code)}
fn expected(root:&Path)->PathBuf{root.join("NEXT Capture").join("NEXT Capture.exe")}
fn check_exe(path:&Path)->io::Result<()>{
    if !path.is_absolute() || !path.is_file(){return Err(io::Error::new(io::ErrorKind::NotFound,"Capture owner unavailable"))}
    for part in path.ancestors(){super::paths::reject_link(part)?;}
    Ok(())
}
/// A responsive owner or held lease must be left alone, including Unknown.
/// No broad process search, no caller-supplied command line, no test arm.
pub(super) fn spawn_if_absent(root:&Path)->io::Result<Option<Child>>{
    let path=expected(root);check_exe(&path)?;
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
    let child=Command::new(&path).current_dir(path.parent().ok_or_else(||error("owner_path"))?)
        .creation_flags(0x08000000).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null())
        .env_remove("DULUKA_DESKTOP_TEST_SCOPE").env_remove("NEXT_CAPTURE_GALLERY_TEST")
        .spawn()?;
    Ok(Some(child))
}
pub(super) fn watch(root:PathBuf,enabled:Arc<AtomicBool>,log:impl Fn(String)+Send+'static){
    thread::spawn(move||{
        let mut child:Option<Child>=None;let mut previous_error=None;
        loop{
            if let Some(c)=child.as_mut(){match c.try_wait(){
                Ok(Some(code))=>{log(format!("Capture owner exited: {code}"));child=None;},
                Ok(None)=>{thread::sleep(Duration::from_secs(5));continue},
                Err(e)=>{log(format!("Capture owner status unavailable: {e}"));thread::sleep(Duration::from_secs(5));continue},
            }}
            if enabled.load(Ordering::Acquire){
                match spawn_if_absent(&root){
                    Ok(Some(c))=>{log(format!("started independent Capture owner pid={} (no Start)",c.id()));child=Some(c);previous_error=None;},
                    Ok(None)=>previous_error=None,
                    Err(e)=>{let msg=e.to_string();if previous_error.as_ref()!=Some(&msg){log(format!("Capture owner startup unavailable: {msg}"));previous_error=Some(msg)}}
                }
            }
            thread::sleep(Duration::from_secs(5));
        }
    });
}

#[cfg(test)]
mod tests{
    use super::*;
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