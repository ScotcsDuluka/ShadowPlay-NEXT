use duluka_media::{Expected,Mux,Plan,Result,recover_owned_scene};
use duluka_session::ticks;
use duluka_video::pipeline::{Pipeline,nvidia_luids};

#[test]
#[ignore="NVENC synthetic video only; requires unique NEXT_P17_SCENE_FIXTURE_DIR"]
fn owned_scene_both_patterns_and_no_publish_on_wrong_marker()->Result<()> {
 let root=std::path::PathBuf::from(std::env::var_os("NEXT_P17_SCENE_FIXTURE_DIR").expect("explicit fixture path"));
 assert!(root.is_absolute()&&!root.exists());std::fs::create_dir(&root)?;
 let plan=Plan{width:640,height:360,system:false,mic:false};
 let frames=30;let expected=Expected{plan,frames,end_100ns:ticks(frames,30).unwrap(),markers:false};
 for (label,wrong) in [("valid",false),("wrong",true),("unchanging",false)] {
    let dir=root.join(label);let mut gpu=Pipeline::new(nvidia_luids().unwrap()[0],640,360).unwrap();
    let first=gpu.synthetic_at(0x55,0).unwrap();
    let mut mux=Mux::start(&dir,plan,&first.bytes,first.pts,ticks(1,30).unwrap(),0)?;
    for n in 1..frames{
      let marker=if wrong&&n==15{0x00}else if label=="unchanging"||n%2==0{0x55}else{0xaa};
      let p=gpu.synthetic_at(marker,ticks(n,30).unwrap()).unwrap();
      mux.video(&p.bytes,p.pts,ticks(n+1,30).unwrap()-p.pts)?;
    }
    gpu.close().unwrap();mux.finalize()?;
    let proof=recover_owned_scene(&dir,expected);
    if label=="valid"{let p=proof?;assert_eq!(p.scene_hits,[15,15]);assert_eq!(p.video_frames,frames);println!("scene verified: {:?}",p.scene_hits);}
    else{assert!(proof.is_err());assert!(!dir.join("recording.mp4").exists());assert!(dir.join("pending.mp4").exists());println!("{label}: rejected without publish");}
 }
 Ok(())
}
