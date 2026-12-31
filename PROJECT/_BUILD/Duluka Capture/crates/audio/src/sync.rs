use crate::{Fault, Input, RATE};
use duluka_session::{SECOND, ticks};

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Quality {
    #[default]
    Warming,
    Target,
    Warning,
    Unreliable,
    Rejected,
}

#[derive(Debug, Default, Clone, Copy)]
pub struct Report {
    pub end_100ns: Option<u64>,
    pub valid: u64,
    pub invalid: u64,
    pub discontinuities: u64,
    pub silent_frames: u64,
    pub gap_frames: u64,
    pub median_100ns: Option<i64>,
    pub quality: Quality,
    pub failure: Option<Fault>,
}
impl Report {
    /// Compare exclusive end timestamps, not the last video frame start.
    pub fn aligned_with(&self, video_end_100ns: u64) -> bool {
        video_end_100ns > 0
            && self.acceptable()
            && self
                .end_100ns
                .is_some_and(|v| v.abs_diff(video_end_100ns) <= 400_000)
    }
    /// Clock evidence only. This is not media verification.
    pub fn acceptable(&self) -> bool {
        self.failure.is_none()
            && self.valid >= 9
            && matches!(self.quality, Quality::Target | Quality::Warning)
            && self
                .median_100ns
                .is_some_and(|m| m.unsigned_abs() <= 400_000)
    }
}

#[derive(Default)]
pub(crate) struct Drift {
    origin: Option<(u64, u64)>,
    window: [i64; 9],
    bad: u8,
    missing: u8,
    pub report: Report,
}
impl Drift {
    pub fn observe(&mut self, input: &Input) -> Result<(), Fault> {
        let Some(stamp) = input.stamp.filter(|s| *s != 0) else {
            self.missing += 1;
            self.report.invalid += 1;
            self.report.quality = Quality::Unreliable;
            if self.origin.is_none() || self.missing >= 5 {
                return Err(Fault::Timestamp);
            }
            return Ok(());
        };
        self.missing = 0;
        let (origin, epoch) = *self.origin.get_or_insert((input.position, stamp));
        let elapsed = ticks(
            input.position.checked_sub(origin).ok_or(Fault::Order)?,
            RATE.into(),
        )
        .map_err(|_| Fault::Timestamp)?;
        let delta = i128::from(stamp) - i128::from(epoch) - i128::from(elapsed);
        self.window[(self.report.valid % 9) as usize] =
            delta.try_into().map_err(|_| Fault::Timestamp)?;
        self.report.valid += 1;
        if self.report.valid < 9 {
            self.report.quality = Quality::Warming;
            return Ok(());
        }
        let mut sorted = self.window;
        sorted.sort_unstable();
        self.report.median_100ns = Some(sorted[4]);
        let deviation = sorted[4].unsigned_abs();
        self.bad = if deviation > SECOND * 40 / 1000 {
            self.bad + 1
        } else {
            0
        };
        if self.bad >= 3 {
            return Err(Fault::Drift);
        }
        self.report.quality = if deviation > SECOND * 20 / 1000 {
            Quality::Warning
        } else {
            Quality::Target
        };
        Ok(())
    }
}
