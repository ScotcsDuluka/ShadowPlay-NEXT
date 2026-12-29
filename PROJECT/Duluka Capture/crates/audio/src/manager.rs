use crate::{Report, sync::Drift};
use duluka_session::{Binding, Engine, Packet, State, Track};

pub const RATE: u32 = 48_000;
const MAX_GAP: u64 = RATE as u64 / 10;

#[derive(Default)]
pub struct Selection {
    /// Exact render endpoint for loopback. None disables this track.
    pub system: Option<String>,
    /// Exact capture endpoint. No fallback to the default microphone.
    pub mic: Option<String>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fault {
    DeviceLost,
    WrongEndpoint,
    Windows(i32),
    Format,
    Timestamp,
    Drift,
    Order,
    Gap,
    Session(duluka_session::Error),
    Disabled,
    Stopped,
}

pub struct Input {
    pub position: u64,
    pub frames: u32,
    pub stamp: Option<u64>,
    pub discontinuity: bool,
    /// None denotes a WASAPI silent packet, never a missing device.
    pub samples: Option<Vec<i16>>,
}
pub trait Source: Sized {
    fn open(track: Track, id: &str) -> Result<Self, Fault>;
    fn read(&mut self) -> Result<Option<Input>, Fault>;
    fn stop(&mut self) -> Result<(), Fault>;
}
pub struct Block {
    pub track: Track,
    pub channels: u16,
    pub start_100ns: u64,
    pub end_100ns: u64,
    pub padding_frames: u32,
    pub samples: Vec<i16>,
}
pub(crate) fn channels(track: Track) -> u16 {
    match track {
        Track::System => 2,
        Track::Mic => 1,
    }
}
struct Lane<S> {
    source: Option<S>,
    drift: Drift,
    next: Option<u64>,
}
impl<S: Source> Lane<S> {
    fn close(&mut self) -> Result<(), Fault> {
        if let Some(mut s) = self.source.take() {
            s.stop()?
        }
        Ok(())
    }
    fn reject(&mut self, f: Fault) {
        self.drift.report.failure = Some(f);
        self.drift.report.quality = crate::Quality::Rejected;
        let _ = self.close();
    }
    fn poll<R>(
        &mut self,
        engine: &mut Engine<R>,
        key: &Binding,
        track: Track,
    ) -> Result<Option<Block>, Fault> {
        let Some(input) = self.source.as_mut().ok_or(Fault::Stopped)?.read()? else {
            return Ok(None);
        };
        let width = channels(track);
        if input.frames == 0
            || input.frames > RATE
            || input
                .samples
                .as_ref()
                .is_some_and(|v| v.len() != input.frames as usize * width as usize)
        {
            return Err(Fault::Format);
        }
        let start = self.next.unwrap_or(input.position);
        let gap = input.position.checked_sub(start).ok_or(Fault::Order)?;
        if gap > MAX_GAP || gap + u64::from(input.frames) > u64::from(RATE) {
            return Err(Fault::Gap);
        }
        let end = input
            .position
            .checked_add(input.frames.into())
            .ok_or(Fault::Order)?;
        self.drift.observe(&input)?;
        let frames = gap as u32 + input.frames;
        let (start_100ns, end_100ns) = engine
            .audio(
                key,
                track,
                Packet {
                    position: start,
                    frames,
                    rate: RATE,
                    stamp: input.stamp,
                },
            )
            .map_err(Fault::Session)?;
        let report = &mut self.drift.report;
        report.end_100ns = Some(end_100ns);
        report.gap_frames += gap;
        report.discontinuities += u64::from(input.discontinuity);
        let samples = match input.samples {
            Some(data) if gap == 0 => data,
            Some(data) => {
                let mut padded = vec![0; gap as usize * width as usize];
                padded.extend(data);
                padded
            }
            None => {
                report.silent_frames += u64::from(input.frames);
                vec![0; frames as usize * width as usize]
            }
        };
        self.next = Some(end);
        Ok(Some(Block {
            track,
            channels: width,
            start_100ns,
            end_100ns,
            padding_frames: gap as u32,
            samples,
        }))
    }
}

/// Poll each enabled lane independently on the COM owner thread.
pub struct Audio<S: Source> {
    key: Binding,
    lanes: [Option<Lane<S>>; 2],
}
impl<S: Source> Audio<S> {
    fn check<R>(engine: &Engine<R>, key: &Binding) -> Result<(), Fault> {
        match engine.status() {
            Some((active, state, _)) if active == key => {
                if matches!(state, State::Starting | State::Recording) {
                    Ok(())
                } else {
                    Err(Fault::Stopped)
                }
            }
            _ => Err(Fault::Session(duluka_session::Error::Stale)),
        }
    }
    pub fn open<R>(engine: &Engine<R>, key: &Binding, selection: Selection) -> Result<Self, Fault> {
        Self::check(engine, key)?;
        let mut manager = Self {
            key: key.clone(),
            lanes: [None, None],
        };
        for (track, id) in [
            (Track::System, selection.system),
            (Track::Mic, selection.mic),
        ] {
            if let Some(id) = id {
                if id.is_empty() || id.contains('\0') {
                    return Err(Fault::WrongEndpoint);
                }
                manager.lanes[track as usize] = Some(Lane {
                    source: Some(S::open(track, &id)?),
                    drift: Drift::default(),
                    next: None,
                });
            }
        }
        Ok(manager)
    }
    pub fn report(&self, track: Track) -> Option<Report> {
        self.lanes[track as usize].as_ref().map(|l| l.drift.report)
    }
    pub fn poll<R>(
        &mut self,
        engine: &mut Engine<R>,
        track: Track,
    ) -> Result<Option<Block>, Fault> {
        if let Err(e) = Self::check(engine, &self.key) {
            let _ = self.stop();
            return Err(e);
        }
        let lane = self.lanes[track as usize].as_mut().ok_or(Fault::Disabled)?;
        if let Some(f) = lane.drift.report.failure {
            return Err(f);
        }
        if lane.source.is_none() {
            return Err(Fault::Stopped);
        }
        let result = lane.poll(engine, &self.key, track);
        if let Err(e) = result {
            lane.reject(e)
        }
        result
    }
    pub fn stop(&mut self) -> Result<(), Fault> {
        let mut result = Ok(());
        for lane in self.lanes.iter_mut().flatten() {
            if let Err(e) = lane.close() {
                lane.reject(e);
                result = Err(e);
            }
        }
        result
    }
}
impl<S: Source> Drop for Audio<S> {
    fn drop(&mut self) {
        let _ = self.stop();
    }
}

#[cfg(test)]
impl<S: Source> Audio<S> {
    pub(crate) fn fake_source(&mut self, t: Track) -> &mut S {
        self.lanes[t as usize]
            .as_mut()
            .unwrap()
            .source
            .as_mut()
            .unwrap()
    }
}
