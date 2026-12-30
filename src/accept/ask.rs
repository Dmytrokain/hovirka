use crate::settings::{self, Settings};
use crate::text::ask::{names, split};
use crate::text::{Typed, finish};

#[test]
#[ignore = "1.1"]
fn finds_the_request_at_the_end() {
    assert_eq!(split("Звіт буде завтра. Говірка, зроби дружнім.", "uk"), Some(("Звіт буде завтра.", "зроби дружнім")));
    assert_eq!(split("Звіт буде завтра? Говірко, будь ласка, перепиши офіційно", "uk"), Some(("Звіт буде завтра?", "будь ласка, перепиши офіційно")));
    assert_eq!(split("The report is late. Hovirka, make it friendlier.", "en"), Some(("The report is late.", "make it friendlier")));
}

/// The recognizer decides on the marks, not the user.
#[test]
#[ignore = "1.1"]
fn whatever_the_marks() {
    for t in ["Звіт завтра, Говірка, зроби дружнім.", "Звіт завтра говірка зроби дружнім", "Звіт завтра. Говірка. Зроби дружнім!"] {
        let (said, request) = split(t, "uk").expect(t);
        assert_eq!((said.trim_end_matches('.'), request.to_lowercase().as_str()), ("Звіт завтра", "зроби дружнім"), "{t}");
    }
}

#[test]
#[ignore = "1.1"]
fn a_style_alone_is_enough() {
    for (t, lang) in [("Звіт завтра. Говірка, коротше.", "uk"), ("Звіт завтра. Говірка, дружньо й англійською.", "uk"), ("Звіт завтра. Говірка, у стилі пірата.", "uk"), ("It's late. Hovirka, shorter.", "en")] {
        assert!(split(t, lang).is_some(), "{t}");
    }
}

/// These would be sent to the cloud by mistake.
#[test]
#[ignore = "1.1"]
fn talking_about_the_app_asks_nothing() {
    for t in [
        "Мені подобається. Говірка – гарна програма.",
        "Мені подобається. Говірка, до речі, оновилася.",
        "Послухай. Говірка зробила мені текст.",
        "Це Говірка, яку я встановив.",
        "Дякую. Говірка, зроби дружнім. А тепер про інше: завтра зустріч.",
        "Зроби цей текст дружнім.",
        "Говірка",
        "",
    ] {
        assert_eq!(split(t, "uk"), None, "{t}");
    }
}

#[test]
#[ignore = "1.1"]
fn nothing_to_rewrite() {
    assert_eq!(split("Говірка, зроби дружнім.", "uk"), None);
    assert_eq!(split(" … Hovirka, make it shorter.", "en"), None);
}

#[test]
#[ignore = "1.1"]
fn knows_the_main_languages() {
    for (t, lang) in [
        ("Отчёт завтра. Говирка, сделай короче.", "ru"),
        ("Raport jutro. Hovirka, napisz to krócej.", "pl"),
        ("Der Bericht kommt morgen. Hovirka, mach das freundlicher.", "de"),
        ("El informe llega mañana. Hovirka, hazlo más corto.", "es"),
        ("Le rapport arrive demain. Hovirka, rends-le plus amical.", "fr"),
        ("It's late. Hovirka, make it shorter.", "en-GB"),
    ] {
        assert!(split(t, lang).is_some(), "{t}");
        assert!(!names(lang).is_empty(), "{lang}");
    }
}

#[test]
#[ignore = "1.1"]
fn only_when_switched_on() {
    let t = "Звіт завтра. Говірка, зроби дружнім.";
    let off = Settings { cloud: false, ..settings::get() };
    assert_eq!(finish(t, "uk", None, &off), Typed::Text(t.into()));
    let on = Settings { cloud: true, ..off };
    assert_eq!(finish(t, "uk", None, &on), Typed::Ask { said: "Звіт завтра.".into(), request: "зроби дружнім".into(), original: "Звіт завтра.".into() });
}

/// A snippet may hold an address or a phone number that wasn't said aloud.
#[test]
#[ignore = "1.1"]
fn snippets_are_not_sent() {
    let s = Settings { cloud: true, snippets: vec!["моя адреса = Хрещатик 1".into()], ..settings::get() };
    let Typed::Ask { said, original, .. } = finish("Чекаю тут: моя адреса. Говірка, зроби дружнім.", "uk", None, &s) else { panic!() };
    assert_eq!((said.as_str(), original.as_str()), ("Чекаю тут: моя адреса.", "Чекаю тут: Хрещатик 1."));
}
