//! Owned NVENC BGRA fixtures only. Never opens the display or audio device.
use duluka_media::{Plan, TimedMux, TimedPacket, recover};
use duluka_session::ticks;
use duluka_video::pipeline::{Pipeline, nvidia_luids};
#[test]
#[ignore = "NVENC synthetic textures; 30/75/120 FPS and constant target bitrate"]
fn configured_rates_full_decode() {
    let root = std::path::PathBuf::from(std::env::var_os("NEXT_P13_PROOF_DIR").unwrap());
    let luid = nvidia_luids().unwrap()[0];
    for (fps, bitrate) in [(30, 1), (60, 20), (75, 40), (75, 120), (120, 120)] {
        let dir = root.join(format!("configured-{}-{fps}-{bitrate}", std::process::id()));
        let (width, height) = if bitrate == 120 {
            (1680, 1050)
        } else {
            (640, 360)
        };
        let mut gpu = Pipeline::new_configured(luid, width, height, fps, bitrate).unwrap();
        let plan = Plan {
            width,
            height,
            system: false,
            mic: false,
        };
        let mut mux =
            TimedMux::manual_desktop_configured(dir.clone(), plan, 0, fps, bitrate).unwrap();
        for n in 0..fps * 2 {
            let p = gpu.synthetic(n).unwrap();
            assert_eq!(p.pts, ticks(n.into(), fps.into()).unwrap());
            mux.push_video(TimedPacket {
                pts: p.pts,
                bytes: p.bytes,
            })
            .unwrap();
        }
        gpu.close().unwrap();
        let done = mux.finish(20_000_000, true).unwrap();
        let evidence = recover(&dir, done.expected).unwrap();
        assert_eq!(evidence.video_frames, u64::from(fps * 2));
        assert!(evidence.video_end.abs_diff(20_000_000) <= 10);
        // Keep the MP4 container overhead within tolerance even at 1 Mbps.
        let bps = std::fs::metadata(dir.join("recording.mp4")).unwrap().len() * 4;
        let target = u64::from(bitrate) * 1_000_000;
        assert!(bps.abs_diff(target) < target / 50, "{bps} bps vs {target}");
        println!(
            "fps={fps}, bitrate target={bitrate} Mbps, {} frames, end={}",
            evidence.video_frames, evidence.video_end
        );
    }
    assert!(Pipeline::new_configured(luid, 640, 360, 121, 20).is_err());
    assert!(Pipeline::new_configured(luid, 640, 360, 60, 121).is_err());
}
