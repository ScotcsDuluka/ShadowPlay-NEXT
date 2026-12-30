//! Isolated P13 harness. Default/list/preflight NEVER acquire pixels or PCM.
//! Actual run requires an explicit privacy-cleared scene argument and exact target.
use duluka_audio::{Audio, Selection, Track, Wasapi};
use duluka_media::{Plan, TimedMux, TimedPacket, recover, recover_owned_scene};
use duluka_session::{Binding, Engine, qpc};
use duluka_video::pipeline::{Desktop, DesktopStep, Target, displays};
use serde::Deserialize;
use serde_json::json;
use std::{
    env, fs,
    os::windows::fs::MetadataExt,
    path::{Path, PathBuf},
    process::ExitCode,
    thread,
    time::{Duration, Instant},
};
type Result<T> = std::result::Result<T, String>;
fn err(e: impl std::fmt::Debug) -> String {
    format!("{e:?}")
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct TargetPlan {
    monitor_id: String,
    luid: String,
    output: u32,
    width: u32,
    height: u32,
    rotation: i32,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct TestPlan {
    target: TargetPlan,
    duration_ms: u64,
    output: PathBuf,
    system_endpoint: Option<String>,
    mic_endpoint: Option<String>,
    #[serde(default)]
    owned_scene: bool,
    #[serde(default)]
    mic_fault_after_ms: Option<u64>,
}
impl TestPlan {
    fn read(path: &Path) -> Result<Self> {
        if !path.is_absolute() {
            return Err("absolute plan path required".into());
        }
        let bytes = fs::read(path).map_err(err)?;
        if bytes.len() > 8192 {
            return Err("plan too large".into());
        }
        serde_json::from_slice(&bytes).map_err(err)
    }
    fn target(&self) -> Result<Target> {
        if self.target.luid.len() != 16 || !self.target.luid.bytes().all(|x| x.is_ascii_hexdigit())
        {
            return Err("LUID".into());
        }
        Ok(Target {
            monitor_id: self.target.monitor_id.clone(),
            luid: u64::from_str_radix(&self.target.luid, 16).map_err(err)?,
            output: self.target.output,
            width: self.target.width,
            height: self.target.height,
            rotation: self.target.rotation,
        })
    }
    fn validate(&self) -> Result<Target> {
        if !(500..=5000).contains(&self.duration_ms) {
            return Err("duration must be 500..5000ms".into());
        }
        if !self.output.is_absolute() || self.output.exists() || self.output.file_name().is_none() {
            return Err("new absolute output required".into());
        }
        for dir in self.output.parent().ok_or("output parent")?.ancestors() {
            let m = fs::symlink_metadata(dir).map_err(err)?;
            if !m.is_dir() || m.file_attributes() & 0x400 != 0 {
                return Err("output reparse/non-directory".into());
            }
        }
        if self.owned_scene && self.system_endpoint.is_some(){return Err("owned scene test is video or explicitly cleared mic-only".into())}
        if self.mic_fault_after_ms.is_some_and(|n|!self.owned_scene||self.mic_endpoint.is_none()||self.system_endpoint.is_some()||!(500..=1500).contains(&n)||self.duration_ms!=3000){return Err("invalid mic test fault plan".into())}
        let target = self.target()?;
        target.validate().map_err(err)?;
        if let Some(id) = &self.system_endpoint {
            Wasapi::validate_endpoint(Track::System, id).map_err(err)?;
        }
        if let Some(id) = &self.mic_endpoint {
            Wasapi::validate_endpoint(Track::Mic, id).map_err(err)?;
        }
        Ok(target)
    }
}
struct Resources {
    desktop: Desktop,
    mux: Option<TimedMux>,
}
fn pump(
    audio: &mut Audio<Wasapi>,
    engine: &mut Engine<Resources>,
    key: &Binding,
    system: bool,
    mic: bool,
) -> Result<()> {
    for (track, enabled) in [(Track::System, system), (Track::Mic, mic)] {
        if !enabled {
            continue;
        }
        for _ in 0..16 {
            let Some(block) = audio.poll(engine, track).map_err(err)? else {
                break;
            };
            engine
                .resources(key)
                .map_err(err)?
                .mux
                .as_mut()
                .ok_or("mux")?
                .push_audio(block)
                .map_err(err)?;
        }
    }
    Ok(())
}
fn run(plan: TestPlan, audio_cleared: bool, owned_tone: bool) -> Result<()> {
    let system = plan.system_endpoint.is_some();
    let mic = plan.mic_endpoint.is_some();
    if (system || mic) && !audio_cleared {
        return Err("explicit audio-clearance flag required".into());
    }
    if owned_tone && (!system || mic || plan.duration_ms != 3000) {
        return Err("owned tone requires exact 3-second system-only plan".into());
    }
    #[cfg(not(feature = "live-tone"))]
    if owned_tone {
        return Err("live-tone fixture disabled".into());
    }
    #[cfg(feature = "live-tone")]
    let tone_endpoint = if owned_tone {
        plan.system_endpoint.clone()
    } else {
        None
    };
    let target = plan.validate()?;
    let media = Plan {
        width: target.width,
        height: target.height,
        system,
        mic,
    };
    let desktop = Desktop::open(target).map_err(err)?;
    let mux = TimedMux::new(plan.output.clone(), media, 16 * 1024 * 1024).map_err(err)?;
    let mut engine = Engine::default();
    let key = engine
        .start(
            "P13-live-validation",
            Resources {
                desktop,
                mux: Some(mux),
            },
        )
        .map_err(err)?;
    let mut audio = Audio::<Wasapi>::open(
        &engine,
        &key,
        Selection {
            system: plan.system_endpoint,
            mic: plan.mic_endpoint,
        },
    )
    .map_err(err)?;
    #[cfg(feature = "live-tone")]
    let mut tone = match tone_endpoint {
        Some(id) => Some(duluka_audio::tone_fixture::ToneFixture::open(&id).map_err(err)?),
        None => None,
    };
    let start = Instant::now();
    let limit = Duration::from_millis(plan.duration_ms);
    let mut last_frame: Option<Instant> = None;
    let mut frames = 0;
    let mut recreated = 0;
    while start.elapsed() < limit {
        #[cfg(feature = "live-tone")]
        if let Some(t) = tone.as_mut() {
            t.pump().map_err(err)?;
        }
        pump(&mut audio, &mut engine, &key, system, mic)?;
        if plan.mic_fault_after_ms.is_some_and(|ms|start.elapsed()>=Duration::from_millis(ms)){
            let report=audio.report(Track::Mic).ok_or("mic not opened")?;
            if !report.acceptable() || frames==0{return Err("no actual mic/video evidence before fault".into())}
            // Deliberate test-only endpoint stop, not a physical driver failure:
            // follow fail-closed behavior, do not finish or publish this pending MP4.
            audio.stop().map_err(err)?;
            if !matches!(audio.poll(&mut engine,Track::Mic),Err(duluka_audio::Fault::Stopped)){return Err("mic lane did not fail closed".into())}
            engine.stop(&key).map_err(err)?;engine.resources(&key).map_err(err)?.desktop.close().map_err(err)?;
            engine.drained(&key).map_err(err)?;engine.quiesced(&key).map_err(err)?;
            if plan.output.join("recording.mp4").exists(){return Err("unexpected final media".into())}
            println!("{}",json!({"outcome":"Failed","reason":"test_mic_endpoint_stopped","recordingPublished":false,
                "micValidPackets":report.valid,"realFrames":frames,"sessionId":key.session_id,"captureElapsedMs":start.elapsed().as_millis()}));
            return Ok(())
        }
        match Desktop::step(&mut engine, &key, |r: &mut Resources| &mut r.desktop).map_err(err)? {
            DesktopStep::Queued => last_frame=Some(Instant::now()),
            DesktopStep::Frame(packet) => {
                last_frame = Some(Instant::now());
                frames += 1;
                engine
                    .resources(&key)
                    .map_err(err)?
                    .mux
                    .as_mut()
                    .ok_or("mux")?
                    .push_video(TimedPacket {
                        pts: packet.pts,
                        bytes: packet.bytes,
                    })
                    .map_err(err)?;
            }
            DesktopStep::Recreated { generation } => {
                recreated += 1;
                eprintln!("source generation {generation}");
            }
            DesktopStep::SourceLost => eprintln!("source interrupted"),
            DesktopStep::Waiting => thread::sleep(Duration::from_millis(1)),
        }
        if last_frame.is_some_and(|t| t.elapsed() > Duration::from_millis(250))
            || (last_frame.is_none() && start.elapsed() > Duration::from_millis(1000))
        {
            return Err("no real frame / bounded gap exceeded".into());
        }
    }
    pump(&mut audio, &mut engine, &key, system, mic)?;
    let end = engine.timestamp(&key, qpc().map_err(err)?).map_err(err)?;
    for track in [Track::System, Track::Mic] {
        if let Some(report) = audio.report(track) {
            if !report.acceptable() {
                return Err("audio drift rejected".into());
            }
        }
    }
    audio.stop().map_err(err)?;
    #[cfg(feature = "live-tone")]
    if let Some(t) = tone.as_mut() {
        t.stop().map_err(err)?;
    }
    engine.stop(&key).map_err(err)?;
    {
        let r=engine.resources(&key).map_err(err)?;
        while let Some(p)=r.desktop.drain_packet().map_err(err)? {
            r.mux.as_mut().ok_or("mux")?.push_video(TimedPacket{pts:p.pts,bytes:p.bytes}).map_err(err)?;
            frames+=1;
        }
    }
    engine
        .resources(&key)
        .map_err(err)?
        .desktop
        .close()
        .map_err(err)?;
    engine.drained(&key).map_err(err)?;
    let result = engine
        .resources(&key)
        .map_err(err)?
        .mux
        .take()
        .ok_or("mux")?
        .finish(end, false)
        .map_err(err)?;
    engine.quiesced(&key).map_err(err)?;
    eprintln!(
        "finalized candidate: expected {:?}, timing {:?}",
        result.expected, result.timing
    );
    let proof = if plan.owned_scene { recover_owned_scene(&plan.output,result.expected) } else { recover(&plan.output,result.expected) }.map_err(err)?;
    println!(
        "{}",
        json!({"source":"Desktop","jobId":key.job_id,"sessionId":key.session_id,"mediaVerified":true,"sceneVerified":plan.owned_scene,"sceneHits":proof.scene_hits,"realFrames":frames,"decodedFrames":proof.video_frames,"videoEnd100ns":proof.video_end,"audioEnds100ns":proof.audio_end,"sourceRecreations":recreated,"maxFrameHold100ns":result.timing.max_frame_duration_100ns,"output":plan.output.join("recording.mp4")})
    );
    Ok(())
}
fn main() -> ExitCode {
    let args: Vec<_> = env::args_os().skip(1).collect();
    let result=match args.as_slice(){
        [a] if a=="--default-render"=>Wasapi::default_render_id().map_err(err).map(|id|println!("{}",json!({"metadataOnly":true,"renderEndpoint":id}))),
        [a] if a=="--list-targets"=>displays().map_err(err).map(|ds|{
            let items:Vec<_>=ds.iter().map(|t|json!({"monitorId":t.monitor_id,"luid":format!("{:016X}",t.luid),"output":t.output,"width":t.width,"height":t.height,"rotation":t.rotation,"physicalEligible":t.validate().is_ok()})).collect();
            println!("{}",json!({"metadataOnly":true,"targets":items}));
        }),
        [a,p] if a=="--preflight"=>TestPlan::read(Path::new(p)).and_then(|p|p.validate()).map(|t|println!("{}",json!({"metadataOnly":true,"eligible":true,"luid":format!("{:016X}",t.luid),"output":t.output,"width":t.width,"height":t.height}))),
        [a,p] if a=="--run-cleared-scene"=>TestPlan::read(Path::new(p)).and_then(|p|run(p,false,false)),
        [a,p,b] if a=="--run-cleared-scene"&&b=="--audio-cleared"=>TestPlan::read(Path::new(p)).and_then(|p|run(p,true,false)),
        [a,p,b] if a=="--run-cleared-scene"&&b=="--owned-tone-cleared"=>TestPlan::read(Path::new(p)).and_then(|p|run(p,true,true)),
        _=>Err("Use --list-targets or --preflight PLAN; live execution requires --run-cleared-scene PLAN and separate audio clearance.".into())
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("P13: {e}");
            ExitCode::FAILURE
        }
    }
}
