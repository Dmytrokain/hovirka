use crate::settings_window::search::{Entry, find};
use crate::tr::{self, Ui};

fn titles(typed: &str) -> Vec<&'static str> {
    find(typed).iter().map(|e: &Entry| tr::tr(e.title)).collect()
}

#[ignore = "1.2"]
#[test]
fn finds_in_either_language() {
    tr::set(Ui::Ukrainian);
    let found = titles("мова");
    assert!(found.contains(&"Мова інтерфейсу"), "{found:?}");
    assert!(find("microphone").iter().any(|e| e.tab == "dictation"));
    assert!(find("мікрофон").iter().any(|e| e.tab == "dictation"));
    tr::set(Ui::English);
    assert!(titles("hands").contains(&"Hands-free"));
    // Nobody who reads English types this by chance, but no harm is done.
    assert!(find("зззз").is_empty());
}

#[ignore = "1.2"]
#[test]
fn part_of_a_word_is_enough() {
    tr::set(Ui::Ukrainian);
    for typed in ["сленг", "СЛЕНГ", "  слен ", "сле"] {
        assert!(find(typed).iter().any(|e| e.tab == "slang"), "{typed}");
    }
    // Several words may be in any order.
    assert!(titles("інтерфейсу мова").contains(&"Мова інтерфейсу"));
    let found = find("клавіш");
    assert!(found.iter().enumerate().all(|(i, e)| !found[i + 1..].contains(e)), "twice: {found:?}");
}

#[ignore = "1.2"]
#[test]
fn every_section_can_be_found() {
    for (lang, words) in [
        (Ui::Ukrainian, ["мови", "диктування", "слова", "сленг", "шаблони", "програм", "переписування", "вигляд", "тур"]),
        (Ui::English, ["languages", "dictation", "words", "slang", "snippets", "app", "rewrit", "look", "tour"]),
    ] {
        tr::set(lang);
        for (word, tab) in words.iter().zip(["languages", "dictation", "words", "slang", "snippets", "apps", "ai", "look", "help"]) {
            assert!(find(word).iter().any(|e| e.tab == tab), "{word}: {:?}", find(word));
        }
    }
}

#[ignore = "1.2"]
#[test]
fn nothing_for_nothing() {
    for typed in ["", "   ", "\t"] {
        assert!(find(typed).is_empty());
    }
}
