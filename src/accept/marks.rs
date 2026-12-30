use crate::label::within;
use crate::settings::{self, Settings};
use crate::text::commands_in;

fn on() -> Settings {
    Settings { cloud: true, commands: true, ..settings::get() }
}

fn marked<'a>(t: &'a str, lang: &str, s: &Settings) -> Vec<&'a str> {
    commands_in(t, lang, s).into_iter().map(|r| &t[r]).collect()
}

#[test]
#[ignore = "1.1"]
fn marks_a_request_once_it_is_one() {
    let s = on();
    assert!(marked("Звіт завтра. Говірка", "uk", &s).is_empty());
    assert_eq!(marked("Звіт завтра. Говірка, зроби", "uk", &s), ["Говірка, зроби"]);
    assert_eq!(marked("Звіт завтра. Говірка, зроби дружнім", "uk", &s), ["Говірка, зроби дружнім"]);
    let named = Settings { name: "Jarvis".into(), heard: vec!["en=Jarvis".into()], ..on() };
    assert_eq!(marked("It's late. Jarvis, make it", "en", &named), ["Jarvis, make it"]);
}

/// Blue promises that it won't be typed.
#[test]
#[ignore = "1.1"]
fn marks_nothing_that_will_be_typed() {
    for t in ["Мені подобається. Говірка – гарна програма.", "Послухай. Говірка зробила мені текст.", "Говірка, зроби дружнім.", "Куплю новий рядок меблів", ""] {
        assert!(marked(t, "uk", &on()).is_empty(), "{t}");
    }
    let off = Settings { cloud: false, commands: false, ..on() };
    for t in ["Звіт завтра. Говірка, зроби дружнім", "Молоко, новий рядок, хліб", "Скасуй"] {
        assert!(marked(t, "uk", &off).is_empty(), "{t}");
    }
}

#[test]
#[ignore = "1.1"]
fn marks_spoken_commands() {
    assert_eq!(marked("Молоко, новий рядок, хліб", "uk", &on()), ["новий рядок"]);
    assert_eq!(marked("Undo that.", "en", &on()), ["Undo that."]);
    assert_eq!(marked("Молоко, новий рядок, хліб. Говірка, зроби коротше", "uk", &on()), ["новий рядок", "Говірка, зроби коротше"]);
}

/// The label cuts the text into lines, and a request may go on in the next one.
#[test]
#[ignore = "1.1"]
fn a_mark_goes_on_in_the_next_line() {
    let marks = [2..5, 8..20];
    assert_eq!(within(&marks, 0..10), [2..5, 8..10]);
    assert_eq!(within(&marks, 10..30), [0..10]);
    assert_eq!(within(&marks, 5..8), []);
}
