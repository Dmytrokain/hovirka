use crate::text::{rules, snippets};
use crate::words::lines;

#[test]
fn a_snippet_is_shown_and_kept_as_typed() {
    let shown = snippets::pair(r"my signature = Best regards,\nOlena = me").unwrap();
    assert_eq!(shown, ("my signature".into(), "Best regards,\nOlena = me".into()));
    assert_eq!(snippets::entry(&shown.0, &shown.1).unwrap(), r"my signature = Best regards,\nOlena = me");
    // As pasted on Windows.
    assert_eq!(snippets::entry("  a ", "b\r\nc\r"), Some(r"a = b\nc".into()));
    for (phrase, text) in [("", "x"), ("a", "  "), ("a=b", "x"), ("a\nb", "x")] {
        assert_eq!(snippets::entry(phrase, text), None, "{phrase:?} {text:?}");
    }
    for broken in ["", "=", "a =", "= b", "a"] {
        assert_eq!(snippets::pair(broken), None, "{broken:?}");
    }
}

#[test]
fn programs_are_shown_once_with_their_rules() {
    let all = lines("Telegram = no-period, lowercase\ntelegram.exe = no-breaks\nslack = No-Breaks, future\nword =\nnonsense\n= lowercase");
    assert_eq!(rules::list(&all), [("Telegram".into(), [true, true, true]), ("slack".into(), [false, false, true]), ("word".into(), [false; 3])]);
}

#[test]
fn a_rule_is_switched_for_one_program() {
    let mut all = lines("Telegram = no-period, future\ntelegram.exe = lowercase\nslack = no-breaks\n my own note");
    rules::switch(&mut all, "TELEGRAM", 1, false);
    rules::switch(&mut all, "telegram", 2, true);
    assert_eq!(rules::list(&all), [("Telegram".into(), [true, false, true]), ("slack".into(), [false, false, true])]);
    // What this version doesn't understand isn't lost.
    let text = all.join("\n");
    assert!(text.contains("future") && text.contains("my own note") && text.contains("slack = no-breaks"), "{text}");
    assert_eq!(rules::apply("Так.\nНі.", Some("Telegram"), &all), "Так. Ні");
    // Without any rule left, the program stays in the list.
    rules::switch(&mut all, "slack", 2, false);
    assert_eq!(rules::list(&all)[1], ("slack".into(), [false; 3]));
}

#[test]
fn programs_are_added_and_removed() {
    let mut all = lines("Telegram = no-period\ntelegram.exe = lowercase");
    assert!(rules::add(&mut all, "  Slack  ") && !rules::add(&mut all, "slack.exe"));
    for bad in ["", "  ", "a=b", "=", "a\nb"] {
        assert!(!rules::add(&mut all, bad), "{bad:?}");
    }
    assert_eq!(rules::list(&all).last().unwrap(), &("Slack".to_string(), [false; 3]));
    // Saving and reading the settings goes through `lines`.
    assert_eq!(rules::list(&lines(&all.join("\n"))), rules::list(&all));
    rules::remove(&mut all, "TELEGRAM");
    assert_eq!(rules::list(&all), [("Slack".to_string(), [false; 3])]);
}

/// A word, with how it sounds or without, as an entry of the user's words and back.
#[ignore = "1.2"]
#[test]
fn words_are_added_and_removed() {
    use crate::settings_window::lists::{add_word, word_parts};
    let mut words = vec!["Олена".to_string()];
    assert!(add_word(&mut words, " GitHub ", " гітхаб "));
    assert!(add_word(&mut words, "Rust", ""));
    assert_eq!(words, ["Олена", "гітхаб = GitHub", "Rust"]);
    // Nothing twice, nothing empty, and nothing that would become another entry.
    assert!(!add_word(&mut words, "Rust", " ") && !add_word(&mut words, "", "щось") && !add_word(&mut words, "  ", ""));
    assert_eq!(words.len(), 3);
    assert!(add_word(&mut words, "дві\nлінії", ""));
    assert_eq!(words[3], "дві лінії");
    assert_eq!(word_parts("гітхаб = GitHub"), ("GitHub".to_string(), Some("гітхаб".to_string())));
    assert_eq!(word_parts("Олена"), ("Олена".to_string(), None));
}
