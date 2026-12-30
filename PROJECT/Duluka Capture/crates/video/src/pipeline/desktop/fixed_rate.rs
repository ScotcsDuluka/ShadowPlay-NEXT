//! Output cadence in RecordingSession time (100 ns). DXGI may be silent on a
//! static screen. Sample the owned texture again without inventing a present.
use super::{Error, Result};
use duluka_session::{SECOND, ticks};

pub(super) struct FixedRate {
    fps: u64,
    origin: Option<u64>,
    next: u64,
    pub(super) overdue: bool,
    pub(super) fresh: u64,
    pub(super) held: u64,
    pub(super) skipped: u64,
    pub(super) max_late: u64,
}

impl FixedRate {
    pub(super) fn new(fps: u32) -> Self {
        Self {
            fps: fps.into(),
            origin: None,
            next: 0,
            overdue:false,
            fresh: 0,
            held: 0,
            skipped: 0,
            max_late: 0,
        }
    }

    fn boundary(&self, slot: u64) -> Result<u64> {
        self.origin
            .ok_or(Error::Packet)?
            .checked_add(ticks(slot, self.fps)?)
            .ok_or(Error::Packet)
    }

    pub(super) fn wait(&self, now: u64) -> Result<u64> {
        if self.origin.is_none() {
            return Ok(0);
        }
        Ok(self.boundary(self.next)?.saturating_sub(now))
    }

    // Return control regularly for stop and WASAPI, even at the lowest FPS.
    pub(super) fn wait_for_slot(&mut self, now: u64) -> Result<bool> {
        let wait = self.wait(now)?;
        let late=now.saturating_sub(self.boundary(self.next)?);
        self.overdue=late>=SECOND.div_ceil(self.fps) && late<=SECOND/10;
        if wait == 0 {
            return Ok(false);
        }
        std::thread::sleep(std::time::Duration::from_nanos(wait.min(40_000) * 100));
        Ok(true)
    }

    // Only a validated source event can establish or restore the surface.
    // No replay across DXGI access loss. A long stall leaves a measurable
    // gap instead of an unbounded burst of stale frames or clock drift.
    pub(super) fn sample(&mut self, now: u64, fresh: bool, restoring: bool) -> Result<u64> {
        if !fresh && (self.origin.is_none() || restoring) {
            return Err(Error::Packet);
        }
        let origin = *self.origin.get_or_insert(now);
        let due = self.boundary(self.next)?;
        let late = now.checked_sub(due).ok_or(Error::Packet)?;
        self.max_late = self.max_late.max(late);
        if restoring || late > SECOND / 10 {
            let slot = ((now - origin) as u128 * self.fps as u128 / SECOND as u128) as u64;
            self.skipped += slot.saturating_sub(self.next);
            self.next = self.next.max(slot);
        }
        let pts = self.boundary(self.next)?;
        self.next += 1;
        if fresh {
            self.fresh += 1;
        } else {
            self.held += 1;
        }
        Ok(pts)
    }

    // Finish only already-due slots. The stop path cannot acquire new pixels.
    // Keep long stalls measurable rather than manufacturing an unlimited tail.
    pub(super) fn trailing_slot(&mut self, stop: u64) -> Result<Option<u64>> {
        if self.origin.is_none() {
            return Ok(None);
        }
        let due = self.boundary(self.next)?;
        let missing = stop.saturating_sub(due);
        if missing > SECOND / 10 || missing < SECOND.div_ceil(2 * self.fps) {
            return Ok(None);
        }
        self.sample(due, false, false).map(Some)
    }

    // Close the last sample at the next frame boundary. Avoid shortening
    // a genuine gap at Stop, and never move audio off its session clock.
    pub(super) fn end(&self, stop: u64) -> Result<u64> {
        if self.origin.is_none() {
            return Ok(stop);
        }
        let end = self.boundary(self.next)?;
        Ok(if end.abs_diff(stop) <= SECOND.div_ceil(self.fps) {
            end
        } else {
            stop
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "Real-time NVENC, owned textures only; never opens DXGI duplication or WASAPI"]
    fn paced_unchanged_surface_on_nvenc() {
        use crate::pipeline::{Pipeline, nvidia_luids};
        let luid = nvidia_luids().unwrap()[0];
        for fps in [75, 120] {
            let mut gpu = Pipeline::new_configured(luid, 1680, 1050, fps, 120).unwrap();
            let mut rate = FixedRate::new(fps);
            let clock = duluka_session::Clock::now().unwrap();
            let time = || clock.pts(duluka_session::qpc().unwrap()).unwrap();
            let mut bytes = 0u64;
            for n in 0..fps * 3 {
                while rate.wait_for_slot(time()).unwrap() {}
                // One new texture in four, then a whole second without any updates.
                let fresh = n < fps * 2 && n % 4 == 0;
                let pts = rate.sample(time(), fresh, n == 0).unwrap();
                let packet = if fresh {
                    gpu.synthetic_at(n, pts)
                } else {
                    gpu.encode(pts)
                }
                .unwrap();
                bytes += packet.bytes.len() as u64;
            }
            gpu.close().unwrap();
            println!(
                "{fps} fps, fresh={}, held={}, dropped={}, maxLate={} us, {} bps",
                rate.fresh,
                rate.held,
                rate.skipped,
                rate.max_late / 10,
                bytes * 8 / 3
            );
            assert_eq!(rate.skipped, 0);
            assert_eq!(rate.fresh + rate.held, u64::from(fps * 3));
            assert!((bytes * 8 / 3).abs_diff(120_000_000) < 1_200_000);
        }
    }

    #[test]
    fn no_placeholder_before_start_or_during_recovery() {
        let mut c = FixedRate::new(120);
        assert!(c.sample(5, false, false).is_err());
        assert_eq!(c.sample(10, true, false).unwrap(), 10);
        assert!(c.sample(90_000, false, true).is_err());
        assert_eq!(c.sample(500_010, true, true).unwrap(), 500_010);
        assert_eq!((c.skipped, c.held, c.fresh), (5, 0, 2));
    }

    #[test]
    fn samples_on_session_grid_despite_jitter_and_unchanged_pixels() {
        for fps in [30, 59, 60, 75, 90, 119, 120] {
            let mut c = FixedRate::new(fps);
            let origin = 378_343;
            let count = u64::from(fps) * 600;
            for i in 0..count {
                let expected = origin + ticks(i, fps.into()).unwrap();
                assert_eq!(c.wait(expected - 1).unwrap(), u64::from(i != 0));
                assert_eq!(
                    c.sample(expected + (i * 673) % 40_000, i % 3 == 0, false)
                        .unwrap(),
                    expected
                );
            }
            assert_eq!(c.fresh + c.held, count);
            assert_eq!(c.held, 2 * count / 3);
            assert_eq!(c.skipped, 0);
            assert_eq!(
                c.end(origin + 600 * SECOND - 1000).unwrap(),
                origin + 600 * SECOND
            );
        }
    }

    #[test]
    fn stop_after_1728_frames_keeps_uniform_duration() {
        let mut c = FixedRate::new(120);
        for i in 0..1728 {
            c.sample(ticks(i, 120).unwrap(), true, false).unwrap();
        }
        let stop = 144_514_170;
        for i in 1728..1734 {
            assert_eq!(c.trailing_slot(stop).unwrap(), Some(ticks(i, 120).unwrap()));
        }
        assert_eq!(c.trailing_slot(stop).unwrap(), None);
        assert_eq!((c.fresh, c.held), (1728, 6));
        assert_eq!(c.end(stop).unwrap(), 144_500_000);
        assert_eq!(c.trailing_slot(stop + SECOND).unwrap(), None);
    }

    #[test]
    fn stalled_encoder_leaves_bounded_work_and_honest_time() {
        let mut c = FixedRate::new(75);
        c.sample(0, true, false).unwrap();
        assert!(c.sample(1, false, false).is_err());
        assert_eq!(c.sample(SECOND, true, false).unwrap(), SECOND);
        assert_eq!(c.skipped, 74);
        assert_eq!(c.end(SECOND * 2).unwrap(), SECOND * 2);
    }
}
