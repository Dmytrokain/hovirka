use std::time::{Duration, Instant};

use crate::keys::{ALT, Action, Bind, CTRL, Choice, Hotkey, KEYS, Keys, META, Pressed, Recorder, SHIFT, judge};

/// The left and the right key of one kind of modifier.
fn side(kind: u8, right: bool) -> u32 {
    KEYS.iter().filter(|k| k.modifier == kind).nth(right as usize).unwrap().code
}

fn code(name: &str) -> u32 {
    KEYS.iter().find(|k| k.name == name).unwrap().code
}

fn both(with: u8, name: &str) -> Hotkey {
    Hotkey { with, code: Some(code(name)) }
}

fn keys(binds: &[(Hotkey, &str)]) -> Keys {
    Keys::new(binds.iter().map(|(key, lang)| Bind { key: *key, lang: lang.to_string() }).collect())
}

fn start(lang: &str) -> Action {
    Action::Start(lang.into())
}

/// Ctrl + Alt + Space, with either Ctrl and either Alt.
#[test]
fn a_combination_is_held() {
    for right in [false, true] {
        let mut k = keys(&[(both(CTRL | ALT, "Space"), "uk")]);
        let (ctrl, alt, space) = (side(CTRL, right), side(ALT, !right), code("Space"));
        // The modifiers still reach other programs, and Space alone is for typing.
        assert_eq!(k.event(space, true), (Action::None, false));
        assert_eq!(k.event(space, false), (Action::None, false));
        assert_eq!(k.event(alt, true), (Action::None, false));
        assert_eq!(k.event(ctrl, true), (Action::None, false));
        assert_eq!(k.event(space, true), (start("uk"), true));
        assert_eq!(k.event(space, true), (Action::None, true));
        assert_eq!(k.event(space, false), (Action::Stop, true));
        // Again, without letting go of the modifiers.
        assert_eq!(k.event(space, true), (start("uk"), true));
        // Any of them ends it. The rest does nothing more, and the hidden key stays hidden until it's up.
        assert_eq!(k.event(alt, false), (Action::Stop, false));
        assert_eq!(k.event(space, true), (Action::None, true));
        assert_eq!(k.event(space, false), (Action::None, true));
        assert_eq!(k.event(ctrl, false), (Action::None, false));
    }
}

#[test]
fn only_exactly_that_combination() {
    let mut k = keys(&[(both(CTRL | ALT, "Space"), "uk")]);
    let (ctrl, alt, shift, space) = (side(CTRL, false), side(ALT, false), side(SHIFT, false), code("Space"));
    for held in [vec![ctrl], vec![alt], vec![ctrl, alt, shift], vec![shift]] {
        held.iter().for_each(|c| _ = k.event(*c, true));
        assert_eq!(k.event(space, true), (Action::None, false), "{held:?}");
        k.event(space, false);
        held.iter().for_each(|c| _ = k.event(*c, false));
    }
}

/// Such as Ctrl + Win.
#[test]
fn modifiers_alone_make_a_combination() {
    let mut k = keys(&[(Hotkey { with: CTRL | META, code: None }, "en")]);
    let (ctrl, win) = (side(CTRL, false), side(META, false));
    assert_eq!(k.event(ctrl, true), (Action::None, false));
    assert_eq!(k.event(win, true), (start("en"), false));
    assert_eq!(k.event(ctrl, false), (Action::Stop, false));
    assert_eq!(k.event(win, false), (Action::None, false));
    // It was a shortcut.
    k.event(win, true);
    assert_eq!(k.event(ctrl, true).0, start("en"));
    assert_eq!(k.event(code("Left"), true), (Action::Cancel, false));
    assert_eq!(k.event(win, false).0, Action::None);
    assert_eq!(k.event(ctrl, false).0, Action::None);
}

/// Right Ctrl begins Ctrl + Alt + Space too.
#[test]
fn one_hotkey_may_grow_into_another() {
    let mut k = keys(&[(Hotkey::alone(side(CTRL, true)), "en"), (both(CTRL | ALT, "Space"), "uk")]);
    let (ctrl, alt, space) = (side(CTRL, true), side(ALT, false), code("Space"));
    assert_eq!(k.event(ctrl, true).0, start("en"));
    assert_eq!(k.event(alt, true).0, Action::Cancel);
    assert_eq!(k.event(space, true), (start("uk"), true));
    assert_eq!(k.event(space, false), (Action::Stop, true));
    k.event(alt, false);
    k.event(ctrl, false);
    // And alone it works as before.
    assert_eq!(k.event(ctrl, true).0, start("en"));
    assert_eq!(k.event(ctrl, false).0, Action::Stop);
}

/// Only the key, or all of it.
#[test]
fn two_taps_work_with_a_combination() {
    let (ctrl, alt, space) = (side(CTRL, false), side(ALT, false), code("Space"));
    let whole = [(ctrl, true), (alt, true), (space, true), (space, false), (alt, false), (ctrl, false)];
    let last = [(ctrl, true), (alt, true), (space, true), (space, false), (space, true), (space, false), (alt, false), (ctrl, false)];
    for events in [[&whole[..], &whole[..]].concat(), last.to_vec()] {
        let (mut k, t) = (keys(&[(both(CTRL | ALT, "Space"), "uk")]), Instant::now());
        k.hands_free = true;
        for (i, (code, down)) in events.iter().enumerate() {
            k.event_at(*code, *down, t + Duration::from_millis(30 * i as u64));
        }
        assert!(k.locked(), "{} events", events.len());
        assert!(k.held().is_none());
        let later: Vec<Action> = whole.iter().map(|(c, d)| k.event_at(*c, *d, t + Duration::from_secs(9)).0).collect();
        assert_eq!(later.iter().filter(|a| **a != Action::None).collect::<Vec<_>>(), [&Action::Stop]);
        assert!(!k.locked());
    }
}

#[test]
fn undo_by_a_combination() {
    let mut k = keys(&[]);
    k.undo_key = Some(both(CTRL | ALT, "Delete"));
    let (ctrl, alt, back) = (side(CTRL, false), side(ALT, false), code("Delete"));
    assert_eq!(k.event(back, true), (Action::None, false));
    k.event(back, false);
    k.event(ctrl, true);
    k.event(alt, true);
    assert_eq!(k.event(back, true), (Action::Undo, true));
    assert_eq!(k.event(back, true), (Action::None, true));
    assert_eq!(k.event(back, false), (Action::None, true));
    assert_eq!(k.event(back, true), (Action::Undo, true));
}

/// Shows what is held, and is done when the first key is let go.
#[test]
fn records_what_is_pressed() {
    let mut r = Recorder::default();
    let (ctrl, alt, space) = (side(CTRL, false), side(ALT, false), code("Space"));
    // Let go of something held since before, such as the Enter that opened it.
    assert_eq!(r.event(code("Tab"), false), Pressed::Nothing);
    let one = Hotkey::alone(ctrl).name();
    assert_eq!(r.event(ctrl, true), Pressed::Holding(one));
    r.event(alt, true);
    assert_eq!(r.event(space, true), Pressed::Holding(both(CTRL | ALT, "Space").name()));
    assert_eq!(r.event(space, true), Pressed::Nothing);
    let Pressed::Done(held) = r.event(alt, false) else { panic!() };
    assert_eq!(judge(&held), Ok(Choice { hotkey: both(CTRL | ALT, "Space"), note: None }));
    // The others are let go later, and the next try begins from nothing.
    assert_eq!(r.event(ctrl, false), Pressed::Nothing);
    assert_eq!(r.event(space, false), Pressed::Nothing);
    r.event(code("F9"), true);
    assert_eq!(r.event(code("F9"), false), Pressed::Done(vec![code("F9")]));
    // Esc isn't among the keys that can be chosen.
    let esc = if cfg!(windows) { 0x1B } else if cfg!(target_os = "macos") { 53 } else { 9 };
    assert_eq!(r.event(esc, true), Pressed::Escaped);
}

#[test]
fn says_which_keys_cannot_be_used() {
    let (ctrl, shift) = (side(CTRL, false), side(SHIFT, false));
    let letter = judge(&[code("D")]).unwrap_err();
    assert!(letter.contains('D') && letter.len() > 10, "{letter}");
    // Shift only makes it another letter.
    for bad in [vec![], vec![shift], vec![code("Space")], vec![shift, code("D")], vec![ctrl, code("D"), code("E")], vec![0xFFFF], vec![ctrl, 0xFFFF]] {
        assert!(judge(&bad).is_err_and(|e| !e.is_empty()), "{bad:?}");
    }
    // Everyone copies with it.
    let copy = if cfg!(target_os = "macos") { side(META, false) } else { ctrl };
    assert!(judge(&[copy, code("C")]).is_err());
}

#[test]
fn says_what_to_know_about_a_key() {
    // Held for shortcuts all day long.
    assert!(judge(&[side(CTRL, false)]).unwrap().note.is_some());
    for good in [side(CTRL, true), side(ALT, true), code("F9")] {
        assert_eq!(judge(&[good]), Ok(Choice { hotkey: Hotkey::alone(good), note: None }));
    }
    let two = judge(&[side(CTRL, false), side(META, false)]).unwrap();
    assert_eq!(two.hotkey, Hotkey { with: CTRL | META, code: None });
    // A letter with AltGr on many keyboards.
    if cfg!(windows) {
        assert!(judge(&[side(CTRL, false), side(ALT, false), code("E")]).unwrap().note.is_some());
    }
}

#[ignore = "1.2"]
#[test]
fn keys_are_named_in_ukrainian() {
    use crate::tr::{self, Ui};
    for k in KEYS {
        let key = Hotkey { with: 0, code: Some(k.code) };
        tr::set(Ui::English);
        assert_eq!(key.shown(), k.name);
        tr::set(Ui::Ukrainian);
        let shown = key.shown();
        // Written so on the keys themselves.
        if k.name.starts_with("Page ") {
            assert_eq!(shown, k.name);
            continue;
        }
        for english in ["Left", "Right", "Numpad", "Space", "Up", "Down", "key"] {
            assert!(!shown.split(' ').any(|w| w == english), "{shown}");
        }
        assert!(!shown.is_empty());
    }
    let right = if cfg!(target_os = "macos") { ("Right Option", "Правий Option") } else { ("Right Alt", "Правий Alt") };
    assert_eq!(Hotkey::named(right.0).unwrap().shown(), right.1);
    let space = Hotkey { with: CTRL | SHIFT, ..Hotkey::named("Space").unwrap() };
    assert_eq!(space.shown(), space.name().replace("Space", "Пробіл"));
}

/// The settings file is read by other versions, and in another language later.
#[ignore = "1.2"]
#[test]
fn the_file_keeps_the_english_names() {
    use crate::tr::{self, Ui};
    tr::set(Ui::Ukrainian);
    for k in KEYS {
        let key = Hotkey { with: 0, code: Some(k.code) };
        assert_eq!(key.name(), k.name);
        assert_eq!(Hotkey::named(&key.name()), Some(key));
    }
}
