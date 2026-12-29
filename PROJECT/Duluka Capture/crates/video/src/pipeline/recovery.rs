//! Same-target source recovery budget. No acquisition, allocation, or fallback.
use std::time::{Duration, Instant};

const DELAY: Duration = Duration::from_millis(25);
const WINDOW: Duration = Duration::from_millis(200);
const MAX_ATTEMPTS: u8 = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecoveryError {
    Exhausted,
    Deadline,
    State,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecoveryAction {
    Wait,
    Reopen,
}
#[derive(Debug, Clone, Copy)]
struct Interrupted {
    deadline: Instant,
    next: Instant,
    inflight: bool,
}

/// Two attempts per recording, rather than per error. A successful reopen does
/// not replenish the budget. The absolute interruption deadline is not extended
/// by a failed attempt. The mux independently bounds the actual prior-frame hold.
#[derive(Debug, Default)]
pub struct RecoveryBudget {
    attempts: u8,
    interrupted: Option<Interrupted>,
}
impl RecoveryBudget {
    pub fn attempts(&self) -> u8 {
        self.attempts
    }
    pub fn lost(&mut self, now: Instant) -> Result<(), RecoveryError> {
        if self.interrupted.is_some() {
            return Err(RecoveryError::State);
        }
        if self.attempts >= MAX_ATTEMPTS {
            return Err(RecoveryError::Exhausted);
        }
        self.interrupted = Some(Interrupted {
            deadline: now + WINDOW,
            next: now + DELAY,
            inflight: false,
        });
        Ok(())
    }
    pub fn poll(&mut self, now: Instant) -> Result<RecoveryAction, RecoveryError> {
        let state = self.interrupted.as_mut().ok_or(RecoveryError::State)?;
        if now >= state.deadline {
            return Err(RecoveryError::Deadline);
        }
        if state.inflight {
            return Err(RecoveryError::State);
        }
        if self.attempts >= MAX_ATTEMPTS {
            return Err(RecoveryError::Exhausted);
        }
        if now < state.next {
            return Ok(RecoveryAction::Wait);
        }
        self.attempts += 1;
        state.inflight = true;
        Ok(RecoveryAction::Reopen)
    }
    /// Only an actual recoverable ACCESS_LOST may call this after reopen failed.
    pub fn retry(&mut self, now: Instant) -> Result<(), RecoveryError> {
        let state = self.interrupted.as_mut().ok_or(RecoveryError::State)?;
        if !state.inflight {
            return Err(RecoveryError::State);
        }
        if self.attempts >= MAX_ATTEMPTS {
            return Err(RecoveryError::Exhausted);
        }
        if now
            .checked_add(DELAY)
            .is_none_or(|next| next >= state.deadline)
        {
            return Err(RecoveryError::Deadline);
        }
        state.inflight = false;
        state.next = now + DELAY;
        Ok(())
    }
    /// Must be checked before publishing a new source generation.
    pub fn reopened(&mut self, now: Instant) -> Result<(), RecoveryError> {
        let state = self.interrupted.ok_or(RecoveryError::State)?;
        if !state.inflight {
            return Err(RecoveryError::State);
        }
        if now >= state.deadline {
            return Err(RecoveryError::Deadline);
        }
        self.interrupted = None;
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn ms(t: Instant, n: u64) -> Instant {
        t + Duration::from_millis(n)
    }
    #[test]
    fn retry_and_reopen_are_bounded_without_replenishing_attempts() {
        let t = Instant::now();
        let mut budget = RecoveryBudget::default();
        assert_eq!(budget.poll(t), Err(RecoveryError::State));
        assert_eq!(budget.lost(t), Ok(()));
        for i in 0..25 {
            assert_eq!(budget.poll(ms(t, i)), Ok(RecoveryAction::Wait));
        }
        assert_eq!(budget.attempts(), 0);
        assert_eq!(budget.poll(ms(t, 25)), Ok(RecoveryAction::Reopen));
        assert_eq!(budget.poll(ms(t, 25)), Err(RecoveryError::State));
        assert_eq!(budget.retry(ms(t, 32)), Ok(()));
        assert_eq!(budget.poll(ms(t, 56)), Ok(RecoveryAction::Wait));
        assert_eq!(budget.poll(ms(t, 57)), Ok(RecoveryAction::Reopen));
        assert_eq!(budget.reopened(ms(t, 60)), Ok(()));
        assert_eq!(budget.attempts(), 2);
        assert_eq!(budget.lost(ms(t, 100)), Err(RecoveryError::Exhausted));
    }
    #[test]
    fn expired_reopen_never_certifies_a_source() {
        let t = Instant::now();
        let mut b = RecoveryBudget::default();
        b.lost(t).unwrap();
        assert_eq!(b.poll(ms(t, 200)), Err(RecoveryError::Deadline));
        let mut b = RecoveryBudget::default();
        b.lost(t).unwrap();
        b.poll(ms(t, 25)).unwrap();
        assert_eq!(b.reopened(ms(t, 200)), Err(RecoveryError::Deadline));
        assert_eq!(b.retry(ms(t, 175)), Err(RecoveryError::Deadline));
    }
    #[test]
    fn second_interruption_does_not_reset_session_budget() {
        let t = Instant::now();
        let mut b = RecoveryBudget::default();
        b.lost(t).unwrap();
        b.poll(ms(t, 25)).unwrap();
        b.reopened(ms(t, 26)).unwrap();
        b.lost(ms(t, 80)).unwrap();
        b.poll(ms(t, 105)).unwrap();
        assert_eq!(b.retry(ms(t, 106)), Err(RecoveryError::Exhausted));
    }
}
