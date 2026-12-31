//! Per-session PCM gain and bounded, sample-aligned stereo combination.
//! This operates on owned samples only; it never changes Windows endpoint
//! levels or activates an audio device.
use crate::{Block, Fault, RATE, Track};
use duluka_session::{SECOND, ticks};
use std::collections::VecDeque;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MixSettings {
    pub system_volume: u32,
    pub mic_volume: u32,
    pub mic_boost_db: u32,
    pub separate: bool,
}
impl Default for MixSettings {
    fn default() -> Self {
        Self { system_volume:100, mic_volume:100, mic_boost_db:0, separate:false }
    }
}
impl MixSettings {
    pub fn valid(self) -> bool {
        self.system_volume <= 100 && self.mic_volume <= 100 && self.mic_boost_db <= 30
    }
    fn gain(self, track: Track) -> f64 {
        match track {
            Track::System => f64::from(self.system_volume) / 100.0,
            Track::Mic => f64::from(self.mic_volume) / 100.0
                * 10f64.powf(f64::from(self.mic_boost_db) / 20.0),
        }
    }
}
fn sample(v:f64) -> i16 {
    v.round().clamp(f64::from(i16::MIN),f64::from(i16::MAX)) as i16
}
fn frames(block:&Block)->Result<usize,Fault>{
    let ch = if block.track==Track::System {2} else {1};
    if block.channels!=ch || !block.samples.len().is_multiple_of(ch as usize) {
        return Err(Fault::Format)
    }
    let n=block.samples.len()/ch as usize;
    if n==0 || n>RATE as usize || block.padding_frames as usize>n {return Err(Fault::Format)}
    let d=ticks(n as u64,RATE.into()).map_err(|_|Fault::Timestamp)?;
    if !block.end_100ns.checked_sub(block.start_100ns).is_some_and(|x|x.abs_diff(d)<=1){
        return Err(Fault::Timestamp)
    }
    Ok(n)
}
/// Apply the owner's saved linear volume and explicit mic boost to a single
/// lane, preserving the original timestamps, channel layout and padding.
pub fn apply_gain(block:&mut Block, settings:MixSettings)->Result<(),Fault>{
    if !settings.valid(){return Err(Fault::Format)}
    frames(block)?;
    let gain=settings.gain(block.track);
    if gain!=1.0 {for v in &mut block.samples {*v=sample(f64::from(*v)*gain);}}
    Ok(())
}
const BOUND:usize=RATE as usize*2;
const CHUNK:usize=RATE as usize/10;
// Each lane must independently be within 40 ms of Stop (Audio::Report).
// Their maximum mutual end skew is therefore 80 ms.
const TAIL:u64=RATE as u64*80/1000;
fn index(t:u64)->Result<u64,Fault>{
    ((u128::from(t)*u128::from(RATE)+u128::from(SECOND/2))/u128::from(SECOND))
        .try_into().map_err(|_|Fault::Timestamp)
}
#[derive(Default)]
struct Lane{
    first:Option<u64>,
    end:u64,
    end_ticks:u64,
    head:u64,
    data:VecDeque<[i16;2]>,
}
impl Lane{
    fn push(&mut self,block:Block)->Result<(),Fault>{
        let n=frames(&block)?;
        let mut begin=index(block.start_100ns)?;
        if self.first.is_none(){
            self.first=Some(begin);
            self.head=begin;
        }else{
            // Each independently anchored lane remains contiguous after
            // Audio::poll's explicitly bounded gap padding. Snap only the
            // tiny round-to-grid ambiguity; never fabricate a midstream gap.
            if block.start_100ns.abs_diff(self.end_ticks)>1 || begin.abs_diff(self.end)>1 {
                return Err(Fault::Gap)
            }
            begin=self.end;
        }
        if self.data.len().checked_add(n).is_none_or(|len|len>BOUND){return Err(Fault::Gap)}
        self.end=begin.checked_add(n as u64).ok_or(Fault::Timestamp)?;
        self.end_ticks=block.end_100ns;
        if block.track==Track::System {
            self.data.extend(block.samples.chunks_exact(2).map(|p|[p[0],p[1]]));
        }else{
            self.data.extend(block.samples.into_iter().map(|v|[v,v]));
        }
        Ok(())
    }
    fn read_at(&mut self,at:u64)->Result<[i16;2],Fault>{
        if at<self.first.ok_or(Fault::Timestamp)? || at>=self.end {
            return Ok([0,0]) // Only a known leading offset or bounded final tail.
        }
        if at!=self.head {return Err(Fault::Order)}
        let sample=self.data.pop_front().ok_or(Fault::Gap)?;
        self.head=self.head.checked_add(1).ok_or(Fault::Timestamp)?;
        Ok(sample)
    }
}
/// Session-owned two-input mixer for Single mode. Both lanes use
/// authoritative session PTS, mapped to one 48 kHz sample grid. A lane starts
/// with silence only before its known first packet; during capture output
/// never advances past the slower lane. Mixing is summed before one clip.
pub struct StereoMixer{
    lanes:[Lane;2],
    next:Option<u64>,
    settings:MixSettings,
}
impl StereoMixer{
    pub fn new(settings:MixSettings)->Result<Self,Fault>{
        if !settings.valid() || settings.separate {return Err(Fault::Format)}
        Ok(Self{lanes:std::array::from_fn(|_|Lane::default()),next:None,settings})
    }
    pub fn push(&mut self,block:Block)->Result<Vec<Block>,Fault>{
        self.lanes[block.track as usize].push(block)?;
        if self.lanes.iter().any(|v|v.first.is_none()){return Ok(vec![])}
        let end=self.lanes[0].end.min(self.lanes[1].end);
        self.drain(end)
    }
    pub fn finish(&mut self)->Result<Vec<Block>,Fault>{
        if self.lanes.iter().any(|v|v.first.is_none()) {return Err(Fault::Gap)}
        let (a,b)=(self.lanes[0].end,self.lanes[1].end);
        if a.abs_diff(b)>TAIL {return Err(Fault::Gap)}
        self.drain(a.max(b))
    }
    fn drain(&mut self,end:u64)->Result<Vec<Block>,Fault>{
        let begin=*self.next.get_or_insert(self.lanes[0].first.unwrap().min(self.lanes[1].first.unwrap()));
        if end<begin || end-begin>BOUND as u64*2{return Err(Fault::Gap)}
        let mut at=begin;
        let mut out=Vec::new();
        let a=self.settings.gain(Track::System);
        let b=self.settings.gain(Track::Mic);
        while at<end {
            let start=at;
            let stop=end.min(at.checked_add(CHUNK as u64).ok_or(Fault::Timestamp)?);
            let mut samples=Vec::with_capacity((stop-at) as usize*2);
            while at<stop {
                let sys=self.lanes[0].read_at(at)?;
                let mic=self.lanes[1].read_at(at)?;
                for ch in 0..2 {
                    samples.push(sample(f64::from(sys[ch])*a+f64::from(mic[ch])*b));
                }
                at+=1;
            }
            out.push(Block{track:Track::System,channels:2,
                start_100ns:ticks(start,RATE.into()).map_err(|_|Fault::Timestamp)?,
                end_100ns:ticks(stop,RATE.into()).map_err(|_|Fault::Timestamp)?,
                padding_frames:0,samples});
        }
        self.next=Some(at);
        Ok(out)
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    fn block(track:Track,start:u64,frames:usize,samples:&[i16])->Block{
        let ch=if track==Track::System{2}else{1};
        assert_eq!(samples.len(),ch as usize);
        Block{track,channels:ch,start_100ns:ticks(start,RATE.into()).unwrap(),
            end_100ns:ticks(start+frames as u64,RATE.into()).unwrap(),padding_frames:0,
            samples:samples.repeat(frames)}
    }
    #[test]fn volume_boost_clipping_and_mute(){
        let mut sys=block(Track::System,0,2,&[1000,-1000]);
        apply_gain(&mut sys,MixSettings{system_volume:50,..Default::default()}).unwrap();
        assert_eq!(sys.samples,[500,-500,500,-500]);
        let mut mic=block(Track::Mic,0,2,&[1000]);
        apply_gain(&mut mic,MixSettings{mic_volume:50,mic_boost_db:20,..Default::default()}).unwrap();
        assert_eq!(mic.samples,[5000,5000]);
        apply_gain(&mut mic,MixSettings{mic_boost_db:30,..Default::default()}).unwrap();
        assert_eq!(mic.samples,[32767,32767]);
        apply_gain(&mut mic,MixSettings{mic_volume:0,mic_boost_db:30,..Default::default()}).unwrap();
        assert_eq!(mic.samples,[0,0]);
        assert!(apply_gain(&mut mic,MixSettings{mic_boost_db:31,..Default::default()}).is_err());
    }
    #[test]fn stereo_alignment_and_clipping_after_sum(){
        let mut m=StereoMixer::new(MixSettings::default()).unwrap();
        assert!(m.push(block(Track::System,0,4,&[32000,-32000])).unwrap().is_empty());
        let first=m.push(block(Track::Mic,2,2,&[2000])).unwrap();
        assert_eq!(first.len(),1);
        assert_eq!(first[0].samples,[32000,-32000,32000,-32000,32767,-30000,32767,-30000]);
        assert_eq!(first[0].start_100ns,0);
        assert_eq!(first[0].end_100ns,ticks(4,RATE.into()).unwrap());
        assert!(m.push(block(Track::Mic,4,3,&[-2000])).unwrap().is_empty());
        let next=m.push(block(Track::System,4,2,&[32000,-32000])).unwrap();
        assert_eq!(next[0].samples,[30000,-32768,30000,-32768]);
        let tail=m.finish().unwrap();
        assert_eq!(tail[0].samples,[-2000,-2000]);
        assert_eq!(tail[0].start_100ns,ticks(6,RATE.into()).unwrap());
    }
    #[test]fn independent_anchor_rounding_and_bounded_queue(){
        let mut m=StereoMixer::new(MixSettings::default()).unwrap();
        for n in 0..100u64{
            let mut a=block(Track::System,n*481,481,&[30,-30]);
            a.start_100ns+=103;a.end_100ns+=103;
            let mut b=block(Track::Mic,n*481,481,&[10]);
            b.start_100ns+=105;b.end_100ns+=105;
            let out1=m.push(a).unwrap();let out2=m.push(b).unwrap();
            assert!(out1.iter().chain(out2.iter()).all(|v|frames(v).is_ok()));
        }
        m.finish().unwrap();
        let mut bad=StereoMixer::new(MixSettings::default()).unwrap();
        bad.push(block(Track::System,0,RATE as usize,&[0,0])).unwrap();
        bad.push(block(Track::System,RATE.into(),RATE as usize,&[0,0])).unwrap();
        assert!(bad.push(block(Track::System,u64::from(RATE)*2,1,&[0,0])).is_err());
        let mut bad=StereoMixer::new(MixSettings::default()).unwrap();
        bad.push(block(Track::System,0,100,&[0,0])).unwrap();
        assert!(bad.push(block(Track::System,110,100,&[0,0])).is_err());
    }
}
