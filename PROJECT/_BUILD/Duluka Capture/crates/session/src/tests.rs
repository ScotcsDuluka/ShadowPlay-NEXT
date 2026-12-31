use super::*;
use std::{cell::Cell, rc::Rc};
struct Guard(Rc<Cell<u32>>);
impl Drop for Guard {
    fn drop(&mut self) {
        self.0.set(self.0.get() + 1)
    }
}
#[test]
fn cancel_waits_and_rejects_previous_session() {
    let mut e = Engine::default();
    let count = Rc::new(Cell::new(0));
    let b = e.start("job", Guard(count.clone())).unwrap();
    assert_eq!(b.session_id.len(), 32);
    assert_eq!(e.stop(&b), Ok(State::Cancelling));
    assert_eq!(e.stop(&b), Ok(State::Cancelling));
    assert_eq!(e.real_frame(&b, 1, qpc().unwrap()), Err(Error::State));
    assert_eq!(e.start("other", Guard(Rc::default())), Err(Error::Busy));
    assert_eq!(count.get(), 0);
    assert_eq!(e.quiesced(&b), Ok(End::Cancelled));
    assert_eq!(count.get(), 1);
    let next = e.start("job", Guard(count.clone())).unwrap();
    assert_ne!(b, next);
    assert_eq!(e.stop(&b), Err(Error::Stale));
    assert_eq!(e.quiesced(&b), Err(Error::Stale));
    assert_eq!(e.real_frame(&b, 1, qpc().unwrap()), Err(Error::Stale));
    assert_eq!(e.status(), Some((&next, State::Starting, 1)));
    e.fail(&next).unwrap();
    assert_eq!(e.quiesced(&next), Ok(End::Failed));
    assert_eq!(count.get(), 2);
}
#[test]
fn drain_before_finalize() {
    let mut e = Engine::default();
    for _ in 0..100 {
        let b = e.start("repeat", ()).unwrap();
        assert_eq!(e.start("other", ()), Err(Error::Busy));
        e.real_frame(&b, 1, qpc().unwrap()).unwrap();
        assert_eq!(e.drained(&b), Err(Error::State));
        assert_eq!(e.stop(&b), Ok(State::Draining));
        assert_eq!(e.quiesced(&b), Err(Error::State));
        e.drained(&b).unwrap();
        assert_eq!(e.stop(&b), Ok(State::Finalizing));
        assert_eq!(e.quiesced(&b), Ok(End::Unverified));
        assert!(e.status().is_none());
    }
}
fn fixture() -> (Engine<()>, Binding) {
    let mut e = Engine::default();
    let b = e
        .start_at("job", (), Clock::new(1000, 1000).unwrap())
        .unwrap();
    (e, b)
}
const P: Packet = Packet {
    position: 800,
    frames: 480,
    rate: 48000,
    stamp: Some(SECOND),
};
#[test]
fn switch_preserves_epoch() {
    let (mut e, b) = fixture();
    assert_eq!(e.audio(&b, Track::System, P), Ok((0, 100000)));
    assert_eq!(e.status().unwrap().1, State::Starting);
    assert_eq!(e.real_frame(&b, 1, 1001), Ok(10000));
    assert_eq!(e.switch_source(&b, 1, 1000), Err(Error::Order));
    assert_eq!(e.switch_source(&b, 1, 1005), Ok(2));
    assert_eq!(e.real_frame(&b, 1, 1006), Err(Error::Generation));
    assert_eq!(e.real_frame(&b, 2, 1005), Err(Error::Order));
    assert_eq!(e.real_frame(&b, 2, 1010), Ok(100000));
    assert_eq!(e.real_frame(&b, 2, 1010), Err(Error::Order));
    assert_eq!(
        e.audio(
            &b,
            Track::System,
            Packet {
                position: 1280,
                stamp: None,
                ..P
            }
        ),
        Ok((100000, 200000))
    );
    assert_eq!(e.status(), Some((&b, State::Recording, 2)));
}
#[test]
fn audio_tracks_are_independent() {
    let (mut e, b) = fixture();
    assert_eq!(
        e.audio(&b, Track::System, Packet { stamp: None, ..P }),
        Err(Error::Clock)
    );
    e.audio(&b, Track::System, P).unwrap();
    assert_eq!(e.audio(&b, Track::System, P), Err(Error::Order));
    assert_eq!(
        e.audio(
            &b,
            Track::System,
            Packet {
                position: 1300,
                ..P
            }
        ),
        Err(Error::Gap)
    );
    assert_eq!(
        e.audio(
            &b,
            Track::Mic,
            Packet {
                stamp: Some(SECOND + 20),
                ..P
            }
        ),
        Ok((20, 100020))
    );
    assert_eq!(
        e.audio(
            &b,
            Track::System,
            Packet {
                position: 1280,
                ..P
            }
        ),
        Ok((100000, 200000))
    );
}
#[test]
fn rounding_and_bounds() {
    assert_eq!(ticks(1, 20_000_000), Ok(1));
    assert_eq!(ticks(2, 30), Ok(666667));
    assert_eq!(ticks(44100 * 3600, 44100), Ok(SECOND * 3600));
    assert_eq!(ticks(u64::MAX, 1), Err(Error::Clock));
    assert_eq!(ticks(1, 0), Err(Error::Clock));
    let (mut e, b) = fixture();
    assert_eq!(e.real_frame(&b, 1, 999), Err(Error::Clock));
}
#[test]
fn wrong_job_rejected() {
    let (mut e, b) = fixture();
    let wrong = Binding {
        job_id: "other".into(),
        ..b.clone()
    };
    assert_eq!(e.fail(&wrong), Err(Error::Stale));
    assert_eq!(e.audio(&wrong, Track::System, P), Err(Error::Stale));
    assert_eq!(e.switch_source(&wrong, 1, 1000), Err(Error::Stale));
    assert_eq!(e.status(), Some((&b, State::Starting, 1)));
}

#[test]
fn synthetic_timeline_never_accepts_live_frames() {
    let mut engine = Engine::default();
    let key = engine.start_synthetic("owned-fixture", ()).unwrap();
    assert_eq!(engine.synthetic_frame(&key, 0, 30).unwrap(), 0);
    assert_eq!(engine.synthetic_frame(&key, 2, 30), Err(Error::Order));
    assert_eq!(
        engine.real_frame(&key, 1, qpc().unwrap()),
        Err(Error::State)
    );
    assert_eq!(engine.synthetic_frame(&key, 1, 30).unwrap(), 333333);
    assert_eq!(engine.stop(&key).unwrap(), State::Draining);
    assert_eq!(engine.synthetic_frame(&key, 2, 30), Err(Error::State));
    engine.drained(&key).unwrap();
    assert_eq!(engine.quiesced(&key).unwrap(), End::Unverified);
}
