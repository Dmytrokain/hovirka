use crate::settings::{self, Settings};
use crate::text::ask::own_names;
use crate::text::{Typed, finish};

fn named(name: &str, heard: &[&str]) -> Settings {
    Settings { cloud: true, name: name.into(), heard: heard.iter().map(|h| h.to_string()).collect(), ..settings::get() }
}

fn asks(t: &str, lang: &str, s: &Settings) -> Option<(String, String)> {
    match finish(t, lang, None, s) {
        Typed::Ask { said, request, .. } => Some((said, request)),
        _ => None,
    }
}

#[test]
#[ignore = "1.1"]
fn answers_to_the_users_name() {
    let s = named("Jarvis", &["uk=Джарвіс"]);
    let said = |a: &str, b: &str| Some((a.to_string(), b.to_string()));
    assert_eq!(asks("Звіт завтра. Джарвіс, зроби дружнім.", "uk", &s), said("Звіт завтра.", "зроби дружнім"));
    assert_eq!(asks("The report is late. Jarvis, make it friendlier.", "en-GB", &s), said("The report is late.", "make it friendlier"));
    // The app's own name works too.
    assert!(asks("Звіт завтра. Говірка, зроби дружнім.", "uk", &s).is_some());
}

#[test]
#[ignore = "1.1"]
fn a_name_may_have_two_words() {
    let s = named("Hey Max", &["en=Hey Max", "uk=Гей Макс"]);
    assert!(asks("It's late. Hey Max, make it shorter.", "en", &s).is_some());
    assert!(asks("Звіт завтра. Гей, Макс, зроби коротше.", "uk", &s).is_some());
    assert!(asks("It's late. Hey, make it shorter.", "en", &s).is_none());
}

/// The name of a real person may be the app's name too.
#[test]
#[ignore = "1.1"]
fn talking_about_someone_asks_nothing() {
    let s = named("Макс", &["uk=Макс"]);
    for t in ["Послухай. Макс зробив мені каву.", "Послухай. Макс, до речі, приїхав.", "Це Макс.", "Макс, зроби коротше."] {
        assert_eq!(asks(t, "uk", &s), None, "{t}");
    }
}

/// Otherwise "a", or nothing at all, would be a name.
#[test]
#[ignore = "1.1"]
fn no_name_that_is_too_short() {
    for n in ["", "  ", "я", "ok", "!!!", "= ,"] {
        let s = named(n, &[&format!("uk={n}"), "en="]);
        assert!(own_names(&s, "uk").is_empty() && own_names(&s, "en").is_empty(), "{n:?}");
    }
    // What was heard belongs to a name that isn't used anymore.
    assert!(own_names(&named("", &["uk=Джарвіс"]), "uk").is_empty());
}
