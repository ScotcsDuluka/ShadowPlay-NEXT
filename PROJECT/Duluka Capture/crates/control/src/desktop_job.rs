//! Explicit opt-in bounded physical display worker. It is not compiled into
//! the normal synthetic worker; no audio provider is opened.
use super::{emit,err,Result};
use duluka_control::{Binding,Command,DesktopTestPlan,Event,MAX_DESKTOP_TEST_FRAMES,valid_id,read};
use duluka_media::{Plan,TimedMux,TimedPacket,recover_owned_scene};
use duluka_session::{Engine,qpc};
use duluka_video::pipeline::{Desktop,DesktopStep,Target,nvidia_luids};
use std::{env,fs,io,path::{Path,PathBuf},sync::mpsc,thread,time::{Duration,Instant},os::windows::fs::MetadataExt};

pub(super) fn parse(raw:Option<&str>)->Result<DesktopTestPlan>{
    let plan:DesktopTestPlan=serde_json::from_str(raw.ok_or("invalid plan")?).map_err(err)?;
    if !plan.valid(){return Err("invalid desktop test plan".into())}
    Ok(plan)
}
fn target(plan:&DesktopTestPlan)->Result<Target>{
    if !plan.valid(){return Err("invalid desktop test plan".into())}
    Ok(Target{monitor_id:plan.monitor_id.clone(),luid:u64::from_str_radix(&plan.luid,16).map_err(err)?,
        output:plan.output,width:plan.width,height:plan.height,rotation:plan.rotation})
}
fn validate_target(plan:&DesktopTestPlan)->Result<Target>{
    let selected=target(plan)?;
    selected.validate().map_err(err)?;
    if !nvidia_luids().map_err(err)?.contains(&selected.luid){return Err("selected source GPU is not NVIDIA NVENC candidate".into())}
    Ok(selected)
}
pub(super) fn preflight(plan:DesktopTestPlan)->Result<()>{
    let selected=validate_target(&plan)?;
    // Validate the exact encoder adapter and resolution using only an owned
    // synthetic GPU texture; no duplication or audio in preflight.
    let mut pipe=duluka_video::pipeline::Pipeline::new(selected.luid,selected.width,selected.height).map_err(err)?;
    pipe.synthetic(0).map_err(err)?;
    pipe.close().map_err(err)
}
fn validate_dir(job:&str,dir:&Path)->Result<()>{
    if !valid_id(job)||!dir.is_absolute()||dir.exists()||dir.file_name().and_then(|x|x.to_str())!=Some(job){
        return Err("invalid output".into());
    }
    for part in dir.parent().ok_or("output parent")?.ancestors(){
        let meta=fs::symlink_metadata(part).map_err(err)?;
        if !meta.is_dir()||meta.file_attributes()&0x400!=0{return Err("unsafe output".into())}
    }
    Ok(())
}
struct Resources{desktop:Desktop,mux:Option<TimedMux>}
pub(super) fn dispatch(job:Option<&str>,dir:PathBuf,plan:Option<&str>,bound:&mut Option<Binding>)->Result<()>{
    // Separate explicitly named process gate; the ordinary worker can't run this
    // command and the controller passes the scope only for a one-shot TEST job.
    if env::var("DULUKA_DESKTOP_TEST_SCOPE").as_deref()!=Ok("cleared-video-only"){
        return Err("desktop test scope required".into())
    }
    let job=job.ok_or("invalid job")?;let plan=parse(plan)?;
    validate_dir(job,&dir)?;
    let selected=validate_target(&plan)?;
    let media=Plan{width:selected.width,height:selected.height,system:false,mic:false};
    let desktop=Desktop::open(selected).map_err(err)?;
    let mux=TimedMux::new(dir.clone(),media,64*1024*1024).map_err(err)?;
    let mut engine=Engine::default();
    let key=engine.start(job,Resources{desktop,mux:Some(mux)}).map_err(err)?;
    let binding=Binding{job_id:key.job_id.clone(),session_id:key.session_id.clone()};*bound=Some(binding.clone());
    let stop_binding=binding.clone();let (tx,rx)=mpsc::sync_channel(1);
    thread::spawn(move||{
        let mut input=io::stdin().lock();
        loop{match read::<Command>(&mut input){
            Ok(Command::Stop{binding}) if binding==stop_binding=>{let _=tx.send(());break}
            Ok(_)=>continue,
            Err(_)=>{let _=tx.send(());break}
        }}
    });
    emit(Event::Bound{binding:binding.clone()})?;
    let start=Instant::now();let limit=Duration::from_millis(plan.duration_ms);
    let mut last:Option<Instant>=None;let mut frames=0;let mut recreated=0;let mut progress=false;let mut source_lost=false;let mut induced=false;
    // A bounded duration and count. No synthetic fallback or invented frames.
    while start.elapsed()<limit && frames<MAX_DESKTOP_TEST_FRAMES{
        if !matches!(rx.try_recv(),Err(mpsc::TryRecvError::Empty)){break}
        match Desktop::step(&mut engine,&key,|r:&mut Resources|&mut r.desktop).map_err(err)?{
            DesktopStep::Frame(p)=>{
                engine.resources(&key).map_err(err)?.mux.as_mut().ok_or("mux")?
                    .push_video(TimedPacket{pts:p.pts,bytes:p.bytes}).map_err(err)?;
                last=Some(Instant::now());frames+=1;
                // TimedMux opens the pending file only after next PTS establishes
                // the duration of its first packet. Show Recording only then.
                if !progress&&dir.exists(){
                    emit(Event::Progress{binding:binding.clone(),frames:1})?;
                    progress=true;
                } else if progress && source_lost {
                    emit(Event::DesktopSourceRecovered{binding:binding.clone()})?;
                }
                source_lost=false;
                if !induced && plan.recreate_after_frames==Some(frames){
                    Desktop::exercise_recovery(&mut engine,&key,|r:&mut Resources|&mut r.desktop).map_err(err)?;
                    induced=true;source_lost=true;
                    emit(Event::DesktopSourceLost{binding:binding.clone()})?;
                }
            }
            DesktopStep::Recreated{..}=>recreated+=1,
            DesktopStep::SourceLost=>{
                if progress && !source_lost {emit(Event::DesktopSourceLost{binding:binding.clone()})?}
                source_lost=true;
            },
            DesktopStep::Waiting=>thread::sleep(Duration::from_millis(1)),
        }
        if last.is_some_and(|t|t.elapsed()>Duration::from_millis(250))
            || (last.is_none()&&start.elapsed()>Duration::from_secs(1)){
            return Err("no real frame / bounded gap exceeded".into())
        }
    }
    let end=engine.timestamp(&key,qpc().map_err(err)?).map_err(err)?;
    engine.stop(&key).map_err(err)?;
    engine.resources(&key).map_err(err)?.desktop.close().map_err(err)?;
    if plan.recreate_after_frames.is_some() && (!induced||recreated!=1||source_lost){return Err("real source recreation was not proven".into())}
    if frames<2||!progress{
        if frames==0{engine.quiesced(&key).map_err(err)?;return emit(Event::Cancelled{binding})}
        return Err("insufficient real frames".into())
    }
    emit(Event::Draining{binding:binding.clone()})?;
    engine.drained(&key).map_err(err)?;
    emit(Event::Finalizing{binding:binding.clone()})?;
    let result=engine.resources(&key).map_err(err)?.mux.take().ok_or("mux")?.finish(end,false).map_err(err)?;
    engine.quiesced(&key).map_err(err)?;
    emit(Event::Finalized{binding:binding.clone()})?;
    let proof=recover_owned_scene(&dir,result.expected).map_err(err)?;
    if proof.video_frames!=frames||!proof.audio_frames.is_empty(){return Err("desktop proof mismatch".into())}
    emit(Event::DesktopVerified{binding,target:plan,frames,decoded:proof.video_frames,end_100ns:proof.video_end,
        audio_tracks:0,max_frame_hold_100ns:result.timing.max_frame_duration_100ns,source_recreations:recreated,scene_hits:proof.scene_hits})
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn invalid_plan_never_opens_source(){
        for s in ["{}",r#"{"monitorId":"x","luid":"0000000000000001","output":0,"width":640,"height":360,"rotation":1,"durationMs":9000}"#]{
            assert!(parse(Some(s)).is_err())
        }
    }
}

