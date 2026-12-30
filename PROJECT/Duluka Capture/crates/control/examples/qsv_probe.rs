//! Owned surfaces + generated PCM through the real manual mux. No screen or audio capture.
use duluka_audio::{Block, MixSettings, RATE, Track};
use duluka_media::{Plan, TimedMux, TimedPacket, recover};
use duluka_session::ticks;
use duluka_video::pipeline::{Pipeline, displays, encoder_for_luid};
use std::{path::PathBuf, time::Instant};

fn amp(track: Track, frame: u64) -> i16 {
    let freq = if track == Track::System {
        500.0
    } else {
        1000.0
    };
    (6000.0 * (std::f64::consts::TAU * freq * frame as f64 / f64::from(RATE)).sin()).round() as i16
}
fn pcm(track: Track, block: u64) -> Block {
    let offset = if track == Track::System { 0 } else { 96 };
    let start = block * 480 + offset;
    let channels = if track == Track::System { 2 } else { 1 };
    let mut samples = Vec::with_capacity(480 * channels as usize);
    for f in start..start + 480 {
        samples.extend(std::iter::repeat_n(amp(track, f), channels as usize));
    }
    Block {
        track,
        channels,
        start_100ns: ticks(start, RATE.into()).unwrap(),
        end_100ns: ticks(start + 480, RATE.into()).unwrap(),
        padding_frames: 0,
        samples,
    }
}

fn main() {
    let mut args = std::env::args().skip(1);
    let dir = PathBuf::from(args.next().unwrap());
    let fps: u32 = args.next().unwrap().parse().unwrap();
    let mbps: u32 = args.next().unwrap().parse().unwrap();
    let mode = args.next().unwrap();
    let seconds:u32=args.next().map_or(2,|s|s.parse().unwrap());
    assert!((1..=120).contains(&seconds));
    let duration=u64::from(seconds)*10_000_000;
    let d = displays()
        .unwrap()
        .into_iter()
        .find(|v| encoder_for_luid(v.luid).ok() == Some("qsv") && v.validate().is_ok())
        .expect("no validated physical Intel display");
    println!(
        "display={}",
        serde_json::json!({"monitorId":d.monitor_id,"luid":format!("{:016X}",d.luid),"output":d.output,"width":d.width,"height":d.height,"rotation":d.rotation,"durationMs":5000})
    );
    let (width, height) = if mode == "small" {
        (640, 360)
    } else {
        (d.width, d.height)
    };
    let system = matches!(mode.as_str(), "separate" | "mixed");
    let mic = system;
    let separate = mode == "separate";
    let plan = Plan {
        width,
        height,
        system,
        mic,
    };
    assert!(!dir.exists() && dir.is_absolute());
    assert!(Pipeline::new_configured(d.luid, width, height, 121, mbps).is_err());
    assert!(Pipeline::new_configured(d.luid, width, height, fps, 121).is_err());
    let start = Instant::now();
    let mut gpu = match Pipeline::new_configured(d.luid, width, height, fps, mbps) {
        Ok(gpu) => gpu,
        Err(e) => {
            eprintln!("QSV preflight failed: {e:?}");
            std::process::exit(2);
        }
    };
    let still = mode == "static";
    println!(
        "qsv hardware D3D11 init={}ms {}x{} {fps} FPS {mbps} Mbps {mode}",
        start.elapsed().as_millis(),
        width,
        height
    );
    if mode=="lifecycle" {
        gpu.preflight().unwrap();
        assert!(gpu.drain_packet().unwrap().is_none());
        gpu.close().unwrap();
        gpu.close().unwrap();
        for count in [0,1,2,3,4,5,17] {
            let mut test=Pipeline::new_configured(d.luid,width,height,fps,mbps).unwrap();
            let mut received=0u64;
            for i in 0..count {
                if let Some(p)=test.submit_marker(i,i).unwrap() {
                    assert_eq!(p.pts,ticks(received,fps.into()).unwrap());
                    received+=1;
                }
            }
            while let Some(p)=test.drain_packet().unwrap() {
                assert_eq!(p.pts,ticks(received,fps.into()).unwrap());
                received+=1;
            }
            assert_eq!(received,u64::from(count));
            assert!(test.drain_packet().unwrap().is_none());
            assert!(test.submit_marker(count,count).is_err());
            test.close().unwrap();
        }
        let mut abandoned=Pipeline::new_configured(d.luid,width,height,fps,mbps).unwrap();
        assert!(abandoned.submit_marker(0,0).unwrap().is_none());
        assert!(abandoned.close().is_err());
        println!("PASS preflight, short queues, repeated EOF, late submit, abandoned close");
        return;
    }
    let mut mux = if system {
        let mix = MixSettings {
            system_volume: 50,
            mic_volume: 50,
            mic_boost_db: 6,
            separate,
        };
        TimedMux::manual_desktop_audio_configured(dir.clone(), plan, 0, fps, mbps, mix)
    } else {
        TimedMux::manual_desktop_configured(dir.clone(), plan, 0, fps, mbps)
    }
    .unwrap();
    let mut audio = 0u64;
    let mut payload = 0u64;
    let start = Instant::now();
    let mut emitted=0u64;
    for n in 0..fps * seconds {
        if let Some(p)=gpu.submit_marker(n,if still {85} else {n}).unwrap() {
            assert_eq!(p.pts,ticks(emitted,fps.into()).unwrap());
            payload+=p.bytes.len() as u64;
            mux.push_video(TimedPacket{pts:p.pts,bytes:p.bytes}).unwrap();
            emitted+=1;
        }
        if system {
            while audio * 100_000 < ticks((n + 1).into(), fps.into()).unwrap() + 200_000 {
                mux.push_audio(pcm(Track::System, audio)).unwrap();
                mux.push_audio(pcm(Track::Mic, audio)).unwrap();
                audio += 1;
            }
        }
    }
    let before=emitted;
    while let Some(p)=gpu.drain_packet().unwrap() {
        assert_eq!(p.pts,ticks(emitted,fps.into()).unwrap());
        payload+=p.bytes.len() as u64;
        mux.push_video(TimedPacket{pts:p.pts,bytes:p.bytes}).unwrap();
        emitted+=1;
    }
    assert!(gpu.drain_packet().unwrap().is_none());
    assert_eq!(emitted,u64::from(fps*seconds));
    println!("submitted={emitted} before_flush={before} drained={}",emitted-before);
    println!(
        "synthetic frames + mux {:.2} frames/s, stream {:.3} Mbps",
        fps as f64 * f64::from(seconds) / start.elapsed().as_secs_f64(),
        payload as f64 / (125000.0*f64::from(seconds))
    );
    gpu.close().unwrap();
    gpu.close().unwrap();
    let done = mux.finish(duration, !still).unwrap();
    let proof = recover(&dir, done.expected).unwrap();
    assert_eq!(proof.video_frames, u64::from(fps * seconds));
    assert!(proof.video_end.abs_diff(duration) <= 10);
    assert_eq!(
        proof.audio_frames.len(),
        if separate {
            2
        } else if system {
            1
        } else {
            0
        }
    );
    assert!(
        proof
            .audio_end
            .iter()
            .all(|t| t.abs_diff(proof.video_end) <= 400_000)
    );
    assert!(payload.abs_diff(u64::from(mbps) * 125000 * u64::from(seconds)) < u64::from(mbps) * 2500 * u64::from(seconds));
    println!(
        "PASS decoded={} synthetic frames, end={}, audio={:?}",
        proof.video_frames, proof.video_end, proof.audio_frames
    );
}
