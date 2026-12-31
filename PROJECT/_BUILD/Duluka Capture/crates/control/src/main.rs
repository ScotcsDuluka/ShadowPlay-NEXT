//! Bounded P12 synthetic worker. Never initializes DXGI duplication or WASAPI.
use duluka_control::{Binding, Command, Event, FRAMES, HEIGHT, RATE, WIDTH, read, valid_id, write};
use duluka_media::{Expected, Mux, Plan, recover};
use duluka_session::{Engine, ticks};
use duluka_video::pipeline::{Pipeline, nvidia_luids};
use std::{
    env, io,
    path::PathBuf,
    process::ExitCode,
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

#[cfg(feature="desktop-test")]
mod desktop_job;
type Result<T> = std::result::Result<T, String>;
fn err(e: impl std::fmt::Debug) -> String {
    format!("{e:?}")
}
fn emit(event: Event) -> Result<()> {
    write(&mut io::stdout().lock(), event).map_err(err)
}
fn pipeline() -> Result<Pipeline> {
    let luid = *nvidia_luids()
        .map_err(err)?
        .first()
        .ok_or("no NVIDIA adapter")?;
    Pipeline::new(luid, WIDTH, HEIGHT).map_err(err)
}
struct Resources {
    gpu: Pipeline,
    mux: Option<Mux>,
}

fn record(job: &str, dir: PathBuf, bound: &mut Option<Binding>) -> Result<()> {
    if !valid_id(job)
        || !dir.is_absolute()
        || dir.file_name().and_then(|x| x.to_str()) != Some(job)
        || dir.exists()
    {
        return Err("invalid job/output".into());
    }
    let mut engine = Engine::default();
    let gpu = pipeline()?;
    let key = engine
        .start_synthetic(job, Resources { gpu, mux: None })
        .map_err(err)?;
    let binding = Binding {
        job_id: key.job_id.clone(),
        session_id: key.session_id.clone(),
    };
    *bound = Some(binding.clone());
    // Parent owns write end. Any EOF/error requests bounded stop; no orphan capture.
    let (tx, rx) = mpsc::sync_channel(1);
    let stop_key = binding.clone();
    thread::spawn(move || {
        let mut input = io::stdin().lock();
        loop {
            match read::<Command>(&mut input) {
                Ok(Command::Stop { binding }) if binding == stop_key => {
                    let _ = tx.send(());
                    break;
                }
                Ok(_) => continue, // stale stop binding
                Err(_) => {
                    let _ = tx.send(());
                    break;
                }
            }
        }
    });
    emit(Event::Bound {
        binding: binding.clone(),
    })?;
    let plan = Plan {
        width: WIDTH,
        height: HEIGHT,
        system: false,
        mic: false,
    };
    let clock = Instant::now();
    let mut frames = 0;
    for frame in 0..FRAMES {
        let due = clock + Duration::from_nanos(frame * 1_000_000_000 / RATE);
        if rx
            .recv_timeout(due.saturating_duration_since(Instant::now()))
            .is_ok()
            || rx.try_recv().is_ok()
        {
            break;
        }
        let pts = engine.synthetic_frame(&key, frame, RATE).map_err(err)?;
        let resource = engine.resources(&key).map_err(err)?;
        let packet = resource.gpu.synthetic(frame as u32).map_err(err)?;
        if packet.pts != pts {
            return Err("timestamp mismatch".into());
        }
        let dur = ticks(frame + 1, RATE).map_err(err)? - pts;
        match resource.mux.as_mut() {
            Some(mux) => mux.video(&packet.bytes, pts, dur).map_err(err)?,
            None => {
                resource.mux = Some(
                    Mux::start(&dir, plan, &packet.bytes, pts, dur, 16 * 1024 * 1024)
                        .map_err(err)?,
                )
            }
        }
        frames += 1;
        if frames == 1 {
            if emit(Event::Progress {
                binding: binding.clone(),
                frames,
            })
            .is_err()
            {
                break;
            }
        }
    }
    engine.stop(&key).map_err(err)?;
    if frames == 0 {
        engine.quiesced(&key).map_err(err)?;
        return emit(Event::Cancelled { binding });
    }
    let _ = emit(Event::Draining {
        binding: binding.clone(),
    });
    engine
        .resources(&key)
        .map_err(err)?
        .gpu
        .close()
        .map_err(err)?;
    engine.drained(&key).map_err(err)?;
    let _ = emit(Event::Finalizing {
        binding: binding.clone(),
    });
    engine
        .resources(&key)
        .map_err(err)?
        .mux
        .take()
        .ok_or("mux missing")?
        .finalize()
        .map_err(err)?;
    engine.quiesced(&key).map_err(err)?;
    let _ = emit(Event::Finalized {
        binding: binding.clone(),
    });
    let expected = Expected {
        plan,
        frames,
        end_100ns: ticks(frames, RATE).map_err(err)?,
        markers: true,
    };
    let evidence = recover(&dir, expected).map_err(err)?;
    let receipt = Event::Verified {
        binding,
        frames,
        decoded: evidence.video_frames,
        end_100ns: evidence.video_end,
        audio_tracks: evidence.audio_frames.len() as u64,
    };
    let mut file = std::fs::File::create_new(dir.join("verified.bin")).map_err(err)?;
    write(&mut file, &receipt).map_err(err)?;
    file.sync_all().map_err(err)?;
    drop(file);
    let _ = emit(receipt);
    Ok(())
}
fn recheck(dir: PathBuf) -> Result<()> {
    use std::io::Read;
    let mut file = std::fs::File::open(dir.join("verified.bin")).map_err(err)?;
    let Event::Verified {
        binding,
        frames,
        decoded,
        end_100ns,
        audio_tracks,
    } = read::<Event>(&mut file).map_err(err)?
    else {
        return Err("invalid receipt".into());
    };
    if !dir.is_absolute()
        || !valid_id(&binding.job_id)
        || !valid_id(&binding.session_id)
        || dir.file_name().and_then(|s| s.to_str()) != Some(binding.job_id.as_str())
        || file.read(&mut [0]).map_err(err)? != 0
        || !(1..=FRAMES).contains(&frames)
        || decoded != frames
        || audio_tracks != 0
    {
        return Err("invalid receipt".into());
    }
    let proof = duluka_media::verify(
        &dir.join("recording.mp4"),
        Expected {
            plan: Plan {
                width: WIDTH,
                height: HEIGHT,
                system: false,
                mic: false,
            },
            frames,
            end_100ns: ticks(frames, RATE).map_err(err)?,
            markers: true,
        },
    )
    .map_err(err)?;
    if proof.video_end != end_100ns
        || proof.video_frames != frames
        || !proof.audio_frames.is_empty()
    {
        return Err("media mismatch".into());
    }
    emit(Event::Verified {
        binding,
        frames,
        decoded: proof.video_frames,
        end_100ns: proof.video_end,
        audio_tracks: 0,
    })
}
fn main() -> ExitCode {
    let mut args = env::args_os().skip(1);
    let mut bound = None;
    let result = match args.next().as_deref().and_then(|s| s.to_str()) {
        Some("--probe") if args.next().is_none() => (|| {
            let mut gpu = pipeline()?;
            gpu.synthetic(0).map_err(err)?;
            gpu.close().map_err(err)?;
            emit(Event::Ready)
        })(),
        Some("--verify-synthetic") => match (args.next(), args.next()) {
            (Some(dir), None) => recheck(dir.into()),
            _ => Err("invalid arguments".into()),
        },
        #[cfg(feature="desktop-test")]
        Some("--desktop-preflight") => match (args.next(),args.next()) {
            (Some(plan),None) => desktop_job::parse(plan.to_str()).and_then(desktop_job::preflight).and_then(|_|emit(Event::Ready)),
            _ => Err("invalid arguments".into()),
        },
        #[cfg(all(feature="desktop-test",not(feature="product-manual")))]
        Some("--desktop-test-job") => match (args.next(),args.next(),args.next(),args.next()) {
            (Some(job),Some(dir),Some(plan),None) => desktop_job::dispatch(job.to_str(),dir.into(),plan.to_str(),&mut bound,false,false,None),
            _ => Err("invalid arguments".into()),
        },
        #[cfg(all(feature="dev-manual",not(feature="product-manual")))]
        Some("--dev-warm") => match (args.next(),args.next()){
            (Some(plan),None)=>desktop_job::warm(plan.to_str(),&mut bound),
            _=>Err("invalid arguments".into()),
        },
        #[cfg(all(feature="dev-manual",not(feature="product-manual")))]
        Some("--dev-manual-job") => match (args.next(),args.next(),args.next(),args.next()) {
            (Some(job),Some(dir),Some(plan),None) => desktop_job::dispatch(job.to_str(),dir.into(),plan.to_str(),&mut bound,true,false,None),
            _ => Err("invalid arguments".into()),
        },
        #[cfg(feature="product-manual")]
        Some("--product-manual-job") => match (args.next(),args.next(),args.next(),args.next()) {
            (Some(job),Some(dir),Some(plan),None)=>desktop_job::dispatch(job.to_str(),dir.into(),plan.to_str(),&mut bound,true,true,None),
            _=>Err("invalid arguments".into()),
        },
        #[cfg(not(feature="product-manual"))]
        Some("--synthetic-job") => match (args.next(), args.next(), args.next()) {
            (Some(job), Some(dir), None) => match job.to_str() {
                Some(job) => record(job, PathBuf::from(dir), &mut bound),
                None => Err("invalid job".into()),
            },
            _ => Err("invalid arguments".into()),
        },
        _ => Err("invalid arguments".into()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(reason) => {
            let _ = emit(Event::Failed {
                binding: bound,
                reason: reason.chars().take(256).collect(),
            });
            ExitCode::FAILURE
        }
    }
}
