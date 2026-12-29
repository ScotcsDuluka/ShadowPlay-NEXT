//! Explicit opt-in native video fixture for the original OSC thumbnail provider.
//! All frames are artificial stripes, never desktop, game, mic or loopback.
use duluka_media::{Expected,Mux,Plan,Result,recover};
use duluka_session::ticks;
use duluka_video::pipeline::{Pipeline,nvidia_luids};

#[test]
#[ignore = "Synthetic NVENC only; requires unique NEXT_P16_THUMB_FIXTURE_DIR"]
fn nonuniform_first_frame_for_gallery() -> Result<()> {
    let dir=std::path::PathBuf::from(std::env::var_os("NEXT_P16_THUMB_FIXTURE_DIR").expect("explicit fixture directory"));
    assert!(dir.is_absolute() && !dir.exists());
    let frames=60;
    let plan=Plan{width:640,height:360,system:false,mic:false};
    let mut gpu=Pipeline::new(nvidia_luids().unwrap()[0],640,360).unwrap();
    // 0x55 generates alternating white/dark bars even in the first frame.
    let first=gpu.synthetic_at(0x55,0).unwrap();
    let mut mux=Mux::start(&dir,plan,&first.bytes,first.pts,ticks(1,30).unwrap(),0)?;
    for n in 1..frames {
        let p=gpu.synthetic_at(0x55,ticks(n,30).unwrap()).unwrap();
        mux.video(&p.bytes,p.pts,ticks(n+1,30).unwrap()-p.pts)?;
    }
    gpu.close().unwrap();
    mux.finalize()?;
    let proof=recover(&dir,Expected{plan,frames,end_100ns:ticks(frames,30).unwrap(),markers:false})?;
    assert_eq!(proof.video_frames,frames);
    assert!(proof.audio_frames.is_empty());
    println!("Synthetic 60-frame alternating-bar MP4: {}",dir.join("recording.mp4").display());
    Ok(())
}
