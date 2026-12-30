use std::time::Duration;

use crate::cloud::Service;
use crate::demo::{Demo, Look, Options, Stage, View};

fn options() -> Options {
    Options { commands: true, fillers: true, name: String::new(), service: Service::Claude, say: String::new(), types: String::new() }
}

/// What is shown from one moment to another, in steps like the window's.
fn watch(s: &mut Stage, o: &Options, from: u64, to: u64) -> Vec<View> {
    (from..to).step_by(40).map(|t| s.view(o, at(t))).collect()
}

fn at(ms: u64) -> Duration {
    Duration::from_millis(ms)
}

fn said(v: &View, look: Look) -> String {
    v.words.iter().filter(|w| w.look == look).map(|w| w.text.as_str()).collect::<Vec<_>>().join(" ")
}

/// Whoever only looks sees it all, and then it's quiet: no endless movement, nothing to draw.
#[test]
#[ignore = "1.1"]
fn plays_by_itself_and_rests() {
    let mut s = Stage::new(&[Demo::Line, Demo::Um, Demo::Undo], false, at(0));
    let all = watch(&mut s, &options(), 0, 90_000);
    for d in [Demo::Line, Demo::Um, Demo::Undo] {
        assert!(all.iter().any(|v| v.demo == d), "{d:?}");
    }
    assert!(all[0].moving && !all.last().unwrap().moving);
    let mut s = Stage::new(&[Demo::Hold], false, at(0));
    let all = watch(&mut s, &options(), 0, 60_000);
    assert!(all.iter().any(|v| v.lit && v.loud > 0.5 && said(v, Look::Unsure) != ""));
    let end = all.last().unwrap();
    assert_eq!((end.typed.as_str(), end.moving, end.lit), ("See you at the office around noon.", false, false));
}

#[test]
#[ignore = "1.1"]
fn the_user_can_hold_the_key() {
    let (mut s, o) = (Stage::new(&[Demo::Hold], false, at(0)), options());
    s.view(&o, at(100));
    s.press(at(1000));
    let held = watch(&mut s, &o, 1000, 2100);
    assert!(held.iter().all(|v| v.lit && v.typed.is_empty()));
    assert!(!held.last().unwrap().words.is_empty());
    s.release(at(2100));
    // Only what was said until then.
    let typed = watch(&mut s, &o, 2100, 4000).last().unwrap().typed.clone();
    assert!(typed.starts_with("See you") && typed.len() < "See you at the office around noon.".len(), "{typed}");
}

#[test]
#[ignore = "1.1"]
fn two_taps_and_one_press() {
    let (mut s, o) = (Stage::new(&[Demo::Free], false, at(0)), options());
    let tap = |s: &mut Stage, t: u64| {
        s.press(at(t));
        s.release(at(t + 80));
    };
    tap(&mut s, 1000);
    // One tap alone does nothing.
    assert!(watch(&mut s, &o, 1100, 4000).iter().all(|v| v.words.is_empty() && v.typed.is_empty()));
    tap(&mut s, 5000);
    tap(&mut s, 5250);
    let free = watch(&mut s, &o, 5400, 8000);
    assert!(free.iter().all(|v| !v.lit) && free.last().unwrap().words.len() > 3);
    tap(&mut s, 8000);
    assert!(!watch(&mut s, &o, 8100, 10_000).last().unwrap().typed.is_empty());
}

#[test]
#[ignore = "1.1"]
fn commands_are_blue_and_followed() {
    let mut s = Stage::new(&[Demo::Line, Demo::Undo], false, at(0));
    s.play(Demo::Line, at(0));
    let all = watch(&mut s, &options(), 0, 6000);
    assert!(all.iter().any(|v| said(v, Look::Command) == "new line"));
    assert!(all.iter().any(|v| v.typed.contains('\n') && !v.typed.contains("new line")));
    // Switched off, it's words like any others.
    let off = Options { commands: false, ..options() };
    s.play(Demo::Line, at(10_000));
    let all = watch(&mut s, &off, 10_000, 16_000);
    assert!(all.iter().all(|v| said(v, Look::Command).is_empty()));
    assert!(all.iter().any(|v| v.typed.contains("new line") && !v.typed.contains('\n')));
    s.play(Demo::Undo, at(20_000));
    let all = watch(&mut s, &options(), 20_000, 26_000);
    assert!(!all[0].typed.is_empty() && all.iter().any(|v| v.typed.is_empty()));
}

#[test]
#[ignore = "1.1"]
fn plays_with_the_users_own_words() {
    let o = Options { name: "Jarvis".into(), service: Service::Gpt, say: "мій номер".into(), types: "+380 44".into(), ..options() };
    let mut s = Stage::new(&[Demo::Friendlier, Demo::Own], false, at(0));
    s.play(Demo::Friendlier, at(0));
    let all = watch(&mut s, &o, 0, 9000);
    assert!(all.iter().any(|v| said(v, Look::Command).starts_with("Jarvis, make it")));
    assert!(all.iter().any(|v| v.words.iter().any(|w| w.text.contains("Rewriting with GPT"))));
    assert!(all.iter().all(|v| !v.typed.contains("Jarvis")));
    s.play(Demo::Own, at(10_000));
    assert!(watch(&mut s, &o, 10_000, 15_000).iter().any(|v| v.typed == "+380 44"));
    // Typed by the user, so it can be anything.
    for say in ["", "   ", "\n", "дуже довга фраза ".repeat(40).as_str()] {
        s.play(Demo::Own, at(20_000));
        watch(&mut s, &Options { say: say.into(), name: "  ".into(), ..o.clone() }, 20_000, 24_000);
    }
}

#[test]
#[ignore = "1.1"]
fn without_animations_shows_how_it_ends() {
    let mut s = Stage::new(&[Demo::Hold], true, at(0));
    let v = s.view(&options(), at(0));
    assert_eq!((v.typed.as_str(), v.moving), ("See you at the office around noon.", false));
}
