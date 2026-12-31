use crate::presence::{Counts, Now, greeting, words};
use crate::tr::{self, Ui};

fn at(month: u32, day: u32, hour: u32) -> Now {
    Now { month, day, hour, days: 1000 }
}

#[ignore = "1.2"]
#[test]
fn greets_by_the_time() {
    tr::set(Ui::Ukrainian);
    let say = |now: Now, last| tr::tr(greeting(&now, last));
    assert_eq!(say(at(5, 12, 14), Some(1000)), "Говірка з вами");
    assert_eq!(say(at(5, 12, 14), None), "Говірка з вами");
    assert_eq!(say(at(5, 12, 23), Some(999)), "Говірка з вами");
    // Only the first time in a morning.
    assert_eq!(say(at(5, 12, 8), Some(999)), "Доброго ранку");
    assert_eq!(say(at(5, 12, 8), Some(1000)), "Говірка з вами");
    // After a week or more.
    assert_eq!(say(at(5, 12, 8), Some(993)), "Знову разом");
    assert_eq!(say(at(5, 12, 20), Some(900)), "Знову разом");
    for day in [1, 2, 3] {
        assert_eq!(say(at(1, day, 9), Some(990)), "З Новим роком!");
    }
    assert_eq!(say(at(1, 4, 14), Some(999)), "Говірка з вами");
    // The clock was set back.
    assert_eq!(say(at(5, 12, 14), Some(2000)), "Говірка з вами");
}

#[ignore = "1.2"]
#[test]
fn counts_words() {
    for (text, lang, n) in [
        ("Побачимося в офісі, близько полудня.", "uk", 5),
        ("It’s a well-known fact — isn't it?", "en", 6),
        ("", "en", 0),
        (" … — ", "uk", 0),
        ("我们明天见。", "zh", 3),
        ("Рядок\nі ще один", "uk", 4),
    ] {
        assert_eq!(words(text, lang), n, "{text}");
    }
}

#[ignore = "1.2"]
#[test]
fn the_first_dictation_is_celebrated_once() {
    tr::set(Ui::Ukrainian);
    let mut c = Counts::default();
    assert_eq!(c.typed(0, true), None); // nothing was typed
    let card = c.typed(4, true).unwrap();
    assert_eq!((card.0.as_str(), card.1.as_str()), ("Вийшло!", "Працює в будь-якій програмі"));
    assert_eq!(c.typed(4, true), None);
    assert_eq!(c.words, 8);
    // It isn't a milestone, so it comes without those too.
    assert!(Counts::default().typed(4, false).is_some());
}

#[ignore = "1.2"]
#[test]
fn milestones_are_rare() {
    tr::set(Ui::Ukrainian);
    let from = |words| Counts { words, begun: true, last: None };
    let card = from(995).typed(10, true).unwrap();
    assert_eq!((card.0.as_str(), card.1.as_str()), ("Уже 1000 слів", "Це приблизно 25 хвилин друку"));
    assert_eq!(from(995).typed(10, false), None);
    let mut told = Vec::new();
    let mut c = from(0);
    while c.words < 310_000 {
        if c.typed(70, true).is_some() {
            told.push(c.words / 1000);
        }
    }
    assert_eq!(told, [1, 10, 50, 100, 200, 300]);
}

#[ignore = "1.2"]
#[test]
fn the_counts_survive() {
    for c in [Counts::default(), Counts { words: 12_345, begun: true, last: Some(20_000) }] {
        assert_eq!(Counts::parse(&c.format()), c);
    }
    assert_eq!(Counts::parse("junk\nwords=many\n=\n"), Counts::default());
}
