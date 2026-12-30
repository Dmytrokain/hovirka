use crate::learn::{forms, suggest};

#[test]
#[ignore = "1.1"]
fn suggests_the_corrected_words() {
    assert_eq!(suggest("Залий це на гітхаб.", "Залий це на GitHub."), ["гітхаб = GitHub"]);
    assert_eq!(suggest("Я читаю маха яну щодня", "Я читаю Махаяну щодня"), ["маха яну = Махаяну"]);
    // Only the capitals differ: the word itself is enough.
    assert_eq!(suggest("Open github now", "Open GitHub now"), ["GitHub"]);
}

#[test]
#[ignore = "1.1"]
fn suggests_nothing_for_other_edits() {
    assert_eq!(suggest("на гітхаб", "на GitHub!").len(), 1); // so this test says something
    for (typed, corrected) in [
        ("Привіт, як справи", "Привіт! Як справи?"),    // punctuation and the capital after it
        ("Привіт", "Привіт і до побачення"),              // added words
        ("Привіт і до побачення", "Привіт"),              // removed words
        ("Зустріч о п'ятій", "Напиши мені завтра зранку"), // another text
        ("", "Привіт"),
        ("Привіт", "Привіт"),
    ] {
        assert_eq!(suggest(typed, corrected), Vec::<String>::new(), "{typed} -> {corrected}");
    }
}

#[test]
#[ignore = "1.1"]
fn offers_ukrainian_cases() {
    let f = forms("гітхаб = GitHub");
    for heard in ["гітхаба", "гітхабу", "гітхабом", "гітхабі"] {
        assert!(f.contains(&format!("{heard} = GitHub")), "{heard}: {f:?}");
    }
    assert!(!f.contains(&"гітхаб = GitHub".to_string()));
    // Nothing where the ending would have to be written too, or isn't known.
    for e in ["GitHub", "маха яна = Махаяна", "foo = Bar", ""] {
        assert!(forms(e).is_empty(), "{e}");
    }
}
