use crate::sounds::{Set, Sound, samples};

const SOUNDS: [Sound; 3] = [Sound::Start, Sound::Done, Sound::Problem];

#[ignore = "1.2"]
#[test]
fn are_short_quiet_and_end_softly() {
    for rate in [44_100, 48_000] {
        for set in &Set::ALL[1..] {
            for sound in SOUNDS {
                let s = samples(*set, sound, rate);
                let long = s.len() as f32 / rate as f32;
                assert!((0.05..=0.5).contains(&long), "{set:?} {sound:?}: {long} s");
                let peak = s.iter().fold(0f32, |m, v| m.max(v.abs()));
                assert!((0.05..=0.3).contains(&peak), "{set:?} {sound:?}: {peak}");
                // A sudden edge would be heard as a click.
                assert!(s[0].abs() < 0.02 && s[s.len() - 1].abs() < 0.02, "{set:?} {sound:?}");
            }
        }
    }
}

#[ignore = "1.2"]
#[test]
fn can_be_told_apart() {
    let all: Vec<_> = Set::ALL[1..].iter().flat_map(|set| SOUNDS.map(|s| samples(*set, s, 48_000))).collect();
    for (i, a) in all.iter().enumerate() {
        assert!(all[i + 1..].iter().all(|b| a != b), "{i}");
    }
    // The drop rises as dictation begins, and falls as it ends: the waves become shorter, or longer.
    let crossings = |s: &[f32]| s.windows(2).filter(|w| (w[0] < 0.0) != (w[1] < 0.0)).count();
    let halves = |sound| {
        let s = samples(Set::Drops, sound, 48_000);
        let used = s.iter().rposition(|v| v.abs() > 1e-4).unwrap();
        (crossings(&s[..used / 2]), crossings(&s[used / 2..used]))
    };
    let (start, done) = (halves(Sound::Start), halves(Sound::Done));
    assert!(start.0 < start.1 && done.0 > done.1, "{start:?} {done:?}");
}

#[ignore = "1.2"]
#[test]
fn off_is_silent() {
    assert!(SOUNDS.iter().all(|s| samples(Set::Off, *s, 48_000).is_empty()));
}
