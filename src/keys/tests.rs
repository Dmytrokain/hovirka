use super::*;

const RIGHT_CTRL: &str = if cfg!(target_os = "macos") { "Right Control" } else { "Right Ctrl" };

const OTHER: u32 = 0xFFFF;

fn keys(names: &[(&str, &str)]) -> Keys {
    let bind = |(key, lang): &(&str, &str)| Bind { key: Hotkey::named(key).unwrap(), lang: lang.to_string() };
    Keys::new(names.iter().map(bind).collect())
}

fn code(name: &str) -> u32 {
    Hotkey::named(name).unwrap().code.unwrap()
}

/// The two modifiers every system has first.
fn two() -> (Keys, u32, u32) {
    (keys(&[(FIRST[0], "en"), (FIRST[1], "uk")]), code(FIRST[0]), code(FIRST[1]))
}

fn start(lang: &str) -> Action {
    Action::Start(lang.into())
}

#[test]
fn every_key_can_be_named() {
    for (i, k) in KEYS.iter().enumerate() {
        assert!(KEYS[..i].iter().all(|o| o.code != k.code && o.name != k.name), "{}", k.name);
        assert_eq!(Hotkey::named(k.name), Some(Hotkey::alone(k.code)));
        if k.modifier == 0 {
            let h = Hotkey { with: CTRL | ALT, code: Some(k.code) };
            assert_eq!(Hotkey::named(&h.name()), Some(h));
        }
    }
    assert!(FIRST.iter().all(|n| Hotkey::named(n).is_some()));
    let two = Hotkey { with: CTRL | META, code: None };
    assert_eq!(Hotkey::named(&two.name()), Some(two));
    for bad in ["", "Nope", " + ", KINDS[0].1, &format!("{0} + {0}", KINDS[0].1), &format!("{} + {}", KINDS[0].1, KEYS[0].name)] {
        assert_eq!(Hotkey::named(bad), None, "{bad}");
    }
}

#[test]
fn hold_and_release() {
    let (mut k, a, b) = two();
    for (code, lang) in [(a, "en"), (b, "uk")] {
        assert_eq!(k.event(code, true), (start(lang), false));
        assert_eq!(k.event(code, true), (Action::None, true));
        assert_eq!(k.event(code, false), (Action::Stop, false));
        assert!(k.held().is_none());
    }
}

#[test]
fn shortcut_cancels_and_does_not_restart_on_repeat() {
    let (mut k, _, b) = two();
    k.event(b, true);
    assert_eq!(k.event(OTHER, true), (Action::Cancel, false));
    assert_eq!(k.event(OTHER, false), (Action::None, false));
    assert_eq!(k.event(b, true), (Action::None, true));
    assert_eq!(k.event(b, false), (Action::None, false));
    assert_eq!(k.event(b, true).0, start("uk"));
}

#[test]
fn releasing_an_earlier_key_does_not_cancel() {
    let (mut k, a, _) = two();
    k.event(a, true);
    assert_eq!(k.event(OTHER, false).0, Action::None);
    assert_eq!(k.event(a, false).0, Action::Stop);
}

#[test]
fn a_modifier_undoes_only_when_let_go_alone() {
    let (mut k, a, b) = two();
    k.binds.truncate(1);
    k.undo_key = Hotkey::first(1);
    assert_eq!(k.event(b, true), (Action::None, false));
    assert!(k.undo_modifier_down()); // Alt has to be masked now, not once it's let go
    assert_eq!(k.event(b, false), (Action::Undo, false));
    assert!(!k.undo_modifier_down());
    k.event(b, true);
    k.event(OTHER, true);
    assert_eq!(k.event(b, false), (Action::None, false));
    // While dictating it cancels, like any key.
    k.event(a, true);
    assert_eq!(k.event(b, true), (Action::Cancel, false));
    assert_eq!(k.event(b, false), (Action::None, false));
}

#[test]
fn a_click_or_another_key_between_taps_prevents_the_lock() {
    let (mut k, a, b) = two();
    k.hands_free = true;
    let t = Instant::now();
    let mut ms = 0;
    let mut tap = |k: &mut Keys, code| {
        ms += 100;
        k.event_at(code, true, t + Duration::from_millis(ms - 50));
        k.event_at(code, false, t + Duration::from_millis(ms));
    };
    tap(&mut k, a);
    k.clicked();
    tap(&mut k, a);
    tap(&mut k, b); // another hotkey
    tap(&mut k, a);
    tap(&mut k, OTHER);
    tap(&mut k, a);
    assert!(!k.locked());
    tap(&mut k, a);
    assert!(k.locked());
    assert!(k.unlock() && !k.locked());
}

#[test]
fn a_release_that_was_not_seen_is_made_up_for() {
    let (ctrl, alt) = (code(FIRST[0]), code(FIRST[1]));
    let mut k = keys(&[("F9", "de")]);
    k.binds[0].key.with = CTRL;
    k.event(ctrl, true);
    // The system says it's up, so F9 alone is F9 again.
    assert_eq!(k.missed(|_| Some(true)), Vec::<u32>::new());
    assert_eq!(k.missed(|_| Some(false)), [ctrl]);
    k.event(ctrl, false);
    assert_eq!(k.event(code("F9"), true), (Action::None, false));
    // And it's no undo.
    k.undo_key = Some(Hotkey::alone(alt));
    k.event(alt, true);
    k.missed(|_| Some(false));
    assert_eq!(k.event(alt, false), (Action::None, false));
}

#[test]
fn a_locked_combination_keeps_its_key_hidden() {
    let (ctrl, f9) = (code(RIGHT_CTRL), code("F9"));
    let mut k = keys(&[("F9", "de")]);
    k.binds[0].key.with = CTRL;
    k.hands_free = true;
    let t = Instant::now();
    let at = |ms| t + Duration::from_millis(ms);
    k.event_at(ctrl, true, at(0));
    k.event_at(f9, true, at(10));
    k.event_at(f9, false, at(20));
    k.event_at(f9, true, at(30));
    // Locked by letting go of the modifier, with the key still down and repeating.
    assert_eq!(k.event_at(ctrl, false, at(40)), (Action::None, false));
    assert!(k.locked());
    assert_eq!(k.event_at(f9, true, at(50)), (Action::None, true));
    assert_eq!(k.event_at(f9, false, at(60)), (Action::None, true));
    // Its modifiers don't cancel; without them it's another key.
    assert_eq!(k.event_at(ctrl, true, at(900)), (Action::None, false));
    k.event_at(ctrl, false, at(910));
    assert_eq!(k.event_at(f9, true, at(920)), (Action::Cancel, false));
}

#[test]
fn an_undo_combination_may_grow_out_of_a_dictation_key() {
    let (ctrl, f9) = (code(RIGHT_CTRL), code("F9"));
    let mut k = keys(&[(RIGHT_CTRL, "en")]);
    k.undo_key = Some(Hotkey { with: CTRL, code: Some(f9) });
    assert_eq!(k.event(ctrl, true).0, start("en"));
    assert_eq!(k.event(f9, true), (Action::Undo, true));
    assert_eq!(k.event(ctrl, false), (Action::None, false));
    assert_eq!(k.event(f9, false), (Action::None, true));
    assert!(k.held().is_none());
}

#[test]
fn other_hotkeys_are_hidden_completely() {
    let mut k = keys(&[("F9", "de")]);
    let f9 = code("F9");
    assert_eq!(k.event(f9, true), (start("de"), true));
    assert_eq!(k.event(f9, true), (Action::None, true));
    assert_eq!(k.event(f9, false), (Action::Stop, true));
    assert_eq!(k.event(code(FIRST[0]), true), (Action::None, false));
}
