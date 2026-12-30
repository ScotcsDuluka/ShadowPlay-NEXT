//! Bounded session mux timing for irregular real-source timestamps.
//! One video packet lookahead derives duration from the next PTS; it never
//! invents new captured frames or resets the shared audio clock.
use crate::{Error, Expected, Mux, Plan, Result, require};
use duluka_audio::{Block, MixSettings, RATE, StereoMixer, Track, apply_gain};
use duluka_session::ticks;
use std::{collections::VecDeque, path::PathBuf};

const MAX_HOLD: u64 = 2_500_000; // 250 ms, explicitly bounded prior-frame hold
const MAX_AUDIO_FRAMES: usize = RATE as usize * 2;

pub struct TimedPacket {
    pub pts: u64,
    pub bytes: Vec<u8>,
}
#[derive(Default, Debug, Clone, Copy)]
pub struct TimingEvidence {
    pub submitted_frames: u64,
    pub media_origin_100ns: u64,
    pub audio_preroll_trimmed_frames: [u64; 2],
    pub video_end_100ns: u64,
    pub max_frame_duration_100ns: u64,
    pub audio_trimmed_frames: [u64; 2],
}
pub struct TimedResult {
    pub expected: Expected,
    pub timing: TimingEvidence,
    pub stage: PathBuf,
}
pub struct TimedMux {
    dir: PathBuf,
    plan: Plan,
    source_plan: Plan,
    mix_settings: Option<MixSettings>,
    mixer: Option<StereoMixer>,
    reserve: u64,
    mux: Option<Mux>,
    pending: Option<TimedPacket>,
    origin: Option<u64>,
    queued: [VecDeque<Block>; 2],
    samples_queued: [usize; 2],
    last_audio: [u64; 2],
    timing: TimingEvidence,
    failed: bool,
    manual_video: bool,
    fps:u32,
    bitrate:u32,
}
fn duration(pts: u64, next: u64) -> Result<u64> {
    let d = next
        .checked_sub(pts)
        .ok_or(Error::Invalid("video timestamp order"))?;
    require((1..=MAX_HOLD).contains(&d), "video gap exceeds bound")?;
    Ok(d)
}
fn frames(block: &Block) -> Result<usize> {
    let ch = if block.track == Track::System { 2 } else { 1 };
    require(
        block.channels == ch && block.samples.len().is_multiple_of(ch as usize),
        "audio channels",
    )?;
    let n = block.samples.len() / ch as usize;
    require(n > 0 && n <= RATE as usize, "audio packet size")?;
    let expected = ticks(n as u64, RATE.into()).map_err(|_| Error::Invalid("audio timestamp"))?;
    require(
        block
            .end_100ns
            .checked_sub(block.start_100ns)
            .is_some_and(|actual| actual.abs_diff(expected) <= 1),
        "audio duration",
    )?;
    Ok(n)
}
/// Trim only samples beyond the explicit session stop time, not earlier gaps.
fn trim(block: &mut Block, end: u64) -> Result<usize> {
    let n = frames(block)?;
    if end >= block.end_100ns {
        return Ok(0);
    }
    if end <= block.start_100ns {
        return Ok(n);
    }
    let allowed = (((end - block.start_100ns) as u128 * RATE as u128) / 10_000_000) as usize;
    let remain = allowed.min(n);
    if remain > 0 {
        block.samples.truncate(remain * block.channels as usize);
        block.end_100ns = block.start_100ns
            + ticks(remain as u64, RATE.into()).map_err(|_| Error::Invalid("audio trim"))?;
        block.padding_frames = block.padding_frames.min(remain as u32);
    }
    Ok(n - remain)
}
/// Clip pre-roll before the first real video frame, at exact PCM boundaries.
/// The session clock is unchanged; only the emitted container uses this origin.
fn trim_before(block: &mut Block, origin: u64) -> Result<usize> {
    let n = frames(block)?;
    if origin <= block.start_100ns {
        return Ok(0);
    }
    if origin >= block.end_100ns {
        return Ok(n);
    }
    let remove =
        (((origin - block.start_100ns) as u128 * RATE as u128).div_ceil(10_000_000)) as usize;
    let remove = remove.min(n);
    if remove < n {
        block.samples.drain(..remove * block.channels as usize);
        block.start_100ns +=
            ticks(remove as u64, RATE.into()).map_err(|_| Error::Invalid("audio preroll trim"))?;
        block.padding_frames = block.padding_frames.saturating_sub(remove as u32);
    }
    Ok(remove)
}
impl TimedMux {
    pub fn new(dir: PathBuf, plan: Plan, reserve: u64) -> Result<Self> {
        plan.validate()?;
        Ok(Self {
            dir,
            plan,
            source_plan:plan,
            mix_settings:None,
            mixer:None,
            reserve,
            mux: None,
            pending: None,
            origin: None,
            queued: std::array::from_fn(|_| VecDeque::new()),
            samples_queued: [0; 2],
            last_audio: [0; 2],
            timing: TimingEvidence::default(),
            failed: false,
            manual_video: false,
            fps:30,
            bitrate:2_000_000,
        })
    }
    /// DXGI may report no changes for a stationary desktop. Use the next
    /// actual timestamp, without generating duplicate packets or frame counts.
    pub fn manual_desktop(dir: PathBuf, plan: Plan, reserve: u64) -> Result<Self> {
        require(!plan.mic, "manual microphone disabled")?;
        let mut mux = Self::new(dir, plan, reserve)?;
        mux.manual_video = true;
        Ok(mux)
    }
    pub fn manual_desktop_configured(dir:PathBuf,plan:Plan,reserve:u64,fps:u32,bitrate_mbps:u32)->Result<Self>{
        require((30..=120).contains(&fps)&&(1..=120).contains(&bitrate_mbps),"video settings")?;
        let mut mux=Self::manual_desktop(dir,plan,reserve)?;
        mux.fps=fps; mux.bitrate=bitrate_mbps*1_000_000;
        Ok(mux)
    }
    /// Actual enabled source lanes are immutable for this session. Single-mode
    /// combination changes only the mux output layout, not the audio devices.
    pub fn manual_desktop_audio_configured(dir:PathBuf,source_plan:Plan,reserve:u64,fps:u32,bitrate_mbps:u32,settings:MixSettings)->Result<Self>{
        require((30..=120).contains(&fps)&&(1..=120).contains(&bitrate_mbps),"video settings")?;
        require(settings.valid(),"audio settings")?;
        let combine=source_plan.system&&source_plan.mic&&!settings.separate;
        let plan=Plan{mic:source_plan.mic&&!combine,..source_plan};
        let mut mux=Self::new(dir,plan,reserve)?;
        mux.source_plan=source_plan;
        mux.manual_video=true;
        mux.fps=fps; mux.bitrate=bitrate_mbps*1_000_000;
        mux.mix_settings=Some(settings);
        if combine {mux.mixer=Some(StereoMixer::new(settings).map_err(|_|Error::Invalid("audio mix settings"))?);}
        Ok(mux)
    }
    fn sample_duration(&self, pts:u64, next:u64) -> Result<u64> {
        if !self.manual_video {return duration(pts,next)}
        next.checked_sub(pts).filter(|d| *d>0).ok_or(Error::Invalid("video timestamp order"))
    }
    fn guard(&self) -> Result<()> {
        require(!self.failed, "timeline failed")
    }
    pub fn push_video(&mut self, packet: TimedPacket) -> Result<()> {
        self.guard()?;
        let result = self.push_video_inner(packet);
        self.failed = result.is_err();
        result
    }
    fn push_video_inner(&mut self, packet: TimedPacket) -> Result<()> {
        require(!packet.bytes.is_empty(), "empty video")?;
        if let Some(previous) = self.pending.take() {
            let d = self.sample_duration(previous.pts, packet.pts)?;
            self.submit(previous, d)?;
        } else {
            require(packet.pts <= duluka_session::SECOND, "first video too late")?;
            self.origin = Some(packet.pts);
            self.timing.media_origin_100ns = packet.pts;
        }
        self.pending = Some(packet);
        self.drain(false)
    }
    fn submit(&mut self, packet: TimedPacket, d: u64) -> Result<()> {
        let origin = self.origin.ok_or(Error::Invalid("media origin"))?;
        let pts = packet
            .pts
            .checked_sub(origin)
            .ok_or(Error::Invalid("video before origin"))?;
        if let Some(mux) = self.mux.as_mut() {
            mux.video(&packet.bytes, pts, d)?;
        } else {
            let mut mux=Mux::prepare(&self.dir,self.plan,&packet.bytes,self.reserve,self.manual_video&&(self.plan.system||self.plan.mic),self.fps,self.bitrate)?;
            mux.video(&packet.bytes,pts,d)?;
            self.mux=Some(mux);
        }
        self.timing.submitted_frames += 1;
        self.timing.video_end_100ns = pts.checked_add(d).ok_or(Error::Invalid("video end"))?;
        self.timing.max_frame_duration_100ns = self.timing.max_frame_duration_100ns.max(d);
        Ok(())
    }
    pub fn push_audio(&mut self, block: Block) -> Result<()> {
        self.guard()?;
        let result = self.push_audio_inner(block);
        self.failed = result.is_err();
        result
    }
    fn push_audio_inner(&mut self,mut block:Block)->Result<()> {
        require(if block.track==Track::System {self.source_plan.system}else{self.source_plan.mic},"disabled source audio")?;
        if let Some(mixer)=self.mixer.as_mut(){
            let mixed=mixer.push(block).map_err(|_|Error::Invalid("audio mix timeline"))?;
            for b in mixed {self.queue_audio(b)?;}
        }else{
            if let Some(settings)=self.mix_settings {apply_gain(&mut block,settings).map_err(|_|Error::Invalid("audio gain"))?;}
            self.queue_audio(block)?;
        }
        Ok(())
    }
    fn queue_audio(&mut self, block: Block) -> Result<()> {
        let i = block.track as usize;
        require(
            if i == 0 {
                self.plan.system
            } else {
                self.plan.mic
            },
            "disabled audio",
        )?;
        let n = frames(&block)?;
        require(block.start_100ns >= self.last_audio[i], "audio order")?;
        // Queue only bounded data before mux creation or if audio is ahead of video.
        require(
            self.samples_queued[i].saturating_add(n) <= MAX_AUDIO_FRAMES,
            "audio backlog",
        )?;
        self.last_audio[i] = block.end_100ns;
        self.samples_queued[i] += n;
        self.queued[i].push_back(block);
        self.drain(false)
    }
    fn drain(&mut self, finalizing: bool) -> Result<()> {
        // An unchanged desktop can hold one packet for many seconds.
        // Open the writer from its header, without fabricating a video frame.
        if self.manual_video && (self.plan.system || self.plan.mic) && self.mux.is_none()
            && self.samples_queued.iter().any(|n|*n>=RATE as usize) {
            if let Some(first) = self.pending.as_ref() {
                self.mux = Some(Mux::prepare(&self.dir,self.plan,&first.bytes,self.reserve,true,self.fps,self.bitrate)?);
            }
        }
        let Some(mux) = self.mux.as_mut() else {
            return Ok(());
        };
        let origin = self.origin.ok_or(Error::Invalid("media origin"))?;
        let horizon = origin
            .checked_add(self.timing.video_end_100ns)
            .ok_or(Error::Invalid("horizon"))?;
        // In manual mode the session clock continues across DXGI idle periods.
        // Retain the last 100 ms for sample-aligned trimming on Stop.
        let horizon = if self.manual_video && !finalizing {
            // Advance only with the common enabled-track watermark. Preserve
            // a 100ms tail for Stop clipping; no mux-ahead of an absent lane.
            let watermark=[(self.plan.system,self.last_audio[0]),(self.plan.mic,self.last_audio[1])]
                .into_iter().filter_map(|(enabled,end)|enabled.then_some(end)).min().unwrap_or(0);
            horizon.max(watermark.saturating_sub(1_000_000))
        } else {horizon};
        for i in 0..2 {
            while self.queued[i]
                .front()
                .is_some_and(|b| finalizing || b.end_100ns <= horizon)
            {
                let mut b = self.queued[i].pop_front().expect("front");
                let n = frames(&b)?;
                self.samples_queued[i] -= n;
                let leading = trim_before(&mut b, origin)?;
                self.timing.audio_preroll_trimmed_frames[i] += leading as u64;
                if leading == n {
                    continue;
                }
                let remaining = n - leading;
                let trimmed = if finalizing {
                    trim(&mut b, horizon)?
                } else {
                    0
                };
                self.timing.audio_trimmed_frames[i] += trimmed as u64;
                if trimmed < remaining {
                    b.start_100ns = b
                        .start_100ns
                        .checked_sub(origin)
                        .ok_or(Error::Invalid("audio origin"))?;
                    b.end_100ns = b
                        .end_100ns
                        .checked_sub(origin)
                        .ok_or(Error::Invalid("audio origin"))?;
                    mux.audio(&b)?;
                }
            }
        }
        Ok(())
    }
    pub fn evidence(&self) -> TimingEvidence {
        self.timing
    }
    pub fn finish(mut self, end_100ns: u64, markers: bool) -> Result<TimedResult> {
        self.guard()?;
        if let Some(mixer)=self.mixer.as_mut(){
            let tail=mixer.finish().map_err(|_|Error::Invalid("audio mix final tail"))?;
            for b in tail {self.queue_audio(b)?;}
        }
        let last = self.pending.take().ok_or(Error::Invalid("no video"))?;
        let d = self.sample_duration(last.pts, end_100ns)?;
        self.submit(last, d)?;
        self.drain(true)?;
        let stage = self.mux.take().ok_or(Error::Invalid("mux"))?.finalize()?;
        Ok(TimedResult {
            expected: Expected {
                plan: self.plan,
                frames: self.timing.submitted_frames,
                end_100ns: self.timing.video_end_100ns,
                markers,
            },
            timing: self.timing,
            stage,
        })
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn durations_are_strict_and_bound_prior_frame_hold() {
        assert_eq!(duration(100, 333_433).unwrap(), 333_333);
        assert!(duration(100, 100).is_err());
        assert!(duration(100, 99).is_err());
        assert!(duration(0, MAX_HOLD + 1).is_err());
        let manual = TimedMux::manual_desktop(PathBuf::new(), Plan {
            width:640,height:360,system:false,mic:false
        },0).unwrap();
        assert_eq!(manual.sample_duration(100,600_000_100).unwrap(),600_000_000);
        assert!(manual.sample_duration(100,100).is_err());
        assert!(manual.sample_duration(100,99).is_err());
    }
    #[test]
    fn trim_is_sample_aligned_and_disabled_tracks_fail() {
        let mut block = Block {
            track: Track::Mic,
            channels: 1,
            start_100ns: 0,
            end_100ns: 100_000,
            padding_frames: 0,
            samples: vec![7; 480],
        };
        assert_eq!(trim(&mut block, 50_000).unwrap(), 240);
        assert_eq!(block.samples.len(), 240);
        assert_eq!(block.end_100ns, 50_000);
        let mut mux = TimedMux::new(
            PathBuf::from("not-created"),
            Plan {
                width: 640,
                height: 360,
                system: false,
                mic: false,
            },
            0,
        )
        .unwrap();
        assert!(mux.push_audio(block).is_err());
        assert!(
            mux.push_video(TimedPacket {
                pts: 0,
                bytes: vec![1]
            })
            .is_err()
        );
    }
    #[test]
    fn backlog_fails_before_allocating_an_unbounded_queue() {
        let mut mux = TimedMux::new(
            PathBuf::from("not-created"),
            Plan {
                width: 640,
                height: 360,
                system: true,
                mic: false,
            },
            0,
        )
        .unwrap();
        for n in 0..2 {
            mux.push_audio(Block {
                track: Track::System,
                channels: 2,
                start_100ns: n * 10_000_000,
                end_100ns: (n + 1) * 10_000_000,
                padding_frames: 0,
                samples: vec![0; 96000],
            })
            .unwrap();
        }
        assert!(
            mux.push_audio(Block {
                track: Track::System,
                channels: 2,
                start_100ns: 20_000_000,
                end_100ns: 30_000_000,
                padding_frames: 0,
                samples: vec![0; 96000]
            })
            .is_err()
        );
    }
}
