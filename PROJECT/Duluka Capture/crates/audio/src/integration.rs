use super::*;
use duluka_session::{Binding, Engine, State, qpc};
use std::{cell::Cell, collections::VecDeque};

thread_local! {static LIVE:Cell<i32>=const{Cell::new(0)};}
struct Fake {
    queue: VecDeque<Result<Input, Fault>>,
}
impl Source for Fake {
    fn open(t: Track, id: &str) -> Result<Self, Fault> {
        if id == "gone" {
            return Err(Fault::DeviceLost);
        }
        assert_eq!(id, if t == Track::System { "out" } else { "in" });
        LIVE.with(|c| c.set(c.get() + 1));
        Ok(Self {
            queue: VecDeque::new(),
        })
    }
    fn read(&mut self) -> Result<Option<Input>, Fault> {
        self.queue.pop_front().transpose()
    }
    fn stop(&mut self) -> Result<(), Fault> {
        LIVE.with(|c| c.set(c.get() - 1));
        Ok(())
    }
}
fn setup(mask: u8) -> (Engine<()>, Binding, Audio<Fake>, u64) {
    let mut e = Engine::default();
    let k = e.start("A", ()).unwrap();
    let epoch = e.epoch_100ns(&k).unwrap();
    let m = Audio::open(
        &e,
        &k,
        Selection {
            system: (mask & 1 != 0).then(|| "out".into()),
            mic: (mask & 2 != 0).then(|| "in".into()),
        },
    )
    .unwrap();
    (e, k, m, epoch)
}
fn packet(track: Track, epoch: u64, n: u64) -> Input {
    Input {
        position: n * 480,
        frames: 480,
        stamp: Some(epoch + n * 100000),
        discontinuity: false,
        samples: Some(vec![7; 480 * channels(track) as usize]),
    }
}
fn feed(
    a: &mut Audio<Fake>,
    e: &mut Engine<()>,
    t: Track,
    p: Result<Input, Fault>,
) -> Result<Block, Fault> {
    a.fake_source(t).queue.push_back(p);
    a.poll(e, t).map(Option::unwrap)
}
#[test]
fn off_system_mic_both_share_video_clock() {
    for mask in 0..4u8 {
        let (mut e, k, mut a, epoch) = setup(mask);
        assert_eq!(LIVE.with(Cell::get), mask.count_ones() as i32);
        let video = e.real_frame(&k, 1, qpc().unwrap()).unwrap();
        for (bit, t) in [(1, Track::System), (2, Track::Mic)] {
            if mask & bit == 0 {
                assert_eq!(a.poll(&mut e, t).err(), Some(Fault::Disabled));
                continue;
            }
            for n in 0..1000 {
                let block = feed(&mut a, &mut e, t, Ok(packet(t, epoch + video, n))).unwrap();
                assert_eq!(block.start_100ns, video + n * 100000);
                assert_eq!(block.end_100ns, video + (n + 1) * 100000);
                assert_eq!(block.samples.len(), 480 * channels(t) as usize);
            }
            let report = a.report(t).unwrap();
            assert!(report.acceptable());
            assert_eq!(report.median_100ns, Some(0));
        }
        e.stop(&k).unwrap();
        assert_eq!(a.poll(&mut e, Track::System).err(), Some(Fault::Stopped));
        a.stop().unwrap();
        assert_eq!(LIVE.with(Cell::get), 0);
    }
}
#[test]
fn unplug_is_terminal_only_for_selected_lane() {
    let (mut e, k, mut a, epoch) = setup(3);
    assert_eq!(
        feed(&mut a, &mut e, Track::Mic, Err(Fault::DeviceLost)).err(),
        Some(Fault::DeviceLost)
    );
    assert_eq!(LIVE.with(Cell::get), 1);
    assert_eq!(a.poll(&mut e, Track::Mic).err(), Some(Fault::DeviceLost));
    feed(
        &mut a,
        &mut e,
        Track::System,
        Ok(packet(Track::System, epoch, 0)),
    )
    .unwrap();
    assert_eq!(e.status(), Some((&k, State::Starting, 1)));
    assert!(!a.report(Track::Mic).unwrap().acceptable());
}
#[test]
fn rollback_if_second_endpoint_missing() {
    let (e, k, _, _) = setup(0);
    let r = Audio::<Fake>::open(
        &e,
        &k,
        Selection {
            system: Some("out".into()),
            mic: Some("gone".into()),
        },
    );
    assert_eq!(r.err(), Some(Fault::DeviceLost));
    assert_eq!(LIVE.with(Cell::get), 0);
}
#[test]
fn bounded_padding_and_silent_packet() {
    let (mut e, _, mut a, epoch) = setup(1);
    let t = Track::System;
    feed(&mut a, &mut e, t, Ok(packet(t, epoch, 0))).unwrap();
    let mut p = packet(t, epoch, 2);
    p.discontinuity = true;
    let b = feed(&mut a, &mut e, t, Ok(p)).unwrap();
    assert_eq!(b.padding_frames, 480);
    assert_eq!(b.start_100ns, 100000);
    assert_eq!(b.end_100ns, 300000);
    assert_eq!(&b.samples[..960], &[0; 960]);
    assert_eq!(&b.samples[960..], &[7; 960]);
    let mut silent = packet(t, epoch, 3);
    silent.samples = None;
    assert_eq!(
        feed(&mut a, &mut e, t, Ok(silent)).unwrap().samples,
        vec![0; 960]
    );
    let report = a.report(t).unwrap();
    assert_eq!(
        (
            report.discontinuities,
            report.silent_frames,
            report.gap_frames
        ),
        (1, 480, 480)
    );
    assert_eq!(
        feed(&mut a, &mut e, t, Ok(packet(t, epoch, 15))).err(),
        Some(Fault::Gap)
    );
}
#[test]
fn drift_window_spike_warning_and_rejection() {
    let t = Track::Mic;
    for offset in [0, 200000, 250000, 400000, 410000] {
        let (mut e, _, mut a, epoch) = setup(2);
        for n in 0..11 {
            let delta = match n {
                0 => 0,
                4 => 800000,
                _ => offset,
            };
            let r = feed(&mut a, &mut e, t, Ok(packet(t, epoch + delta, n)));
            if n == 10 && offset > 400000 {
                assert_eq!(r.err(), Some(Fault::Drift))
            } else {
                r.unwrap();
            }
        }
        let r = a.report(t).unwrap();
        assert_eq!(r.median_100ns, Some(offset as i64));
        assert_eq!(
            r.quality,
            if offset > 400000 {
                Quality::Rejected
            } else if offset > 200000 {
                Quality::Warning
            } else {
                Quality::Target
            }
        );
        assert_eq!(r.acceptable(), offset <= 400000);
    }
}
#[test]
fn unreliable_clock_and_invalid_packets() {
    let t = Track::Mic;
    for initial in [true, false] {
        let (mut e, _, mut a, epoch) = setup(2);
        if !initial {
            feed(&mut a, &mut e, t, Ok(packet(t, epoch, 0))).unwrap();
        }
        for n in 1..=5 {
            let mut p = packet(t, epoch, n);
            p.stamp = None;
            let r = feed(&mut a, &mut e, t, Ok(p));
            if initial || n == 5 {
                assert_eq!(r.err(), Some(Fault::Timestamp));
                break;
            }
            assert!(r.is_ok());
        }
    }
    let (mut e, _, mut a, epoch) = setup(2);
    let mut bad = packet(t, epoch, 0);
    bad.samples = Some(vec![1]);
    assert_eq!(feed(&mut a, &mut e, t, Ok(bad)).err(), Some(Fault::Format));
}

#[test]
fn independent_track_end_skew() {
    let (mut e, _, mut a, epoch) = setup(3);
    for n in 0..100 {
        feed(
            &mut a,
            &mut e,
            Track::System,
            Ok(packet(Track::System, epoch, n)),
        )
        .unwrap();
        if n < 95 {
            feed(&mut a, &mut e, Track::Mic, Ok(packet(Track::Mic, epoch, n))).unwrap();
        }
    }
    a.stop().unwrap();
    let sys = a.report(Track::System).unwrap();
    let mic = a.report(Track::Mic).unwrap();
    assert!(sys.aligned_with(10_000_000));
    assert!(mic.acceptable());
    assert!(!mic.aligned_with(10_000_000));
    assert!(mic.aligned_with(9_900_000));
    assert!(!mic.aligned_with(9_900_001));
}
#[test]
fn stale_session_releases_both_inputs() {
    let (mut e, k, mut a, _) = setup(3);
    e.stop(&k).unwrap();
    e.quiesced(&k).unwrap();
    let next = e.start("B", ()).unwrap();
    assert_eq!(
        a.poll(&mut e, Track::System).err(),
        Some(Fault::Session(duluka_session::Error::Stale))
    );
    assert_eq!(LIVE.with(Cell::get), 0);
    assert_eq!(e.status(), Some((&next, State::Starting, 1)));
}
