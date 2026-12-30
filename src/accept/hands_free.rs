use std::time::{Duration, Instant};

use crate::keys::{Action, Bind, HOTKEYS, Keys};

const OTHER: u32 = 0xFFFF;

/// Presses (true) and releases of the first hotkey, at these milliseconds.
fn play(k: &mut Keys, t0: Instant, events: &[(bool, u64)]) -> Vec<Action> {
    events.iter().map(|&(down, ms)| k.event_at(HOTKEYS[0].code, down, t0 + Duration::from_millis(ms)).0).collect()
}

fn keys(on: bool) -> Keys {
    let mut k = Keys::new(vec![Bind { key: 0, lang: "uk".into() }]);
    k.hands_free = on;
    k
}

fn start() -> Action {
    Action::Start("uk".into())
}

/// Two quick taps start it, and the next press ends it.
#[test]
#[ignore = "1.1"]
fn two_taps_start_and_one_ends() {
    let (mut k, t) = (keys(true), Instant::now());
    assert_eq!(play(&mut k, t, &[(true, 0), (false, 100), (true, 250), (false, 350)]), [start(), Action::Stop, start(), Action::None]);
    assert!(k.locked());
    // The key isn't down, so nobody should wait for its release.
    assert!(k.held().is_none());
    assert_eq!(play(&mut k, t, &[(true, 9000), (false, 9100)]), [Action::Stop, Action::None]);
    assert!(!k.locked());
    // That press was not the first tap of the next pair.
    assert_eq!(play(&mut k, t, &[(true, 9200), (false, 9300)]), [start(), Action::Stop]);
}

#[test]
#[ignore = "1.1"]
fn holding_still_works() {
    let (mut k, t) = (keys(true), Instant::now());
    assert_eq!(play(&mut k, t, &[(true, 0), (false, 2000)]), [start(), Action::Stop]);
    // A tap, and then a long hold.
    assert_eq!(play(&mut k, t, &[(true, 3000), (false, 3100), (true, 3200), (false, 5000)]), [start(), Action::Stop, start(), Action::Stop]);
    // Two taps far apart.
    assert_eq!(play(&mut k, t, &[(true, 7000), (false, 7100), (true, 8000), (false, 8100)]), [start(), Action::Stop, start(), Action::Stop]);
}

#[test]
#[ignore = "1.1"]
fn another_key_cancels() {
    let (mut k, t) = (keys(true), Instant::now());
    play(&mut k, t, &[(true, 0), (false, 100), (true, 200), (false, 300)]);
    assert!(k.locked());
    assert_eq!(k.event_at(OTHER, true, t + Duration::from_millis(900)), (Action::Cancel, false));
    assert!(!k.locked());
    assert_eq!(play(&mut k, t, &[(true, 2000), (false, 4000)]), [start(), Action::Stop]);
}

#[test]
#[ignore = "1.1"]
fn only_when_switched_on() {
    let (mut k, t) = (keys(false), Instant::now());
    assert_eq!(play(&mut k, t, &[(true, 0), (false, 100), (true, 200), (false, 300)]), [start(), Action::Stop, start(), Action::Stop]);
    assert!(!k.locked());
    // And it does lock when on, so this test says something.
    k.hands_free = true;
    play(&mut k, t, &[(true, 1000), (false, 1100), (true, 1200), (false, 1300)]);
    assert!(k.locked());
}

/// The key to take back the last text.
#[test]
#[ignore = "1.1"]
fn undo_key() {
    let (mut k, t) = (keys(false), Instant::now());
    let f9 = HOTKEYS.iter().position(|h| h.name == "F9").unwrap();
    k.undo_key = Some(f9);
    assert_eq!(k.event_at(HOTKEYS[f9].code, true, t), (Action::Undo, true));
    assert_eq!(k.event_at(HOTKEYS[f9].code, true, t).0, Action::None); // auto-repeat must not delete more
    assert_eq!(k.event_at(HOTKEYS[f9].code, false, t), (Action::None, true));
    assert_eq!(k.event_at(HOTKEYS[f9].code, true, t).0, Action::Undo);
}
