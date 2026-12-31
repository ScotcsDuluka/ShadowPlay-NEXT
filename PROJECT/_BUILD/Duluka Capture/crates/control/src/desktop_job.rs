//! Explicit opt-in bounded physical display worker. It is not compiled into
//! the normal synthetic worker. Only a manual job may open render loopback.
use super::{emit,err,Result};
use duluka_control::{Binding,Command,DesktopTestPlan,Event,MAX_DESKTOP_TEST_FRAMES,valid_id,read};
use duluka_media::{Plan,TimedMux,TimedPacket,recover_owned_scene};
use duluka_session::{Engine,qpc};
use duluka_video::pipeline::{Desktop,DesktopStep,Target,encoder_for_luid};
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
    encoder_for_luid(selected.luid).map_err(err)?;
    Ok(selected)
}
fn pipeline(plan:&DesktopTestPlan,selected:&Target)->Result<duluka_video::pipeline::Pipeline>{
    let (fps,bitrate)=plan.video.as_ref().map(|v|(v.fps,v.bitrate_mbps)).unwrap_or((30,0));
    duluka_video::pipeline::Pipeline::new_configured(selected.luid,selected.width,selected.height,fps,bitrate).map_err(err)
}
pub(super) fn preflight(plan:DesktopTestPlan)->Result<()>{
    let selected=validate_target(&plan)?;
    // Validate the exact encoder adapter and resolution using only an owned
    // synthetic GPU texture; no duplication or audio in preflight.
    let mut pipe=pipeline(&plan,&selected)?;
    pipe.preflight().map_err(err)?;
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
#[cfg(feature="dev-manual")]
pub(super) fn warm(raw:Option<&str>,bound:&mut Option<Binding>)->Result<()> {
    let plan=parse(raw)?;
    let target=validate_target(&plan)?;
    // Prepare an unused encoder. No desktop duplication, frames or file until Start.
    let pipe=pipeline(&plan,&target)?;
    emit(Event::Ready)?;
    let (job,dir):(String,PathBuf)=read(&mut io::stdin().lock()).map_err(err)?;
    dispatch(Some(&job),dir,raw,bound,true,false,Some(pipe))
}
mod writer;
mod endpoint;
struct Resources{desktop:Desktop,mux:Option<writer::Writer>}
#[derive(Default)]
struct LoopPacing{count:u64,total_us:u64,max_us:u64,over_4ms:u64,over_10ms:u64}
impl LoopPacing{
    fn observe(&mut self,started:Instant){let us=started.elapsed().as_micros().min(u64::MAX as u128) as u64;self.count+=1;self.total_us=self.total_us.saturating_add(us);self.max_us=self.max_us.max(us);self.over_4ms+=u64::from(us>4000);self.over_10ms+=u64::from(us>10000)}
    fn json(&self)->serde_json::Value{serde_json::json!({"count":self.count,"totalUs":self.total_us,"maxUs":self.max_us,"over4ms":self.over_4ms,"over10ms":self.over_10ms})}
}
use duluka_audio::{Audio, Selection, Track, Wasapi};

enum Inputs { Direct(Audio<Wasapi>), Intel(Audio<endpoint::Endpoint>) }
fn pump_audio(audio:&mut Option<Inputs>, engine:&mut Engine<Resources>,key:&duluka_session::Binding,system:bool,mic:bool)->Result<()> {
    match audio {
        Some(Inputs::Direct(a))=>poll_tracks(a,engine,key,system,mic,16),
        Some(Inputs::Intel(a))=>poll_tracks(a,engine,key,system,mic,64),
        None=>Ok(())
    }
}
fn poll_tracks<S:duluka_audio::Source>(lane: &mut Audio<S>, engine: &mut Engine<Resources>, key: &duluka_session::Binding, system:bool,mic:bool,limit:usize) -> Result<()> {

    for (enabled,track) in [(system,Track::System),(mic,Track::Mic)] {
        if !enabled {continue}
        for _ in 0..limit {
            let Some(block)=lane.poll(engine,track).map_err(err)? else {break};
            engine.resources(key).map_err(err)?.mux.as_mut().ok_or("mux")?.push_audio(block).map_err(err)?;
        }
    }
    Ok(())
}
pub(super) fn dispatch(job:Option<&str>,dir:PathBuf,plan:Option<&str>,bound:&mut Option<Binding>,manual:bool,product:bool,prepared:Option<duluka_video::pipeline::Pipeline>)->Result<()>{
    // Separate explicitly named process gate; the ordinary worker can't run this
    // command and the controller passes the scope only for a one-shot TEST job.
    let mode=env::var("DULUKA_DEV_MANUAL").unwrap_or_default();
    let system=manual && !product && mode=="system";
    if product {
        if !cfg!(feature="product-manual")||!manual||!mode.is_empty()||env::var_os("DULUKA_DESKTOP_TEST_SCOPE").is_some(){
            return Err("invalid Product worker".into())
        }
    }
    if manual && !product {
        if !cfg!(feature="dev-manual") || !matches!(mode.as_str(),"video-only"|"system")
            || !env::current_exe().map_err(err)?.ends_with("Build-DEV/NEXT Capture/Duluka-Capture-Manual.exe") {
            return Err("invalid DEV worker".into())
        }
    } else if !product && env::var("DULUKA_DESKTOP_TEST_SCOPE").as_deref()!=Ok("cleared-video-only"){
        return Err("desktop test scope required".into())
    }
    let job=job.ok_or("invalid job")?;let plan=parse(plan)?;
    if manual && plan.recreate_after_frames.is_some(){return Err("invalid manual target".into())}
    if !manual && plan.video.is_some(){return Err("manual video settings only".into())}
    validate_dir(job,&dir)?;
    if product {
        if plan.video.as_ref().is_none_or(|v|v.audio.mic_enabled) || plan.recreate_after_frames.is_some()
           || !dir.parent().and_then(Path::file_name).is_some_and(|n|n=="ShadowPlay NEXT Capture Outputs"){
            return Err("invalid Product job selection".into())
        }
        // Controller transfers the service-issued one-shot capability on the
        // private child stdin. It is never an argument or environment variable.
        #[cfg(feature="product-manual")]
        {
            duluka_control::product_permit::worker_layout_authorized().map_err(err)?;
            let ticket:String=read(&mut io::stdin().lock()).map_err(err)?;
            duluka_control::product_permit::consume(job,&ticket).map_err(err)?;
        }
        #[cfg(not(feature="product-manual"))]
        return Err("Product worker not compiled".into());
    }
    let selected=validate_target(&plan)?;
    let encoder=encoder_for_luid(selected.luid).map_err(err)?;
    let opts=plan.video.as_ref().map(|v|v.audio.clone()).unwrap_or_default();
    let mic=manual&&opts.mic_enabled;
    let capture_cursor=manual&&plan.video.as_ref().is_some_and(|v|v.capture_cursor);
    let media=Plan{width:selected.width,height:selected.height,system,mic};
    let mut desktop=if let Some(pipe)=prepared {
        Desktop::open_prepared_with_cursor(selected,pipe,capture_cursor)
    } else {let pipe=pipeline(&plan,&selected)?;Desktop::open_prepared_with_cursor(selected,pipe,capture_cursor)}.map_err(err)?;
    if manual && plan.video.is_some() { desktop.enable_fixed_rate().map_err(err)?; }
    let mix=duluka_audio::MixSettings{system_volume:opts.system_volume,mic_volume:opts.mic_volume,mic_boost_db:opts.mic_boost_db,separate:opts.tracks==duluka_control::AudioTracks::Separate};
    let dest=dir.clone();let video=plan.video.clone();
    let mux=writer::Writer::new(manual && encoder=="qsv",move ||{
        let dir=dest;
        if manual {if let Some(v)=video.as_ref(){TimedMux::manual_desktop_audio_configured(dir.clone(),media,64*1024*1024,v.fps,v.bitrate_mbps,mix)}else{TimedMux::manual_desktop(dir.clone(),media,64*1024*1024)}}
        else {TimedMux::new(dir.clone(),media,64*1024*1024)}.map_err(err)
    })?;
    let mut engine=Engine::default();
    let key=engine.start(job,Resources{desktop,mux:Some(mux)}).map_err(err)?;
    // WASAPI lanes are opened only after explicit manual Start; warm/preflight never opens microphone.
    let mut audio=if system||mic {
        let system_id=if system{Some(Wasapi::default_render_id().map_err(err)?)}else{None};
        let mic_id=if mic{Some(opts.mic_endpoint_id.clone().ok_or("microphone source required")?)}else{None};
        let selection=Selection{system:system_id,mic:mic_id};
        Some(if encoder=="qsv" {
            Inputs::Intel(Audio::open(&engine,&key,selection).map_err(err)?)
        }else{
            Inputs::Direct(Audio::open(&engine,&key,selection).map_err(err)?)
        })
    }else{None};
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
    let mut last:Option<Instant>=None;let mut frames=0;let mut submitted=0;let mut recreated=0;let mut progress=false;let mut source_lost=false;let mut induced=false;
    // Only TEST scenes have a fixed duration and frame count.
    let mut first=None;let mut audio_timing=LoopPacing::default();let mut step_timing=LoopPacing::default();let mut mux_timing=LoopPacing::default();
    while manual || (start.elapsed()<limit && submitted<MAX_DESKTOP_TEST_FRAMES){
        if !matches!(rx.try_recv(),Err(mpsc::TryRecvError::Empty)){break}
        let started=Instant::now();pump_audio(&mut audio,&mut engine,&key,system,mic)?;audio_timing.observe(started);
        let started=Instant::now();let step=Desktop::step(&mut engine,&key,|r:&mut Resources|&mut r.desktop).map_err(err)?;step_timing.observe(started);
        match step{
            DesktopStep::Queued=>{submitted+=1;last=Some(Instant::now());},
            DesktopStep::Frame(p)=>{
                submitted+=1;
                if manual && first.is_none(){
                    let encoded=qpc().map_err(err)?;
                    let present=engine.resources(&key).map_err(err)?.desktop.last_present_qpc();
                    first=Some((present,encoded));
                }
                let started=Instant::now();engine.resources(&key).map_err(err)?.mux.as_mut().ok_or("mux")?
                    .push_video(TimedPacket{pts:p.pts,bytes:p.bytes}).map_err(err)?;mux_timing.observe(started);
                last=Some(Instant::now());frames+=1;
                // TimedMux opens the pending file only after next PTS establishes
                // the duration of its first packet. Show Recording only then.
                if !progress&&dir.exists(){
                    emit(Event::Progress{binding:binding.clone(),frames:1})?;
                    progress=true;
                    if let Some((present,encoded))=first {
                        let _=fs::write(dir.join("first-frame.qpc"),format!("{present} {encoded}"));
                    }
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
            // AcquireNextFrame already blocks when no desktop event is available. After a cadence-rejected event, sleeping an extra Windows timer tick can miss the next real present. Retain backoff only for source recovery and TEST.
            DesktopStep::Waiting=>if manual&&!source_lost {thread::yield_now()}else{thread::sleep(Duration::from_millis(1))},
        }
        if ((!manual || source_lost) && last.is_some_and(|t|t.elapsed()>Duration::from_millis(250)))
            || (last.is_none()&&start.elapsed()>Duration::from_secs(1)){
            return Err("no real frame / bounded gap exceeded".into())
        }
    }
    pump_audio(&mut audio,&mut engine,&key,system,mic)?;
    let end=engine.timestamp(&key,qpc().map_err(err)?).map_err(err)?;
    if let Some(lane)=audio.as_mut(){
        let valid=[(system,Track::System),(mic,Track::Mic)].into_iter().all(|(enabled,track)|!enabled||{
            let report=match lane {Inputs::Direct(a)=>a.report(track),Inputs::Intel(a)=>a.report(track)};
            report.is_some_and(|r|r.aligned_with(end))
        });
        match lane {Inputs::Direct(a)=>a.stop(),Inputs::Intel(a)=>a.stop()}.map_err(err)?;
        if !valid{return Err("audio clock rejected".into())}
    }
    let mut tail_frames=0;
    if manual && (progress || submitted>frames) && !source_lost {
        let r=engine.resources(&key).map_err(err)?;
        while let Some(p)=r.desktop.trailing_packet(end).map_err(err)? {
            let started=Instant::now();
            if let Some(p)=p {
                r.mux.as_mut().ok_or("mux")?.push_video(TimedPacket{pts:p.pts,bytes:p.bytes}).map_err(err)?;
                frames+=1;
            }
            mux_timing.observe(started);
            tail_frames+=1;submitted+=1;
        }
    }
    let video_end=engine.resources(&key).map_err(err)?.desktop.video_end(end).map_err(err)?;
    engine.stop(&key).map_err(err)?;
    {
        let r=engine.resources(&key).map_err(err)?;
        while let Some(p)=r.desktop.drain_packet().map_err(err)? {
            let started=Instant::now();
            r.mux.as_mut().ok_or("mux")?.push_video(TimedPacket{pts:p.pts,bytes:p.bytes}).map_err(err)?;
            mux_timing.observe(started);
            frames+=1;
        }
    }
    engine.resources(&key).map_err(err)?.mux.as_mut().ok_or("mux")?.flush()?;
    if frames!=submitted {return Err("encoder drain count mismatch".into())}
    if !progress && frames>=2 && dir.is_dir() {
        emit(Event::Progress{binding:binding.clone(),frames:1})?;
        progress=true;
    }
    if manual&&dir.is_dir(){
        let (stages,counts)=engine.resources(&key).map_err(err)?.desktop.pacing_stats();
        let (fresh,held,missed,late)=engine.resources(&key).map_err(err)?.desktop.rate_stats()
            .unwrap_or((frames,0,0,0));
        if fresh == 0 || fresh + held != frames { return Err("frame accounting mismatch".into()); }
        let value=serde_json::json!({"encoder":encoder,"stageFields":["count","totalUs","maxUs","over4ms","over10ms"],"acquire":stages[0],"cursor":stages[1],"encode":stages[2],"acquired":counts[0],"timeouts":counts[1],"skipped":counts[2],"audioPump":audio_timing.json(),"desktopStep":step_timing.json(),"muxPush":mux_timing.json(),"targetFps":plan.video.as_ref().map(|v|v.fps).unwrap_or(30),"realFrames":fresh,"heldFrames":held,"heldAtStop":tail_frames,"outputFrames":frames,"missedSlots":missed,"maxLate100ns":late,"targetMbps":plan.video.as_ref().map(|v|v.bitrate_mbps)});
        let _=fs::write(dir.join("frame-pacing.json"),value.to_string());
    }
    engine.resources(&key).map_err(err)?.desktop.close().map_err(err)?;
    if plan.recreate_after_frames.is_some() && (!induced||recreated!=1||source_lost){return Err("real source recreation was not proven".into())}
    if frames<2||!progress{
        if frames==0{engine.quiesced(&key).map_err(err)?;return emit(Event::Cancelled{binding})}
        return Err("insufficient real frames".into())
    }
    emit(Event::Draining{binding:binding.clone()})?;
    engine.drained(&key).map_err(err)?;
    emit(Event::Finalizing{binding:binding.clone()})?;
    let result=engine.resources(&key).map_err(err)?.mux.take().ok_or("mux")?.finish(video_end)?;
    engine.quiesced(&key).map_err(err)?;
    emit(Event::Finalized{binding:binding.clone()})?;
    let proof=if manual {
        if !dir.join("pending.mp4").is_file() || dir.join("recording.mp4").exists(){return Err("invalid staging file".into())}
        duluka_media::recover(&dir,result.expected)
    } else {recover_owned_scene(&dir,result.expected)}.map_err(err)?;
    if proof.video_frames!=frames||proof.audio_frames.len()!=opts.track_count(system) as usize || proof.audio_frames.contains(&0){return Err("desktop proof mismatch".into())}
    emit(Event::DesktopVerified{binding,target:plan,frames,decoded:proof.video_frames,end_100ns:proof.video_end,
        audio_tracks:proof.audio_frames.len() as u64,max_frame_hold_100ns:result.timing.max_frame_duration_100ns,source_recreations:recreated,scene_hits:proof.scene_hits})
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

