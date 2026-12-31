use crate::settings::{self, Settings};
use crate::text::{Typed, commands_in, finish};

fn with(styles: &[&str]) -> Settings {
    Settings { cloud: true, styles: styles.iter().map(|s| s.to_string()).collect(), ..settings::get() }
}

fn ours() -> Settings {
    with(&["for customers = Politely and short. Keep names.", "для клієнтів = Ввічливо й коротко.", "very simple = So that a child understands it."])
}

fn asks(t: &str, lang: &str, s: &Settings) -> Option<(String, String)> {
    match finish(t, lang, None, s) {
        Typed::Ask { said, request, .. } => Some((said, request)),
        _ => None,
    }
}

/// What is sent is how to write it, not only its name.
#[test]
#[ignore = "1.1"]
fn a_style_is_asked_for_by_its_name() {
    let s = ours();
    for t in ["The report is late. Hovirka, for customers.", "The report is late, Hovirka. For customers!", "The report is late. Hovirka, for customers, please."] {
        let (said, request) = asks(t, "en", &s).expect(t);
        assert!(said.starts_with("The report is late") && !said.contains("Hovirka"), "{said}");
        assert!(request.contains("Politely and short. Keep names."), "{request}");
    }
    let (said, request) = asks("Звіт буде завтра. Говірка, для клієнтів.", "uk", &s).unwrap();
    assert_eq!(said, "Звіт буде завтра.");
    assert!(request.contains("Ввічливо й коротко."), "{request}");
    let named = Settings { name: "Jarvis".into(), ..s };
    assert!(asks("The report is late. Jarvis, very simple.", "en", &named).unwrap().1.contains("a child"));
}

#[test]
#[ignore = "1.1"]
fn also_within_a_request() {
    let (_, request) = asks("The report is late. Hovirka, make it for customers and in Ukrainian.", "en", &ours()).unwrap();
    assert!(request.contains("in Ukrainian") && request.contains("Politely and short."), "{request}");
    // One that isn't there changes nothing.
    assert_eq!(asks("The report is late. Hovirka, make it shorter.", "en", &ours()).unwrap().1, "make it shorter");
}

/// The user's own comes before what the app would do by itself.
#[test]
#[ignore = "1.1"]
fn a_style_may_be_named_like_a_request() {
    let (_, request) = asks("The report is late. Hovirka, shorter.", "en", &with(&["shorter = In five words."])).unwrap();
    assert!(request.contains("In five words."), "{request}");
}

/// Only what was asked is sent anywhere.
#[test]
#[ignore = "1.1"]
fn talking_is_no_request() {
    for (t, lang) in [
        ("Послухай. Говірка для клієнтів безкоштовна.", "uk"),
        ("Це Говірка для клієнтів", "uk"),
        ("I like Hovirka for customers", "en"),
        ("Thanks. Hovirka, for customers. And now something else: the meeting is tomorrow.", "en"),
        ("This text is for customers.", "en"),
        ("Hovirka, for customers.", "en"),
    ] {
        assert_eq!(asks(t, lang, &ours()), None, "{t}");
    }
    let off = Settings { cloud: false, ..ours() };
    assert_eq!(asks("The report is late. Hovirka, for customers.", "en", &off), None);
}

/// As while it's being typed in the settings.
#[test]
#[ignore = "1.1"]
fn an_unfinished_style_does_nothing() {
    let s = with(&["= Politely.", "for customers", "for customers =", " = ", "!!! = Loudly."]);
    for t in ["The report is late. Hovirka, for customers.", "The report is late. Hovirka, politely.", "The report is late. Hovirka!!!", "The report is late. Hovirka."] {
        let r = asks(t, "en", &s);
        assert!(r.as_ref().is_none_or(|(_, r)| !r.contains("Loudly") && !r.is_empty()), "{t} {r:?}");
        assert!(t.contains("politely") || r.is_none(), "{t} {r:?}");
    }
}

/// Blue on screen, like every request.
#[test]
#[ignore = "1.1"]
fn a_style_is_blue() {
    let marked = |t: &str, lang: &str| commands_in(t, lang, &ours()).into_iter().map(|r| t[r].to_string()).collect::<Vec<_>>();
    assert!(marked("Звіт завтра. Говірка, для", "uk").is_empty());
    assert_eq!(marked("Звіт завтра. Говірка, для клієнтів", "uk"), ["Говірка, для клієнтів"]);
    assert_eq!(marked("It's late. Hovirka, very simple", "en"), ["Hovirka, very simple"]);
}
