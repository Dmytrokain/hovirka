use crate::talk::Who::{self, *};
use crate::talk::mix::Mix;

/// Plays `secs` of a side in pieces of 10 ms, from `from` on.
fn piece(m: &mut Mix, who: Who, rate: u32, loud: f32, at: f64) {
    m.add(who, &vec![loud; rate as usize / 100], rate, at);
}

fn first(x: &[f32]) -> f32 {
    x.iter().position(|s| *s > 0.1).map_or(-1.0, |i| i as f32 / 16_000.0)
}

fn last(x: &[f32]) -> f32 {
    x.iter().rposition(|s| *s > 0.1).map_or(-1.0, |i| i as f32 / 16_000.0)
}

/// The computer's sound comes only while something plays, and at another rate; still both are on one clock.
#[test]
#[ignore = "1.3"]
fn both_sides_share_a_clock() {
    let mut m = Mix::new();
    let (mut me, mut others) = (Vec::new(), Vec::new());
    for i in 1..=2000 {
        let at = i as f64 / 100.0;
        piece(&mut m, Me, 48_000, if (700..800).contains(&i) { 0.5 } else { 0.0 }, at);
        if (700..800).contains(&i) {
            piece(&mut m, Others, 44_100, 0.5, at);
        }
        let (a, b) = m.take(at);
        assert_eq!(a.len(), b.len());
        me.extend(a);
        others.extend(b);
    }
    let secs = me.len() as f32 / 16_000.0;
    assert!((19.0..=20.0).contains(&secs), "{secs}");
    for x in [&me, &others] {
        assert!((first(x) - 7.0).abs() < 0.05 && (last(x) - 8.0).abs() < 0.05, "{} {}", first(x), last(x));
    }
    assert!((m.secs(20.0) - 20.0).abs() < 0.01);
}

/// Two devices never run equally fast. An hour later they must still agree, or the echo isn't found anymore.
#[test]
#[ignore = "1.3"]
fn an_hour_later_they_still_agree() {
    let mut m = Mix::new();
    let (mut n, mut heard) = (0usize, [Vec::new(), Vec::new()]);
    for i in 1..=36_000 {
        let at = i as f64 / 10.0;
        let mark = i == 35_950;
        // One device is 0.03 % fast, the other 0.03 % slow.
        for (who, len) in [(Me, 1600 + (i % 2 == 0) as usize), (Others, 1600 - (i % 2 == 0) as usize)] {
            m.add(who, &vec![if mark { 0.5 } else { 0.0 }; len], 16_000, at);
        }
        let (a, b) = m.take(at);
        n += a.len();
        if i > 35_900 {
            heard[0].extend(a);
            heard[1].extend(b);
        }
    }
    assert!((n as f32 / 16_000.0 - 3600.0).abs() < 1.0, "{n}");
    assert!(first(&heard[0]) > 0.0 && (first(&heard[0]) - first(&heard[1])).abs() < 0.15, "{} {}", first(&heard[0]), first(&heard[1]));
}

/// A headset that goes over to call quality in the middle has another rate from then on.
#[test]
#[ignore = "1.3"]
fn a_new_rate_keeps_the_time() {
    let mut m = Mix::new();
    let mut others = Vec::new();
    for i in 1..=1000 {
        let at = i as f64 / 100.0;
        piece(&mut m, Me, 48_000, 0.0, at);
        piece(&mut m, Others, if i <= 500 { 48_000 } else { 16_000 }, if (800..900).contains(&i) { 0.5 } else { 0.0 }, at);
        others.extend(m.take(at).1);
    }
    assert!((first(&others) - 8.0).abs() < 0.06 && (last(&others) - 9.0).abs() < 0.06, "{} {}", first(&others), last(&others));
}

#[test]
#[ignore = "1.3"]
fn a_pause_is_left_out() {
    let mut m = Mix::new();
    let mut me = Vec::new();
    for i in 1..=1000 {
        let at = i as f64 / 100.0;
        if i == 301 {
            m.pause(3.0);
        }
        if i == 701 {
            m.resume(7.0);
        }
        // What is said during the pause must not be there.
        piece(&mut m, Me, 16_000, if (350..650).contains(&i) { 0.9 } else if i >= 801 { 0.5 } else { 0.0 }, at);
        me.extend(m.take(at).0);
        if i == 500 {
            assert!((m.secs(at) - 3.0).abs() < 0.01 && m.levels(at) == [0.0, 0.0]);
        }
    }
    assert!((m.secs(10.0) - 6.0).abs() < 0.01);
    assert!(me.iter().all(|s| *s < 0.8) && (first(&me) - 4.0).abs() < 0.05, "{}", first(&me));
}

#[test]
#[ignore = "1.3"]
fn tells_when_the_others_are_not_heard() {
    let mut m = Mix::new();
    for i in 1..=2000 {
        let at = i as f64 / 10.0;
        m.add(Me, &[0.3; 1600], 16_000, at);
        // A stream that is there but silent, which a Mac without the permission gives, is silence too.
        m.add(Others, &[if (700..710).contains(&i) { 0.2 } else { 0.0 }; 1600], 16_000, at);
        m.take(at);
        match i {
            300 => assert!(!m.others_quiet(at)),
            650 => assert!(m.others_quiet(at)),
            750 => assert!(!m.others_quiet(at)),
            1400 => assert!(m.others_quiet(at)),
            705 => assert!(m.levels(at).iter().all(|l| (0.05..=1.0).contains(l)), "{:?}", m.levels(at)),
            _ => {}
        }
    }
    // Nothing more comes.
    assert_eq!(m.levels(205.0), [0.0, 0.0]);
}
