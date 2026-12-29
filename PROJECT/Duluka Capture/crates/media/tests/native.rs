use duluka_audio::{Block, Track};
use duluka_media::*;
use duluka_session::ticks;
use duluka_video::pipeline::{Pipeline, nvidia_luids};
use std::{fs, path::Path};

fn fixture(dir: &Path, frames: u64, system: bool, mic: bool) -> Result<Expected> {
    let plan = Plan {
        width: 640,
        height: 360,
        system,
        mic,
    };
    let expected = Expected {
        plan,
        frames,
        end_100ns: ticks(frames, 30).unwrap(),
        markers: true,
    };
    let mut gpu = Pipeline::new(nvidia_luids().unwrap()[0], 640, 360).unwrap();
    let first = gpu.synthetic(0).unwrap();
    let mut mux = Mux::start(dir, plan, &first.bytes, first.pts, ticks(1, 30).unwrap(), 0)?;
    for n in 0..frames {
        let end = ticks(n + 1, 30).unwrap();
        if n > 0 {
            let p = gpu.synthetic(n as u32).unwrap();
            mux.video(&p.bytes, p.pts, end - p.pts)?;
        }
        for (track, channels, on) in [(Track::System, 2, system), (Track::Mic, 1, mic)] {
            if !on {
                continue;
            }
            let samples = (0..1600)
                .flat_map(|x| {
                    let v = if (n * 1600 + x) % (96 * channels as u64) < 48 * channels as u64 {
                        1800
                    } else {
                        -1800
                    };
                    std::iter::repeat_n(v, channels as usize)
                })
                .collect();
            mux.audio(&Block {
                track,
                channels,
                start_100ns: ticks(n, 30).unwrap(),
                end_100ns: end,
                padding_frames: 0,
                samples,
            })?;
        }
    }
    gpu.close().unwrap();
    let stage = mux.finalize()?;
    println!("stage {}", stage.display());
    Ok(expected)
}
#[test]
#[ignore = "Real NVENC, synthetic BGRA and PCM only"]
fn native_media() -> Result<()> {
    let root = std::env::current_dir()?
        .join("../../target")
        .canonicalize()?
        .join(format!("p11-{}", std::process::id()));
    fs::create_dir(&root)?;
    for (name, n, sys, mic) in [
        ("complete", 60, true, true),
        ("stop", 30, true, false),
        ("mic", 30, false, true),
        ("video", 60, false, false),
    ] {
        let dir = root.join(name);
        let expected = fixture(&dir, n, sys, mic)?;
        let evidence = recover(&dir, expected)?;
        println!("{name}: {evidence:?}");
        assert_eq!(recover(&dir, expected)?.video_frames, n);
        let final_path = dir.join("recording.mp4");
        let corrupt = root.join(format!("{name}-damaged"));
        fs::create_dir(&corrupt)?;
        let stage = corrupt.join("pending.mp4");
        let data = fs::read(&final_path)?;
        fs::write(&stage, &data[..data.len() / 2])?;
        assert!(recover(&corrupt, expected).is_err());
        assert!(!corrupt.join("recording.mp4").exists());
        assert!(stage.exists());
        let wrong = Expected {
            frames: n + 1,
            ..expected
        };
        assert!(verify(&final_path, wrong).is_err());
    }
    Ok(())
}
