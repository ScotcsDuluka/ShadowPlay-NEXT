//! CAP034: real native mux and full media decode using owned NVENC textures
//! and mathematically generated PCM only. Never opens a display or audio endpoint.
use duluka_audio::{Block, MixSettings, RATE, Track};
use duluka_media::{Plan, TimedMux, TimedPacket, recover};
use duluka_session::ticks;
use duluka_video::pipeline::{Pipeline,nvidia_luids};
use std::{path::{Path,PathBuf},os::windows::ffi::OsStrExt};
use windows::{Win32::{Media::MediaFoundation::*,System::Com::*},core::PCWSTR};

struct Runtime;
impl Drop for Runtime{fn drop(&mut self){unsafe{let _=MFShutdown();CoUninitialize();}}}
fn amp(track:Track,frame:u64)->i16 {
    let freq=if track==Track::System{500.0}else{1000.0};
    (6000.0*(std::f64::consts::TAU*freq*frame as f64/f64::from(RATE)).sin()).round() as i16
}
fn pcm(track:Track,block:u64)->Block{
    let offset=if track==Track::System{0}else{96};
    let start=block*480+offset;
    let channels=if track==Track::System{2}else{1};
    let mut samples=Vec::with_capacity(480*channels as usize);
    for f in start..start+480{
        samples.extend(std::iter::repeat_n(amp(track,f),channels as usize));
    }
    Block{track,channels,start_100ns:ticks(start,RATE.into()).unwrap(),
        end_100ns:ticks(start+480,RATE.into()).unwrap(),padding_frames:0,samples}
}
/// Inspect two deterministic tone amplitudes after native AAC decode. Discard
/// 250ms of priming and clip padding, read numeric evidence only.
fn tones(path:&Path,count:u32)->windows::core::Result<Vec<(u32,[f64;2])>>{
    let mut url:Vec<_>=path.as_os_str().encode_wide().chain(Some(0)).collect();
    if url.starts_with(&[92,92,63,92])&&url.get(5)==Some(&58){url.drain(..4);}
    unsafe{
        CoInitializeEx(None,COINIT_MULTITHREADED).ok()?;
        MFStartup(MF_VERSION,MFSTARTUP_FULL)?;
        let _rt=Runtime;
        let mut out=Vec::new();
        for i in 0..=count{
            let r=MFCreateSourceReaderFromURL(PCWSTR(url.as_ptr()),None)?;
            let native=r.GetNativeMediaType(i,0)?;
            if native.GetGUID(&MF_MT_MAJOR_TYPE)?!=MFMediaType_Audio {continue}
            let native_ch=native.GetUINT32(&MF_MT_AUDIO_NUM_CHANNELS)?;
            r.SetStreamSelection(MF_SOURCE_READER_ALL_STREAMS.0 as u32,false)?;
            r.SetStreamSelection(i,true)?;
            let t=MFCreateMediaType()?;
            t.SetGUID(&MF_MT_MAJOR_TYPE,&MFMediaType_Audio)?;
            t.SetGUID(&MF_MT_SUBTYPE,&MFAudioFormat_PCM)?;
            t.SetUINT32(&MF_MT_AUDIO_NUM_CHANNELS,native_ch)?;
            t.SetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND,RATE)?;
            t.SetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE,16)?;
            t.SetUINT32(&MF_MT_AUDIO_BLOCK_ALIGNMENT,native_ch*2)?;
            t.SetUINT32(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND,native_ch*2*RATE)?;
            r.SetCurrentMediaType(i,None,&t)?;
            let mut n=0usize;let mut valid=0usize;let mut re=[0f64;2];let mut im=[0f64;2];
            let mut ch=native_ch;
            loop{
                let(mut flags,mut sample)=(0,None);
                r.ReadSample(i,0,None,Some(&mut flags),None,Some(&mut sample))?;
                if flags&MF_SOURCE_READERF_CURRENTMEDIATYPECHANGED.0 as u32!=0{
                    let actual=r.GetCurrentMediaType(i)?;
                    assert_eq!(actual.GetGUID(&MF_MT_SUBTYPE)?,MFAudioFormat_PCM);
                    assert_eq!(actual.GetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE)?,16);
                    assert_eq!(actual.GetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND)?,RATE);
                    ch=actual.GetUINT32(&MF_MT_AUDIO_NUM_CHANNELS)?;
                    assert!(ch==native_ch||(native_ch==1&&ch==2));
                }
                if let Some(s)=sample{
                    let b=s.ConvertToContiguousBuffer()?;
                    let len=b.GetCurrentLength()? as usize;let stride=ch as usize*2;
                    assert_eq!(len%stride,0);
                    let mut ptr=std::ptr::null_mut();b.Lock(&mut ptr,None,None)?;
                    let data=std::slice::from_raw_parts(ptr,len);
                    for frame in data.chunks_exact(stride){
                        if (RATE as usize/4..RATE as usize*2).contains(&n){
                            let x=f64::from(i16::from_le_bytes([frame[0],frame[1]]));
                            for (j,freq) in [500.0,1000.0].iter().enumerate(){
                                let phase=std::f64::consts::TAU*freq*n as f64/f64::from(RATE);
                                let(sin,cos)=phase.sin_cos();
                                re[j]+=x*cos;im[j]+=x*sin;
                            }
                            valid+=1;
                        }
                        n+=1;
                    }
                    b.Unlock()?;
                }
                if flags&MF_SOURCE_READERF_ENDOFSTREAM.0 as u32!=0{break}
                assert!(n<RATE as usize*6);
            }
            assert!(valid>RATE as usize);
            out.push((native_ch,std::array::from_fn(|j|2.0*re[j].hypot(im[j])/valid as f64)));
        }
        assert_eq!(out.len(),count as usize);
        Ok(out)
    }
}
#[test]
#[ignore="Real NVENC owned textures + generated PCM only, never physical audio or desktop"]
fn native_manual_audio_single_and_separate_full_decode(){
    let root=PathBuf::from(std::env::var_os("NEXT_P13_PROOF_DIR").unwrap());
    let luid=nvidia_luids().unwrap()[0];
    let mut gpu=Pipeline::new_configured(luid,640,360,30,20).unwrap();
    let offset=120_123u64;
    let time=|n:u64|offset+ticks(n,30).unwrap()+if n>0{13_000_000}else{0};
    let packets=(0..60).map(|n|{
        let p=gpu.synthetic_at(n as u32,time(n)).unwrap();
        (p.pts,p.bytes)
    }).collect::<Vec<_>>();
    gpu.close().unwrap();
    let end=time(60);
    for (name,system,mic,separate,tracks) in [
        ("mixed",true,true,false,1usize),
        ("separate",true,true,true,2),
        ("system",true,false,false,1),
        ("mic",false,true,false,1),
        ("video",false,false,false,0)
    ]{
        let dir=root.join(format!("cap034-audio-{}-{name}",std::process::id()));
        let plan=Plan{width:640,height:360,system,mic};
        let settings=MixSettings{system_volume:50,mic_volume:50,mic_boost_db:6,separate};
        let mut mux=TimedMux::manual_desktop_audio_configured(dir.clone(),plan,0,30,20,settings).unwrap();
        let mut audio=0u64;
        for (n,(pts,bytes)) in packets.iter().enumerate(){
            mux.push_video(TimedPacket{pts:*pts,bytes:bytes.clone()}).unwrap();
            while audio*100_000<time(n as u64+1)+200_000{
                if system{mux.push_audio(pcm(Track::System,audio)).unwrap();}
                if mic{mux.push_audio(pcm(Track::Mic,audio)).unwrap();}
                audio+=1;
            }
        }
        let result=mux.finish(end,true).unwrap();
        let proof=recover(&dir,result.expected).unwrap();
        assert_eq!(proof.video_frames,60);
        assert_eq!(proof.audio_frames.len(),tracks);
        assert!(proof.audio_end.iter().all(|v|v.abs_diff(proof.video_end)<=400_000));
        let levels=tones(&dir.join("recording.mp4"),tracks as u32).unwrap();
        let present=|v:f64,expected:f64|v>expected*0.65&&v<expected*1.35;
        match name{
            "mixed"=>{assert_eq!(levels.len(),1);assert_eq!(levels[0].0,2);
                assert!(present(levels[0].1[0],3000.0)&&present(levels[0].1[1],5985.8),"{levels:?}");},
            "separate"=>{let sys=levels.iter().find(|x|x.0==2).unwrap().1;let mic=levels.iter().find(|x|x.0==1).unwrap().1;
                assert!(present(sys[0],3000.0)&&sys[1]<250.0&&mic[0]<250.0&&present(mic[1],5985.8),"{levels:?}");},
            "system"=>{assert_eq!(levels[0].0,2);assert!(present(levels[0].1[0],3000.0)&&levels[0].1[1]<250.0,"{levels:?}");},
            "mic"=>{assert_eq!(levels[0].0,1);assert!(levels[0].1[0]<250.0&&present(levels[0].1[1],5985.8),"{levels:?}");},
            "video"=>assert!(levels.is_empty()),
            _=>unreachable!(),
        }
        println!("{name}: {} full-decoded video frames, {} audio tracks, end={}, audio_end={:?}, decoded tone amplitude={levels:?}",proof.video_frames,proof.audio_frames.len(),proof.video_end,proof.audio_end);
    }
}

/// User preset with a non-zero first-frame offset and a non-integer clip
/// length. Generated audio crosses Stop so the mux must trim it to the grid.
#[test]
#[ignore = "NVENC synthetic 1680x1050 and two generated PCM lanes, no physical inputs"]
fn configured_manual_120fps_separate_tracks() {
    let dir = PathBuf::from(std::env::var_os("NEXT_P13_PROOF_DIR").unwrap())
        .join(format!("fixed-av-{}", std::process::id()));
    let luid = nvidia_luids().unwrap()[0];
    let mut gpu = Pipeline::new_configured(luid, 1680, 1050, 120, 120).unwrap();
    let plan = Plan { width: 1680, height: 1050, system: true, mic: true };
    let mix = MixSettings { system_volume: 100, mic_volume: 100, mic_boost_db: 0, separate: true };
    let mut mux = TimedMux::manual_desktop_audio_configured(dir.clone(), plan, 0, 120, 120, mix).unwrap();
    let origin = 179_243;
    let count = 257;
    let mut block = 0;
    for i in 0..count {
        let pts = origin + ticks(i, 120).unwrap();
        let packet = gpu.synthetic_at(i as u32, pts).unwrap();
        mux.push_video(TimedPacket { pts, bytes: packet.bytes }).unwrap();
        while block * 100_000 < pts + 300_000 {
            mux.push_audio(pcm(Track::System, block)).unwrap();
            mux.push_audio(pcm(Track::Mic, block)).unwrap();
            block += 1;
        }
    }
    gpu.close().unwrap();
    let duration = ticks(count, 120).unwrap();
    let done = mux.finish(origin + duration, true).unwrap();
    let proof = recover(&dir, done.expected).unwrap();
    assert_eq!(proof.video_frames, count);
    assert!(proof.video_end.abs_diff(duration) <= 10);
    assert_eq!(proof.audio_end.len(), 2);
    assert!(proof.audio_end.iter().all(|end| end.abs_diff(proof.video_end) <= 400_000));
}
