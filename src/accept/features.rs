use crate::features::{Feature, State, close_tip, tip};
use crate::keys::Hotkey;
use crate::settings::Settings;
use crate::slang::{Chosen, SETS};

/// A user who has just started, with these languages.
fn new(langs: &[&str]) -> Settings {
    let binds = langs.iter().enumerate().map(|(i, l)| crate::keys::Bind { key: Hotkey::first(i).unwrap(), lang: l.to_string() }).collect();
    Settings {
        binds,
        hands_free: false,
        commands: false,
        fillers: false,
        undo_key: None,
        words: Vec::new(),
        snippets: Vec::new(),
        rules: Vec::new(),
        cloud: false,
        slang: Chosen::NONE,
        tips: Vec::new(),
        ..crate::settings::get()
    }
}

#[test]
fn each_is_explained_in_a_line() {
    for f in Feature::ALL {
        assert!(!f.name().is_empty() && f.name().chars().count() <= 22, "{f:?}");
        // Two in a row in the narrowest window, but the first has its row for itself.
        assert!((10..=if f == Feature::ALL[0] { 76 } else { 38 }).contains(&f.about().chars().count()), "{f:?}: {}", f.about());
        assert!(f.tab().is_none_or(|t| ["talks", "languages", "dictation", "words", "ai", "look", "help"].contains(&t)), "{f:?}");
        assert!(Feature::ALL.iter().all(|g| *g == f || g.id() != f.id()));
    }
}

#[test]
fn says_what_is_on() {
    let mut s = new(&["en", "uk"]);
    let state = |s: &Settings, f: Feature| f.state(s, None);
    assert_eq!((state(&s, Feature::HandsFree), state(&s, Feature::Slang), state(&s, Feature::Look)), (State::Off, State::Off, State::Always));
    s.hands_free = true;
    s.fillers = true;
    s.slang.switch(&SETS[0], true);
    s.slang.switch(&SETS[4], true);
    assert_eq!((state(&s, Feature::HandsFree), state(&s, Feature::Fillers), state(&s, Feature::Commands)), (State::On, State::On, State::Off));
    assert_eq!(state(&s, Feature::Slang), State::Sets(2));
    // A set of a language the user no longer has does nothing.
    s.binds.truncate(1);
    assert_eq!(state(&s, Feature::Slang), State::Sets(1));
}

#[test]
fn rewriting_needs_a_key() {
    let mut s = new(&["en"]);
    assert_eq!(Feature::Rewrite.state(&s, Some(false)), State::NeedsKey);
    s.cloud = true;
    assert_eq!(Feature::Rewrite.state(&s, Some(false)), State::NeedsKey);
    assert_eq!(Feature::Rewrite.state(&s, Some(true)), State::On);
    s.cloud = false;
    assert_eq!(Feature::Rewrite.state(&s, Some(true)), State::Off);
    // The user's own server may ask for none.
    s.service = crate::cloud::Service::Server;
    s.server = "http://localhost:11434/v1".into();
    s.cloud = true;
    assert_eq!(Feature::Rewrite.state(&s, Some(false)), State::On);
}

/// One at a time, never about what the user has already, and never again once closed.
#[test]
fn tips_end() {
    let mut s = new(&["en", "uk"]);
    s.hands_free = true;
    let mut told = Vec::new();
    while let Some((f, text)) = tip(&s) {
        assert_eq!(tip(&s), Some((f, text)), "the same one until it's closed");
        assert!(!told.contains(&f) && text.chars().count() <= 90, "{f:?}");
        told.push(f);
        close_tip(&mut s, f);
    }
    assert!(told.len() >= 4 && told.contains(&Feature::Slang) && !told.contains(&Feature::HandsFree), "{told:?}");
    // There is no slang for this language.
    let mut s = new(&["de"]);
    while let Some((f, _)) = tip(&s) {
        assert_ne!(f, Feature::Slang);
        close_tip(&mut s, f);
    }
}
