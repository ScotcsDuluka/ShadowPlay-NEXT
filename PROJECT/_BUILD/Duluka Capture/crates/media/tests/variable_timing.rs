//! Real NVENC and native MP4, test-owned synthetic texture and PCM only.
use duluka_audio::{Audio, Fault, Input, Selection, Source, Track};
use duluka_media::{Plan, TimedMux, TimedPacket, recover, recover_owned_scene};
use duluka_session::{Engine, ticks};
use duluka_video::pipeline::{Pipeline, nvidia_luids};
use std::{cell::Cell, path::PathBuf};
thread_local! {static EPOCH:Cell<u64>=const{Cell::new(0)};}
struct FixtureSource {
    track: Track,
    n: u64,
}
impl Source for FixtureSource {
    fn open(track: Track, id: &str) -> Result<Self, Fault> {
        assert_eq!(
            id,
            if track == Track::System {
                "synthetic-system"
            } else {
                "synthetic-mic"
            }
        );
        Ok(Self { track, n: 0 })
    }
    fn read(&mut self) -> Result<Option<Input>, Fault> {
        let n = self.n;
        self.n += 1;
        let ch = if self.track == Track::System { 2 } else { 1 };
        let samples = (0..480)
            .flat_map(|x| {
                std::iter::repeat_n(
                    if (x + n * 480) % 96 < 48 {
                        1800i16
                    } else {
                        -1800i16
                    },
                    ch,
                )
            })
            .collect();
        Ok(Some(Input {
            position: n * 480,
            frames: 480,
            stamp: Some(EPOCH.with(Cell::get) + n * 100_000),
            discontinuity: false,
            samples: Some(samples),
        }))
    }
    fn stop(&mut self) -> Result<(), Fault> {
        Ok(())
    }
}
struct Resources {
    gpu: Pipeline,
    mux: Option<TimedMux>,
}
fn pts(n: u64) -> u64 {
    // Two intervals: 16.667 ms then 50 ms, with 30 FPS mean. Not a CFR fixture.
    ticks(n / 2 * 2, 30).unwrap() + if n % 2 == 1 { 166_667 } else { 0 }
}
#[test]
#[ignore = "Real NVENC hardware, variable synthetic texture and PCM only"]
fn native_variable_timing_with_session_audio() -> Result<(), Box<dyn std::error::Error>> {
    scenario(0,false)?;
    scenario(1_200_000,false)?;
    scenario(1_200_123,false)
}
#[test]
#[ignore = "Owned synthetic scene markers and generated mic PCM; no actual microphone"]
fn native_owned_scene_and_mic_pcm()->Result<(),Box<dyn std::error::Error>>{scenario(2_000_000,true)}
#[test]
#[ignore = "NVENC synthetic textures only, no desktop or audio"]
fn manual_long_video() {
    let dir = PathBuf::from(std::env::var_os("NEXT_P13_PROOF_DIR").unwrap())
        .join(format!("manual-long-{}",std::process::id()));
    let plan = Plan {width:640,height:360,system:false,mic:false};
    let mut mux = TimedMux::manual_desktop(dir.clone(),plan,0).unwrap();
    let mut gpu = Pipeline::new(nvidia_luids().unwrap()[0],640,360).unwrap();
    for n in 0..720 {
        let time = ticks(n,30).unwrap() + if n >= 320 {10_000_000} else {0};
        let packet = gpu.synthetic_at((n%256) as u32,time).unwrap();
        mux.push_video(TimedPacket{pts:packet.pts,bytes:packet.bytes}).unwrap();
    }
    gpu.close().unwrap();
    let result = mux.finish(250_000_000,true).unwrap();
    assert_eq!(result.expected.frames,720);
    assert_eq!(result.expected.end_100ns,250_000_000);
    let evidence = recover(&dir,result.expected).unwrap();
    assert_eq!(evidence.video_frames,720);
    assert!(evidence.audio_frames.is_empty());
    println!("full decode {} frames, end {} ticks", evidence.video_frames,evidence.video_end);
}
#[test]
#[ignore = "NVENC generated textures and system PCM only"]
fn manual_system_pcm() -> Result<(), Box<dyn std::error::Error>> {
    run_scenario(1_300_000,false,true)
}
fn scenario(offset: u64, owned_mic:bool) -> Result<(), Box<dyn std::error::Error>> {
    run_scenario(offset,owned_mic,false)
}
fn run_scenario(offset:u64,owned_mic:bool,manual:bool) -> Result<(),Box<dyn std::error::Error>> {
    let base = std::env::var_os("NEXT_P13_PROOF_DIR")
        .map(PathBuf::from)
        .unwrap_or(std::env::current_dir()?.join("../../target"));
    std::fs::create_dir_all(&base)?;
    let dir = base.join(format!("variable-{}-{}", std::process::id(), offset));
    let plan = Plan {
        width: 640,
        height: 360,
        system: !owned_mic,
        mic: !manual,
    };
    let gpu = Pipeline::new(nvidia_luids().unwrap()[0], 640, 360).unwrap();
    let mux = if manual {TimedMux::manual_desktop(dir.clone(),plan,0)} else {TimedMux::new(dir.clone(),plan,0)}.unwrap();
    let mut engine = Engine::default();
    let key = engine
        .start_synthetic(
            "variable-synthetic",
            Resources {
                gpu,
                mux: Some(mux),
            },
        )
        .unwrap();
    EPOCH.with(|v| v.set(engine.epoch_100ns(&key).unwrap()));
    let mut audio = Audio::<FixtureSource>::open(
        &engine,
        &key,
        Selection {
            system: (!owned_mic).then(||"synthetic-system".into()),
            mic: (!manual).then(||"synthetic-mic".into()),
        },
    )
    .unwrap();
    let mut audio_count = 0u64;
    let frame_time = |n| pts(n) + if manual && n>0 {30_000_000} else {0};
    for n in 0..60 {
        let stamp = engine.synthetic_frame_at(&key, n, offset + frame_time(n)).unwrap();
        let resource = engine.resources(&key).unwrap();
        let marker=if owned_mic{if n%2==0{0x55}else{0xaa}}else{n as u32};let packet = resource.gpu.synthetic_at(marker, stamp).unwrap();
        resource
            .mux
            .as_mut()
            .unwrap()
            .push_video(TimedPacket {
                pts: packet.pts,
                bytes: packet.bytes,
            })
            .unwrap();
        // Feed both lanes ahead by 20ms, exercising bounded queue and final trim.
        while audio_count * 100_000 < offset + frame_time(n + 1) + 200_000 {
            for track in [Track::System, Track::Mic] {
                if manual&&track==Track::Mic || owned_mic&&track==Track::System{continue}
                let block = audio.poll(&mut engine, track).unwrap().unwrap();
                engine
                    .resources(&key)
                    .unwrap()
                    .mux
                    .as_mut()
                    .unwrap()
                    .push_audio(block)
                    .unwrap();
            }
            audio_count += 1;
        }
    }
    if !manual {assert!(audio.report(Track::Mic).unwrap().acceptable());}if !owned_mic{assert!(audio.report(Track::System).unwrap().acceptable())}
    audio.stop().unwrap();
    engine.stop(&key).unwrap();
    engine.resources(&key).unwrap().gpu.close().unwrap();
    engine.drained(&key).unwrap();
    let result = engine
        .resources(&key)
        .unwrap()
        .mux
        .take()
        .unwrap()
        .finish(offset + frame_time(60), !owned_mic)
        .unwrap();
    engine.quiesced(&key).unwrap();
    assert_eq!(result.expected.frames, 60);
    assert_eq!(result.expected.end_100ns, frame_time(60));
    assert_eq!(result.timing.media_origin_100ns, offset);
    if !owned_mic && !manual{assert_eq!(result.timing.audio_preroll_trimmed_frames,[((offset as u128*48_000).div_ceil(10_000_000)) as u64;2]);}
    assert!(result.timing.max_frame_duration_100ns >= 499_999);
    if manual {assert!(result.timing.audio_trimmed_frames[0]>0);}
    if !owned_mic && !manual{assert!(result.timing.audio_trimmed_frames.iter().all(|x| *x > 0));}
    let proof=if owned_mic{recover_owned_scene(&dir,result.expected)}else{recover(&dir,result.expected)}.unwrap();
    assert_eq!(proof.video_frames,60);assert_eq!(proof.audio_frames.len(),if owned_mic||manual{1}else{2});if owned_mic{assert_eq!(proof.scene_hits,[30,30]);}
    assert!(
        proof
            .audio_end
            .iter()
            .all(|t| t.abs_diff(proof.video_end) <= 400_000)
    );
    println!(
        "P13 variable timing {:?}; decode {:?}; path {}",
        result.timing,
        proof,
        dir.display()
    );
    Ok(())
}

/// Synthetic source loss/reopen through the same budget used by Desktop::step.
/// Real NVENC, Media Foundation and two deterministic PCM fixtures; no display,
/// loopback or microphone is opened by this test. Physical DXGI ACCESS_LOST
/// acceptance remains a separate explicitly scoped test.
#[test]
#[ignore = "Uses NVIDIA hardware; owned textures and synthetic audio only"]
fn native_same_session_source_recovery() -> Result<(), Box<dyn std::error::Error>> {
    use duluka_session::{Error as SessionError, qpc, qpc_frequency};
    use duluka_video::pipeline::recovery::{RecoveryAction, RecoveryBudget, RecoveryError};
    use std::time::{Duration, Instant};
    let base = std::env::var_os("NEXT_P13_PROOF_DIR")
        .map(PathBuf::from)
        .unwrap_or(std::env::current_dir()?.join("../../target"));
    std::fs::create_dir_all(&base)?;
    let dir = base.join(format!("recovery-synthetic-{}", std::process::id()));
    let plan = Plan {
        width: 640,
        height: 360,
        system: true,
        mic: true,
    };
    let gpu = Pipeline::new(nvidia_luids().unwrap()[0], plan.width, plan.height).unwrap();
    let mux = TimedMux::new(dir.clone(), plan, 0).unwrap();
    let mut engine = Engine::default();
    let key = engine
        .start(
            "synthetic-recovery",
            Resources {
                gpu,
                mux: Some(mux),
            },
        )
        .unwrap();
    let id = key.session_id.clone();
    let epoch = engine.epoch_100ns(&key).unwrap();
    EPOCH.with(|v| v.set(epoch));
    let start = qpc().unwrap();
    let hz = qpc_frequency().unwrap();
    let raw = |slot: u64| start + ((slot as u128 * hz as u128) / 30) as u64;
    let mut audio = Audio::<FixtureSource>::open(
        &engine,
        &key,
        Selection {
            system: Some("synthetic-system".into()),
            mic: Some("synthetic-mic".into()),
        },
    )
    .unwrap();
    let mut audio_count = 0u64;
    let mut generation = 1;
    let mut budget = RecoveryBudget::default();
    let original_resources = engine.resources(&key).unwrap() as *const Resources as usize;
    let first_pts = engine.timestamp(&key, start).unwrap();
    for frame in 0..60u64 {
        let slot = frame + if frame >= 30 { 3 } else { 0 };
        if frame == 30 {
            let fault = Instant::now();
            budget.lost(fault).unwrap();
            assert_eq!(
                budget.poll(fault + Duration::from_millis(24)),
                Ok(RecoveryAction::Wait)
            );
            assert_eq!(
                budget.poll(fault + Duration::from_millis(25)),
                Ok(RecoveryAction::Reopen)
            );
            budget.retry(fault + Duration::from_millis(35)).unwrap();
            assert_eq!(
                budget.poll(fault + Duration::from_millis(60)),
                Ok(RecoveryAction::Reopen)
            );
            // No generation advances until same-target reopen is successful.
            assert_eq!(engine.status().unwrap().2, generation);
            budget.reopened(fault + Duration::from_millis(65)).unwrap();
            generation = engine.switch_source(&key, generation, raw(31)).unwrap();
            assert_eq!(generation, 2);
            assert_eq!(
                engine.real_frame(&key, 1, raw(slot)),
                Err(SessionError::Generation)
            );
            assert_eq!(engine.epoch_100ns(&key).unwrap(), epoch);
            assert_eq!(engine.status().unwrap().0.session_id, id);
            assert_eq!(
                engine.resources(&key).unwrap() as *const Resources as usize,
                original_resources
            );
        }
        let pts = engine.real_frame(&key, generation, raw(slot)).unwrap();
        let resources = engine.resources(&key).unwrap();
        let packet = resources.gpu.synthetic_at(frame as u32, pts).unwrap();
        resources
            .mux
            .as_mut()
            .unwrap()
            .push_video(TimedPacket {
                pts: packet.pts,
                bytes: packet.bytes,
            })
            .unwrap();
        // Continuously feed the two original, independent PCM lanes across source loss.
        while audio_count * 100_000 < pts + 500_000 {
            for track in [Track::System, Track::Mic] {
                let block = audio.poll(&mut engine, track).unwrap().unwrap();
                engine
                    .resources(&key)
                    .unwrap()
                    .mux
                    .as_mut()
                    .unwrap()
                    .push_audio(block)
                    .unwrap();
            }
            audio_count += 1;
        }
    }
    assert_eq!(budget.attempts(), 2);
    assert_eq!(budget.lost(Instant::now()), Err(RecoveryError::Exhausted));
    assert!(audio.report(Track::System).unwrap().acceptable());
    assert!(audio.report(Track::Mic).unwrap().acceptable());
    audio.stop().unwrap();
    let horizon = engine.timestamp(&key, raw(63)).unwrap();
    engine.stop(&key).unwrap();
    engine.resources(&key).unwrap().gpu.close().unwrap();
    engine.drained(&key).unwrap();
    let result = engine
        .resources(&key)
        .unwrap()
        .mux
        .take()
        .unwrap()
        .finish(horizon, true)
        .unwrap();
    engine.quiesced(&key).unwrap();
    assert_eq!(result.expected.frames, 60);
    assert_eq!(result.timing.media_origin_100ns, first_pts);
    assert!(result.timing.max_frame_duration_100ns >= 1_333_330);
    assert!(result.timing.max_frame_duration_100ns <= 2_500_000);
    let proof = recover(&dir, result.expected).unwrap();
    assert_eq!(proof.video_frames, 60);
    assert_eq!(proof.audio_frames.len(), 2);
    assert!(
        proof
            .audio_end
            .iter()
            .all(|t| t.abs_diff(proof.video_end) <= 400_000)
    );
    println!(
        "P13 synthetic recovery session={} generation={} attempts={} timing {:?}; decode {:?}; path {}",
        id,
        generation,
        budget.attempts(),
        result.timing,
        proof,
        dir.display()
    );
    Ok(())
}
