use crate::meter::{Heard, Judge};

fn after(judge: &mut Judge, seconds: f32, level: impl Fn(usize) -> f32) -> Heard {
    (0..(seconds * 20.0) as usize).map(|i| judge.push(level(i), 0.05)).last().unwrap()
}

#[ignore = "1.2"]
#[test]
fn a_voice_is_heard_well() {
    let mut j = Judge::default();
    assert_eq!(j.push(0.0, 0.05), Heard::Waiting);
    // Speech rises and falls.
    assert_eq!(after(&mut j, 1.5, |i| if i % 4 == 0 { 0.1 } else { 0.6 }), Heard::Well);
    // A pause for breath changes nothing.
    assert_eq!(after(&mut j, 2.0, |_| 0.02), Heard::Well);
}

#[ignore = "1.2"]
#[test]
fn silence_is_told_after_a_while() {
    let mut j = Judge::default();
    assert_eq!(after(&mut j, 1.5, |_| 0.03), Heard::Waiting);
    // One knock on the table is no voice.
    assert_eq!(after(&mut j, 5.0, |i| if i == 3 { 0.9 } else { 0.03 }), Heard::Nothing);
    // And then the user switches the microphone on.
    assert_eq!(after(&mut j, 1.5, |_| 0.5), Heard::Well);
}
