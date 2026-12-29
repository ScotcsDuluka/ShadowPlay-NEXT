//! Duluka's single-writer recording lifecycle. No device acquisition.
use windows_sys::Win32::System::{
    Com::CoCreateGuid,
    Performance::{QueryPerformanceCounter, QueryPerformanceFrequency},
};
pub const SECOND: u64 = 10_000_000;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    Busy,
    InvalidJob,
    Identity,
    Stale,
    State,
    Generation,
    Clock,
    Order,
    Gap,
    Format,
}
pub type Result<T> = std::result::Result<T, Error>;

/// Match DesktopAvSessionClock: round absolute nonnegative positions half up.
pub fn ticks(value: u64, rate: u64) -> Result<u64> {
    if rate == 0 {
        return Err(Error::Clock);
    }
    ((u128::from(value) * u128::from(SECOND) + u128::from(rate / 2)) / u128::from(rate))
        .try_into()
        .map_err(|_| Error::Clock)
}
pub fn qpc() -> Result<u64> {
    let mut raw = 0;
    // SAFETY: synchronous write into a local LARGE_INTEGER.
    if unsafe { QueryPerformanceCounter(&mut raw) } == 0 || raw < 0 {
        return Err(Error::Clock);
    }
    Ok(raw as u64)
}
pub fn qpc_frequency() -> Result<u64> {
    let mut hz = 0;
    if unsafe { QueryPerformanceFrequency(&mut hz) } == 0 || hz <= 0 {
        return Err(Error::Clock);
    }
    Ok(hz as u64)
}
#[derive(Clone, Copy)]
pub struct Clock {
    origin: u64,
    hz: u64,
    epoch: u64,
}
impl Clock {
    pub fn now() -> Result<Self> {
        let mut hz = 0;
        // SAFETY: synchronous write into a local LARGE_INTEGER.
        if unsafe { QueryPerformanceFrequency(&mut hz) } == 0 || hz <= 0 {
            return Err(Error::Clock);
        }
        Self::new(qpc()?, hz as u64)
    }
    fn new(origin: u64, hz: u64) -> Result<Self> {
        Ok(Self {
            origin,
            hz,
            epoch: ticks(origin, hz)?,
        })
    }
    pub fn pts(&self, raw: u64) -> Result<u64> {
        if raw < self.origin {
            return Err(Error::Clock);
        }
        ticks(raw, self.hz)?
            .checked_sub(self.epoch)
            .ok_or(Error::Clock)
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Binding {
    pub job_id: String,
    pub session_id: String,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Starting,
    Recording,
    Cancelling,
    Draining,
    Finalizing,
    Failing,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum End {
    Cancelled,
    Failed,
    Unverified,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Track {
    System,
    Mic,
}
#[derive(Clone, Copy)]
pub struct Packet {
    pub position: u64,
    pub frames: u32,
    pub rate: u32,
    /// WASAPI already reports 100 ns units. None indicates a timestamp error.
    pub stamp: Option<u64>,
}
#[derive(Clone, Copy)]
struct Cursor {
    anchor: u64,
    origin: u64,
    end: u64,
    rate: u32,
}

pub struct RecordingSession<R> {
    key: Binding,
    state: State,
    clock: Clock,
    generation: u64,
    switch: Option<u64>,
    last: Option<u64>,
    audio: [Option<Cursor>; 2],
    synthetic_next: Option<u64>,
    synthetic_pts: Option<u64>,
    resources: R,
}
pub struct Engine<R> {
    active: Option<RecordingSession<R>>,
}
impl<R> Default for Engine<R> {
    fn default() -> Self {
        Self { active: None }
    }
}
impl<R> Engine<R> {
    pub fn status(&self) -> Option<(&Binding, State, u64)> {
        self.active
            .as_ref()
            .map(|s| (&s.key, s.state, s.generation))
    }
    pub fn start(&mut self, job: &str, resources: R) -> Result<Binding> {
        self.start_at(job, resources, Clock::now()?)
    }
    /// Synthetic jobs use a deterministic frame timeline and cannot accept live frames.
    pub fn start_synthetic(&mut self, job: &str, resources: R) -> Result<Binding> {
        let key = self.start(job, resources)?;
        self.current(&key)?.synthetic_next = Some(0);
        Ok(key)
    }
    pub fn synthetic_frame(&mut self, k: &Binding, frame: u64, rate: u64) -> Result<u64> {
        self.synthetic_frame_at(k, frame, ticks(frame, rate)?)
    }
    /// Explicit variable sample times, for owned fixture sources only.
    pub fn synthetic_frame_at(&mut self, k: &Binding, frame: u64, pts: u64) -> Result<u64> {
        let s = self.live(k)?;
        if s.synthetic_next != Some(frame) || s.synthetic_pts.is_some_and(|p| pts <= p) {
            return Err(Error::Order);
        }
        s.synthetic_next = Some(frame.checked_add(1).ok_or(Error::Clock)?);
        s.synthetic_pts = Some(pts);
        s.state = State::Recording;
        Ok(pts)
    }

    fn start_at(&mut self, job: &str, resources: R, clock: Clock) -> Result<Binding> {
        if self.active.is_some() {
            return Err(Error::Busy);
        }
        if !(1..=64).contains(&job.len())
            || !job
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
        {
            return Err(Error::InvalidJob);
        }
        let mut id = windows_sys::core::GUID::from_u128(0);
        // SAFETY: initialized GUID is writable for this call.
        if unsafe { CoCreateGuid(&mut id) } < 0 {
            return Err(Error::Identity);
        }
        let session_id = format!(
            "{:08x}{:04x}{:04x}{:016x}",
            id.data1,
            id.data2,
            id.data3,
            u64::from_be_bytes(id.data4)
        );
        let key = Binding {
            job_id: job.into(),
            session_id,
        };
        self.active = Some(RecordingSession {
            key: key.clone(),
            state: State::Starting,
            clock,
            generation: 1,
            switch: None,
            last: None,
            audio: [None; 2],
            synthetic_next: None,
            synthetic_pts: None,
            resources,
        });
        Ok(key)
    }
    fn current(&mut self, k: &Binding) -> Result<&mut RecordingSession<R>> {
        self.active
            .as_mut()
            .filter(|s| s.key == *k)
            .ok_or(Error::Stale)
    }
    /// Common absolute origin for WASAPI timestamps in 100 ns units.
    pub fn epoch_100ns(&mut self, k: &Binding) -> Result<u64> {
        Ok(self.current(k)?.clock.epoch)
    }
    /// Session-relative QPC time, including the final real source stop instant.
    pub fn timestamp(&mut self, k: &Binding, raw: u64) -> Result<u64> {
        self.current(k)?.clock.pts(raw)
    }
    pub fn resources(&mut self, k: &Binding) -> Result<&mut R> {
        Ok(&mut self.current(k)?.resources)
    }
    fn live(&mut self, k: &Binding) -> Result<&mut RecordingSession<R>> {
        let s = self.current(k)?;
        if !matches!(s.state, State::Starting | State::Recording) {
            return Err(Error::State);
        }
        Ok(s)
    }
    pub fn switch_source(&mut self, k: &Binding, old: u64, raw: u64) -> Result<u64> {
        let s = self.live(k)?;
        s.clock.pts(raw)?;
        if old != s.generation {
            return Err(Error::Generation);
        }
        if s.switch.is_some_and(|t| raw <= t) || s.last.is_some_and(|t| raw < t) {
            return Err(Error::Order);
        }
        s.generation = old.checked_add(1).ok_or(Error::Generation)?;
        s.switch = Some(raw);
        Ok(s.generation)
    }
    /// Acquisition adapters must submit real frames only.
    pub fn real_frame(&mut self, k: &Binding, generation: u64, raw: u64) -> Result<u64> {
        let s = self.live(k)?;
        if s.synthetic_next.is_some() {
            return Err(Error::State);
        }
        if generation != s.generation {
            return Err(Error::Generation);
        }
        let pts = s.clock.pts(raw)?;
        if s.switch.is_some_and(|t| raw <= t) {
            return Err(Error::Order);
        }
        if let Some(t) = s.last {
            if pts <= s.clock.pts(t)? {
                return Err(Error::Order);
            }
        }
        s.last = Some(raw);
        s.state = State::Recording;
        Ok(pts)
    }
    pub fn audio(&mut self, k: &Binding, track: Track, p: Packet) -> Result<(u64, u64)> {
        let s = self.live(k)?;
        if p.rate == 0 || p.frames == 0 || p.frames > p.rate {
            return Err(Error::Format);
        }
        let slot = &mut s.audio[track as usize];
        let mut c = match *slot {
            Some(c) => c,
            None => {
                let anchor = p
                    .stamp
                    .ok_or(Error::Clock)?
                    .checked_sub(s.clock.epoch)
                    .ok_or(Error::Clock)?;
                if anchor > SECOND {
                    return Err(Error::Clock);
                }
                Cursor {
                    anchor,
                    origin: p.position,
                    end: p.position,
                    rate: p.rate,
                }
            }
        };
        if p.rate != c.rate {
            return Err(Error::Format);
        }
        if p.position < c.end {
            return Err(Error::Order);
        }
        // Do not silently synthesize missing audio. P10 owns gap handling.
        if p.position > c.end {
            return Err(Error::Gap);
        }
        let end = p
            .position
            .checked_add(u64::from(p.frames))
            .ok_or(Error::Clock)?;
        let time = |frame: u64| {
            c.anchor
                .checked_add(ticks(frame - c.origin, c.rate.into())?)
                .ok_or(Error::Clock)
        };
        let range = (time(p.position)?, time(end)?);
        if range.1 <= range.0 {
            return Err(Error::Clock);
        }
        c.end = end;
        *slot = Some(c);
        Ok(range)
    }
    pub fn stop(&mut self, k: &Binding) -> Result<State> {
        let s = self.current(k)?;
        s.state = match s.state {
            State::Starting => State::Cancelling,
            State::Recording => State::Draining,
            other => other,
        };
        Ok(s.state)
    }
    pub fn drained(&mut self, k: &Binding) -> Result<()> {
        let s = self.current(k)?;
        if s.state != State::Draining {
            return Err(Error::State);
        }
        s.state = State::Finalizing;
        Ok(())
    }
    pub fn fail(&mut self, k: &Binding) -> Result<()> {
        self.current(k)?.state = State::Failing;
        Ok(())
    }
    /// Call once all workers have acknowledged shutdown.
    pub fn quiesced(&mut self, k: &Binding) -> Result<End> {
        let end = match self.current(k)?.state {
            State::Cancelling => End::Cancelled,
            State::Failing => End::Failed,
            State::Finalizing => End::Unverified,
            _ => return Err(Error::State),
        };
        drop(self.active.take());
        Ok(end)
    }
}
#[cfg(test)]
mod tests;
